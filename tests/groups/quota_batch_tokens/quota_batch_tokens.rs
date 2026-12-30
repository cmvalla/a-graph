use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use a_graph::{Rule, run};
use serde_json::json;

use crate::common::http::{Req, Resp, listen};
use crate::common::with_ports;

fn msg(text: &str, in_tok: u64, out_tok: u64) -> serde_json::Value {
    json!({
        "id": "msg_1",
        "type": "message",
        "role": "assistant",
        "model": "claude-haiku-4-5",
        "content": [{ "type": "text", "text": text }],
        "stop_reason": "end_turn",
        "usage": { "input_tokens": in_tok, "output_tokens": out_tok }
    })
}

/// A batch job's responses are counted towards `max_total_tokens`, so the next call (`out_n`)
/// is refused with `quota_exceeded`.
#[tokio::test]
async fn quota_batch_tokens() {
    // SAFETY: test-only env var for mock anthropic server.
    unsafe { std::env::set_var("A_GRAPH_TEST_QUOTA_ANTHROPIC", "test-key") };
    let messages_calls = Arc::new(AtomicUsize::new(0));
    let mc = Arc::clone(&messages_calls);
    let (port, _) = listen(move |req: &Req| {
        if req.path == "/v1/messages" {
            mc.fetch_add(1, Ordering::SeqCst);
            // `start_n` uses 2 tokens (< 15)
            return Resp::ok(msg("in", 1, 1).to_string());
        }
        if req.path == "/v1/messages/batches" && req.method == "POST" {
            return Resp::ok(
                json!({
                    "id": "msgbatch_1",
                    "processing_status": "ended",
                    "results_url": "/v1/messages/batches/msgbatch_1/results"
                })
                .to_string(),
            );
        }
        if req.path == "/v1/messages/batches/msgbatch_1" && req.method == "GET" {
            return Resp::ok(
                json!({
                    "id": "msgbatch_1",
                    "processing_status": "ended",
                    "results_url": "/v1/messages/batches/msgbatch_1/results"
                })
                .to_string(),
            );
        }
        if req.path == "/v1/messages/batches/msgbatch_1/results" {
            // Each branch uses 10 tokens (total 22 >= 15)
            let r0 = json!({ "custom_id": "0", "result": { "type": "succeeded", "message": msg("a", 5, 5) } });
            let r1 = json!({ "custom_id": "1", "result": { "type": "succeeded", "message": msg("b", 5, 5) } });
            return Resp::ok(format!("{r0}\n{r1}\n"));
        }
        Resp::status(404, "{}")
    })
    .await;

    let raw = include_str!("quota_batch_tokens.yml");
    let program = Arc::new(run::build(&with_ports(raw, &[("model", port)])).unwrap());
    let err = program.run("hi").await.unwrap_err();
    assert_eq!(err.rule, Rule::QuotaExceeded, "{err}");
    assert_eq!(
        messages_calls.load(Ordering::SeqCst),
        1,
        "out_n must not be called after batch pushes tokens over max_total_tokens"
    );
}
