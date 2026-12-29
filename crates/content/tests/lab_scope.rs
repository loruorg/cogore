use cogore_content::{BoardSnapshot, LevelSpec, Part, lab_scope::*};
fn level() -> LevelSpec {
    serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))
    .unwrap()
}
#[test]
fn core_rejects_all_queue_lab_parts_on_normal_and_imported_boards() {
    let mut level = level();
    level.lab = None;
    for (part_type, _) in LAB_ONLY_PARTS {
        let board = BoardSnapshot {
            parts: vec![Part {
                id: "part".into(),
                part_type: part_type.into(),
                ..Part::default()
            }],
            ..BoardSnapshot::default()
        };
        assert!(validate_lab_part_scope(&level, &board).is_err());
    }
    for ordinary in ["queue.managed", "queue.rabbit", "svc.worker", "client.web"] {
        assert_eq!(lab_part_scope(ordinary), None);
        let board = BoardSnapshot {
            parts: vec![Part {
                id: "part".into(),
                part_type: ordinary.into(),
                ..Part::default()
            }],
            ..BoardSnapshot::default()
        };
        assert!(validate_lab_part_scope(&level, &board).is_ok());
    }
}
#[test]
fn v2_add_tray_excludes_protected_endpoints() {
    for part in [
        "queue.producer",
        "queue.inbox",
        "queue.worker",
        "queue.work",
    ] {
        assert!(!lab_part_addable(LabPartScope::WorkQueueV2, part));
    }
    for part in ["queue.dispatcher", "queue.records", "queue.timer"] {
        assert!(lab_part_addable(LabPartScope::WorkQueueV2, part));
    }
}

#[cfg(feature = "lab-codec")]
#[test]
fn trusted_queue_versions_accept_only_their_own_lab_part_types() {
    use cogore_content::{LabSpec, work_queue::WorkQueueSpec, work_queue_v2::WorkQueueSpecV2};
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../packages/schema/fixtures/work-queue-json.json"
    ))
    .unwrap();
    let v1 = WorkQueueSpec::parse_json(corpus["spec"].to_string().as_bytes()).unwrap();
    let v2 = WorkQueueSpecV2::parse_json(include_bytes!(
        "../../sim/tests/fixtures/work_queue_v2/sources/s1.json"
    ))
    .unwrap();
    for (lab, scope) in [
        (
            LabSpec::WorkQueue {
                source: Box::new(v1),
            },
            LabPartScope::WorkQueueV1,
        ),
        (
            LabSpec::WorkQueueV2 {
                source: Box::new(v2),
            },
            LabPartScope::WorkQueueV2,
        ),
    ] {
        let mut level = level();
        level.lab = Some(lab);
        assert_eq!(trusted_lab_part_scope(&level), Some(scope));
        for (part_type, required) in LAB_ONLY_PARTS {
            let board = BoardSnapshot {
                parts: vec![Part {
                    id: "part".into(),
                    part_type: part_type.into(),
                    ..Part::default()
                }],
                ..BoardSnapshot::default()
            };
            assert_eq!(
                validate_lab_part_scope(&level, &board).is_ok(),
                required == scope,
                "{scope:?}: {part_type}"
            );
        }
    }
}

#[cfg(feature = "lab-codec")]
#[test]
fn v2_scope_ids_match_every_closed_actor_role() {
    use cogore_content::work_queue_v2::WorkQueueActorRoleV2 as Role;
    use std::collections::BTreeSet;
    let roles = [
        Role::Producer,
        Role::Worker,
        Role::Inbox,
        Role::Dispatcher,
        Role::Store,
        Role::Timer,
    ];
    let expected: BTreeSet<_> = roles.iter().map(|role| role.catalog_id()).collect();
    let actual: BTreeSet<_> = LAB_ONLY_PARTS
        .iter()
        .filter_map(|(id, scope)| (*scope == LabPartScope::WorkQueueV2).then_some(*id))
        .collect();
    assert_eq!(actual, expected);
    for role in roles {
        assert_eq!(Role::from_catalog_id(role.catalog_id()), Some(role));
        assert_eq!(
            lab_part_scope(role.catalog_id()),
            Some(LabPartScope::WorkQueueV2)
        );
    }
    assert_eq!(
        lab_part_scope("queue.work"),
        Some(LabPartScope::WorkQueueV1)
    );
    assert_eq!(Role::from_catalog_id("queue.work"), None);
}
