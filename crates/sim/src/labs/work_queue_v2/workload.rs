//! The protected seed binds run identity. V2 keeps authored operation order.
use cogore_content::{Event, work_queue_v2::*};
use std::collections::BTreeSet;

pub(super) fn derive(
    source: &WorkQueueSpecV2,
    events: &[Event],
) -> Result<WorkQueueSpecV2, WorkQueueError> {
    let invalid = |message: &str| WorkQueueError {
        path: "events".into(),
        message: message.into(),
    };
    source.validate()?;
    let total = source
        .operations
        .len()
        .checked_add(events.len())
        .filter(|total| *total <= MAX_WORK_QUEUE_V2_OPERATIONS)
        .ok_or_else(|| invalid("Use at most 4096 combined authored and fault operations."))?;
    let mut used: BTreeSet<_> = source
        .operations
        .iter()
        .map(|op| op.id.as_str().to_owned())
        .collect();
    let mut faults = Vec::with_capacity(events.len());
    for (index, event) in events.iter().enumerate() {
        let (worker, at_ms, duration_ms) = source.fault(event)?;
        let id = (0..=MAX_WORK_QUEUE_V2_OPERATIONS)
            .find_map(|probe| {
                let id = format!("wq-fault-v2-{index}-{probe}");
                used.insert(id.clone()).then_some(id)
            })
            .ok_or_else(|| invalid("A fault operation ID is unavailable."))?;
        faults.push((
            index,
            WorkQueueOperation {
                id: WorkQueueId::new(id)?,
                at_ms,
                action: WorkQueueAction::PauseWorker {
                    worker_id: worker.clone(),
                    duration_ms,
                },
            },
        ));
    }
    faults.sort_unstable_by_key(|(index, op)| (op.at_ms, *index));
    let mut authored = source.operations.iter().cloned().peekable();
    let mut operations = Vec::with_capacity(total);
    // Faults precede authored commands at the same timestamp. Both lists keep
    // their own original ordinal. No V1 reserve-order shuffle is applied.
    for (_, fault) in faults {
        while authored.peek().is_some_and(|op| op.at_ms < fault.at_ms) {
            if let Some(op) = authored.next() {
                operations.push(op);
            }
        }
        operations.push(fault);
    }
    operations.extend(authored);
    let mut result = source.clone();
    result.operations = operations;
    result.validate()?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source() -> WorkQueueSpecV2 {
        WorkQueueSpecV2::parse_json(include_bytes!(
            "../../../tests/fixtures/work_queue_v2/sources/s6.json"
        ))
        .unwrap()
    }
    fn event() -> Event {
        Event::Fail {
            at: 0.144,
            part: Some("wqWorker0001".into()),
            zone: None,
            duration: Some(0.01),
        }
    }
    #[test]
    fn official_fault_matches_the_native_fixture_with_its_versioned_operation_id() {
        let source = source();
        let derived = derive(&source, &[event()]).unwrap();
        let expected = WorkQueueSpecV2::parse_json(include_bytes!(
            "../../../tests/fixtures/work_queue_v2/sources/burn-in.json"
        ))
        .unwrap();
        assert_eq!(derived, expected);
        assert_eq!(derive(&source, &[]).unwrap(), source);
    }
    #[test]
    fn fault_ids_use_a_bounded_probe_and_do_not_replace_authored_operations() {
        let mut source = source();
        source.operations[0].id = WorkQueueId::new("wq-fault-v2-0-0").unwrap();
        let derived = derive(&source, &[event()]).unwrap();
        assert!(
            derived
                .operations
                .iter()
                .any(|op| op.id.as_str() == "wq-fault-v2-0-1")
        );
        let authored: Vec<_> = derived
            .operations
            .iter()
            .filter(|op| op.id.as_str() != "wq-fault-v2-0-1")
            .cloned()
            .collect();
        assert_eq!(authored, source.operations);
    }
    #[test]
    fn same_time_faults_keep_their_order_before_all_authored_operations() {
        let source = source();
        assert_eq!(source.operations[0].at_ms, 0);
        let events: Vec<_> = source.bindings.worker_ids[..2]
            .iter()
            .map(|worker| Event::Fail {
                at: 0.0,
                part: Some(worker.as_str().into()),
                zone: None,
                duration: Some(0.001),
            })
            .collect();
        let derived = derive(&source, &events).unwrap();
        for (index, operation) in derived.operations[..2].iter().enumerate() {
            assert_eq!(operation.id.as_str(), format!("wq-fault-v2-{index}-0"));
            assert_eq!(operation.at_ms, 0);
            assert_eq!(
                operation.action,
                WorkQueueAction::PauseWorker {
                    worker_id: source.bindings.worker_ids[index].clone(),
                    duration_ms: 1,
                }
            );
        }
        assert_eq!(derived.operations[2..], source.operations);
    }
    #[test]
    fn combined_operations_accept_4096_and_reject_4097_without_changing_source() {
        let mut source = source();
        source.operations = (0..4095)
            .map(|index| WorkQueueOperation {
                id: WorkQueueId::new(format!("op-{index}")).unwrap(),
                at_ms: 0,
                action: WorkQueueAction::Enqueue {
                    job_id: source.jobs[0].clone(),
                },
            })
            .collect();
        source.validate().unwrap();
        let before = source.clone();
        let derived = derive(&source, &[event()]).unwrap();
        assert_eq!(derived.operations.len(), 4096);
        assert!(derive(&source, &[event(), event()]).is_err());
        assert_eq!(source, before);
    }
    #[test]
    fn fault_shape_target_time_and_duration_are_checked_at_exact_boundaries() {
        let source = source();
        let make = |at, part: Option<String>, zone, duration| Event::Fail {
            at,
            part,
            zone,
            duration,
        };
        let worker = Some(source.bindings.worker_ids[0].as_str().to_owned());
        for (at, duration, expected) in [
            (0.0, 0.001, (0, 1)),
            (
                source.horizon_ms as f64 / 1000.0,
                60.0,
                (source.horizon_ms, 60_000),
            ),
        ] {
            let event = make(at, worker.clone(), None, Some(duration));
            assert_eq!(
                source
                    .fault(&event)
                    .map(|(_, at, duration)| (at, duration))
                    .unwrap(),
                expected
            );
            assert!(derive(&source, &[event]).is_ok());
        }
        for duration in [-0.0, 0.0, -0.001, 0.0005, 60.001, f64::NAN, f64::INFINITY] {
            assert!(derive(&source, &[make(0.0, worker.clone(), None, Some(duration))]).is_err());
        }
        for at in [
            -0.0,
            -0.001,
            0.0005,
            (source.horizon_ms + 1) as f64 / 1000.0,
            f64::NAN,
            f64::INFINITY,
        ] {
            assert!(derive(&source, &[make(at, worker.clone(), None, Some(0.001))]).is_err());
        }
        for part in [
            None,
            Some(source.bindings.producer_id.as_str().into()),
            Some(source.bindings.queue_id.as_str().into()),
            Some("missingWorker".into()),
        ] {
            assert!(derive(&source, &[make(0.0, part, None, Some(0.001))]).is_err());
        }
        for event in [
            make(0.0, worker.clone(), Some("zone-a".into()), Some(0.001)),
            make(0.0, worker.clone(), None, None),
            Event::Recover {
                at: 0.0,
                part: worker,
                zone: None,
            },
        ] {
            assert!(derive(&source, &[event]).is_err());
        }
    }
}
