use std::sync::{
    Arc,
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
async fn quota_calls() {
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_c = Arc::clone(&hits);
    let (port, _) = listen(move |_| {
        hits_c.fetch_add(1, Ordering::SeqCst);
        Resp::ok(ollama_ok("ok"))
    })
    .await;

    let raw = include_str!("quota_calls.yml");
    let program = Arc::new(run::build(&with_ports(raw, &[("model", port)])).unwrap());
    let err = program.run("hi").await.unwrap_err();
    assert_eq!(err.rule, Rule::QuotaExceeded, "{err}");
    assert_eq!(hits.load(Ordering::SeqCst), 1, "second call must not be sent");
}
