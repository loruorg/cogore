//! Quality metrics from fixed traffic labels.
//!
//! A class without `labels` has no state here, so its results do not change.
//! The sample walk records the parts that it visits. This module turns that
//! path into expected outcomes. It makes no random draw, so it does not move
//! any other random stream.
//!
//! Stages on a request path:
//! - A scorer (`ml.model.cpu`, `ml.model.gpu`) has a skill `s` from the level
//!   labels. With `k = 1 / (1 - s)` and the `threshold` prop `t`, the share of
//!   positives that it flags is `1 - t^k` and the share of negatives that it
//!   flags is `(1 - t)^k`. Two scorers in series flag a request only when both
//!   flag it.
//! - Drift shifts lower the skill until a retrain. A `driftMonitor` model
//!   sends an alert when the loss reaches `alertDrop`. A linked `ml.trainer`
//!   then starts a retrain that is in service after `retrainSeconds`.
//! - A feedback loop lowers the skill each day unless the `exploration` prop
//!   reaches `explorationNeeded`. Exploration slots have `randomSkill`.
//! - `leakage` lowers the skill unless a `pointInTime` feature store is on
//!   the path.
//! - `db.vector` finds the relevant item with a recall that grows with the
//!   search width. The width is the larger of `efSearch` and the width that
//!   the `recall` prop needs. `hybridSearch` adds a keyword leg.
//! - A `cache.semantic` hit is wrong with a share that grows as
//!   `similarityThreshold` falls. A lower threshold also merges more phrasings.
//! - Late labels (`labelDelay`): a retrain uses data that is at least the
//!   `labelWaitDays` prop of its trainer old, so it learns the drift only up
//!   to that age. Its skill falls with the mean label share of the data over
//!   `trainingDays` from that age. The model in service at the start has
//!   complete labels.

use cogore_content::{BoardSnapshot, LabelSpec, LevelSpec, Metric, Properties, TrafficClass};

use crate::{
    SimError,
    board_check::{flag, number, text},
};

/// Reference miss share of a vector index at width 64 on one million vectors.
const VECTOR_MISS: f64 = 0.05;
const VECTOR_WIDTH: f64 = 64.0;
const VECTOR_EXPONENT: f64 = 0.8;
/// Exact-term queries: vector recall share, and keyword leg recall.
const VECTOR_KEYWORD_SHARE: f64 = 0.4;
const KEYWORD_EXACT_RECALL: f64 = 0.9;
const KEYWORD_PARAPHRASE_RECALL: f64 = 0.5;
/// CPU and latency factor of the keyword leg for labeled classes.
pub(crate) const HYBRID_COST: f64 = 1.25;
const DAY_SECONDS: f64 = 86_400.0;

pub(crate) fn is_quality(metric: Metric) -> bool {
    matches!(
        metric,
        Metric::Recall
            | Metric::Precision
            | Metric::Accuracy
            | Metric::Quality
            | Metric::FalsePositiveRate
            | Metric::BudgetLoss
            | Metric::DetectionTime
    )
}

fn index_scale(vectors: f64) -> f64 {
    VECTOR_WIDTH * libm::log2(vectors.max(2.0)) / libm::log2(1e6)
}

/// Search width that a labeled class uses on a vector index.
pub(crate) fn vector_width(props: &Properties) -> f64 {
    let ef = number(props, "efSearch", 64.0).max(1.0);
    let target = number(props, "recall", 0.95).clamp(0.0, 1.0);
    let scale = index_scale(number(props, "vectors", 1e6));
    let needed = if target > 0.0 {
        scale
            * libm::pow(
                VECTOR_MISS / (1.0 - target).max(1e-6),
                1.0 / VECTOR_EXPONENT,
            )
    } else {
        0.0
    };
    ef.max(needed).min(1e7)
}

/// Recall at a search width on an index with this many vectors.
pub(crate) fn vector_recall(width: f64, vectors: f64) -> f64 {
    let miss = VECTOR_MISS * libm::pow(index_scale(vectors) / width.max(1e-9), VECTOR_EXPONENT);
    (1.0 - miss).clamp(0.0, 1.0)
}

/// Share of requests that find the relevant item on this vector index.
pub(crate) fn vector_found(props: &Properties, labels: &LabelSpec) -> f64 {
    let recall = vector_recall(vector_width(props), number(props, "vectors", 1e6));
    let keyword = labels
        .retrieval
        .as_ref()
        .map_or(0.0, |retrieval| retrieval.keyword_share);
    let (paraphrase, exact) = if flag(props, "hybridSearch", false) {
        (
            1.0 - (1.0 - recall) * (1.0 - KEYWORD_PARAPHRASE_RECALL),
            1.0 - (1.0 - recall * VECTOR_KEYWORD_SHARE) * (1.0 - KEYWORD_EXACT_RECALL),
        )
    } else {
        (recall, recall * VECTOR_KEYWORD_SHARE)
    };
    ((1.0 - keyword) * paraphrase + keyword * exact).clamp(0.0, 1.0)
}

