//! Table scans over files (`TrafficClass.table`) at olap parts, and top-K
//! reports (`TrafficClass.topK`) at stream processors.
//!
//! A level with no table or top-K facts makes no state here and changes no
//! result. The module makes no random draw.
//!
//! Table laws (an olap part on the path of a class with table facts):
//! - Lake: the part has a link to an object store. The table is files in the
//!   store. With `tableFormat: none` a query lists and reads every file of
//!   the table. With `tableFormat: manifest` it reads only the files that
//!   partitions and file statistics keep (`readShare`).
//! - Warehouse: no link to an object store. The table is on the disk of the
//!   part (`diskGb` must hold it) and a query reads `readShare` of it.
//! - Files: writers make files of `fileMb`. With `compaction: true` the part
//!   rewrites them to `fileSizeMb`. Compaction is a background job: it reads
//!   and writes each MB that the part takes in (2 MB of scan work per MB).
//! - Query cost: scan CPU = scanned MB / `scanMbpsPerVcpu`, spread over the
//!   vCPU of one replica. Each file adds `openMs` to the query time. In a
//!   lake, each file is one GET request at the object store.
//! - An object store runs no queries: a table query that reaches it from a
//!   part that is not an olap engine fails.
//!
//! Top-K laws (a stream processor on the path of a class with top-K facts):
//! - `sketch: exact` keeps one 64 B counter for each key seen in the window:
//!   min(keys, events in the window). The report has no error.
//! - `sketch: count_min` keeps `ceil(e / errorBound) x 5` cells of 4 B and a
//!   heap of K keys. A key whose share of the events is below `errorBound`
//!   cannot be told from collision noise, so the report misses the top-K
//!   keys below that share (from the Zipf law of the class keys).
//! - `sketch: hyperloglog` counts distinct keys only: it misses every key.
//! - The state adds to the RAM of the processor. Dropped events also make
//!   the report wrong: error = 1 - (1 - sketch error) x (1 - drop share).
use cogore_content::{BehaviourKind, BoardSnapshot, LevelSpec, TableSpec, TrafficClass};

use crate::{
    SimError,
    board_check::{flag, number, text},
    resources::Resources,
};

