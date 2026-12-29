//! Silent corruption (`corrupt` events) and integrity checks.
//!
//! A level with no corrupt event makes no state here and changes no result.
//! The module makes no random draw.
//!
//! Laws:
//! - A `corrupt` event changes `share` of the rows of a part with no error
//!   and no delay. Shares of several events combine.
//! - A read that a part with bad rows serves returns wrong data with the bad
//!   share (`corruptedReads`). Bad parts on one path combine. A cache hit that
//!   returns before the bad part does not count.
//! - A checker is an available observability part (`obs.*`) with
//!   `checksums: true`. It checks each part that it links to. It reads
//!   `ingestMbps x vcpu x replicas` MB/s, split over the checked parts, and
//!   at most the disk bandwidth of each checked part (`diskMbS`). One pass
//!   over a part takes its data size (`storageGb`, else `diskGb`, times
//!   `replicas`) over that rate. Each tick it checks `dt / pass` of the rows
//!   and finds the bad rows among them.
//! - With `reconciliation: true`, the checker repairs the found rows from
//!   the other part that it links to with the fewest bad rows (the reference
//!   copy): the bad share falls by `found x (1 - reference bad share)`. With
//!   no reference or no reconciliation, it only finds them.
use cogore_content::{BehaviourKind, BoardSnapshot, Event, LevelSpec};