fn semantic_ratio(props: &Properties, labels: &LabelSpec) -> f64 {
    let paraphrase = labels
        .semantic_cache
        .as_ref()
        .map_or(0.9, |cache| cache.paraphrase_similarity)
        .clamp(0.0, 0.999);
    (1.0 - number(props, "similarityThreshold", 0.95).clamp(0.0, 1.0)) / (1.0 - paraphrase)
}

/// Share of phrasing variants that one semantic cache entry serves.
pub(crate) fn semantic_merge(props: &Properties, labels: &LabelSpec) -> f64 {
    semantic_ratio(props, labels).clamp(0.0, 1.0)
}

/// Share of semantic cache hits that return the answer to another question.
pub(crate) fn semantic_wrong(props: &Properties, labels: &LabelSpec) -> f64 {
    let ratio = semantic_ratio(props, labels);
    let share = labels
        .semantic_cache
        .as_ref()
        .map_or(0.05, |cache| cache.confusable_share);
    (share * ratio * ratio).clamp(0.0, 1.0)
}

/// Right-answer share of an LLM part for labels with `llm` facts: the skill
/// by modelTier (llm.api) or part type, times the kept context share of a
/// GPU server whose contextTokens prop is below the context that is needed.
/// With no `llm` facts the factor is 1.
pub(crate) fn llm_factor(part: &cogore_content::Part, labels: &LabelSpec) -> f64 {
    let Some(llm) = &labels.llm else {
        return 1.0;
    };
    let key = if part.part_type == "llm.api" {
        text(&part.props, "modelTier", "small")
    } else {
        part.part_type.as_str()
    };
    let skill = llm.skill.get(key).copied().unwrap_or(1.0);
    let kept = if part.part_type == "llm.api" || llm.context_tokens <= 0.0 {
        1.0
    } else {
        (number(&part.props, "contextTokens", 8192.0) / llm.context_tokens).min(1.0)
    };
    (skill * kept).clamp(0.0, 1.0)
}

/// Flagged shares of positives and negatives for one scorer.
pub(crate) fn flag_rates(skill: f64, threshold: f64) -> (f64, f64) {
    let k = 1.0 / (1.0 - skill.clamp(0.0, 0.999));
    let t = threshold.clamp(0.0, 1.0);
    (1.0 - libm::pow(t, k), libm::pow(1.0 - t, k))
}

/// Skill lost to drift for a model with data up to `cutoff`.
pub(crate) fn drift_loss(labels: &LabelSpec, cutoff: Option<f64>, now: f64) -> f64 {
    let Some(drift) = &labels.drift else {
        return 0.0;
    };
    let mut loss = 0.0;
    for shift in drift.shifts.iter().filter(|shift| shift.at <= now) {
        let (instant, start) = match cutoff {
            Some(cutoff) if shift.at <= cutoff => (0.0, cutoff),
            _ => (shift.drop, shift.at),
        };
        loss += instant + shift.loss_per_day * (now - start).max(0.0) / DAY_SECONDS;
    }
    loss.clamp(0.0, 1.0)
}

/// Share of positives with a label at an age in days: straight lines join
/// (0, 0) and the curve points; after the last point the share stays.
fn label_share(delay: &cogore_content::LabelDelay, days: f64) -> f64 {
    let (mut previous_days, mut previous_share) = (0.0, 0.0);
    for point in &delay.curve {
        if days <= point.days {
            let span = point.days - previous_days;
            return if span > 0.0 {
                previous_share + (point.share - previous_share) * (days - previous_days) / span
            } else {
                point.share
            };
        }
        (previous_days, previous_share) = (point.days, point.share);
    }
    previous_share
}

/// Skill factor of a model trained on data at least `wait_days` old.
/// A negative wait is the model in service at the start (complete labels).
pub(crate) fn label_factor(labels: &LabelSpec, wait_days: f64) -> f64 {
    let Some(delay) = &labels.label_delay else {
        return 1.0;
    };
    if wait_days < 0.0 {
        return 1.0;
    }
    const STEPS: usize = 256;
    let width = delay.training_days.max(0.0);
    let mean = (0..STEPS)
        .map(|step| {
            label_share(
                delay,
                wait_days + width * (step as f64 + 0.5) / STEPS as f64,
            )
        })
        .sum::<f64>()
        / STEPS as f64;
    (1.0 - delay.missing_label_loss * (1.0 - mean.clamp(0.0, 1.0))).clamp(0.0, 1.0)
}

/// Skill lost to a feedback loop at an exploration share.
pub(crate) fn feedback_loss(labels: &LabelSpec, exploration: f64, now: f64) -> f64 {
    labels.feedback.as_ref().map_or(0.0, |feedback| {
        let open = 1.0 - (exploration / feedback.exploration_needed.max(1e-9)).min(1.0);
        (feedback.loss_per_day * open * now.max(0.0) / DAY_SECONDS).clamp(0.0, 1.0)
    })
}

