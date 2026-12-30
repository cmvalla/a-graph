use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use a_graph::{Rule, run};

use crate::common::http::{Resp, listen};
use crate::common::with_ports;

#[tokio::test]
async fn retry_no_400() {
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_c = Arc::clone(&hits);
    let (port, _) = listen(move |_| {
        hits_c.fetch_add(1, Ordering::SeqCst);
        Resp::status(400, r#"{"error":"bad request"}"#)
    })
    .await;

    let raw = include_str!("retry_no_400.yml");
    let program = Arc::new(run::build(&with_ports(raw, &[("model", port)])).unwrap());
    let err = program.run("hi").await.unwrap_err();
    assert_eq!(err.rule, Rule::ModelFailed);
    assert_eq!(hits.load(Ordering::SeqCst), 1, "400 must not be retried");
}
