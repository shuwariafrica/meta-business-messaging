//! The calls the crate's types refuse. Each case in `tests/negatives` is a program that builds as the
//! right call, and fails as the wrong one, under the `bad` feature, with the error code its first line
//! names: a refusal for any other reason is no evidence of the rule.

#![allow(clippy::panic)] // A test asserts; a failed expectation is the finding.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

const CRATE: &str = env!("CARGO_MANIFEST_DIR");

/// The cases on disk, by name, sorted.
fn cases() -> Vec<(String, PathBuf)> {
    let dir = Path::new(CRATE).join("tests/negatives");
    let mut all: Vec<(String, PathBuf)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_stem()?.to_str()?.to_owned();
            (path.extension()? == "rs").then_some((name, path))
        })
        .collect();
    all.sort();
    all
}

/// A package of the cases, one program each, that depends on the crate by path. It lives in the test's
/// own directory, pinned to the crate's own `Cargo.lock`, so it resolves nothing anew.
fn package(cases: &[(String, PathBuf)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("negatives");
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    // A TOML literal string carries a path as it is, and holds no `'`.
    let literal = |path: &Path| {
        let text = path.to_str().unwrap_or_else(|| panic!("{} is not UTF-8", path.display()));
        assert!(!text.contains('\''), "{text} holds a `'`");
        format!("'{text}'")
    };
    let mut manifest = format!(
        "[package]\nname = \"negatives\"\nedition = \"2024\"\nversion = \"0.0.0\"\npublish = false\n\n[features]\nbad = []\n\n\
         [dependencies]\nmeta-business-messaging = {{ path = {} }}\nserde_json = \"1.0.151\"\n\n[workspace]\n",
        literal(Path::new(CRATE))
    );
    for (name, path) in cases {
        let _ = write!(manifest, "\n[[bin]]\nname = \"{name}\"\npath = {}\n", literal(path));
    }
    std::fs::write(dir.join("Cargo.toml"), manifest).unwrap_or_else(|e| panic!("{e}"));
    std::fs::copy(Path::new(CRATE).join("Cargo.lock"), dir.join("Cargo.lock")).unwrap_or_else(|e| panic!("{e}"));
    // Adds the package itself to the lock, and keeps every version the crate's lock pins.
    let (done, stderr) = cargo(&dir, &["metadata", "--offline", "--format-version", "1"]);
    assert!(done, "the cases' package does not resolve from the crate's lock:\n{stderr}");
    dir
}

/// `cargo <args>` on the package in `dir`, run from the crate's root so its toolchain and configuration
/// hold: whether it succeeded, and its stderr.
fn cargo(dir: &Path, args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO"))
        .current_dir(CRATE)
        .args(args)
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        .output()
        .unwrap_or_else(|e| panic!("cargo did not run: {e}"));
    (output.status.success(), String::from_utf8_lossy(&output.stderr).into_owned())
}

/// Why the case `name` at `path` does not hold, where it does not.
fn fault(dir: &Path, name: &str, path: &Path) -> Option<String> {
    let source = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let Some(code) = source.lines().next().and_then(|line| line.strip_prefix("// expect: ")) else {
        return Some(format!("{name}: no `// expect: E....` first line"));
    };
    let digits = code.strip_prefix('E').unwrap_or_default();
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Some(format!("{name}: `{code}` is no error code"));
    }
    let target = dir.join("target");
    let target = target.to_str().unwrap_or_else(|| panic!("{} is not UTF-8", target.display()));
    let check = ["check", "--offline", "--locked", "--quiet", "--color=never", "--target-dir", target, "--bin", name];
    let (built, stderr) = cargo(dir, &check);
    if !built {
        return Some(format!("{name}: the right call does not build:\n{stderr}"));
    }
    let (built, stderr) = cargo(dir, &[&check[..], &["--features", "bad"]].concat());
    if built {
        return Some(format!("{name}: the wrong call builds"));
    }
    (!stderr.contains(&format!("error[{code}]"))).then(|| format!("{name}: refused, but not with {code}:\n{stderr}"))
}

#[test]
fn each_wrong_call_is_refused_with_its_own_error_code() {
    let cases = cases();
    assert_eq!(cases.len(), 13, "the cases on disk: {cases:?}");
    let dir = package(&cases);
    let faults: Vec<String> = cases.iter().filter_map(|(name, path)| fault(&dir, name, path)).collect();
    assert!(faults.is_empty(), "{} of {} cases do not hold:\n{}", faults.len(), cases.len(), faults.join("\n"));
}
