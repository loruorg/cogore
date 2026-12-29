//! Alert rules and synthetic probes (`TrafficClass.monitoring`).
//!
//! An available obs.alerts part runs the rules of each monitored class. An
//! available obs.synthetic part probes each monitored class with a probe
//! block on each of its links, every `syntheticIntervalS`. Each start of
//! firing is one page. A page in a real incident range is true; any other
//! page is false. A level with no monitoring makes no state and no draw.
use cogore_content::{AlertMetric, BoardSnapshot, LevelSpec, Metric, MonitoringSpec};

use crate::{SimError, rng::Stream};

#[derive(Clone, Debug)]
struct RuleState {
    long_ticks: usize,
    short_ticks: usize,
    pending: u32,
    for_ticks: u32,
    firing: bool,
    pages: f64,
    false_pages: f64,
}

#[derive(Clone, Debug)]
struct ClassState {
    class: usize,
    spec: MonitoringSpec,
    rules: Vec<RuleState>,
    /// Time of the first page in each incident. Negative: no page yet.
    detected: Vec<f64>,
    requests: Vec<f64>,
    errors: Vec<f64>,
    p99: Vec<f64>,
    head: usize,
    filled: usize,
    /// Pages of probes that a checkpoint board removed.
    removed_pages: f64,
    removed_false_pages: f64,
}

#[derive(Clone, Debug)]
struct ProbeState {
    prober: usize,
    edge: usize,
    target: usize,
    class: usize,
    failures: u32,
    needed: u32,
    timeout_ms: f64,
    firing: bool,
    next_at: f64,
    pages: f64,
    false_pages: f64,
}

/// Facts of one tick for one class.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ClassTick {
    pub requests: f64,
    pub errors: f64,
    pub p99_ms: f64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Monitoring {
    enabled: bool,
    classes: Vec<ClassState>,
    probes: Vec<ProbeState>,
    /// One stream for each prober part, in probe order of first use.
    streams: Vec<(usize, Stream)>,
    /// Seconds that a probe alert on the link target has fired, by link.
    probe_down_for: Vec<f64>,
    target_firing: Vec<bool>,
    link_targets: Vec<usize>,
    alerts_parts: Vec<usize>,
    part_ids: Vec<String>,
}

/// The window value of a class: the error rate over the window, or the mean
/// tick p99. The newest tick is the slot before `head`.
fn window(class: &ClassState, length: usize, metric: AlertMetric) -> f64 {
    let size = class.requests.len();
    let count = length.min(class.filled);
    let (mut requests, mut errors, mut p99) = (0.0, 0.0, 0.0);
    for back in 1..=count {
        let slot = (class.head + size - back) % size;
        requests += class.requests[slot];
        errors += class.errors[slot];
        p99 += class.p99[slot];
    }
    match metric {
        AlertMetric::ErrorRate => {
            if requests > 0.0 {
                errors / requests
            } else {
                0.0
            }
        }
        AlertMetric::P99 => p99 / count.max(1) as f64,
    }
}

/// Mark the first page of each incident that covers `time`. True: a real page.
fn page(class: &mut ClassState, time: f64) -> bool {
    let mut real = false;
    for (incident, detected) in class.spec.incidents.iter().zip(&mut class.detected) {
        if time + 1e-9 >= incident.at && time <= incident.at + incident.duration + 1e-9 {
            real = true;
            if *detected < 0.0 {
                *detected = time;
            }
        }
    }
    real
}

pub(crate) fn is_monitoring(metric: Metric) -> bool {
    matches!(metric, Metric::Pages | Metric::FalsePages)
}

