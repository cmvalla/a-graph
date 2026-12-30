use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use a_graph::{Rule, run};
use serde_json::json;

use crate::common::http::{Resp, listen};
use crate::common::with_ports;

fn ollama_ok(text: &str) -> String {
    json!({
        "model": "m",
        "message": { "role": "assistant", "content": text },
        "done": true,
        "done_reason": "stop",
        "prompt_eval_count": 5,
        "eval_count": 5
    })
    .to_string()
}

#[tokio::test]
async fn quota_tokens() {
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_c = Arc::clone(&hits);
    let (port, _) = listen(move |_| {
        hits_c.fetch_add(1, Ordering::SeqCst);
        Resp::ok(ollama_ok("paid"))
    })
    .await;

    let raw = include_str!("quota_tokens.yml");
    let mut program = run::build(&with_ports(raw, &[("model", port)])).unwrap();
    let seen_events = Arc::new(Mutex::new(Vec::<String>::new()));
    let se = Arc::clone(&seen_events);
    program.observer = Some(Arc::new(move |ev| {
        se.lock().unwrap().push(ev.code.clone());
    }));

    let err = Arc::new(program).run("hi").await.unwrap_err();
    assert_eq!(err.rule, Rule::QuotaExceeded, "{err}");
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    let evs = seen_events.lock().unwrap();
    assert!(
        evs.iter().any(|c| c == "model.call"),
        "model.call must be emitted: {evs:?}"
    );
    assert!(
        evs.iter().any(|c| c == "node.end"),
        "node a must finish cleanly: {evs:?}"
    );
}
