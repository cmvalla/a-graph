use std::sync::Arc;

use a_graph::{Rule, run};
use serde_json::json;

use crate::common::http::{Resp, listen};
use crate::common::with_ports;

#[tokio::test]
async fn quota_parallel() {
    let (port, _) = listen(|_| {
        Resp::ok(
            json!({
                "model": "m",
                "message": { "role": "assistant", "content": "ok" },
                "done": true,
                "done_reason": "stop",
                "prompt_eval_count": 10,
                "eval_count": 10
            })
            .to_string(),
        )
    })
    .await;

    let raw = include_str!("quota_parallel.yml");
    let program = Arc::new(run::build(&with_ports(raw, &[("model", port)])).unwrap());
    let err = program.run("hi").await.unwrap_err();
    assert_eq!(err.rule, Rule::QuotaExceeded, "{err}");
}
