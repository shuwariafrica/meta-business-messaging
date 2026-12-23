//! What reading costs per event: a Page body of 1,000 message events, the most Meta batches into one call,
//! and a WhatsApp body of 1,000 messages, each read 200 times. `cargo bench --bench read_cost` runs it in the
//! release profile, and it fails where a read of one event takes 50 microseconds or more, a hundred-thousandth
//! of the five seconds Meta waits for an answer.
use std::time::Instant;

use meta_business_messaging::{Messenger, Proven, WhatsApp, read};

fn main() {
    let event = r#"{"sender":{"id":"PSID"},"recipient":{"id":"PAGE"},"timestamp":1458692752478,"message":{"mid":"m_1","text":"Habari, bei ya kiatu hiki ni kiasi gani? https://example.com/p/1","reply_to":{"mid":"m_0"},"quick_reply":{"payload":"PRICE"}}}"#;
    let page = format!(r#"{{"object":"page","entry":[{{"id":"PAGE","time":1,"messaging":[{}]}}]}}"#, vec![event; 1000].join(","));
    let message = r#"{"from":"16505551234","id":"wamid.1","timestamp":"1749416383","type":"text","text":{"body":"Does it come in another color?"}}"#;
    let wa = format!(
        r#"{{"object":"whatsapp_business_account","entry":[{{"id":"1","changes":[{{"field":"messages","value":{{"messaging_product":"whatsapp","metadata":{{"display_phone_number":"1","phone_number_id":"2"}},"contacts":[{{"profile":{{"name":"S"}},"wa_id":"16505551234"}}],"messages":[{}]}}}}]}}]}}"#,
        vec![message; 1000].join(",")
    );
    let mut worst = 0.0_f64;
    let page_events: fn(&[u8]) -> usize = |b| read::<Messenger>(&Proven::new_unchecked(b)).iter().filter(|e| e.is_ok()).count();
    let wa_events: fn(&[u8]) -> usize = |b| read::<WhatsApp>(&Proven::new_unchecked(b)).iter().filter(|e| e.is_ok()).count();
    for (name, body, read_all) in [("page", page.as_bytes(), page_events), ("whatsapp", wa.as_bytes(), wa_events)] {
        assert_eq!(read_all(body), 1000, "{name}: every event reads");
        let start = Instant::now();
        for _ in 0..200 {
            assert_eq!(read_all(body), 1000);
        }
        let per_event = start.elapsed().as_secs_f64() * 1e6 / 200_000.0;
        println!("{name}: {} bytes, {per_event:.2} microseconds an event", body.len());
        worst = worst.max(per_event);
    }
    assert!(worst < 50.0, "a read of one event took {worst:.2} microseconds");
}
