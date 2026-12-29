//! Checked V2 host. The caller must load level and resources from trusted content.
use super::{WorkQueueMachineV2, check_work_queue_v2, host_output::*, output::*, workload};
use crate::{
    LabAnomaly, LabAnomalyKind, LabKind, LabResult, LabStep, LabValue, SimError, SimInput,
    resources::Resources,
};
use cogore_content::{
    LabSpec, LevelSpec, LevelType, Part, PartCatalog, PropertySpec, canonicalize, lab_scope,
    work_queue_v2::WorkQueueSpecV2,
};
use std::{collections::BTreeMap, io::Write};

fn invalid(error: impl std::fmt::Display) -> SimError {
    SimError::Invalid(error.to_string())
}
struct HashWriter(blake3::Hasher);
impl Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A narrow Build exception. All other locked-part checks stay unchanged.
/// Inputs must be canonical parts from the trusted given and current board.
pub(crate) fn locked_anchor_matches_v2(
    level: &LevelSpec,
    original: &Part,
    part: &Part,
    catalog: &PartCatalog,
) -> bool {
    let Some(LabSpec::WorkQueueV2 { source }) = &level.lab else {
        return false;
    };
    if level.level_type != LevelType::Build
        || original.id != source.bindings.queue_id.as_str()
        || original.part_type != "queue.inbox"
        || part.id != original.id
        || part.part_type != original.part_type
        || !original.locked
        || !part.locked
        || part.parent != original.parent
        || part.x != original.x
        || part.y != original.y
    {
        return false;
    }
    let fixed = |part: &Part| {
        part.props
            .iter()
            .filter(|(key, _)| !matches!(key.as_str(), "capacityJobs" | "maxAttempts"))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<BTreeMap<_, _>>()
    };
    fixed(original) == fixed(part)
        && ["capacityJobs", "maxAttempts"].into_iter().all(|key| {
            original.props.get(key) == part.props.get(key)
                || catalog
                    .parts
                    .get("queue.inbox")
                    .and_then(|spec| spec.props.get(key))
                    .is_some_and(|spec| matches!(spec, PropertySpec::Number { editable: true, .. }))
        })
}

fn anchors(input: &SimInput, source: &WorkQueueSpecV2, data: &Resources) -> Result<(), SimError> {
    let given = canonicalize(&input.level.given, &data.catalog).map_err(invalid)?;
    let board = canonicalize(&input.board, &data.catalog).map_err(invalid)?;
    for bound in [&source.bindings.producer_id, &source.bindings.queue_id]
        .into_iter()
        .chain(&source.bindings.worker_ids)
    {
        let original = given
            .parts
            .iter()
            .find(|part| part.id == bound.as_str())
            .ok_or_else(|| invalid("A protected given anchor is absent."))?;
        let selected = board
            .parts
            .iter()
            .find(|part| part.id == bound.as_str())
            .ok_or_else(|| invalid("A protected board anchor is absent."))?;
        if !original.locked
            || !selected.locked
            || (original != selected
                && !locked_anchor_matches_v2(&input.level, original, selected, &data.catalog))
        {
            return Err(invalid(
                "Only the bound Inbox capacity and attempt properties can change on a protected anchor.",
            ));
        }
    }
    Ok(())
}

