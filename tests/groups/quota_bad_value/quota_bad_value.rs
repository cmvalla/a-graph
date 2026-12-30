use a_graph::{Rule, run};

#[test]
fn quota_bad_value() {
    let base = include_str!("quota_bad_value.yml");
    for bad in ["0", "-5"] {
        let yml = base.replace("max_total_tokens: 0", &format!("max_total_tokens: {bad}"));
        let errs = run::build(&yml).err().expect("expected invalid quota error");
        assert!(
            errs.0.iter().any(|e| e.rule == Rule::BadValue),
            "bad value `{bad}` should fail with bad_value: {errs}"
        );
    }
    let large_u64 = base.replace("max_total_tokens: 0", "max_total_tokens: 10000000000000000000");
    assert!(run::build(&large_u64).is_ok());
}
