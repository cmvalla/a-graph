use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

struct StaticToken;

#[async_trait::async_trait]
impl TokenSource for StaticToken {
    async fn token(&self) -> Result<String, String> {
        Ok("test-bearer-token".into())
    }
}

fn vertex_batch_client(base: &str) -> Gemini {
    let mut m = vertex_model("us-central1");
    m.batch = Some(VertexBatch {
        input_uri: "gs://in-bucket/in/".into(),
        output_uri_prefix: "gs://out-bucket/out/".into(),
    });
    Gemini::vertex(&m, &Path::root().key("models").idx(0))
        .unwrap()
        .with_token_source(Box::new(StaticToken))
        .with_batch_urls(
            format!("{base}/v1/projects/my-project/locations/us-central1/batchPredictionJobs"),
            base,
        )
        .with_poll_interval(Duration::from_millis(5))
}

/// Mixing requests without a schema and requests with distinct schemas creates one Vertex AI
/// batch job per distinct schema, each JSONL holding only its own rows, and returns every answer
/// under its original request id.
#[tokio::test]
async fn vertex_batch_split() {
    let uploads = Arc::new(Mutex::new(Vec::<Vec<Value>>::new()));
    let uploads_srv = Arc::clone(&uploads);
    let jobs_created = Arc::new(AtomicUsize::new(0));
    let jobs_srv = Arc::clone(&jobs_created);

    let (base, _) = serve(move |req: &Req| {
        if req.method == "POST" && req.path.starts_with("/upload/storage/v1/b/in-bucket/o") {
            let lines: Vec<Value> = req
                .body
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str::<Value>(l).unwrap())
                .collect();
            uploads_srv.lock().unwrap().push(lines);
            return Resp::ok(r#"{"name":"in/a-graph.jsonl"}"#);
        }
        if req.method == "POST" && req.path == "/v1/projects/my-project/locations/us-central1/batchPredictionJobs" {
            let idx = jobs_srv.fetch_add(1, Ordering::SeqCst);
            return Resp::ok(
                json!({
                    "name": format!("projects/my-project/locations/us-central1/batchPredictionJobs/job{idx}"),
                    "state": "JOB_STATE_SUCCEEDED",
                    "outputInfo": { "gcsOutputDirectory": format!("gs://out-bucket/out/pred-{idx}") }
                })
                .to_string(),
            );
        }
        if req.method == "GET"
            && req
                .path
                .starts_with("/v1/projects/my-project/locations/us-central1/batchPredictionJobs/job")
        {
            let idx = req.path.rsplit("job").next().unwrap_or("0");
            return Resp::ok(
                json!({
                    "name": format!("job{idx}"),
                    "state": "JOB_STATE_SUCCEEDED",
                    "outputInfo": { "gcsOutputDirectory": format!("gs://out-bucket/out/pred-{idx}") }
                })
                .to_string(),
            );
        }
        if req.method == "GET" && req.path.starts_with("/storage/v1/b/out-bucket/o?prefix=") {
            let idx = req.path.rsplit("pred-").next().unwrap_or("0").trim_end_matches("%2F");
            return Resp::ok(json!({ "items": [{ "name": format!("out/pred-{idx}/predictions.jsonl") }] }).to_string());
        }
        if req.method == "GET" && req.path.contains("predictions.jsonl") {
            let idx: usize = req
                .path
                .split("pred-")
                .nth(1)
                .and_then(|s| s.split("%2F").next())
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let answer = format!("ans-job-{idx}");
            let line = json!({
                "key": "REC00000000",
                "status": "",
                "response": {
                    "candidates": [{
                        "content": { "role": "model", "parts": [{ "text": answer }] },
                        "finishReason": "STOP"
                    }]
                }
            });
            return Resp::ok(format!("{line}\n"));
        }
        Resp::status(404, "{}")
    })
    .await;

    let plain = call("plain");
    let mut with_a = call("schema a");
    with_a.schema =
        Some(json!({ "type": "object", "properties": { "a": { "type": "integer" } }, "additionalProperties": false }));
    let mut with_b = call("schema b");
    with_b.schema =
        Some(json!({ "type": "object", "properties": { "b": { "type": "string" } }, "additionalProperties": false }));

    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let results = vertex_batch_client(&base)
        .invoke_batch(
            vec![
                BatchRequest {
                    id: "r_plain".into(),
                    invocation: plain,
                },
                BatchRequest {
                    id: "r_a".into(),
                    invocation: with_a,
                },
                BatchRequest {
                    id: "r_b".into(),
                    invocation: with_b,
                },
            ],
            tx,
        )
        .await
        .unwrap();

    assert_eq!(
        jobs_created.load(Ordering::SeqCst),
        3,
        "expected one job per distinct schema"
    );
    let files = uploads.lock().unwrap();
    assert_eq!(files.len(), 3);
    assert_eq!(files[0].len(), 1);
    assert!(files[0][0]["request"].get("generationConfig").is_none());
    assert_eq!(files[1].len(), 1);
    assert!(
        files[1][0]["request"]["generationConfig"]["responseFormat"][0]["text"]["schema"]["properties"]
            .get("a")
            .is_some()
    );
    assert_eq!(files[2].len(), 1);
    assert!(
        files[2][0]["request"]["generationConfig"]["responseFormat"][0]["text"]["schema"]["properties"]
            .get("b")
            .is_some()
    );

    let get = |id: &str| {
        results
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .result
            .as_ref()
            .unwrap()
            .message
            .as_deref()
            .unwrap()
    };
    assert_eq!(get("r_plain"), "ans-job-0");
    assert_eq!(get("r_a"), "ans-job-1");
    assert_eq!(get("r_b"), "ans-job-2");
}
