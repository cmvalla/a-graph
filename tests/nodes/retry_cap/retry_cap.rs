use a_graph::{Rule, run};

#[test]
fn retry_cap() {
    let raw = include_str!("retry_cap.yml");
    let errs = run::build(raw).err().expect("expected retries cap error");
    assert!(
        errs.0
            .iter()
            .any(|e| e.rule == Rule::BadValue && e.path.to_string().contains("retries")),
        "expected retries cap error: {errs}"
    );
}