pub struct WorkQueueSessionV2 {
    machine: WorkQueueMachineV2,
    input_hash: String,
}
impl WorkQueueSessionV2 {
    pub fn open(input: &SimInput, data: &Resources) -> Result<Self, SimError> {
        crate::physical_version::check(input)?;
        if input.level.sim_version != crate::SIM_VERSION
            || input.level.price_table != data.prices.version
            || input.board.price_table != data.prices.version
            || input.level.given.price_table != data.prices.version
            || input.board.catalog_version != data.catalog.version
            || input.level.given.catalog_version != data.catalog.version
        {
            return Err(invalid(
                "Queue simulator, catalog and price versions must match trusted resources.",
            ));
        }
        if input.level.level_type != LevelType::Build
            || input.options.sandbox
            || input.answer.is_some()
            || !input.checkpoints.is_empty()
            || input.seed != input.level.seed
            || input.options.hint_tier > 3
        {
            return Err(invalid(
                "V2 requires its Build level, protected seed, and no sandbox, answer or checkpoints.",
            ));
        }
        let Some(LabSpec::WorkQueueV2 { source }) = input.level.lab.as_ref() else {
            return Err(invalid("This level has no V2 queue source."));
        };
        if input.lab.as_ref().is_some_and(
            |selected| !matches!(selected, LabSpec::WorkQueueV2 { source: copy } if copy == source),
        ) {
            return Err(invalid(
                "The selected lab changed the protected queue source.",
            ));
        }
        source.validate().map_err(invalid)?;
        cogore_content::validate_level(&input.level, &data.catalog).map_err(invalid)?;
        lab_scope::validate_lab_part_scope(&input.level, &input.board).map_err(invalid)?;
        anchors(input, source, data)?;
        // Check raw selected scalars before board canonicalization can normalize them.
        let checked = check_work_queue_v2(source, &input.board, &data.catalog).map_err(invalid)?;
        for part in &checked.board().parts {
            let item = &data.catalog.parts[&part.part_type].price_item;
            let price = data
                .prices
                .items
                .get(item)
                .ok_or_else(|| invalid("A queue price item is absent."))?;
            if !price.usd.is_finite() || price.usd < 0.0 {
                return Err(invalid("A queue price is invalid."));
            }
        }
        let derived = workload::derive(source, &input.level.events).map_err(invalid)?;
        let executed =
            check_work_queue_v2(&derived, checked.board(), &data.catalog).map_err(invalid)?;
        let mut canonical = input.clone();
        canonical.board = checked.board().clone();
        canonical.options.normalize_display_for_hash();
        canonical.lab = None;
        let mut digest = HashWriter(blake3::Hasher::new());
        digest.0.update(b"cogore/work-queue/checked-input/v2\0");
        crate::canonical_hash::canonical(
            &mut digest,
            &(
                crate::SIM_VERSION,
                WorkQueueModelVersionV2::V2,
                &canonical,
                checked.selection(),
                &derived,
                &data.catalog,
                &data.protocols,
                &data.network,
                &data.prices,
            ),
        )
        .map_err(invalid)?;
        let session = Self {
            machine: WorkQueueMachineV2::new(executed),
            input_hash: digest.0.finalize().to_hex().to_string(),
        };
        session.view()?;
        Ok(session)
    }
    pub fn input_hash(&self) -> &str {
        &self.input_hash
    }
    pub fn time_ms(&self) -> u64 {
        u64::from(self.machine.time_ms())
    }
    pub fn cursor(&self) -> u32 {
        self.machine.cursor()
    }
    pub fn step(&mut self, count: u16) -> Result<u16, SimError> {
        if !(1..=256).contains(&count) {
            return Err(invalid("Queue step count must be from 1 to 256."));
        }
        self.apply(|candidate| candidate.step(count))
    }
    pub fn finish(&mut self) -> Result<(), SimError> {
        self.apply(WorkQueueMachineV2::finish)
    }
    // The command becomes live only after its full wire result is valid and
    // within the byte bound. A rejected projection cannot leave hidden progress.
    fn apply<T>(
        &mut self,
        transition: impl FnOnce(&mut WorkQueueMachineV2) -> T,
    ) -> Result<T, SimError> {
        let mut candidate = self.machine.clone();
        let result = transition(&mut candidate);
        self.present(candidate.wire_result()?)?;
        self.machine = candidate;
        Ok(result)
    }
    pub fn view(&self) -> Result<WorkQueueViewV2, SimError> {
        self.present(self.machine.wire_result()?)
    }
    pub fn scrub(&self, cursor: u32) -> Result<WorkQueueViewV2, SimError> {
        self.present(self.machine.wire_scrub(cursor)?)
    }
    fn present(&self, result: WorkQueueWireResultV2) -> Result<WorkQueueViewV2, SimError> {
        let view = WorkQueueViewV2 {
            input_hash: self.input_hash.clone(),
            result,
        };
        view.check_encoding()?;
        Ok(view)
    }
    pub(crate) fn report_result(&self) -> Result<LabResult, SimError> {
        let view = self.view()?.result;
        let mut result = super::super::empty(LabKind::WorkQueue);
        result.complete = matches!(
            view.stop,
            WorkQueueStopV2::Exhausted | WorkQueueStopV2::Horizon
        );
        result.pass = view.passed;
        for (index, row) in view.trace.iter().enumerate() {
            let command = serde_json::to_value(row.command).map_err(invalid)?;
            let command = command
                .as_str()
                .ok_or_else(|| invalid("Queue command is not a string."))?;
            let mut state = BTreeMap::new();
            for (key, value) in [
                ("jobId", row.job_id.as_ref()),
                ("reservationId", row.reservation_id.as_ref()),
                ("edgeId", row.edge_id.as_ref()),
            ] {
                if let Some(value) = value {
                    state.insert(key.into(), LabValue::Text(value.as_str().into()));
                }
            }
            state.insert("reply".into(), LabValue::Flag(row.reply));
            result.steps.push(LabStep {
                step: index as u32,
                time_ms: f64::from(row.time_ms),
                actor: row.actor_id.as_str().into(),
                action: command.into(),
                text_key: format!("lab.workQueueV2.command.{command}"),
                state,
            });
            for witness in &row.witnesses {
                let value = serde_json::to_value(witness).map_err(invalid)?;
                let value = value
                    .as_str()
                    .ok_or_else(|| invalid("Queue witness is not a string."))?;
                result.anomalies.push(LabAnomaly {
                    kind: LabAnomalyKind::InvariantViolation,
                    step: index as u32,
                    actors: vec![row.actor_id.as_str().into()],
                    text_key: format!("lab.workQueueV2.witness.{value}"),
                });
            }
        }
        if !view.passed && result.anomalies.is_empty() {
            result.anomalies.push(LabAnomaly {
                kind: LabAnomalyKind::InvariantViolation,
                step: view.cursor.saturating_sub(1),
                actors: vec![],
                text_key: "lab.workQueueV2.expectedOutcome".into(),
            });
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn internal_publication_failure_keeps_the_previous_live_state_usable() {
        let source = WorkQueueSpecV2::parse_json(include_bytes!(
            "../../../tests/fixtures/work_queue_v2/sources/s1.json"
        ))
        .unwrap();
        let board = serde_json::from_slice(include_bytes!(
            "../../../tests/fixtures/work_queue_v2/boards/final-central.json"
        ))
        .unwrap();
        let catalog = serde_json::from_slice(include_bytes!(
            "../../../tests/fixtures/work_queue_v2/catalog.json"
        ))
        .unwrap();
        let design = check_work_queue_v2(&source, &board, &catalog).unwrap();
        let mut session = WorkQueueSessionV2 {
            machine: WorkQueueMachineV2::new(design),
            input_hash: "0".repeat(64),
        };
        let before = session.view().unwrap();
        let rejected = session.apply(|candidate| {
            assert_eq!(candidate.step(1), 1);
            // Inject a projection defect only inside this host unit test. No
            // request, product result, API response or native witness is mocked.
            candidate.trace[0].command = "not-a-public-command".into();
        });
        assert!(rejected.is_err());
        assert_eq!(session.view().unwrap(), before);
        assert_eq!(session.cursor(), 0);
        session.finish().unwrap();
        assert!(session.view().unwrap().result.passed);
    }
}
