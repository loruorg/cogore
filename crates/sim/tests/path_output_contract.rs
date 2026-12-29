#![cfg(feature = "labs")]
//! Projection wire checks. This target does not select a public Path runtime.
use cogore_content::{
    Ps,
    path::{Count64, PathId, PhysicsHash},
};
use cogore_sim::{SimInput, TestReport, VisualBudget, physical_timing};
use serde::Serialize;
use serde_json::json;
#[allow(dead_code)]
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
#[allow(dead_code)]
#[path = "../src/labs/path/identity.rs"]
mod identity;
#[allow(dead_code)]
#[path = "../src/labs/path/output.rs"]
mod output;
use output::*;

fn hash() -> PhysicsHash {
    PhysicsHash::new("0".repeat(64)).unwrap()
}

#[test]
fn canonical_digest_keeps_bytes_and_hash_from_one_encoding() {
    struct Counted(std::cell::Cell<u32>);
    impl Serialize for Counted {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            self.0.set(self.0.get() + 1);
            serializer.serialize_u8(7)
        }
    }
    let value = Counted(std::cell::Cell::new(0));
    let (bytes, hash) = identity::canonical_digest(identity::Domain::Input, &value, 1).unwrap();
    assert_eq!(bytes, b"7");
    assert_eq!(value.0.get(), 1);
    assert_eq!(
        serde_json::to_value(hash).unwrap(),
        blake3::hash(b"cogore/path/input/v1\x007")
            .to_hex()
            .to_string()
    );
    assert!(identity::canonical_digest(identity::Domain::Input, &value, 0).is_err());
}
fn id() -> PathId {
    PathId::new("set").unwrap()
}
fn terms() -> PathTimingTerms {
    PathTimingTerms {
        propagation_ps: Ps::new(0),
        serialization_ps: Ps::new(0),
        switching_ps: Ps::new(0),
        stack_ps: Ps::new(0),
        queue_ps: Ps::new(0),
        device_ps: Ps::new(0),
        compute_ps: Ps::new(0),
        setup_ps: Ps::new(0),
    }
}
fn pending() -> PathPendingIdentity {
    PathPendingIdentity::FrameEvents(FramePendingIdentity {
        input_hash: hash(),
        path_set_id: id(),
        time_ps: Ps::new(0),
        next_serial: Count64::new(1),
        messages: vec![],
        frames: vec![],
        queues: vec![],
        resources: vec![],
        visits: vec![],
        events: vec![],
    })
}

