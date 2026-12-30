use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use a_graph::{Rule, run};
use serde_json::json;

use crate::common::http::{Resp, listen};
use crate::common::with_ports;

#[tokio::test]
async fn quota_batch_calls() {
    // SAFETY: test-only env var for mock openai server.
    unsafe { std::env::set_var("A_GRAPH_TEST_QUOTA_OPENAI", "test-key") };
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_c = Arc::clone(&hits);
    let (port, _) = listen(move |_| {
        hits_c.fetch_add(1, Ordering::SeqCst);
        Resp::ok(
            json!({
                "id": "resp_1",
                "status": "completed",
                "output": [{ "type": "message", "content": [{ "type": "output_text", "text": "in" }] }],
                "usage": { "input_tokens": 1, "output_tokens": 1 }
            })
            .to_string(),
        )
    })
    .await;

    let raw = include_str!("quota_batch_calls.yml");
    let program = Arc::new(run::build(&with_ports(raw, &[("model", port)])).unwrap());
    let err = program.run("hi").await.unwrap_err();
    assert_eq!(err.rule, Rule::QuotaExceeded, "{err}");
    assert_eq!(
        hits.load(Ordering::SeqCst),
        1,
        "batch must not be submitted when over quota"
    );
}
