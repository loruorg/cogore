//! Protected deterministic workload variation. The host owns source and faults.
use cogore_content::{
    Event,
    work_queue::{
        MAX_WORK_QUEUE_OPERATIONS, WorkQueueAction, WorkQueueError, WorkQueueId,
        WorkQueueOperation, WorkQueueSpec,
    },
};
use std::collections::BTreeSet;

type Result<T> = std::result::Result<T, WorkQueueError>;
const ORDER_DOMAIN: &[u8] = b"cogore/work-queue/reserve-order/v1\0";

fn error(path: impl Into<String>, message: &str) -> WorkQueueError {
    WorkQueueError {
        path: path.into(),
        message: message.into(),
    }
}
fn order_key(seed: u64, index: usize) -> ([u8; 32], usize) {
    let mut hash = blake3::Hasher::new();
    hash.update(ORDER_DOMAIN);
    hash.update(&seed.to_le_bytes());
    hash.update(&(index as u32).to_le_bytes());
    (*hash.finalize().as_bytes(), index)
}
fn fault_id(used: &mut BTreeSet<String>, index: usize) -> Result<WorkQueueId> {
    // At most4096 names are occupied. These4097 bounded names contain a free ID.
    for probe in 0..=MAX_WORK_QUEUE_OPERATIONS {
        let id = format!("wq-fault-v1-{index}-{probe}");
        if used.insert(id.clone()) {
            return WorkQueueId::new(id);
        }
    }
    Err(error("events", "A fault operation ID is unavailable."))
}

/// Source and event authority belongs to the checked host, not this helper.
/// The result remains subject to the script's expanded event preflight.
pub(super) fn derive(source: &WorkQueueSpec, seed: u64, events: &[Event]) -> Result<WorkQueueSpec> {
    let total = source
        .operations
        .len()
        .checked_add(events.len())
        .ok_or_else(|| error("events", "The combined operation count is too large."))?;
    if total > MAX_WORK_QUEUE_OPERATIONS {
        return Err(error(
            "events",
            "Use at most4096 combined authored and fault operations.",
        ));
    }
    source.validate()?;
    let mut used: BTreeSet<_> = source
        .operations
        .iter()
        .map(|op| op.id.as_str().to_owned())
        .collect();
    let mut faults = Vec::with_capacity(events.len());
    for (index, event) in events.iter().enumerate() {
        let (worker_id, at_ms, duration_ms) = source.fault(event).map_err(|mut error| {
            error.path = format!("events[{index}].{}", error.path);
            error
        })?;
        at_ms
            .checked_add(duration_ms)
            .ok_or_else(|| error(format!("events[{index}]"), "The fault deadline overflowed."))?;
        faults.push((
            index,
            WorkQueueOperation {
                id: fault_id(&mut used, index)?,
                at_ms,
                action: WorkQueueAction::PauseWorker {
                    worker_id: worker_id.clone(),
                    duration_ms,
                },
            },
        ));
    }
    faults.sort_unstable_by_key(|(index, operation)| (operation.at_ms, *index));
    let mut derived = source.clone();
    let mut authored: Vec<_> = std::mem::take(&mut derived.operations)
        .into_iter()
        .enumerate()
        .collect();
    if seed != 0 {
        let mut start = 0;
        while start < authored.len() {
            if !matches!(authored[start].1.action, WorkQueueAction::Reserve { .. }) {
                start += 1;
                continue;
            }
            let at_ms = authored[start].1.at_ms;
            let mut end = start + 1;
            while end < authored.len()
                && authored[end].1.at_ms == at_ms
                && matches!(authored[end].1.action, WorkQueueAction::Reserve { .. })
            {
                end += 1;
            }
            authored[start..end].sort_unstable_by_key(|(index, _)| order_key(seed, *index));
            start = end;
        }
    }
    let mut authored = authored.into_iter().peekable();
    let mut operations = Vec::with_capacity(total);
    for (_, fault) in faults {
        while authored
            .peek()
            .is_some_and(|(_, op)| op.at_ms < fault.at_ms)
        {
            if let Some((_, operation)) = authored.next() {
                operations.push(operation);
            }
        }
        operations.push(fault);
    }
    operations.extend(authored.map(|(_, operation)| operation));
    derived.operations = operations;
    derived.validate()?;
    Ok(derived)
}