use crate::{
    board_check::{flag, number},
    resources::Resources,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct Integrity {
    enabled: bool,
    classes: usize,
    /// Per part: share of bad rows.
    bad: Vec<f64>,
    /// Per part: checker rate in MB/s (zero for a part that does not check).
    rate_mb_s: Vec<f64>,
    reconcile: Vec<bool>,
    /// Per checker part: the parts that it links to.
    checked: Vec<Vec<usize>>,
    /// Per part: data size in MB and disk bandwidth in MB/s.
    size_mb: Vec<f64>,
    disk_mb_s: Vec<f64>,
    /// Per part: first time a checker found a bad row, or a negative value.
    found_at: Vec<f64>,
    /// Per part and class: corrupted reads that the part served.
    served_bad: Vec<f64>,
    /// Per class: corrupted reads.
    corrupted: Vec<f64>,
    // Scratch of one sample.
    sample_good: f64,
    sample_part: Option<usize>,
}

impl Integrity {
    pub fn new(
        level: &LevelSpec,
        board: &BoardSnapshot,
        data: &Resources,
    ) -> Result<Self, crate::SimError> {
        let corrupt = level
            .events
            .iter()
            .chain(
                level
                    .survive
                    .iter()
                    .flat_map(|survive| survive.waves.iter().flat_map(|wave| &wave.events)),
            )
            .any(|event| matches!(event, Event::Corrupt { .. }));
        if !corrupt {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let parts = board.parts.len();
        let classes = level.traffic.classes.len();
        let mut rate_mb_s = vec![0.0; parts];
        let mut reconcile = vec![false; parts];
        let mut checked = vec![vec![]; parts];
        let mut size_mb = vec![0.0; parts];
        let mut disk_mb_s = vec![0.0; parts];
        for (index, part) in board.parts.iter().enumerate() {
            let p = &part.props;
            let replicas = number(p, "replicas", 1.0).max(1.0);
            disk_mb_s[index] = number(
                p,
                "diskMbS",
                data.catalog.parts[&part.part_type].capacity.disk_mb_s,
            )
            .max(0.0)
                * replicas;
            size_mb[index] =
                number(p, "storageGb", number(p, "diskGb", 10.0)).max(0.0) * 1000.0 * replicas;
            let observer =
                data.catalog.parts[&part.part_type].behaviour == BehaviourKind::Observability;
            if observer && flag(p, "checksums", false) {
                rate_mb_s[index] = number(p, "ingestMbps", 100.0).max(0.0)
                    * number(p, "vcpu", 1.0).max(0.0)
                    * replicas;
                reconcile[index] = flag(p, "reconciliation", false);
            }
        }
        for link in &board.connections {
            let from = board
                .parts
                .iter()
                .position(|part| part.id == link.from.node);
            let to = board.parts.iter().position(|part| part.id == link.to.node);
            if let (Some(from), Some(to)) = (from, to)
                && rate_mb_s[from] > 0.0
                && from != to
                && !checked[from].contains(&to)
            {
                checked[from].push(to);
            }
        }
        Ok(Self {
            enabled: true,
            classes,
            bad: vec![0.0; parts],
            rate_mb_s,
            reconcile,
            checked,
            size_mb,
            disk_mb_s,
            found_at: vec![-1.0; parts],
            served_bad: vec![0.0; parts * classes],
            corrupted: vec![0.0; classes],
            sample_good: 1.0,
            sample_part: None,
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    /// Keeps the bad rows of parts that stay on a rebuilt board.
    pub fn carry_from(&mut self, old: &Self, old_ids: &[String], new_ids: &[String]) {
        if !self.enabled() || !old.enabled() {
            return;
        }
        for (new, id) in new_ids.iter().enumerate() {
            if let Some(previous) = old_ids.iter().position(|old_id| old_id == id) {
                self.bad[new] = old.bad[previous];
                self.found_at[new] = old.found_at[previous];
                for class in 0..self.classes.min(old.classes) {
                    self.served_bad[new * self.classes + class] =
                        old.served_bad[previous * old.classes + class];
                }
            }
        }
        self.corrupted.clone_from(&old.corrupted);
    }

    pub fn corrupt(&mut self, part: usize, share: f64) {
        if let Some(bad) = self.bad.get_mut(part) {
            *bad = 1.0 - (1.0 - *bad) * (1.0 - share.clamp(0.0, 1.0));
        }
    }

    /// Checkers scan the parts that they link to.
    pub fn advance(&mut self, now: f64, dt: f64, available: impl Fn(usize) -> bool) {
        if !self.enabled() {
            return;
        }
        for checker in 0..self.checked.len() {
            let count = self.checked[checker].len();
            if count == 0 || self.rate_mb_s[checker] <= 0.0 || !available(checker) {
                continue;
            }
            let rate = self.rate_mb_s[checker] / count as f64;
            for position in 0..count {
                let target = self.checked[checker][position];
                if self.bad[target] <= 0.0 {
                    continue;
                }
                let pass_s = self.size_mb[target] / rate.min(self.disk_mb_s[target]).max(1e-9);
                let found = self.bad[target] * (dt / pass_s.max(1e-9)).min(1.0);
                if found > 0.0 && self.found_at[target] < 0.0 {
                    self.found_at[target] = now + dt;
                }
                if self.reconcile[checker] {
                    let reference = self.checked[checker]
                        .iter()
                        .filter(|part| **part != target)
                        .map(|part| self.bad[*part])
                        .fold(f64::MAX, f64::min);
                    if reference < f64::MAX {
                        self.bad[target] = (self.bad[target] - found * (1.0 - reference)).max(0.0);
                    }
                }
            }
        }
    }

    pub fn begin_sample(&mut self) {
        self.sample_good = 1.0;
        self.sample_part = None;
    }

    /// A read passes a part on its path.
    pub fn visit(&mut self, part: usize) {
        let bad = self.bad[part];
        if bad > 0.0 {
            self.sample_good *= 1.0 - bad;
            self.sample_part = Some(part);
        }
    }

    /// A completed read sample that stands for `reads` reads.
    pub fn finish_read(&mut self, class: usize, reads: f64) {
        let wrong = reads * (1.0 - self.sample_good);
        if wrong > 0.0 {
            self.corrupted[class] += wrong;
            if let Some(part) = self.sample_part {
                self.served_bad[part * self.classes + class] += wrong;
            }
        }
    }

    /// Corrupted reads of one class, or of all classes.
    pub fn corrupted_reads(&self, class: Option<usize>) -> f64 {
        match class {
            Some(class) => self.corrupted.get(class).copied().unwrap_or(0.0),
            None => self.corrupted.iter().sum(),
        }
    }

    /// The part that served the most corrupted reads, and its first find time.
    pub fn cause(&self, class: Option<usize>) -> Option<(usize, f64)> {
        (0..self.bad.len())
            .map(|part| {
                let served: f64 = (0..self.classes)
                    .filter(|other| class.is_none_or(|class| class == *other))
                    .map(|other| self.served_bad[part * self.classes + other])
                    .sum();
                (part, served)
            })
            .filter(|(_, served)| *served > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
            .map(|(part, _)| (part, self.found_at[part]))
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Integrity;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    fn finite(value: f64) -> Result<f64> {
        if value.is_finite() {
            Ok(value)
        } else {
            Err(CodecError::InvalidValue)
        }
    }

    /// A level with no corrupt event writes no bytes.
    impl State for Integrity {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for value in self
                .bad
                .iter()
                .chain(&self.found_at)
                .chain(&self.served_bad)
                .chain(&self.corrupted)
            {
                out.f64(*value)?;
            }
            Ok(())
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            let count =
                self.bad.len() + self.found_at.len() + self.served_bad.len() + self.corrupted.len();
            for _ in 0..count {
                finite(input.f64()?)?;
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for value in self
                .bad
                .iter_mut()
                .chain(self.found_at.iter_mut())
                .chain(self.served_bad.iter_mut())
                .chain(self.corrupted.iter_mut())
            {
                *value = finite(input.f64()?)?;
            }
            Ok(())
        }
    }
}
