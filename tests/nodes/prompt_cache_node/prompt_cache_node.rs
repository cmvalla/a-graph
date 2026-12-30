use std::sync::{Arc, Mutex};

use a_graph::run;
use serde_json::{Value, json};

use crate::common::http::{Resp, listen};
use crate::common::with_ports;

fn anthropic_ok(text: &str) -> String {
    json!({
        "id": "msg_1",
        "type": "message",
        "role": "assistant",
        "model": "claude-haiku-4-5-20251001",
        "content": [{ "type": "text", "text": text }],
        "stop_reason": "end_turn",
        "usage": {
            "input_tokens": 10,
            "output_tokens": 5,
            "cache_read_input_tokens": 42,
            "cache_creation_input_tokens": 128
        }
    })
    .to_string()
}

#[tokio::test]
async fn prompt_cache_node() {
    // SAFETY: test-only env var for mock anthropic server.
    unsafe { std::env::set_var("A_GRAPH_TEST_CACHE_ANTHROPIC", "test-key") };
    let (port, seen) = listen(|_| Resp::ok(anthropic_ok("ok"))).await;
    let mem_path = std::env::temp_dir().join(format!("a_graph_cache_mem_{}.json", std::process::id()));
    let _ = std::fs::remove_file(&mem_path);

    let raw = include_str!("prompt_cache_node.yml").replace("{{mem_path}}", &mem_path.display().to_string());
    let mut program = run::build(&with_ports(&raw, &[("model", port)])).unwrap();
    let cache_fields = Arc::new(Mutex::new((0u64, 0u64)));
    let cf = Arc::clone(&cache_fields);
    program.observer = Some(Arc::new(move |ev| {
        if ev.code == "node.end" {
            let r = ev
                .fields
                .iter()
                .find(|(k, _)| k == "cache_read_tokens")
                .and_then(|(_, v)| v.as_u64())
                .unwrap_or(0);
            let w = ev
                .fields
                .iter()
                .find(|(k, _)| k == "cache_write_tokens")
                .and_then(|(_, v)| v.as_u64())
                .unwrap_or(0);
            *cf.lock().unwrap() = (r, w);
        }
    }));

    let program = Arc::new(program);
    program.run("first").await.unwrap();
    program.run("second").await.unwrap();
    let _ = std::fs::remove_file(&mem_path);

    assert_eq!(*cache_fields.lock().unwrap(), (42, 128));

    let reqs = seen.lock().unwrap();
    assert!(
        reqs.len() >= 3,
        "expected node calls + memory summary call, got {}",
        reqs.len()
    );
    let mut saw_node_cache = false;
    let mut saw_synt_cache = false;
    for r in reqs.iter() {
        let body: Value = serde_json::from_str(&r.body).unwrap();
        if body["system"]
            == json!([{
                "type": "text",
                "text": "Node cached system.",
                "cache_control": { "type": "ephemeral" }
            }])
        {
            saw_node_cache = true;
        }
        if body["system"]
            == json!([{
                "type": "text",
                "text": "Summary cached system.",
                "cache_control": { "type": "ephemeral" }
            }])
        {
            saw_synt_cache = true;
        }
    }
    assert!(saw_node_cache, "node prompt did not send cache_control");
    assert!(saw_synt_cache, "memory summary prompt did not send cache_control");
}
