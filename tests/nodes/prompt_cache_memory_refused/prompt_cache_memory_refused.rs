use a_graph::{Rule, run};

#[test]
fn prompt_cache_memory_refused() {
    let raw = include_str!("prompt_cache_memory_refused.yml");
    let errs = run::build(raw)
        .err()
        .expect("expected synt.model (ollama) to refuse cache: true on synt.prompt");
    assert!(
        errs.0
            .iter()
            .any(|e| e.rule == Rule::NotSupported && e.path.to_string().contains("external.memory[0].synt.model")),
        "expected not_supported at external.memory[0].synt.model: {errs}"
    );
}