const COUNTER_BYTES: f64 = 64.0;
const SKETCH_ROWS: f64 = 5.0;
const CELL_BYTES: f64 = 4.0;
const HLL_MB: f64 = 0.016;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Scan {
    pub cpu_ms: f64,
    pub own_ms: f64,
    files: f64,
    open_ms: f64,
    /// GET requests to each linked object store for one query (lake only).
    gets: f64,
    full: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Lake {
    enabled: bool,
    classes: usize,
    /// Per part and class: the cost of one table query.
    scan: Vec<Option<Scan>>,
    /// Per part: table GB kept on the part disk (warehouse).
    stored_gb: Vec<f64>,
    /// Per part: compaction CPU ms for each MB written (zero when off).
    compact_ms_per_mb: Vec<f64>,
    /// Per class: request bytes, for the written MB.
    req_mb: Vec<f64>,
    /// Per part and class: top-K state law (kind, fixed MB, key count, window)
    /// and the sketch error.
    top: Vec<Option<TopState>>,
    /// Per class: the class has top-K facts.
    top_class: Vec<bool>,
    /// Per class: the class has table facts.
    table_class: Vec<bool>,
    /// Per class: worst top-K error, or a negative value before any report.
    top_error: Vec<f64>,
    /// Per class: the processor with the worst error.
    top_part: Vec<Option<usize>>,
}

#[derive(Clone, Copy, Debug)]
struct TopState {
    exact: bool,
    fixed_mb: f64,
    keys: f64,
    window_s: f64,
    error: f64,
}

impl Lake {
    pub fn new(
        level: &LevelSpec,
        board: &BoardSnapshot,
        data: &Resources,
        outgoing: &[Vec<usize>],
        target: impl Fn(usize) -> usize,
    ) -> Result<Self, SimError> {
        let traffic = &level.traffic.classes;
        for class in traffic {
            check_class(class)?;
        }
        if traffic
            .iter()
            .all(|class| class.table.is_none() && class.top_k.is_none())
        {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let classes = traffic.len();
        let parts = board.parts.len();
        let kind = |part: usize| data.catalog.parts[&board.parts[part].part_type].behaviour;
        let mut scan = vec![None; parts * classes];
        let mut stored_gb = vec![0.0; parts];
        let mut compact_ms_per_mb = vec![0.0; parts];
        let mut top = vec![None; parts * classes];
        for (index, part) in board.parts.iter().enumerate() {
            let p = &part.props;
            match kind(index) {
                BehaviourKind::Olap => {
                    let lake = outgoing[index]
                        .iter()
                        .any(|edge| kind(target(*edge)) == BehaviourKind::ObjectStore);
                    let manifest = text(p, "tableFormat", "none") == "manifest";
                    let compaction = flag(p, "compaction", false);
                    for (class, traffic) in traffic.iter().enumerate() {
                        let Some(table) = &traffic.table else {
                            continue;
                        };
                        scan[index * classes + class] =
                            Some(scan_cost(table, p, lake, manifest, compaction));
                        if !lake {
                            stored_gb[index] = f64::max(stored_gb[index], table.gb);
                        }
                        if compaction {
                            compact_ms_per_mb[index] =
                                2000.0 / number(p, "scanMbpsPerVcpu", 1000.0).max(0.001);
                        }
                    }
                }
                BehaviourKind::StreamProc => {
                    for (class, traffic) in traffic.iter().enumerate() {
                        if let Some(spec) = &traffic.top_k {
                            top[index * classes + class] = Some(top_state(p, traffic, spec));
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(Self {
            enabled: true,
            classes,
            scan,
            stored_gb,
            compact_ms_per_mb,
            req_mb: traffic
                .iter()
                .map(|class| class.req_bytes as f64 / 1e6)
                .collect(),
            top,
            top_class: traffic.iter().map(|class| class.top_k.is_some()).collect(),
            table_class: traffic.iter().map(|class| class.table.is_some()).collect(),
            top_error: vec![-1.0; classes],
            top_part: vec![None; classes],
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    pub fn carry_from(&mut self, old: &Self) {
        if self.enabled() && old.enabled() {
            self.top_error.clone_from(&old.top_error);
            self.top_part.clone_from(&old.top_part);
        }
    }

    /// CPU ms and own time of one table query at a part, if it has one.
    pub fn scan_cost(&self, part: usize, class: usize) -> Option<Scan> {
        if !self.enabled() {
            return None;
        }
        self.scan[part * self.classes + class]
    }

    /// Requests that one request of a class makes on a link from `part` to
    /// a part of kind `to`: the GETs of a lake query, else one.
    pub fn link_factor(&self, part: usize, to: BehaviourKind, class: usize) -> f64 {
        match self.scan_cost(part, class) {
            Some(scan) if to == BehaviourKind::ObjectStore => scan.gets,
            _ => 1.0,
        }
    }

    /// An object store does not run queries: a table query reaches it only
    /// from a query engine (an olap part).
    pub fn blocks(&self, from: BehaviourKind, to: BehaviourKind, class: usize) -> bool {
        self.enabled()
            && self.table_class[class]
            && to == BehaviourKind::ObjectStore
            && from != BehaviourKind::Olap
    }

    /// Table GB on the disk of a part (warehouse).
    pub fn stored_gb(&self, part: usize) -> f64 {
        if self.enabled() {
            self.stored_gb[part]
        } else {
            0.0
        }
    }

    /// Compaction CPU ms per second at a part. `writes(class)` gives the
    /// written requests per second of a class.
    pub fn background_cpu_ms(&self, part: usize, writes: impl Fn(usize) -> f64) -> f64 {
        if !self.enabled() || self.compact_ms_per_mb[part] <= 0.0 {
            return 0.0;
        }
        (0..self.classes)
            .map(|class| writes(class) * self.req_mb[class])
            .sum::<f64>()
            * self.compact_ms_per_mb[part]
    }

    /// Top-K state in MB at a part. `rate(class)` gives the events per second.
    pub fn state_mb(&self, part: usize, rate: impl Fn(usize) -> f64) -> f64 {
        if !self.enabled() {
            return 0.0;
        }
        (0..self.classes)
            .filter_map(|class| {
                let state = self.top[part * self.classes + class]?;
                let events = rate(class);
                (events > 0.0).then(|| {
                    if state.exact {
                        state.keys.min(events * state.window_s) * COUNTER_BYTES / 1e6
                    } else {
                        state.fixed_mb
                    }
                })
            })
            .sum()
    }

    /// After a part serves: the top-K error of each class that it counts.
    pub fn record(&mut self, part: usize, class: usize, rate: f64, drop: f64) {
        if !self.enabled() || rate <= 0.0 {
            return;
        }
        let Some(state) = self.top[part * self.classes + class] else {
            return;
        };
        let error = 1.0 - (1.0 - state.error) * (1.0 - drop.clamp(0.0, 1.0));
        if error > self.top_error[class] {
            self.top_error[class] = error;
            self.top_part[class] = Some(part);
        }
    }

    /// Worst top-K error of a class, or of all top-K classes. A class that
    /// no processor counted has error 1.
    pub fn top_k_error(&self, class: Option<usize>) -> f64 {
        if !self.enabled() {
            return 0.0;
        }
        (0..self.classes)
            .filter(|index| class.is_none_or(|class| class == *index))
            .filter(|index| self.top_class[*index])
            .map(|index| {
                if self.top_error[index] < 0.0 {
                    1.0
                } else {
                    self.top_error[index]
                }
            })
            .fold(0.0, f64::max)
    }

    /// The processor with the worst top-K error, for the postmortem.
    pub fn top_cause(&self, class: Option<usize>) -> Option<usize> {
        (0..self.classes)
            .filter(|index| class.is_none_or(|class| class == *index))
            .filter_map(|index| self.top_part[index].map(|part| (part, self.top_error[index])))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(part, _)| part)
    }

    /// The scan with the worst law: a lake query with no table format
    /// (`fullScan`), else one that spends more time opening files than
    /// scanning (`smallFiles`). `served(part, class)` tells if it ran.
    pub fn scan_cause(
        &self,
        served: impl Fn(usize, usize) -> bool,
    ) -> Option<(usize, &'static str, f64)> {
        if !self.enabled() {
            return None;
        }
        let mut worst: Option<(usize, &'static str, f64, f64)> = None;
        for (cell, scan) in self.scan.iter().enumerate() {
            let Some(scan) = scan else {
                continue;
            };
            let (part, class) = (cell / self.classes, cell % self.classes);
            if !served(part, class) {
                continue;
            }
            let metric = if scan.full {
                "fullScan"
            } else if scan.open_ms >= scan.own_ms - scan.open_ms {
                "smallFiles"
            } else {
                continue;
            };
            if worst.is_none_or(|(_, _, _, own)| scan.own_ms > own) {
                worst = Some((part, metric, scan.files, scan.own_ms));
            }
        }
        worst.map(|(part, metric, files, _)| (part, metric, files))
    }
}

fn scan_cost(
    table: &TableSpec,
    p: &cogore_content::Properties,
    lake: bool,
    manifest: bool,
    compaction: bool,
) -> Scan {
    let full = lake && !manifest;
    let scanned_mb = table.gb * 1000.0 * if full { 1.0 } else { table.read_share };
    let file_mb = if compaction {
        number(p, "fileSizeMb", 128.0)
    } else {
        table.file_mb
    }
    .max(0.001);
    let files = (scanned_mb / file_mb).max(1.0);
    let cpu_ms = scanned_mb / number(p, "scanMbpsPerVcpu", 1000.0).max(0.001) * 1000.0;
    let open_ms = files * table.open_ms;
    Scan {
        cpu_ms: cpu_ms.max(0.001),
        own_ms: cpu_ms / number(p, "vcpu", 1.0).max(0.05) + open_ms,
        files,
        open_ms,
        gets: if lake { files } else { 1.0 },
        full,
    }
}

fn top_state(
    p: &cogore_content::Properties,
    class: &TrafficClass,
    spec: &cogore_content::TopKSpec,
) -> TopState {
    let (keys, zipf) = class.keys.as_ref().map_or((10_000.0, 1.0), |keys| {
        (keys.count.max(1) as f64, keys.zipf.max(0.0))
    });
    let heap_mb = spec.k as f64 * COUNTER_BYTES / 1e6;
    let bound = number(p, "errorBound", 0.01).clamp(1e-9, 1.0);
    let (exact, fixed_mb, error) = match text(p, "sketch", "exact") {
        "count_min" => {
            let cells = libm::ceil(core::f64::consts::E / bound) * SKETCH_ROWS;
            (
                false,
                cells * CELL_BYTES / 1e6 + heap_mb,
                missed_share(spec.k as f64, keys, zipf, bound),
            )
        }
        "hyperloglog" => (false, HLL_MB, 1.0),
        _ => (true, 0.0, 0.0),
    };
    TopState {
        exact,
        fixed_mb,
        keys,
        window_s: spec.window_s,
        error,
    }
}

/// Share of the top `k` keys whose share of the events is below `bound`,
/// for `keys` keys with Zipf exponent `zipf`.
fn missed_share(k: f64, keys: f64, zipf: f64, bound: f64) -> f64 {
    let harmonic = if (zipf - 1.0).abs() < 1e-9 {
        1.0 + libm::log(keys)
    } else {
        1.0 + (libm::pow(keys, 1.0 - zipf) - 1.0) / (1.0 - zipf)
    };
    // Rank r has the share r^-zipf / harmonic. Ranks above `last` are below the bound.
    let last = if zipf <= 0.0 {
        if 1.0 / harmonic >= bound { keys } else { 0.0 }
    } else {
        libm::pow(1.0 / (bound * harmonic.max(1.0)), 1.0 / zipf)
    };
    ((k - libm::floor(last).min(k)) / k).clamp(0.0, 1.0)
}

fn check_class(class: &TrafficClass) -> Result<(), SimError> {
    let positive = |value: f64| value.is_finite() && value > 0.0;
    let valid = class.table.as_ref().is_none_or(|table| {
        positive(table.gb)
            && table.read_share.is_finite()
            && (0.0..=1.0).contains(&table.read_share)
            && positive(table.file_mb)
            && table.open_ms.is_finite()
            && table.open_ms >= 0.0
    }) && class
        .top_k
        .as_ref()
        .is_none_or(|top| top.k >= 1 && positive(top.window_s));
    if valid {
        Ok(())
    } else {
        Err(SimError::Invalid(format!(
            "Table or top-K facts on traffic class {} have a value out of range",
            class.id
        )))
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Lake;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    /// A level with no table or top-K facts writes no bytes.
    impl State for Lake {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for (error, part) in self.top_error.iter().zip(&self.top_part) {
                out.f64(*error)?;
                out.f64(part.map_or(-1.0, |part| part as f64))?;
            }
            Ok(())
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for _ in &self.top_error {
                if !input.f64()?.is_finite() || !input.f64()?.is_finite() {
                    return Err(CodecError::InvalidValue);
                }
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for index in 0..self.top_error.len() {
                self.top_error[index] = input.f64()?;
                let part = input.f64()?;
                self.top_part[index] = (part >= 0.0).then_some(part as usize);
            }
            Ok(())
        }
    }
}
