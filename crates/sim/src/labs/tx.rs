//! MVCC rows, row locks, atomic updates, and conservative SSI conflict checks.
use super::{anomaly, empty, step};
use crate::{
    LabAnomaly, LabAnomalyKind as Anomaly, LabKind, LabResult, LabValue, SimError, rng::Stream,
};
use cogore_content::{
    Isolation, LabSpec, ScheduledOperation, Transaction, TransactionInvariant,
    TransactionOperation as Op,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone)]
struct Row {
    value: i64,
    revision: u64,
    writer: Option<usize>,
}
#[derive(Clone, Copy, PartialEq)]
enum Status {
    Waiting,
    Active,
    Committed,
    Aborted,
}
struct Tx {
    definition: Transaction,
    status: Status,
    snapshot: BTreeMap<String, Row>,
    start: u64,
    end: Option<u64>,
    reads: BTreeMap<String, Option<Row>>,
    observed: BTreeMap<String, Option<i64>>,
    scans: BTreeMap<String, BTreeSet<String>>,
    writes: BTreeMap<String, (i64, u64)>,
    atomic: BTreeSet<String>,
    waiting_on: Option<String>,
    queue: VecDeque<usize>,
    declared: usize,
}
struct Engine {
    isolation: Isolation,
    rows: BTreeMap<String, Row>,
    transactions: Vec<Tx>,
    locks: BTreeMap<String, usize>,
    dependencies: Vec<Vec<bool>>,
    revision: u64,
    sequence: u64,
    result: LabResult,
}
pub fn run(spec: &LabSpec, seed: u64) -> Result<LabResult, SimError> {
    let LabSpec::Tx {
        isolation,
        rows,
        transactions,
        schedule,
        invariants,
    } = spec
    else {
        return Err(SimError::Invalid("Expected a transaction lab".into()));
    };
    if rows.len() > 256
        || transactions
            .iter()
            .any(|tx| tx.operations.is_empty() || tx.operations.len() > 1024)
        || rows
            .values()
            .any(|value| value.unsigned_abs() > 9_007_199_254_740_991)
    {
        return Err(SimError::Invalid(
            "Transaction lab size or row values exceed the limit".into(),
        ));
    }
    let count = transactions.len();
    let mut engine = Engine {
        isolation: *isolation,
        rows: rows
            .iter()
            .map(|(key, value)| {
                (
                    key.clone(),
                    Row {
                        value: *value,
                        revision: 0,
                        writer: None,
                    },
                )
            })
            .collect(),
        transactions: transactions
            .iter()
            .map(|definition| Tx {
                definition: definition.clone(),
                status: Status::Waiting,
                snapshot: BTreeMap::new(),
                start: 0,
                end: None,
                reads: BTreeMap::new(),
                observed: BTreeMap::new(),
                scans: BTreeMap::new(),
                writes: BTreeMap::new(),
                atomic: BTreeSet::new(),
                waiting_on: None,
                queue: VecDeque::new(),
                declared: 0,
            })
            .collect(),
        locks: BTreeMap::new(),
        dependencies: vec![vec![false; count]; count],
        revision: 0,
        sequence: 0,
        result: empty(LabKind::Tx),
    };
    let schedule = if schedule.is_empty() {
        seeded_schedule(transactions, seed)
    } else {
        schedule.clone()
    };
    for request in schedule {
        let index = engine
            .transactions
            .iter()
            .position(|tx| tx.definition.id == request.transaction)
            .ok_or_else(|| SimError::Invalid("Unknown transaction in schedule".into()))?;
        let tx = &mut engine.transactions[index];
        if request.operation as usize != tx.declared
            || request.operation as usize >= tx.definition.operations.len()
        {
            return Err(SimError::Invalid(format!(
                "Operations for {} must keep their program order",
                tx.definition.id
            )));
        }
        tx.declared += 1;
        tx.queue.push_back(request.operation as usize);
        engine.drain()?;
    }
    // A complete schedule with blocked operations has a lock cycle. Abort its last actor.
    while engine.transactions.iter().any(|tx| !tx.queue.is_empty()) {
        let before = engine
            .transactions
            .iter()
            .map(|tx| tx.queue.len())
            .sum::<usize>();
        engine.drain()?;
        let after = engine
            .transactions
            .iter()
            .map(|tx| tx.queue.len())
            .sum::<usize>();
        if after == 0 {
            break;
        }
        if before == after {
            let Some(victim) = engine.deadlock_victim() else {
                break;
            };
            engine.finish(victim, false, "deadlockAbort");
        }
    }
    engine.result.complete = engine
        .transactions
        .iter()
        .all(|tx| matches!(tx.status, Status::Committed | Status::Aborted));
    if engine.result.complete {
        engine.check_invariants(invariants)?;
    }
    engine.result.pass = engine.result.complete && engine.result.anomalies.is_empty();
    Ok(engine.result)
}
fn seeded_schedule(transactions: &[Transaction], seed: u64) -> Vec<ScheduledOperation> {
    let mut random = Stream::new(seed, "txlab", "schedule");
    let mut next = vec![0; transactions.len()];
    let mut schedule = vec![];
    loop {
        let ready: Vec<_> = transactions
            .iter()
            .enumerate()
            .filter(|(index, tx)| next[*index] < tx.operations.len())
            .map(|(index, _)| index)
            .collect();
        if ready.is_empty() {
            break;
        }
        let index = ready[(random.uniform() * ready.len() as f64) as usize];
        schedule.push(ScheduledOperation {
            transaction: transactions[index].id.clone(),
            operation: next[index] as u32,
        });
        next[index] += 1;
    }
    schedule
}
impl Engine {
    fn check_invariants(&mut self, invariants: &[TransactionInvariant]) -> Result<(), SimError> {
        if invariants.is_empty() {
            return Ok(());
        }
        let mut state = self.state();
        let step_index = self.result.steps.len() as u32;
        for (index, invariant) in invariants.iter().enumerate() {
            let (pass, measured, bound) = match invariant {
                TransactionInvariant::SumAtLeast { rows, minimum } => {
                    let sum = rows.iter().try_fold(0_i64, |sum, key| {
                        let row = self.rows.get(key).ok_or_else(|| {
                            SimError::Invalid("An invariant row is missing from final state".into())
                        })?;
                        sum.checked_add(row.value).ok_or_else(|| {
                            SimError::Invalid("Transaction invariant sum exceeds i64".into())
                        })
                    })?;
                    (sum >= *minimum, sum.to_string(), minimum.to_string())
                }
                TransactionInvariant::RowCountAtMost { prefix, maximum } => {
                    let count = self
                        .rows
                        .keys()
                        .filter(|key| key.starts_with(prefix))
                        .count();
                    (
                        count <= *maximum as usize,
                        count.to_string(),
                        maximum.to_string(),
                    )
                }
            };
            state.insert(format!("invariant:{index}:pass"), LabValue::Flag(pass));
            // A sum of safe row values can exceed the exact JS number range.
            state.insert(format!("invariant:{index}:value"), LabValue::Text(measured));
            state.insert(format!("invariant:{index}:bound"), LabValue::Text(bound));
            if !pass {
                self.result.anomalies.push(LabAnomaly {
                    kind: Anomaly::InvariantViolation,
                    step: step_index,
                    actors: self
                        .transactions
                        .iter()
                        .filter(|tx| tx.status == Status::Committed)
                        .map(|tx| tx.definition.id.clone())
                        .collect(),
                    text_key: "lab.tx.invariantViolation".into(),
                });
            }
        }
        step(
            &mut self.result,
            self.sequence as f64,
            "invariants",
            "checkInvariants",
            state,
        );
        Ok(())
    }
    fn state(&self) -> BTreeMap<String, LabValue> {
        let mut state: BTreeMap<_, _> = self
            .rows
            .iter()
            .map(|(key, row)| (format!("row:{key}"), LabValue::Number(row.value as f64)))
            .collect();
        for tx in &self.transactions {
            let id = &tx.definition.id;
            state.insert(
                format!("tx:{id}:waitingFor"),
                tx.waiting_on
                    .as_ref()
                    .map_or(LabValue::Null, |row| LabValue::Text(row.clone())),
            );
            state.insert(
                format!("tx:{id}:status"),
                LabValue::Text(
                    match tx.status {
                        Status::Waiting => "waiting",
                        Status::Active => "active",
                        Status::Committed => "committed",
                        Status::Aborted => "aborted",
                    }
                    .into(),
                ),
            );
            for (key, value) in &tx.observed {
                state.insert(
                    format!("tx:{id}:read:{key}"),
                    value.map_or(LabValue::Null, |value| LabValue::Number(value as f64)),
                );
            }
            for (key, (value, _)) in &tx.writes {
                state.insert(
                    format!("tx:{id}:write:{key}"),
                    LabValue::Number(*value as f64),
                );
            }
        }
        for (row, index) in &self.locks {
            state.insert(
                format!("lock:{row}"),
                LabValue::Text(self.transactions[*index].definition.id.clone()),
            );
        }
        state
    }
    fn record(&mut self, index: usize, action: &str) {
        let state = self.state();
        let actor = self.transactions[index].definition.id.clone();
        step(
            &mut self.result,
            self.sequence as f64,
            &actor,
            action,
            state,
        );
        self.sequence += 1;
    }
    fn drain(&mut self) -> Result<(), SimError> {
        loop {
            let mut progress = false;
            for index in 0..self.transactions.len() {
                if let Some(operation) = self.transactions[index].queue.front().copied()
                    && self.execute(index, operation)?
                {
                    self.transactions[index].queue.pop_front();
                    progress = true;
                }
            }
            if !progress {
                return Ok(());
            }
        }
    }
    fn finish(&mut self, index: usize, commit: bool, action: &str) {
        self.transactions[index].status = if commit {
            Status::Committed
        } else {
            Status::Aborted
        };
        self.transactions[index].end = Some(self.sequence);
        self.transactions[index].waiting_on = None;
        self.locks.retain(|_, owner| *owner != index);
        if commit {
            self.result.metrics.committed_transactions += 1;
        } else {
            self.result.metrics.aborted_transactions += 1;
            self.transactions[index].writes.clear();
        }
        self.record(index, action);
    }
    fn active_overlap(&self, a: usize, b: usize) -> bool {
        self.transactions[b].status != Status::Waiting
            && self.transactions[b].status != Status::Aborted
            && self.transactions[b]
                .end
                .is_none_or(|end| end >= self.transactions[a].start)
    }
    fn read_value(&mut self, index: usize, key: &str) -> Option<Row> {
        if let Some((value, _)) = self.transactions[index].writes.get(key) {
            return Some(Row {
                value: *value,
                revision: self.revision,
                writer: Some(index),
            });
        }
        if self.isolation == Isolation::ReadUncommitted {
            let dirty = self
                .transactions
                .iter()
                .enumerate()
                .filter(|(other, tx)| *other != index && tx.status == Status::Active)
                .filter_map(|(other, tx)| {
                    tx.writes.get(key).map(|(value, seq)| (other, *value, *seq))
                })
                .max_by_key(|(_, _, seq)| *seq);
            if let Some((other, value, _)) = dirty {
                anomaly(
                    &mut self.result,
                    Anomaly::DirtyRead,
                    vec![
                        self.transactions[index].definition.id.clone(),
                        self.transactions[other].definition.id.clone(),
                    ],
                    "lab.tx.dirtyRead",
                );
                return Some(Row {
                    value,
                    revision: self.revision,
                    writer: Some(other),
                });
            }
        }
        if matches!(
            self.isolation,
            Isolation::Snapshot | Isolation::Serializable
        ) {
            self.transactions[index].snapshot.get(key).cloned()
        } else {
            self.rows.get(key).cloned()
        }
    }
    fn read(&mut self, index: usize, key: &str) -> Option<Row> {
        let value = self.read_value(index, key);
        if let Some(first) = self.transactions[index].reads.get(key)
            && first.as_ref().map(|row| row.value) != value.as_ref().map(|row| row.value)
            && !self.transactions[index].writes.contains_key(key)
        {
            anomaly(
                &mut self.result,
                Anomaly::NonRepeatableRead,
                vec![self.transactions[index].definition.id.clone()],
                "lab.tx.nonRepeatableRead",
            );
        }
        self.transactions[index]
            .reads
            .entry(key.into())
            .or_insert_with(|| value.clone());
        self.transactions[index]
            .observed
            .insert(key.into(), value.as_ref().map(|row| row.value));
        for other in 0..self.transactions.len() {
            if other != index
                && self.active_overlap(index, other)
                && self.transactions[other].writes.contains_key(key)
                && value.as_ref().and_then(|row| row.writer) != Some(other)
            {
                self.dependencies[index][other] = true;
            }
        }
        value
    }
    fn lock(&mut self, index: usize, key: &str) -> bool {
        if self.locks.get(key).is_some_and(|owner| *owner != index) {
            if self.transactions[index].waiting_on.as_deref() != Some(key) {
                self.transactions[index].waiting_on = Some(key.into());
                self.record(index, "waitForLock");
            }
            return false;
        }
        self.transactions[index].waiting_on = None;
        self.locks.insert(key.into(), index);
        true
    }
    fn deadlock_victim(&self) -> Option<usize> {
        (0..self.transactions.len()).rev().find(|start| {
            let mut visited = BTreeSet::new();
            let mut actor = *start;
            while visited.insert(actor) {
                let Some(row) = self.transactions[actor].waiting_on.as_ref() else {
                    return false;
                };
                let Some(owner) = self.locks.get(row) else {
                    return false;
                };
                actor = *owner;
            }
            actor == *start
        })
    }
    fn committed_cycle(&self, start: usize, path: Vec<usize>) -> Option<Vec<usize>> {
        let last = *path.last()?;
        for next in 0..self.transactions.len() {
            if !self.dependencies[last][next] || self.transactions[next].status != Status::Committed
            {
                continue;
            }
            if next == start && path.len() > 1 {
                return Some(path);
            }
            if !path.contains(&next) {
                let mut extended = path.clone();
                extended.push(next);
                if let Some(cycle) = self.committed_cycle(start, extended) {
                    return Some(cycle);
                }
            }
        }
        None
    }
    fn write(&mut self, index: usize, key: &str, value: i64) -> Result<(), SimError> {
        if value.unsigned_abs() > 9_007_199_254_740_991 {
            return Err(SimError::Invalid(
                "Transaction value exceeds JSON integer range".into(),
            ));
        }
        for other in 0..self.transactions.len() {
            if other != index
                && self.active_overlap(index, other)
                && (self.transactions[other].reads.contains_key(key)
                    || self.transactions[other]
                        .scans
                        .keys()
                        .any(|prefix| key.starts_with(prefix)))
            {
                self.dependencies[other][index] = true;
            }
        }
        self.transactions[index]
            .writes
            .insert(key.into(), (value, self.sequence));
        Ok(())
    }
    fn dangerous(&self, index: usize) -> bool {
        let n = self.transactions.len();
        (0..n).any(|a| {
            (0..n).any(|b| {
                (0..n).any(|c| {
                    a != b
                        && b != c
                        && [a, b, c].contains(&index)
                        && [a, b, c]
                            .iter()
                            .all(|i| self.transactions[*i].status != Status::Aborted)
                        && self.dependencies[a][b]
                        && self.dependencies[b][c]
                })
            })
        })
    }
    fn commit(&mut self, index: usize) {
        let snapshot = matches!(
            self.isolation,
            Isolation::Snapshot | Isolation::Serializable
        );
        let conflict = self.transactions[index].writes.keys().any(|key| {
            self.rows.get(key).map_or(0, |row| row.revision)
                > self.transactions[index]
                    .snapshot
                    .get(key)
                    .map_or(0, |row| row.revision)
        });
        if snapshot && conflict {
            self.finish(index, false, "writeConflictAbort");
            return;
        }
        if self.isolation == Isolation::Serializable && self.dangerous(index) {
            self.finish(index, false, "serializationAbort");
            return;
        }
        let writes = self.transactions[index].writes.clone();
        for (key, (value, _)) in writes {
            if !self.transactions[index].atomic.contains(&key)
                && let Some(Some(read)) = self.transactions[index].reads.get(&key)
                && self
                    .rows
                    .get(&key)
                    .is_some_and(|row| row.revision > read.revision && row.writer != Some(index))
            {
                anomaly(
                    &mut self.result,
                    Anomaly::LostUpdate,
                    vec![self.transactions[index].definition.id.clone()],
                    "lab.tx.lostUpdate",
                );
            }
            self.revision += 1;
            self.rows.insert(
                key,
                Row {
                    value,
                    revision: self.revision,
                    writer: Some(index),
                },
            );
        }
        self.finish(index, true, "commit");
        if let Some(cycle) = self.committed_cycle(index, vec![index])
            && cycle.iter().all(|a| {
                cycle.iter().all(|b| {
                    a == b
                        || self.transactions[*a]
                            .writes
                            .keys()
                            .all(|row| !self.transactions[*b].writes.contains_key(row))
                })
            })
        {
            anomaly(
                &mut self.result,
                Anomaly::WriteSkew,
                cycle
                    .iter()
                    .map(|actor| self.transactions[*actor].definition.id.clone())
                    .collect(),
                "lab.tx.writeSkew",
            );
            if let Some(last) = self.result.anomalies.last_mut() {
                last.step = self.result.steps.len().saturating_sub(1) as u32;
            }
        }
    }

