use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use a_graph::run;
use serde_json::json;

use crate::common::http::{Resp, listen};
use crate::common::with_ports;

#[tokio::test]
async fn retry_transient() {
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_c = Arc::clone(&hits);
    let (port, _) = listen(move |_| {
        if hits_c.fetch_add(1, Ordering::SeqCst) == 0 {
            Resp::status(503, r#"{"error":"overloaded"}"#)
        } else {
            Resp::ok(
                json!({
                    "model": "m",
                    "message": { "role": "assistant", "content": "recovered" },
                    "done": true,
                    "done_reason": "stop",
                    "prompt_eval_count": 1,
                    "eval_count": 1
                })
                .to_string(),
            )
        }
    })
    .await;

    let raw = include_str!("retry_transient.yml");
    let program = Arc::new(run::build(&with_ports(raw, &[("model", port)])).unwrap());
    let out = program.run("hi").await.unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 2);
    assert_eq!(out.items[0].message, Some(run::Content::Text("recovered".into())));
}