#[test]
fn ratio_preserves_fraction_and_reduces_without_a_ceiling() {
    let ratio = RatioPs::try_from(physical_timing::RatioPs::new(10, 6).unwrap()).unwrap();
    let bytes = identity::canonical_bytes(&ratio, 100).unwrap();
    assert_eq!(bytes, br#"{"denominator":"3","numerator":"5"}"#);
    let zero = RatioPs::try_from(physical_timing::RatioPs::new(0, 99).unwrap()).unwrap();
    assert_eq!(
        serde_json::to_value(zero).unwrap(),
        json!({"numerator":"0","denominator":"1"})
    );
    let high =
        RatioPs::try_from(physical_timing::RatioPs::new(u128::from(u64::MAX) * 2 - 1, 2).unwrap())
            .unwrap();
    assert_eq!(
        serde_json::to_value(high).unwrap()["numerator"],
        "36893488147419103229"
    );
    assert!(RatioPs::try_from(physical_timing::RatioPs::new(u128::MAX, 1).unwrap()).is_err());
}

#[test]
fn canonical_writer_preserves_old_float_escape_and_array_rules() {
    #[derive(Serialize)]
    struct OldNumbers {
        z: f64,
        a: Vec<f64>,
        text: &'static str,
    }
    let value = OldNumbers {
        z: -0.0,
        a: vec![1.0, 1e-7, 3.5],
        text: "λ\n\"\\",
    };
    assert_eq!(
        identity::canonical_bytes(&value, 1024).unwrap(),
        "{\"a\":[1.0,1e-7,3.5],\"text\":\"λ\\n\\\"\\\\\",\"z\":-0.0}".as_bytes()
    );
}

#[test]
fn pending_bytes_include_kind_empty_arrays_and_decimal_counts() {
    let value = pending();
    let expected = format!(
        "{{\"events\":[],\"frames\":[],\"inputHash\":\"{}\",\"kind\":\"frameEvents\",\"messages\":[],\"nextSerial\":\"1\",\"pathSetId\":\"set\",\"queues\":[],\"resources\":[],\"timePs\":\"0\",\"visits\":[]}}",
        "0".repeat(64)
    );
    assert_eq!(
        identity::canonical_bytes(&value, 1024).unwrap(),
        expected.as_bytes()
    );
    let mut expected_hash = blake3::Hasher::new();
    expected_hash.update(b"cogore/path/pending/v1\0");
    expected_hash.update(expected.as_bytes());
    assert_eq!(
        identity::pending_hash(&value).unwrap().as_str(),
        expected_hash.finalize().to_hex().as_str()
    );
    let domains = [
        identity::Domain::Input,
        identity::Domain::Result,
        identity::Domain::Pending,
        identity::Domain::Comparison,
    ];
    let hashes: std::collections::BTreeSet<_> = domains
        .into_iter()
        .map(|domain| identity::digest(domain, &value).unwrap())
        .collect();
    assert_eq!(hashes.len(), 4);
}

#[test]
fn scheduled_delay_has_no_service_or_future_boundary_claim() {
    let ratio = RatioPs::try_from(physical_timing::RatioPs::integer(Ps::new(7))).unwrap();
    let value = PathVisitIdentity::Delay(DelayVisitIdentity {
        key: VisitKey {
            message_index: 0,
            frame_index: 1,
            action_index: 2,
        },
        segment_id: PathId::new("delay").unwrap(),
        eligibility_ps: Ps::new(7),
        upstream_header_at: ratio,
        upstream_tail_at: ratio,
        header_at: None,
        tail_at: None,
        critical_path: terms(),
        state: DelayVisitState::Scheduled,
    });
    let value = serde_json::to_value(value).unwrap();
    assert_eq!(value["kind"], "delay");
    assert_eq!(value["state"], "scheduled");
    for absent in [
        "resourceId",
        "reservationBytes",
        "txStartPs",
        "headerAt",
        "tailAt",
    ] {
        assert!(value.get(absent).is_none(), "{absent}");
    }
    assert_eq!(value["criticalPath"]["setupPs"], "0");
}

#[test]
fn exact_byte_limit_rejects_overflow_without_a_partial_result() {
    assert_eq!(identity::canonical_bytes(&"x", 3).unwrap(), b"\"x\"");
    assert!(identity::canonical_bytes(&"x", 2).is_err());
    assert!(identity::canonical_bytes(&"x", identity::MAX_OUTPUT_BYTES + 1).is_err());
    assert_eq!(identity::canonical_bytes(&"x", 3).unwrap(), b"\"x\"");
}

#[test]
fn output_schemas_are_closed_and_new_state_names_are_explicit() {
    let schema = serde_json::to_value(schemars::schema_for!(PathPendingIdentity)).unwrap();
    assert!(schema.to_string().contains("scheduled"));
    assert!(schema.to_string().contains("serviceAndPropagation"));
    assert!(schema.to_string().contains("delayStart"));
    assert!(schema.to_string().contains("additionalProperties\":false"));
    let ratio = serde_json::to_value(schemars::schema_for!(RatioPs)).unwrap();
    assert_eq!(ratio["additionalProperties"], false);
}

#[test]
fn every_alpha_event_and_resource_union_variant_has_a_finite_schema_bound() {
    let schema = serde_json::to_value(schemars::schema_for!(AlphaEventAction)).unwrap();
    let variants = schema["oneOf"].as_array().unwrap();
    assert_eq!(variants.len(), 3);
    for variant in variants {
        let fields = &variant["properties"];
        let (index, maximum) = if fields.get("messageIndex").is_some() {
            (&fields["messageIndex"], 1023)
        } else {
            (&fields["taskIndex"], 131071)
        };
        assert_eq!(index["minimum"], 0);
        assert_eq!(index["maximum"], maximum);
        assert_eq!(index["x-rejectNegativeZero"], true);
    }
    let schema = serde_json::to_value(schemars::schema_for!(ResourceIdentity)).unwrap();
    let variants = schema["oneOf"].as_array().unwrap();
    assert_eq!(variants.len(), 2);
    for variant in variants {
        assert_eq!(variant["properties"]["rows"]["maxItems"], 256);
    }
}

#[test]
fn full_and_summary_keep_one_semantic_result_hash() {
    let zero = Count64::new(0);
    let identity = PathResultIdentity {
        schema: 1,
        input_hash: hash(),
        path_set_id: id(),
        model: PathModel::FrameEvents,
        complete: true,
        pass: true,
        stop_reason: PathStopReason::AllTerminal,
        observed_until_ps: Ps::new(0),
        totals: PathLogicalTotals {
            scheduled_messages: zero,
            not_released_messages: zero,
            released_messages: zero,
            completed_messages: zero,
            failed_messages: zero,
            pending_messages: zero,
            logical_payload_bytes: zero,
            logical_complete_frame_bytes: zero,
        },
        messages: vec![],
        resources: ResourceIdentity::FrameEvents { rows: vec![] },
        pending_state_hash: identity::pending_hash(&pending()).unwrap(),
    };
    let result_hash = identity::result_hash(&identity).unwrap();
    let full = SinglePathResult::Full {
        kind: SingleKind::Single,
        identity: identity.clone(),
        result_hash: result_hash.clone(),
        timeline: PathTimeline {
            observed_records: 0,
            records: vec![],
        },
    };
    let summary = SinglePathResult::Summary {
        kind: SingleKind::Single,
        identity,
        result_hash,
    };
    let full = serde_json::to_value(full).unwrap();
    let summary = serde_json::to_value(summary).unwrap();
    assert_eq!(full["resultHash"], summary["resultHash"]);
    assert_eq!(full["identity"], summary["identity"]);
    assert_eq!(full["kind"], "single");
    assert_eq!(full["detail"], "full");
    assert_eq!(summary["detail"], "summary");
    assert_eq!(full["timeline"], json!({"observedRecords":0,"records":[]}));
    assert!(summary.get("timeline").is_none());
}