fn check(spec: &MonitoringSpec, class: &str) -> Result<(), SimError> {
    let invalid = |message: &str| {
        Err(SimError::Invalid(format!(
            "Monitoring of class {class}: {message}"
        )))
    };
    if !(0.5..=0.99999).contains(&spec.slo) || spec.rules.len() > 16 || spec.incidents.len() > 64 {
        return invalid("slo, rules or incidents are out of range.");
    }
    for rule in &spec.rules {
        let window_ok = |value: f64| (0.0..=31_536_000.0).contains(&value);
        if rule.id.is_empty()
            || !window_ok(rule.window_s)
            || !window_ok(rule.for_s)
            || rule.short_window_s.is_some_and(|value| !window_ok(value))
            || rule.burn_rate.is_some() == rule.threshold.is_some()
            || rule
                .burn_rate
                .is_some_and(|value| !value.is_finite() || value <= 0.0)
            || rule
                .threshold
                .is_some_and(|value| !value.is_finite() || value < 0.0)
            || (rule.burn_rate.is_some() && rule.metric != AlertMetric::ErrorRate)
        {
            return invalid(
                "a rule needs an ID, finite windows, and exactly one of threshold or burnRate (burnRate only for errorRate).",
            );
        }
    }
    for incident in &spec.incidents {
        if !incident.at.is_finite()
            || incident.at < 0.0
            || !incident.duration.is_finite()
            || incident.duration < 0.0
        {
            return invalid("an incident needs a finite start and duration.");
        }
    }
    if let Some(probe) = &spec.probe
        && (!(1..=100).contains(&probe.failures)
            || !probe.timeout_ms.is_finite()
            || probe.timeout_ms < 1.0)
    {
        return invalid("a probe needs 1 to 100 failures and a timeout of 1 ms or more.");
    }
    Ok(())
}

