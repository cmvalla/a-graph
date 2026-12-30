use a_graph::{Rule, run};

#[test]
fn prompt_cache_refused() {
    let raw = include_str!("prompt_cache_refused.yml");
    let errs = run::build(raw).err().expect("expected ollama to refuse cache: true");
    assert!(
        errs.0.iter().any(|e| e.rule == Rule::NotSupported),
        "expected not_supported: {errs}"
    );
}