/// Validates level labels. Content validation runs the engine, so these
/// checks also reject an invalid level file.
pub(crate) fn check_labels(class: &TrafficClass) -> Result<(), SimError> {
    let Some(labels) = &class.labels else {
        return Ok(());
    };
    let unit = |value: f64| value.is_finite() && (0.0..=1.0).contains(&value);
    let positive = |value: f64| value.is_finite() && value >= 0.0;
    let mut valid = unit(labels.positive_rate)
        && labels.positive_rate < 1.0
        && (0.0..=0.999).contains(&labels.skill)
        && labels
            .skill_by_kind
            .values()
            .all(|value| (0.0..=0.999).contains(value))
        && unit(labels.leakage);
    if let Some(costs) = &labels.costs {
        valid &= [
            costs.miss_usd,
            costs.flag_usd,
            costs.false_flag_usd,
            costs.wrong_usd,
            costs.retrain_usd,
        ]
        .into_iter()
        .all(positive);
    }
    if let Some(drift) = &labels.drift {
        valid &= (1..=16).contains(&drift.shifts.len())
            && unit(drift.alert_drop)
            && positive(drift.retrain_seconds)
            && positive(drift.retrain_every_seconds)
            && drift
                .shifts
                .iter()
                .all(|shift| positive(shift.at) && unit(shift.drop) && unit(shift.loss_per_day));
    }
    if let Some(feedback) = &labels.feedback {
        valid &= unit(feedback.loss_per_day)
            && feedback.exploration_needed.is_finite()
            && (0.001..=1.0).contains(&feedback.exploration_needed)
            && unit(feedback.random_skill);
    }
    if let Some(retrieval) = &labels.retrieval {
        valid &= unit(retrieval.keyword_share) && unit(retrieval.context_share);
    }
    if let Some(llm) = &labels.llm {
        valid &= llm.skill.values().all(|value| unit(*value))
            && llm.context_tokens.is_finite()
            && llm.context_tokens >= 0.0;
    }
    if let Some(cache) = &labels.semantic_cache {
        valid &=
            (0.0..=0.999).contains(&cache.paraphrase_similarity) && unit(cache.confusable_share);
    }
    if let Some(delay) = &labels.label_delay {
        valid &= (1..=16).contains(&delay.curve.len())
            && delay
                .curve
                .iter()
                .all(|point| positive(point.days) && unit(point.share))
            && delay
                .curve
                .windows(2)
                .all(|pair| pair[0].days < pair[1].days)
            && delay.training_days.is_finite()
            && delay.training_days > 0.0
            && unit(delay.missing_label_loss);
    }
    if valid {
        Ok(())
    } else {
        Err(SimError::Invalid(format!(
            "Labels on traffic class {} have a value out of range",
            class.id
        )))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    None,
    Scorer,
    Vector,
    Features,
    SemanticCache,
    /// An LLM part, when a class has `labels.llm`.
    Llm,
}

#[derive(Clone, Copy, Debug, Default)]
struct Totals {
    requests: f64,
    positives: f64,
    true_flags: f64,
    negatives: f64,
    false_flags: f64,
    found: f64,
    good: f64,
    answered_good: f64,
    loss_usd: f64,
}

impl Totals {
    fn add(&mut self, other: &Self) {
        self.requests += other.requests;
        self.positives += other.positives;
        self.true_flags += other.true_flags;
        self.negatives += other.negatives;
        self.false_flags += other.false_flags;
        self.found += other.found;
        self.good += other.good;
        self.answered_good += other.answered_good;
        self.loss_usd += other.loss_usd;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ModelState {
    /// Data cutoff of the model in service. None means before the run.
    cutoff: Option<f64>,
    /// Data cutoff and in-service time of a running retrain.
    pending: Option<(f64, f64)>,
    next_schedule: f64,
}

/// One postmortem stage for a failed quality target.
pub(crate) struct QualityCause {
    pub part: Option<usize>,
    pub metric: &'static str,
    pub value: f64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Quality {
    enabled: bool,
    classes: usize,
    labels: Vec<Option<LabelSpec>>,
    part_ids: Vec<String>,
    stages: Vec<Stage>,
    point_in_time: Vec<bool>,
    monitor: Vec<bool>,
    trainer: Vec<Option<usize>>,
    retrain_seconds: f64,
    retrain_every: f64,
    /// True when a class has late labels. Only then the label wait state
    /// below is replay state.
    delayed: bool,
    /// Per model: label wait in days of the model in service (negative:
    /// the model at the start), and of the running retrain.
    wait_days: Vec<f64>,
    pending_wait_days: Vec<f64>,
    // Per part and class. Scorer values change each tick.
    tpr: Vec<f64>,
    fpr: Vec<f64>,
    tpr_leak: Vec<f64>,
    fpr_leak: Vec<f64>,
    skill: Vec<f64>,
    skill_leak: Vec<f64>,
    found: Vec<f64>,
    context: Vec<f64>,
    wrong: Vec<f64>,
    models: Vec<ModelState>,
    /// Per class and shift: first alert time, or a negative value.
    detected: Vec<Vec<f64>>,
    total: Vec<Totals>,
    tick: Vec<Totals>,
    // Postmortem evidence per part and class.
    seen: Vec<f64>,
    seen_tpr: Vec<f64>,
    seen_fpr: Vec<f64>,
    seen_factor: Vec<f64>,
    // Scratch for one sample.
    trace: Vec<usize>,
    semantic_hit: Option<usize>,
}

impl Quality {
    pub fn new(level: &LevelSpec, board: &BoardSnapshot) -> Result<Self, SimError> {
        let traffic = &level.traffic.classes;
        for class in traffic {
            check_labels(class)?;
        }
        if traffic.iter().all(|class| class.labels.is_none()) {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let classes = traffic.len();
        let parts = board.parts.len();
        let llm_labels = traffic.iter().any(|class| {
            class
                .labels
                .as_ref()
                .is_some_and(|labels| labels.llm.is_some())
        });
        let stages: Vec<_> = board
            .parts
            .iter()
            .map(|part| match part.part_type.as_str() {
                "ml.model.cpu" | "ml.model.gpu" => Stage::Scorer,
                "db.vector" => Stage::Vector,
                "ml.features" => Stage::Features,
                "cache.semantic" => Stage::SemanticCache,
                "llm.api" | "llm.server" if llm_labels => Stage::Llm,
                _ => Stage::None,
            })
            .collect();
        let mut found = vec![1.0; parts * classes];
        let mut context = vec![1.0; parts * classes];
        let mut wrong = vec![0.0; parts * classes];
        for (part, spec) in board.parts.iter().enumerate() {
            for (class, traffic) in traffic.iter().enumerate() {
                let Some(labels) = &traffic.labels else {
                    continue;
                };
                let cell = part * classes + class;
                match stages[part] {
                    Stage::Vector => {
                        found[cell] = vector_found(&spec.props, labels);
                        context[cell] = if flag(&spec.props, "rerank", false) {
                            1.0
                        } else {
                            labels
                                .retrieval
                                .as_ref()
                                .map_or(1.0, |retrieval| retrieval.context_share)
                        };
                    }
                    Stage::SemanticCache => wrong[cell] = semantic_wrong(&spec.props, labels),
                    Stage::Llm => context[cell] = llm_factor(spec, labels),
                    _ => {}
                }
            }
        }
        // A trainer serves a model when a link path leads from it to the model.
        let mut trainer = vec![None; parts];
        for (source, spec) in board.parts.iter().enumerate() {
            if spec.part_type != "ml.trainer" {
                continue;
            }
            let mut reached = vec![false; parts];
            reached[source] = true;
            let mut stack = vec![source];
            while let Some(node) = stack.pop() {
                for link in &board.connections {
                    if board.parts[node].id != link.from.node {
                        continue;
                    }
                    if let Some(next) = board.parts.iter().position(|part| part.id == link.to.node)
                        && !reached[next]
                    {
                        reached[next] = true;
                        stack.push(next);
                    }
                }
            }
            for (model, slot) in trainer.iter_mut().enumerate() {
                if stages[model] == Stage::Scorer && reached[model] && slot.is_none() {
                    *slot = Some(source);
                }
            }
        }
        let drifts = || {
            traffic
                .iter()
                .filter_map(|class| class.labels.as_ref()?.drift.as_ref())
        };
        let retrain_every = drifts()
            .map(|drift| drift.retrain_every_seconds)
            .filter(|every| *every > 0.0)
            .fold(0.0, |minimum: f64, every| {
                if minimum == 0.0 {
                    every
                } else {
                    minimum.min(every)
                }
            });
        let delayed = traffic.iter().any(|class| {
            class
                .labels
                .as_ref()
                .is_some_and(|labels| labels.label_delay.is_some())
        });
        Ok(Self {
            enabled: true,
            classes,
            delayed,
            wait_days: vec![-1.0; parts],
            pending_wait_days: vec![-1.0; parts],
            labels: traffic.iter().map(|class| class.labels.clone()).collect(),
            part_ids: board.parts.iter().map(|part| part.id.clone()).collect(),
            point_in_time: board
                .parts
                .iter()
                .map(|part| flag(&part.props, "pointInTime", false))
                .collect(),
            monitor: board
                .parts
                .iter()
                .map(|part| flag(&part.props, "driftMonitor", false))
                .collect(),
            trainer,
            retrain_seconds: drifts()
                .map(|drift| drift.retrain_seconds)
                .fold(0.0, f64::max),
            retrain_every,
            tpr: vec![0.0; parts * classes],
            fpr: vec![0.0; parts * classes],
            tpr_leak: vec![0.0; parts * classes],
            fpr_leak: vec![0.0; parts * classes],
            skill: vec![0.0; parts * classes],
            skill_leak: vec![0.0; parts * classes],
            found,
            context,
            wrong,
            models: vec![
                ModelState {
                    cutoff: None,
                    pending: None,
                    next_schedule: retrain_every,
                };
                parts
            ],
            detected: traffic
                .iter()
                .map(|class| {
                    vec![
                        -1.0;
                        class
                            .labels
                            .as_ref()
                            .and_then(|labels| labels.drift.as_ref())
                            .map_or(0, |drift| drift.shifts.len())
                    ]
                })
                .collect(),
            total: vec![Totals::default(); classes],
            tick: vec![Totals::default(); classes],
            seen: vec![0.0; parts * classes],
            seen_tpr: vec![0.0; parts * classes],
            seen_fpr: vec![0.0; parts * classes],
            seen_factor: vec![0.0; parts * classes],
            trace: Vec::with_capacity(2 * parts + 2),
            semantic_hit: None,
            stages,
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    pub fn labeled(&self, class: usize) -> bool {
        self.labels.get(class).is_some_and(Option::is_some)
    }

    /// Keeps run totals, alerts and model training state at a checkpoint.
    /// Board-derived factors stay those of the new board.
    pub fn carry_from(&mut self, old: &Self) {
        if !self.enabled() || !old.enabled() {
            return;
        }
        self.total.clone_from(&old.total);
        self.detected.clone_from(&old.detected);
        for (part, id) in self.part_ids.iter().enumerate() {
            if let Some(previous) = old.part_ids.iter().position(|old| old == id) {
                self.models[part] = old.models[previous];
                self.wait_days[part] = old.wait_days[previous];
                self.pending_wait_days[part] = old.pending_wait_days[previous];
                for class in 0..self.classes {
                    let cell = part * self.classes + class;
                    let before = previous * old.classes + class;
                    self.seen[cell] = old.seen[before];
                    self.seen_tpr[cell] = old.seen_tpr[before];
                    self.seen_fpr[cell] = old.seen_fpr[before];
                    self.seen_factor[cell] = old.seen_factor[before];
                }
            }
        }
    }

    /// Updates model state and stage factors before the samples of a tick.
    /// `serves(part, class)` is true when the class reaches the part now.
    pub fn advance(
        &mut self,
        board: &BoardSnapshot,
        now: f64,
        serves: impl Fn(usize, usize) -> bool,
        available: impl Fn(usize) -> bool,
    ) {
        if !self.enabled() {
            return;
        }
        self.tick.fill(Totals::default());
        for part in 0..self.stages.len() {
            if self.stages[part] != Stage::Scorer {
                continue;
            }
            if let Some((cutoff, ready)) = self.models[part].pending
                && now + 1e-9 >= ready
            {
                self.models[part].cutoff = Some(cutoff);
                self.models[part].pending = None;
                self.wait_days[part] = self.pending_wait_days[part];
            }
            let trainer_ready = self.trainer[part].is_some_and(&available);
            let mut retrain = false;
            if self.retrain_every > 0.0 && now + 1e-9 >= self.models[part].next_schedule {
                retrain = true;
                while self.models[part].next_schedule <= now + 1e-9 {
                    self.models[part].next_schedule += self.retrain_every;
                }
            }
            for class in 0..self.classes {
                let Some(labels) = &self.labels[class] else {
                    continue;
                };
                let Some(drift) = &labels.drift else {
                    continue;
                };
                if !self.monitor[part] || !serves(part, class) {
                    continue;
                }
                let loss = drift_loss(labels, self.models[part].cutoff, now);
                if loss > 0.0 && loss + 1e-12 >= drift.alert_drop {
                    for (shift, detected) in drift.shifts.iter().zip(&mut self.detected[class]) {
                        if shift.at <= now + 1e-9 && *detected < 0.0 {
                            *detected = now;
                        }
                    }
                    retrain = true;
                }
            }
            if retrain && trainer_ready && self.models[part].pending.is_none() {
                // The newest data with labels is labelWaitDays old.
                let wait_days = self.trainer[part].map_or(0.0, |trainer| {
                    number(&board.parts[trainer].props, "labelWaitDays", 0.0).max(0.0)
                });
                self.pending_wait_days[part] = wait_days;
                self.models[part].pending =
                    Some((now - wait_days * DAY_SECONDS, now + self.retrain_seconds));
                for class in 0..self.classes {
                    let cost = self.labels[class]
                        .as_ref()
                        .and_then(|labels| labels.costs.as_ref())
                        .map_or(0.0, |costs| costs.retrain_usd);
                    if cost > 0.0
                        && (serves(part, class) || self.seen[part * self.classes + class] > 0.0)
                    {
                        self.total[class].loss_usd += cost;
                        self.tick[class].loss_usd += cost;
                    }
                }
            }
            let props = &board.parts[part].props;
            let kind = if board.parts[part].part_type == "ml.model.cpu" {
                text(props, "modelKind", "boosted_trees")
            } else {
                board.parts[part].part_type.as_str()
            };
            let threshold = number(props, "threshold", 0.5);
            let exploration = number(props, "exploration", 0.0).clamp(0.0, 1.0);
            for class in 0..self.classes {
                let Some(labels) = &self.labels[class] else {
                    continue;
                };
                let base = labels
                    .skill_by_kind
                    .get(kind)
                    .copied()
                    .unwrap_or(labels.skill);
                let trained = base
                    * (1.0 - drift_loss(labels, self.models[part].cutoff, now))
                    * (1.0 - feedback_loss(labels, exploration, now))
                    * if self.delayed {
                        label_factor(labels, self.wait_days[part])
                    } else {
                        1.0
                    };
                let random = labels
                    .feedback
                    .as_ref()
                    .map_or(0.0, |feedback| feedback.random_skill);
                let mix = |skill: f64| (1.0 - exploration) * skill + exploration * random;
                let cell = part * self.classes + class;
                self.skill[cell] = mix(trained);
                self.skill_leak[cell] = mix(trained * (1.0 - labels.leakage));
                (self.tpr[cell], self.fpr[cell]) = flag_rates(self.skill[cell], threshold);
                (self.tpr_leak[cell], self.fpr_leak[cell]) =
                    flag_rates(self.skill_leak[cell], threshold);
            }
        }
    }

    pub fn begin(&mut self) {
        self.trace.clear();
        self.semantic_hit = None;
    }

    pub fn visit(&mut self, part: usize) {
        if self
            .stages
            .get(part)
            .is_some_and(|stage| *stage != Stage::None)
            && self.trace.len() < self.trace.capacity()
        {
            self.trace.push(part);
        }
    }

    pub fn semantic_hit(&mut self, part: usize) {
        if self.stages.get(part) == Some(&Stage::SemanticCache) {
            self.semantic_hit = Some(part);
        }
    }

    /// Adds one completed sample that represents `weight` requests.
    pub fn finish(&mut self, class: usize, weight: f64) {
        let Some(labels) = self.labels.get(class).and_then(Option::as_ref) else {
            return;
        };
        let classes = self.classes;
        let point_in_time = self
            .trace
            .iter()
            .any(|part| self.stages[*part] == Stage::Features && self.point_in_time[*part]);
        let leak = labels.leakage > 0.0 && !point_in_time;
        let answer_class = labels.positive_rate <= 0.0;
        let (mut tpr, mut fpr, mut found, mut answer) = (1.0, 1.0, 1.0, 1.0);
        let (mut scorer, mut vector) = (false, false);
        for position in 0..self.trace.len() {
            let part = self.trace[position];
            let cell = part * classes + class;
            match self.stages[part] {
                Stage::Scorer => {
                    scorer = true;
                    let (own_tpr, own_fpr, skill) = if leak {
                        (
                            self.tpr_leak[cell],
                            self.fpr_leak[cell],
                            self.skill_leak[cell],
                        )
                    } else {
                        (self.tpr[cell], self.fpr[cell], self.skill[cell])
                    };
                    tpr *= own_tpr;
                    fpr *= own_fpr;
                    if answer_class {
                        answer *= skill;
                    }
                    self.seen[cell] += weight;
                    self.seen_tpr[cell] += weight * own_tpr;
                    self.seen_fpr[cell] += weight * own_fpr;
                    self.seen_factor[cell] += weight * skill;
                }
                Stage::Vector => {
                    vector = true;
                    found *= self.found[cell];
                    answer *= self.context[cell];
                    self.seen[cell] += weight;
                    self.seen_factor[cell] += weight * self.found[cell] * self.context[cell];
                }
                Stage::Llm => {
                    answer *= self.context[cell];
                    self.seen[cell] += weight;
                    self.seen_factor[cell] += weight * self.context[cell];
                }
                Stage::SemanticCache if self.semantic_hit == Some(part) => {
                    answer *= 1.0 - self.wrong[cell];
                    self.seen[cell] += weight;
                    self.seen_factor[cell] += weight * (1.0 - self.wrong[cell]);
                }
                _ => {}
            }
        }
        if !scorer {
            tpr = 0.0;
            fpr = 0.0;
        }
        if labels
            .retrieval
            .as_ref()
            .is_some_and(|retrieval| retrieval.required)
            && !vector
        {
            found = 0.0;
        }
        let positive = labels.positive_rate;
        let (decision, served) = if answer_class {
            (found, found * answer)
        } else {
            (positive * tpr + (1.0 - positive) * (1.0 - fpr), answer)
        };
        let costs = labels.costs.clone().unwrap_or_default();
        let flagged = positive * tpr + (1.0 - positive) * fpr;
        let sample = Totals {
            requests: weight,
            positives: weight * positive,
            true_flags: weight * positive * tpr,
            negatives: weight * (1.0 - positive),
            false_flags: weight * (1.0 - positive) * fpr,
            found: weight * found,
            good: weight * decision * answer,
            answered_good: weight * found * answer,
            loss_usd: weight
                * (positive * (1.0 - tpr) * costs.miss_usd
                    + flagged * costs.flag_usd
                    + (1.0 - positive) * fpr * costs.false_flag_usd
                    + (1.0 - served) * costs.wrong_usd),
        };
        self.total[class].add(&sample);
        self.tick[class].add(&sample);
    }

    fn class_value(&self, class: usize, metric: Metric, aggregate: bool, now: f64) -> f64 {
        let Some(labels) = &self.labels[class] else {
            return 0.0;
        };
        let totals = if aggregate {
            &self.total[class]
        } else {
            &self.tick[class]
        };
        let ratio = |a: f64, b: f64| {
            if b > 0.0 {
                (a / b).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let answer_class = labels.positive_rate <= 0.0;
        match metric {
            Metric::Recall if answer_class => ratio(totals.found, totals.requests),
            Metric::Recall => ratio(totals.true_flags, totals.positives),
            Metric::Precision if answer_class => ratio(totals.answered_good, totals.found),
            Metric::Precision => ratio(totals.true_flags, totals.true_flags + totals.false_flags),
            Metric::FalsePositiveRate if answer_class => 0.0,
            Metric::FalsePositiveRate => ratio(totals.false_flags, totals.negatives),
            Metric::Accuracy if !answer_class => ratio(
                totals.true_flags + totals.negatives - totals.false_flags,
                totals.requests,
            ),
            Metric::Accuracy | Metric::Quality => ratio(totals.good, totals.requests),
            Metric::BudgetLoss => self.total[class].loss_usd,
            Metric::DetectionTime => labels.drift.as_ref().map_or(0.0, |drift| {
                drift
                    .shifts
                    .iter()
                    .zip(&self.detected[class])
                    .filter(|(shift, _)| shift.at <= now + 1e-9)
                    .map(|(shift, detected)| {
                        if *detected >= 0.0 {
                            detected - shift.at
                        } else {
                            now - shift.at
                        }
                    })
                    .fold(0.0, f64::max)
            }),
            _ => 0.0,
        }
    }

    /// A quality metric for one class, the primary class, or "*" (the worst
    /// labeled class; budget loss is the sum).
    pub fn metric(&self, metric: Metric, class: Option<usize>, aggregate: bool, now: f64) -> f64 {
        if let Some(class) = class {
            return self.class_value(class, metric, aggregate, now);
        }
        let values = (0..self.classes)
            .filter(|class| self.labeled(*class))
            .map(|class| self.class_value(class, metric, aggregate, now));
        match metric {
            Metric::BudgetLoss => values.sum(),
            Metric::FalsePositiveRate | Metric::DetectionTime => values.fold(0.0, f64::max),
            _ => values.fold(f64::INFINITY, f64::min).clamp(0.0, 1.0),
        }
    }

    /// The labeled class value used for a per-tick green check.
    pub fn tick_value(&self, metric: Metric, class: usize, now: f64) -> Option<f64> {
        self.labeled(class)
            .then(|| self.class_value(class, metric, false, now))
    }

    fn mean(&self, values: &[f64], cell: usize) -> f64 {
        values[cell] / self.seen[cell].max(1e-12)
    }

    /// A model that served a drifting class with no alert or no retrain.
    pub fn drift_cause(&self, class: Option<usize>, now: f64) -> Option<QualityCause> {
        let class = class.or_else(|| (0..self.classes).find(|class| self.labeled(*class)))?;
        self.labels[class].as_ref()?.drift.as_ref()?;
        let late = self.class_value(class, Metric::DetectionTime, true, now);
        let part = (0..self.stages.len()).find(|part| {
            self.stages[*part] == Stage::Scorer
                && self.seen[part * self.classes + class] > 0.0
                && (!self.monitor[*part] || self.trainer[*part].is_none())
        })?;
        (late > 0.0).then_some(QualityCause {
            part: Some(part),
            metric: "detectionTime",
            value: late,
        })
    }

    /// The stage that explains a failed quality target, for the postmortem.
    pub fn cause(&self, metric: Metric, class: Option<usize>, now: f64) -> Option<QualityCause> {
        let class = class.or_else(|| (0..self.classes).find(|class| self.labeled(*class)))?;
        let labels = self.labels[class].as_ref()?;
        let classes = self.classes;
        let cells = |stage: Stage| {
            (0..self.stages.len())
                .filter(move |part| {
                    self.stages[*part] == stage && self.seen[part * classes + class] > 0.0
                })
                .map(move |part| (part, part * classes + class))
        };
        let lowest = |stage: Stage, values: &[f64]| {
            cells(stage).min_by(|a, b| self.mean(values, a.1).total_cmp(&self.mean(values, b.1)))
        };
        let highest = |stage: Stage, values: &[f64]| {
            cells(stage).max_by(|a, b| self.mean(values, a.1).total_cmp(&self.mean(values, b.1)))
        };
        let step = |found: Option<(usize, usize)>, name: &'static str, values: &[f64]| {
            Some(match found {
                Some((part, cell)) => QualityCause {
                    part: Some(part),
                    metric: name,
                    value: self.mean(values, cell),
                },
                None => QualityCause {
                    part: None,
                    metric: name,
                    value: 0.0,
                },
            })
        };
        if metric == Metric::DetectionTime {
            let part = cells(Stage::Scorer)
                .find(|(part, _)| !self.monitor[*part] || self.trainer[*part].is_none())
                .or_else(|| cells(Stage::Scorer).next())
                .map(|(part, _)| part);
            return Some(QualityCause {
                part,
                metric: "detectionTime",
                value: self.class_value(class, Metric::DetectionTime, true, now),
            });
        }
        if labels.positive_rate <= 0.0 {
            if metric == Metric::Recall {
                return step(
                    lowest(Stage::Vector, &self.seen_factor),
                    "recall",
                    &self.seen_factor,
                );
            }
            let worst = [
                Stage::Scorer,
                Stage::Vector,
                Stage::SemanticCache,
                Stage::Llm,
            ]
            .into_iter()
            .filter_map(|stage| lowest(stage, &self.seen_factor).map(|found| (stage, found)))
            .min_by(|a, b| {
                self.mean(&self.seen_factor, a.1.1)
                    .total_cmp(&self.mean(&self.seen_factor, b.1.1))
            });
            return match worst {
                Some((Stage::Vector, found)) => step(Some(found), "recall", &self.seen_factor),
                Some((_, found)) => step(Some(found), "quality", &self.seen_factor),
                None => step(None, "quality", &self.seen_factor),
            };
        }
        let totals = &self.total[class];
        let costs = labels.costs.clone().unwrap_or_default();
        let missed = (totals.positives - totals.true_flags).max(0.0);
        let misses_lead = match metric {
            Metric::Recall => true,
            Metric::Precision | Metric::FalsePositiveRate => false,
            Metric::BudgetLoss => {
                missed * costs.miss_usd
                    >= (totals.true_flags + totals.false_flags) * costs.flag_usd
                        + totals.false_flags * costs.false_flag_usd
            }
            _ => missed >= totals.false_flags,
        };
        if misses_lead {
            step(
                lowest(Stage::Scorer, &self.seen_tpr),
                "recall",
                &self.seen_tpr,
            )
        } else {
            step(
                highest(Stage::Scorer, &self.seen_fpr),
                "falsePositiveRate",
                &self.seen_fpr,
            )
        }
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::{ModelState, Quality, Totals};
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::{State, Value};

    fn totals(value: &Totals) -> [f64; 9] {
        [
            value.requests,
            value.positives,
            value.true_flags,
            value.negatives,
            value.false_flags,
            value.found,
            value.good,
            value.answered_good,
            value.loss_usd,
        ]
    }
    fn set_totals(value: &mut Totals, fields: [f64; 9]) {
        *value = Totals {
            requests: fields[0],
            positives: fields[1],
            true_flags: fields[2],
            negatives: fields[3],
            false_flags: fields[4],
            found: fields[5],
            good: fields[6],
            answered_good: fields[7],
            loss_usd: fields[8],
        };
    }
    fn write_model(model: &ModelState, out: &mut Writer<'_>) -> Result<()> {
        Value::write(model.cutoff, out)?;
        Value::write(model.pending, out)?;
        out.f64(model.next_schedule)
    }
    fn read_model(input: &mut Reader<'_>) -> Result<ModelState> {
        Ok(ModelState {
            cutoff: Value::read(input)?,
            pending: Value::read(input)?,
            next_schedule: input.f64()?,
        })
    }
    fn finite(value: f64) -> Result<f64> {
        if value.is_finite() {
            Ok(value)
        } else {
            Err(CodecError::InvalidValue)
        }
    }

    /// A level with no labels writes no bytes, so existing replay bytes stay
    /// the same. The layout comes from the compiled board, never the bytes.
    impl State for Quality {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for model in &self.models {
                write_model(model, out)?;
            }
            if self.delayed {
                for value in self.wait_days.iter().chain(&self.pending_wait_days) {
                    out.f64(*value)?;
                }
            }
            for shifts in &self.detected {
                for value in shifts {
                    out.f64(*value)?;
                }
            }
            for value in self.total.iter().chain(&self.tick) {
                for field in totals(value) {
                    out.f64(field)?;
                }
            }
            for values in [
                &self.seen,
                &self.seen_tpr,
                &self.seen_fpr,
                &self.seen_factor,
            ] {
                for value in values {
                    out.f64(*value)?;
                }
            }
            Ok(())
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for _ in &self.models {
                let model = read_model(input)?;
                finite(model.next_schedule)?;
            }
            if self.delayed {
                for _ in 0..self.wait_days.len() * 2 {
                    finite(input.f64()?)?;
                }
            }
            for shifts in &self.detected {
                for _ in shifts {
                    finite(input.f64()?)?;
                }
            }
            for _ in 0..(self.total.len() + self.tick.len()) * 9 {
                finite(input.f64()?)?;
            }
            for _ in 0..self.seen.len() * 4 {
                finite(input.f64()?)?;
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for model in &mut self.models {
                *model = read_model(input)?;
            }
            if self.delayed {
                for value in self
                    .wait_days
                    .iter_mut()
                    .chain(self.pending_wait_days.iter_mut())
                {
                    *value = input.f64()?;
                }
            }
            for shifts in &mut self.detected {
                for value in shifts {
                    *value = input.f64()?;
                }
            }
            for value in self.total.iter_mut().chain(&mut self.tick) {
                let mut fields = [0.0; 9];
                for field in &mut fields {
                    *field = input.f64()?;
                }
                set_totals(value, fields);
            }
            for values in [
                &mut self.seen,
                &mut self.seen_tpr,
                &mut self.seen_fpr,
                &mut self.seen_factor,
            ] {
                for value in values.iter_mut() {
                    *value = input.f64()?;
                }
            }
            Ok(())
        }
    }
}
