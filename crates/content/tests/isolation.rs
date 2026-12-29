use cogore_content::{
    IsolationResource, IsolationRule, LevelSpec, LevelType, validate_isolation_rules,
};

fn level() -> LevelSpec {
    serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-20.json"
    ))
    .unwrap()
}
fn rule(a: &str, b: &str) -> IsolationRule {
    IsolationRule {
        classes: [a.into(), b.into()],
        resource: IsolationResource::ServiceWorkerPool,
    }
}

#[test]
fn fixed_rules_bind_existing_distinct_classes_and_supported_level_types() {
    let mut level = level();
    level.isolation_rules = vec![rule("checkout", "batch")];
    for kind in [
        LevelType::Build,
        LevelType::Fix,
        LevelType::Tune,
        LevelType::Survive,
    ] {
        level.level_type = kind;
        validate_isolation_rules(&level).unwrap();
    }
    for kind in [LevelType::Estimate, LevelType::Choose, LevelType::Order] {
        level.level_type = kind;
        assert!(validate_isolation_rules(&level).is_err());
    }
    level.level_type = LevelType::Build;
    for pair in [
        ("checkout", "checkout"),
        ("checkout", "missing"),
        ("", "batch"),
    ] {
        level.isolation_rules = vec![rule(pair.0, pair.1)];
        assert!(validate_isolation_rules(&level).is_err());
    }
    level.isolation_rules = vec![rule("checkout", "batch"), rule("batch", "checkout")];
    assert!(validate_isolation_rules(&level).is_err());
    level.isolation_rules = vec![rule("checkout", "batch"); 2];
    assert!(validate_isolation_rules(&level).is_err());
    let lab: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/quorum/quorum-17.json"
    ))
    .unwrap();
    level.isolation_rules.truncate(1);
    level.lab = lab.lab;
    assert!(level.lab.is_some());
    assert!(validate_isolation_rules(&level).is_err());
}

#[test]
fn all_six_pairs_fit_and_string_lengths_are_bounded() {
    let mut level = level();
    let mut class = level.traffic.classes[0].clone();
    class.id = "third".into();
    level.traffic.classes.push(class.clone());
    class.id = "fourth".into();
    level.traffic.classes.push(class);
    let ids = ["checkout", "batch", "third", "fourth"];
    level.isolation_rules.clear();
    for first in 0..ids.len() {
        for second in first + 1..ids.len() {
            level.isolation_rules.push(rule(ids[first], ids[second]));
        }
    }
    validate_isolation_rules(&level).unwrap();
    level.isolation_rules.push(rule("checkout", "batch"));
    assert!(validate_isolation_rules(&level).is_err());
    for length in [1, 64, 65] {
        let id = "a".repeat(length);
        level.traffic.classes[0].id = id.clone();
        level.isolation_rules = vec![rule(&id, "batch")];
        assert_eq!(validate_isolation_rules(&level).is_ok(), length <= 64);
    }
    for id in ["bad.id", "Bad", "-bad", "bad-", "has space", "bad\n"] {
        level.traffic.classes[0].id = id.into();
        level.isolation_rules = vec![rule(id, "batch")];
        assert!(validate_isolation_rules(&level).is_err());
    }
}

#[test]
fn absent_and_empty_rules_preserve_old_bytes_and_cannot_add_unknown_controls() {
    let original: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let bytes = serde_json::to_vec(&original).unwrap();
    let mut explicit = serde_json::to_value(&original).unwrap();
    assert!(explicit.get("isolationRules").is_none());
    explicit["isolationRules"] = serde_json::json!([]);
    let explicit: LevelSpec = serde_json::from_value(explicit).unwrap();
    assert_eq!(serde_json::to_vec(&explicit).unwrap(), bytes);
    assert_eq!(
        cogore_content::sha256(&serde_json::to_vec(&explicit).unwrap()),
        cogore_content::sha256(&bytes)
    );
    for value in [
        serde_json::json!({"classes":["a"],"resource":"serviceWorkerPool"}),
        serde_json::json!({"classes":["a","b","c"],"resource":"serviceWorkerPool"}),
        serde_json::json!({"classes":["a","b"],"resource":"database"}),
        serde_json::json!({"classes":["a","b"],"resource":"serviceWorkerPool","editable":true}),
    ] {
        assert!(serde_json::from_value::<IsolationRule>(value).is_err());
    }
    let schema = serde_json::to_value(schemars::schema_for!(LevelSpec)).unwrap();
    assert_eq!(schema["properties"]["isolationRules"]["maxItems"], 6);
    assert!(
        schema["properties"]["isolationRules"]
            .get("default")
            .is_none()
    );
}