    fn execute(&mut self, index: usize, operation: usize) -> Result<bool, SimError> {
        if matches!(
            self.transactions[index].status,
            Status::Committed | Status::Aborted
        ) {
            return Ok(true);
        }
        if self.transactions[index].status == Status::Waiting {
            self.transactions[index].status = Status::Active;
            self.transactions[index].snapshot = self.rows.clone();
            self.transactions[index].start = self.sequence;
            self.record(index, "begin");
        }
        let operation = self.transactions[index].definition.operations[operation].clone();
        match operation {
            Op::Read { row } => {
                self.read(index, &row);
                self.record(index, "read");
            }
            Op::Scan { prefix } => {
                let base = if matches!(
                    self.isolation,
                    Isolation::Snapshot | Isolation::Serializable
                ) {
                    &self.transactions[index].snapshot
                } else {
                    &self.rows
                };
                let mut keys: BTreeSet<String> = base
                    .keys()
                    .filter(|key| key.starts_with(&prefix))
                    .cloned()
                    .collect();
                for tx in &self.transactions {
                    if tx.definition.id == self.transactions[index].definition.id
                        || (self.isolation == Isolation::ReadUncommitted
                            && tx.status == Status::Active)
                    {
                        keys.extend(
                            tx.writes
                                .keys()
                                .filter(|key| key.starts_with(&prefix))
                                .cloned(),
                        );
                    }
                }
                if self.transactions[index]
                    .scans
                    .get(&prefix)
                    .is_some_and(|before| {
                        let mut expected = before.clone();
                        expected.extend(
                            self.transactions[index]
                                .writes
                                .keys()
                                .filter(|row| row.starts_with(&prefix))
                                .cloned(),
                        );
                        expected != keys
                    })
                {
                    anomaly(
                        &mut self.result,
                        Anomaly::Phantom,
                        vec![self.transactions[index].definition.id.clone()],
                        "lab.tx.phantom",
                    );
                }
                for key in &keys {
                    self.read(index, key);
                }
                self.transactions[index].scans.entry(prefix).or_insert(keys);
                self.record(index, "scan");
            }
            Op::Lock { row } => {
                if !self.lock(index, &row) {
                    return Ok(false);
                }
                if matches!(
                    self.isolation,
                    Isolation::Snapshot | Isolation::Serializable
                ) && self.rows.get(&row).map_or(0, |row| row.revision)
                    > self.transactions[index]
                        .snapshot
                        .get(&row)
                        .map_or(0, |row| row.revision)
                {
                    self.finish(index, false, "writeConflictAbort");
                    return Ok(true);
                }
                let value = self.rows.get(&row).cloned();
                self.transactions[index]
                    .observed
                    .insert(row.clone(), value.as_ref().map(|row| row.value));
                self.transactions[index].reads.insert(row, value);
                self.record(index, "lock");
            }
            Op::Write { row, value } => {
                if !self.lock(index, &row) {
                    return Ok(false);
                }
                self.transactions[index].atomic.remove(&row);
                self.write(index, &row, value)?;
                self.record(index, "write");
            }
            Op::Add { row, value } => {
                if !self.lock(index, &row) {
                    return Ok(false);
                }
                let base = self.transactions[index]
                    .writes
                    .get(&row)
                    .map(|(value, _)| *value)
                    .or_else(|| self.rows.get(&row).map(|row| row.value))
                    .unwrap_or(0);
                let value = base
                    .checked_add(value)
                    .ok_or_else(|| SimError::Invalid("Transaction integer overflow".into()))?;
                self.transactions[index].atomic.insert(row.clone());
                self.write(index, &row, value)?;
                self.record(index, "add");
            }
            Op::CompareAndSet {
                row,
                expected,
                value,
            } => {
                if !self.lock(index, &row) {
                    return Ok(false);
                }
                if self.transactions[index]
                    .writes
                    .get(&row)
                    .map(|(value, _)| *value)
                    .or_else(|| self.rows.get(&row).map(|row| row.value))
                    == Some(expected)
                {
                    self.transactions[index].atomic.insert(row.clone());
                    self.write(index, &row, value)?;
                    self.record(index, "compareAndSet");
                } else {
                    self.record(index, "compareRejected");
                }
            }
            Op::Commit => self.commit(index),
            Op::Abort => self.finish(index, false, "abort"),
        }
        Ok(true)
    }
}