impl Monitoring {
    pub fn new(
        level: &LevelSpec,
        board: &BoardSnapshot,
        outgoing: &[Vec<usize>],
        seed: u64,
    ) -> Result<Self, SimError> {
        let dt = level.time.tick_seconds;
        let mut classes = vec![];
        for (index, class) in level.traffic.classes.iter().enumerate() {
            let Some(spec) = &class.monitoring else {
                continue;
            };
            check(spec, &class.id)?;
            let ticks = |seconds: f64| libm::ceil(seconds / dt - 1e-9).max(1.0) as usize;
            let rules: Vec<RuleState> = spec
                .rules
                .iter()
                .map(|rule| RuleState {
                    long_ticks: ticks(rule.window_s).min(level.time.ticks as usize),
                    short_ticks: ticks(rule.short_window_s.unwrap_or(rule.window_s))
                        .min(level.time.ticks as usize),
                    pending: 0,
                    for_ticks: libm::ceil(rule.for_s / dt - 1e-9).max(0.0) as u32,
                    firing: false,
                    pages: 0.0,
                    false_pages: 0.0,
                })
                .collect();
            let size = rules
                .iter()
                .map(|rule| rule.long_ticks.max(rule.short_ticks))
                .max()
                .unwrap_or(1);
            classes.push(ClassState {
                class: index,
                spec: spec.clone(),
                rules,
                detected: vec![-1.0; spec.incidents.len()],
                requests: vec![0.0; size],
                errors: vec![0.0; size],
                p99: vec![0.0; size],
                head: 0,
                filled: 0,
                removed_pages: 0.0,
                removed_false_pages: 0.0,
            });
        }
        if classes.is_empty() {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let mut probes = vec![];
        let mut streams = vec![];
        for (index, part) in board.parts.iter().enumerate() {
            if part.part_type != "obs.synthetic" {
                continue;
            }
            for edge in &outgoing[index] {
                let target = board
                    .parts
                    .iter()
                    .position(|item| item.id == board.connections[*edge].to.node)
                    .expect("checked link target");
                for state in &classes {
                    if let Some(probe) = &state.spec.probe {
                        probes.push(ProbeState {
                            prober: index,
                            edge: *edge,
                            target,
                            class: state.class,
                            failures: 0,
                            needed: probe.failures,
                            timeout_ms: probe.timeout_ms,
                            firing: false,
                            next_at: 0.0,
                            pages: 0.0,
                            false_pages: 0.0,
                        });
                    }
                }
            }
            if probes.iter().any(|probe| probe.prober == index) {
                streams.push((index, Stream::new(seed, &part.id, "probe")));
            }
        }
        let link_targets = board
            .connections
            .iter()
            .map(|link| {
                board
                    .parts
                    .iter()
                    .position(|part| part.id == link.to.node)
                    .expect("checked link target")
            })
            .collect();
        Ok(Self {
            enabled: true,
            classes,
            probes,
            streams,
            probe_down_for: vec![0.0; board.connections.len()],
            target_firing: vec![false; board.parts.len()],
            link_targets,
            alerts_parts: board
                .parts
                .iter()
                .enumerate()
                .filter(|(_, part)| part.part_type == "obs.alerts")
                .map(|(index, _)| index)
                .collect(),
            part_ids: board.parts.iter().map(|part| part.id.clone()).collect(),
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    pub fn has_incidents(&self, class: Option<usize>) -> bool {
        self.classes.iter().any(|state| {
            class.is_none_or(|class| class == state.class) && !state.spec.incidents.is_empty()
        })
    }

    pub fn alerts_parts(&self) -> &[usize] {
        &self.alerts_parts
    }

    /// The first part that runs probes.
    pub fn prober(&self) -> Option<usize> {
        self.probes.first().map(|probe| probe.prober)
    }

    /// Record one tick and run the rules. `part_state(index)` gives the
    /// availability and the burnRateAlert prop of an obs.alerts part.
    pub fn advance_rules(
        &mut self,
        now: f64,
        dt: f64,
        tick_of: impl Fn(usize) -> ClassTick,
        part_state: impl Fn(usize) -> (bool, bool),
    ) {
        if !self.enabled() {
            return;
        }
        let end = now + dt;
        for class in &mut self.classes {
            let tick = tick_of(class.class);
            let size = class.requests.len();
            class.requests[class.head] = tick.requests;
            class.errors[class.head] = tick.errors;
            class.p99[class.head] = tick.p99_ms;
            class.head = (class.head + 1) % size;
            class.filled = (class.filled + 1).min(size);
            for index in 0..class.spec.rules.len() {
                let rule = &class.spec.rules[index];
                let active = self.alerts_parts.iter().any(|part| {
                    let (available, burn_rate_alert) = part_state(*part);
                    available
                        && rule
                            .part
                            .as_ref()
                            .is_none_or(|id| &self.part_ids[*part] == id)
                        && rule
                            .burn_rate_alert
                            .is_none_or(|wanted| wanted == burn_rate_alert)
                });
                let state = &class.rules[index];
                let condition = active
                    && match rule.burn_rate {
                        Some(burn) => {
                            let limit = burn * (1.0 - class.spec.slo);
                            window(class, state.long_ticks, AlertMetric::ErrorRate) > limit
                                && window(class, state.short_ticks, AlertMetric::ErrorRate) > limit
                        }
                        None => {
                            window(class, state.long_ticks, rule.metric)
                                > rule.threshold.unwrap_or(0.0)
                        }
                    };
                let state = &mut class.rules[index];
                if !condition {
                    state.pending = 0;
                    state.firing = false;
                    continue;
                }
                state.pending += 1;
                if state.firing || state.pending <= state.for_ticks {
                    continue;
                }
                state.firing = true;
                state.pages += 1.0;
                if !page(class, end) {
                    class.rules[index].false_pages += 1.0;
                }
            }
        }
    }

    /// Run due probes. `outcome(edge, class)` gives the success chance and the
    /// latency of one probe; `available(part)` is the prober state.
    pub fn advance_probes(
        &mut self,
        now: f64,
        dt: f64,
        mut outcome: impl FnMut(usize, usize) -> (f64, f64),
        available: impl Fn(usize) -> bool,
        interval: impl Fn(usize) -> f64,
    ) {
        if !self.enabled() || self.probes.is_empty() {
            return;
        }
        let end = now + dt;
        for index in 0..self.probes.len() {
            let probe = &self.probes[index];
            if probe.next_at > now + 1e-9 {
                continue;
            }
            let step = interval(probe.prober).max(1.0);
            let mut next = probe.next_at;
            while next <= now + 1e-9 {
                next += step;
            }
            self.probes[index].next_at = next;
            if !available(self.probes[index].prober) {
                continue;
            }
            let (chance, latency) = outcome(self.probes[index].edge, self.probes[index].class);
            let prober = self.probes[index].prober;
            let draw = self
                .streams
                .iter_mut()
                .find(|(part, _)| *part == prober)
                .expect("probe stream")
                .1
                .uniform();
            let probe = &mut self.probes[index];
            if draw < chance && latency <= probe.timeout_ms {
                probe.failures = 0;
                probe.firing = false;
                continue;
            }
            probe.failures += 1;
            if probe.firing || probe.failures < probe.needed {
                continue;
            }
            probe.firing = true;
            let class = probe.class;
            let state = self
                .classes
                .iter()
                .position(|state| state.class == class)
                .expect("probed class");
            let real = page(&mut self.classes[state], end);
            let probe = &mut self.probes[index];
            probe.pages += 1.0;
            if !real {
                probe.false_pages += 1.0;
            }
        }
        for (part, firing) in self.target_firing.iter_mut().enumerate() {
            *firing = self
                .probes
                .iter()
                .any(|probe| probe.firing && probe.target == part);
        }
        for (edge, down) in self.probe_down_for.iter_mut().enumerate() {
            *down = if self.target_firing[self.link_targets[edge]] {
                *down + dt
            } else {
                0.0
            };
        }
    }

    /// Seconds that a probe alert on the target of this link has fired.
    pub fn probe_down_for(&self, edge: usize) -> f64 {
        if self.enabled() {
            self.probe_down_for.get(edge).copied().unwrap_or(0.0)
        } else {
            0.0
        }
    }

    /// Pages and false pages of one class, or of all classes.
    pub fn pages(&self, class: Option<usize>, false_only: bool) -> f64 {
        let wanted = |index: usize| class.is_none_or(|class| class == index);
        let rules: f64 = self
            .classes
            .iter()
            .filter(|state| wanted(state.class))
            .map(|state| {
                state
                    .rules
                    .iter()
                    .map(|rule| {
                        if false_only {
                            rule.false_pages
                        } else {
                            rule.pages
                        }
                    })
                    .sum::<f64>()
                    + if false_only {
                        state.removed_false_pages
                    } else {
                        state.removed_pages
                    }
            })
            .sum();
        let probes: f64 = self
            .probes
            .iter()
            .filter(|probe| wanted(probe.class))
            .map(|probe| {
                if false_only {
                    probe.false_pages
                } else {
                    probe.pages
                }
            })
            .sum();
        rules + probes
    }

    /// The longest time from an incident start to its first page. An incident
    /// with no page counts until `now`. An incident after `now` counts 0.
    pub fn detection_time(&self, class: Option<usize>, now: f64) -> f64 {
        self.classes
            .iter()
            .filter(|state| class.is_none_or(|class| class == state.class))
            .flat_map(|state| state.spec.incidents.iter().zip(&state.detected))
            .map(|(incident, detected)| {
                if *detected >= 0.0 {
                    detected - incident.at
                } else {
                    (now - incident.at).max(0.0)
                }
            })
            .fold(0.0, f64::max)
    }

    /// The rule or probe with the most pages, as a part index and a text ID.
    pub fn noisiest(&self, class: Option<usize>, false_only: bool) -> Option<(usize, String)> {
        let wanted = |index: usize| class.is_none_or(|class| class == index);
        let mut best: Option<(f64, usize, String)> = None;
        for state in self.classes.iter().filter(|state| wanted(state.class)) {
            for (rule, spec) in state.rules.iter().zip(&state.spec.rules) {
                let value = if false_only {
                    rule.false_pages
                } else {
                    rule.pages
                };
                let part = spec
                    .part
                    .as_ref()
                    .and_then(|id| self.part_ids.iter().position(|own| own == id))
                    .or_else(|| self.alerts_parts.first().copied());
                if let Some(part) = part
                    && value > 0.0
                    && best.as_ref().is_none_or(|(old, _, _)| value > *old)
                {
                    best = Some((value, part, spec.id.clone()));
                }
            }
        }
        for probe in self.probes.iter().filter(|probe| wanted(probe.class)) {
            let value = if false_only {
                probe.false_pages
            } else {
                probe.pages
            };
            if value > 0.0 && best.as_ref().is_none_or(|(old, _, _)| value > *old) {
                best = Some((value, probe.prober, "probe".into()));
            }
        }
        best.map(|(_, part, id)| (part, id))
    }

    /// Keep counts, windows and probe states across a checkpoint board.
    pub fn carry_from(&mut self, old: &Self) {
        if !self.enabled() || !old.enabled() {
            return;
        }
        for (state, previous) in self.classes.iter_mut().zip(&old.classes) {
            state.rules.clone_from(&previous.rules);
            state.detected.clone_from(&previous.detected);
            state.requests.clone_from(&previous.requests);
            state.errors.clone_from(&previous.errors);
            state.p99.clone_from(&previous.p99);
            state.head = previous.head;
            state.filled = previous.filled;
            state.removed_pages = previous.removed_pages;
            state.removed_false_pages = previous.removed_false_pages;
        }
        for probe in &mut self.probes {
            let same = |other: &ProbeState| {
                old.part_ids[other.prober] == self.part_ids[probe.prober]
                    && old.part_ids[other.target] == self.part_ids[probe.target]
                    && other.class == probe.class
            };
            if let Some(previous) = old.probes.iter().find(|other| same(other)) {
                probe.failures = previous.failures;
                probe.firing = previous.firing;
                probe.next_at = previous.next_at;
                probe.pages = previous.pages;
                probe.false_pages = previous.false_pages;
            }
        }
        // A removed probe keeps its pages in the run total.
        for previous in &old.probes {
            let kept = self.probes.iter().any(|probe| {
                old.part_ids[previous.prober] == self.part_ids[probe.prober]
                    && old.part_ids[previous.target] == self.part_ids[probe.target]
                    && previous.class == probe.class
            });
            if !kept
                && let Some(state) = self
                    .classes
                    .iter_mut()
                    .find(|state| state.class == previous.class)
            {
                state.removed_pages += previous.pages;
                state.removed_false_pages += previous.false_pages;
            }
        }
        for (index, stream) in &mut self.streams {
            if let Some((_, previous)) = old
                .streams
                .iter()
                .find(|(part, _)| old.part_ids[*part] == self.part_ids[*index])
            {
                stream.clone_from(previous);
            }
        }
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Monitoring;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    fn finite(value: f64) -> Result<f64> {
        if value.is_finite() {
            Ok(value)
        } else {
            Err(CodecError::InvalidValue)
        }
    }

    /// A level with no monitoring writes no bytes. The layout comes from the
    /// compiled level and board, never from the bytes.
    impl State for Monitoring {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for class in &self.classes {
                for rule in &class.rules {
                    out.u32(rule.pending)?;
                    out.boolean(rule.firing)?;
                    out.f64(rule.pages)?;
                    out.f64(rule.false_pages)?;
                }
                for value in class
                    .detected
                    .iter()
                    .chain(&class.requests)
                    .chain(&class.errors)
                    .chain(&class.p99)
                {
                    out.f64(*value)?;
                }
                out.u32(class.head as u32)?;
                out.u32(class.filled as u32)?;
                out.f64(class.removed_pages)?;
                out.f64(class.removed_false_pages)?;
            }
            for probe in &self.probes {
                out.u32(probe.failures)?;
                out.boolean(probe.firing)?;
                out.f64(probe.next_at)?;
                out.f64(probe.pages)?;
                out.f64(probe.false_pages)?;
            }
            for (_, stream) in &self.streams {
                State::save(stream, out)?;
            }
            for value in &self.probe_down_for {
                out.f64(*value)?;
            }
            for value in &self.target_firing {
                out.boolean(*value)?;
            }
            Ok(())
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for class in &self.classes {
                for _ in &class.rules {
                    input.u32()?;
                    input.boolean()?;
                    finite(input.f64()?)?;
                    finite(input.f64()?)?;
                }
                for _ in 0..class.detected.len() + class.requests.len() * 3 {
                    finite(input.f64()?)?;
                }
                let size = class.requests.len() as u32;
                if input.u32()? >= size || input.u32()? > size {
                    return Err(CodecError::InvalidValue);
                }
                finite(input.f64()?)?;
                finite(input.f64()?)?;
            }
            for _ in &self.probes {
                input.u32()?;
                input.boolean()?;
                for _ in 0..3 {
                    finite(input.f64()?)?;
                }
            }
            for (_, stream) in &self.streams {
                stream.validate(input)?;
            }
            for _ in &self.probe_down_for {
                finite(input.f64()?)?;
            }
            for _ in &self.target_firing {
                input.boolean()?;
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for class in &mut self.classes {
                for rule in &mut class.rules {
                    rule.pending = input.u32()?;
                    rule.firing = input.boolean()?;
                    rule.pages = input.f64()?;
                    rule.false_pages = input.f64()?;
                }
                for value in class
                    .detected
                    .iter_mut()
                    .chain(&mut class.requests)
                    .chain(&mut class.errors)
                    .chain(&mut class.p99)
                {
                    *value = input.f64()?;
                }
                class.head = input.u32()? as usize;
                class.filled = input.u32()? as usize;
                class.removed_pages = input.f64()?;
                class.removed_false_pages = input.f64()?;
            }
            for probe in &mut self.probes {
                probe.failures = input.u32()?;
                probe.firing = input.boolean()?;
                probe.next_at = input.f64()?;
                probe.pages = input.f64()?;
                probe.false_pages = input.f64()?;
            }
            for (_, stream) in &mut self.streams {
                stream.apply(input)?;
            }
            for value in &mut self.probe_down_for {
                *value = input.f64()?;
            }
            for value in &mut self.target_firing {
                *value = input.boolean()?;
            }
            Ok(())
        }
    }
}
