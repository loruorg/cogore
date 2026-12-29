//! LLM serving and voice turns (`TrafficClass.llm`, `TrafficClass.voice`,
//! and the billed items "llm.tokens" and "gpu.servers").
//!
//! A level with none of these makes no state here and changes no result.
//! The sample walk reports its parts and links; this module turns them into
//! first-token and first-audio times. It makes no random draw.
//!
//! Laws:
//! - An LLM part is an `llm.api` part (tokens from a provider) or a GPU model
//!   server (`llm.server`, `ml.model.gpu`). An `llm.gateway` part routes.
//!   Other parts with the LLM API behavior (`ext.*`) are not LLM parts here.
//! - First token: a request streams when its LLM part streams (`stream` prop
//!   of `llm.api`; a GPU server always streams) and the first link from the
//!   client uses a streaming protocol (sse, websocket, grpc, webrtc). Then the
//!   first token arrives after the path to the LLM part, its queue wait and
//!   its time to first token. Else the first token comes with the full answer.
//! - A service part on the path of an `llm` class holds a worker while its
//!   downstream call runs, so its worker pool must cover rate x answer time.
//! - Voice: a stage streams when the link that it sends on uses a streaming
//!   protocol (the last stage: the first link from the client). A streaming
//!   stage adds only `chunkShare` of its own time (an LLM stage: its time to
//!   first token) to the time to first audio.
//! - Barge-in: interrupted turns stop only when the first link from the
//!   client is two-way (websocket, webrtc). Then the LLM stage and the stages
//!   after it skip the rest of the answer. Else the agent keeps talking.
use cogore_content::{
    BargeIn, BehaviourKind, BoardSnapshot, LevelSpec, Metric, Protocol, TrafficClass,
};

use crate::{
    SimError,
    board_check::{flag, number, text},
    hist::Histogram,
    report::CostLine,
    resources::Resources,
};

/// Own time of an `llm.gateway` that routes the calls of an LLM class.
pub(crate) const ROUTER_MS: f64 = 2.0;
/// Share of the ttftMs prop that is prompt prefill work, which a prompt cache skips.
const PREFILL_SHARE: f64 = 0.75;
/// Price of a cached input token as a share of the input price.
const CACHED_PRICE: f64 = 0.1;
const MONTH_SECONDS: f64 = 30.0 * 24.0 * 3600.0;

pub(crate) fn is_serving(metric: Metric) -> bool {
    matches!(
        metric,
        Metric::Ttft | Metric::TimeToFirstAudio | Metric::TalkOver
    )
}

/// Share of input tokens that a prompt cache serves for this class.
pub(crate) fn cached_share(props: &cogore_content::Properties, class: &TrafficClass) -> f64 {
    class.llm.as_ref().map_or(0.0, |llm| {
        number(props, "promptCacheRatio", 0.0)
            .clamp(0.0, 1.0)
            .min(llm.prefix_share)
    })
}

/// Time to first token of an `llm.api` part. A class with no `llm` block
/// keeps the plain prop value.
pub(crate) fn api_ttft_ms(
    props: &cogore_content::Properties,
    class: &TrafficClass,
    fallback: f64,
) -> f64 {
    let ttft = number(props, "ttftMs", fallback);
    if class.llm.is_some() {
        ttft * (1.0 - PREFILL_SHARE * cached_share(props, class))
    } else {
        ttft
    }
}

/// Protocols that carry a stream of chunks on one request.
pub(crate) fn streams(protocol: Protocol) -> bool {
    matches!(
        protocol,
        Protocol::Sse | Protocol::Websocket | Protocol::Grpc | Protocol::Webrtc
    )
}

fn two_way(protocol: Protocol) -> bool {
    matches!(protocol, Protocol::Websocket | Protocol::Webrtc)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    None,
    Api,
    Router,
    Gpu,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum First {
    Unset,
    At(f64),
    Full,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Serving {
    enabled: bool,
    classes: usize,
    /// Class has an `llm` block (first token, held workers).
    llm: Vec<bool>,
    /// Class has a `voice` block: chunk share and barge-in.
    voice: Vec<Option<(f64, Option<BargeIn>)>>,
    /// The first link from the class source streams / is two-way.
    client_stream: Vec<bool>,
    cancel: Vec<bool>,
    role: Vec<Role>,
    /// The LLM part sends tokens as they come.
    token_stream: Vec<bool>,
    /// Per part and class: share of the own time before the first token.
    first_share: Vec<f64>,
    /// Per part and class: work factor after barge-in cancel.
    work: Vec<f64>,
    /// Router part: its fallback targets in order (part indexes).
    fallbacks: Vec<Vec<usize>>,
    billing: bool,
    part_ids: Vec<String>,
    /// Per part: uncached input, cached input and output tokens over the run.
    tokens: Vec<[f64; 3]>,
    ttft: Vec<Histogram>,
    tick_ttft: Vec<Histogram>,
    audio: Vec<Histogram>,
    tick_audio: Vec<Histogram>,
    interrupted: Vec<f64>,
    talked: Vec<f64>,
    /// Per part and class: weighted own time that a stream did not hide.
    slow_seen: Vec<f64>,
    /// Per class: requests whose LLM part did not stream to the client.
    unstreamed: Vec<f64>,
    // Scratch of one sample.
    first: Option<First>,
    saved: f64,
    pending: Option<(usize, f64)>,
    trace: Vec<(usize, f64)>,
}

impl Serving {
    pub fn new(
        level: &LevelSpec,
        board: &BoardSnapshot,
        data: &Resources,
    ) -> Result<Self, SimError> {
        let traffic = &level.traffic.classes;
        let billing = level
            .limits
            .billed_items
            .iter()
            .any(|item| item == "llm.tokens");
        for class in traffic {
            check_class(class)?;
        }
        if !billing
            && traffic
                .iter()
                .all(|class| class.llm.is_none() && class.voice.is_none())
        {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let classes = traffic.len();
        let parts = board.parts.len();
        let role: Vec<Role> = board
            .parts
            .iter()
            .map(|part| match data.catalog.parts[&part.part_type].behaviour {
                BehaviourKind::LlmApi if part.part_type == "llm.gateway" => Role::Router,
                BehaviourKind::LlmApi if part.part_type == "llm.api" => Role::Api,
                BehaviourKind::GpuInfer => Role::Gpu,
                _ => Role::None,
            })
            .collect();
        let token_stream: Vec<bool> = board
            .parts
            .iter()
            .zip(&role)
            .map(|(part, role)| match role {
                Role::Api => flag(&part.props, "stream", false),
                Role::Gpu => true,
                _ => false,
            })
            .collect();
        let first_link = |class: &TrafficClass| {
            board
                .connections
                .iter()
                .filter(|link| link.from.node == class.from)
                .min_by(|a, b| a.id.cmp(&b.id))
                .map(|link| link.protocol)
        };
        let client_stream = traffic
            .iter()
            .map(|class| first_link(class).is_some_and(streams))
            .collect();
        let cancel: Vec<bool> = traffic
            .iter()
            .map(|class| first_link(class).is_some_and(two_way))
            .collect();
        let mut first_share = vec![1.0; parts * classes];
        for (index, part) in board.parts.iter().enumerate() {
            for (class, traffic) in traffic.iter().enumerate() {
                first_share[index * classes + class] = match role[index] {
                    Role::Api => {
                        let ttft = api_ttft_ms(&part.props, traffic, 150.0);
                        let total = ttft
                            + traffic.output_tokens as f64
                                / number(&part.props, "tokensPerSecond", 100.0).max(0.001)
                                * 1000.0;
                        ttft / total.max(1e-9)
                    }
                    Role::Gpu => gpu_first_share(&part.props, traffic),
                    _ => 1.0,
                };
            }
        }
        // Parts at or after an LLM part do the answer work that a cancel skips.
        let mut after = vec![false; parts];
        for (index, part_role) in role.iter().enumerate() {
            if matches!(part_role, Role::Api | Role::Gpu) {
                after[index] = true;
            }
        }
        for _ in 0..=parts {
            let mut changed = false;
            for link in &board.connections {
                let from = board
                    .parts
                    .iter()
                    .position(|part| part.id == link.from.node);
                let to = board.parts.iter().position(|part| part.id == link.to.node);
                if let (Some(from), Some(to)) = (from, to)
                    && after[from]
                    && !after[to]
                    && data.catalog.parts[&board.parts[to].part_type].behaviour
                        != BehaviourKind::Client
                {
                    after[to] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let mut work = vec![1.0; parts * classes];
        for (class, traffic) in traffic.iter().enumerate() {
            let Some(barge) = traffic
                .voice
                .as_ref()
                .and_then(|voice| voice.barge_in.as_ref())
            else {
                continue;
            };
            if !cancel[class] {
                continue;
            }
            for (index, after) in after.iter().enumerate() {
                if *after {
                    work[index * classes + class] = 1.0 - barge.share * (1.0 - barge.at);
                }
            }
        }
        let fallbacks = board
            .parts
            .iter()
            .zip(&role)
            .map(|(part, role)| {
                if *role != Role::Router {
                    return vec![];
                }
                let Some(cogore_content::PropertyValue::TextList(list)) =
                    part.props.get("fallbacks")
                else {
                    return vec![];
                };
                list.iter()
                    .filter_map(|id| {
                        let target = board.parts.iter().position(|part| &part.id == id)?;
                        board
                            .connections
                            .iter()
                            .any(|link| link.from.node == part.id && link.to.node == *id)
                            .then_some(target)
                    })
                    .collect()
            })
            .collect();
        Ok(Self {
            enabled: true,
            classes,
            llm: traffic.iter().map(|class| class.llm.is_some()).collect(),
            voice: traffic
                .iter()
                .map(|class| {
                    class
                        .voice
                        .as_ref()
                        .map(|voice| (voice.chunk_share, voice.barge_in.clone()))
                })
                .collect(),
            client_stream,
            cancel,
            role,
            token_stream,
            first_share,
            work,
            fallbacks,
            billing,
            part_ids: board.parts.iter().map(|part| part.id.clone()).collect(),
            tokens: vec![[0.0; 3]; parts],
            ttft: vec![Histogram::default(); classes],
            tick_ttft: vec![Histogram::default(); classes],
            audio: vec![Histogram::default(); classes],
            tick_audio: vec![Histogram::default(); classes],
            interrupted: vec![0.0; classes],
            talked: vec![0.0; classes],
            slow_seen: vec![0.0; parts * classes],
            unstreamed: vec![0.0; classes],
            first: None,
            saved: 0.0,
            pending: None,
            trace: Vec::with_capacity(parts + 1),
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    /// The class measures first token time.
    pub fn measured(&self, class: usize) -> bool {
        self.enabled() && (self.llm[class] || self.voice[class].is_some())
    }

    /// A service part of an LLM class holds a worker for the downstream call.
    pub fn holds(&self, class: usize) -> bool {
        self.enabled() && self.llm[class]
    }

    /// Work factor of a part for a class after barge-in cancels.
    pub fn work_factor(&self, part: usize, class: usize) -> f64 {
        if self.enabled() {
            self.work[part * self.classes + class]
        } else {
            1.0
        }
    }

    /// Fallback targets of a router part (empty for other parts).
    pub fn fallbacks(&self, part: usize) -> &[usize] {
        if self.enabled() && self.llm.iter().any(|llm| *llm) {
            &self.fallbacks[part]
        } else {
            &[]
        }
    }

    pub fn begin_sample(&mut self) {
        self.first = Some(First::Unset);
        self.saved = 0.0;
        self.pending = None;
        self.trace.clear();
    }

    /// A sample reached a part. `before` is the latency before the part,
    /// `queue` its queue wait and `service` its own service time.
    pub fn on_part(&mut self, part: usize, class: usize, before: f64, queue: f64, service: f64) {
        self.close_pending(class, None);
        let cell = part * self.classes + class;
        if matches!(self.role[part], Role::Api | Role::Gpu) && self.first == Some(First::Unset) {
            self.first = Some(if self.token_stream[part] && self.client_stream[class] {
                First::At(before + queue + service * self.first_share[cell])
            } else {
                First::Full
            });
        }
        self.pending = Some((part, service));
    }

    /// The sample leaves its current part on a link with this protocol.
    pub fn on_link(&mut self, class: usize, protocol: Protocol) {
        self.close_pending(class, Some(protocol));
    }

    fn close_pending(&mut self, class: usize, protocol: Option<Protocol>) {
        let Some((part, service)) = self.pending.take() else {
            return;
        };
        let Some((chunk, _)) = self.voice[class] else {
            return;
        };
        let cell = part * self.classes + class;
        let link_streams = match protocol {
            Some(protocol) => streams(protocol),
            None => self.client_stream[class],
        };
        let share = match self.role[part] {
            Role::Api | Role::Gpu if self.token_stream[part] => self.first_share[cell],
            Role::Api | Role::Gpu => 1.0,
            _ => chunk,
        };
        let hidden = if link_streams {
            service * (1.0 - share)
        } else {
            0.0
        };
        self.saved += hidden;
        self.trace.push((part, service - hidden));
    }

    /// Records one finished sample that represents `weight` requests.
    pub fn finish_sample(&mut self, class: usize, latency: f64, success: bool, weight: f64) {
        self.close_pending(class, None);
        if !self.measured(class) {
            return;
        }
        let first = match self.first.take() {
            Some(First::At(at)) if success => at.min(latency),
            Some(First::Full) => {
                self.unstreamed[class] += weight;
                latency
            }
            _ => latency,
        };
        self.ttft[class].record_weighted(first, weight);
        self.tick_ttft[class].record(first);
        if self.voice[class].is_some() {
            let audio = if success {
                (latency - self.saved).max(0.0)
            } else {
                latency
            };
            self.audio[class].record_weighted(audio, weight);
            self.tick_audio[class].record(audio);
            for (part, unhidden) in &self.trace {
                self.slow_seen[part * self.classes + class] += unhidden * weight;
            }
        }
    }

    /// Starts a tick: clears tick histograms and counts barge-in turns.
    pub fn begin_tick(&mut self, requests: impl Fn(usize) -> f64) {
        if !self.enabled() {
            return;
        }
        for class in 0..self.classes {
            self.tick_ttft[class].clear();
            self.tick_audio[class].clear();
            if let Some((_, Some(barge))) = &self.voice[class] {
                let turns = requests(class) * barge.share;
                self.interrupted[class] += turns;
                if !self.cancel[class] {
                    self.talked[class] += turns;
                }
            }
        }
    }

    /// Adds the tokens of requests that an `llm.api` part served this tick.
    pub fn record_tokens(
        &mut self,
        part: usize,
        served: &[f64],
        dt: f64,
        board: &BoardSnapshot,
        traffic: &[TrafficClass],
    ) {
        if !self.enabled() || !self.billing || self.role[part] != Role::Api {
            return;
        }
        for (class, rate) in served.iter().enumerate() {
            let requests = rate * dt;
            if requests <= 0.0 {
                continue;
            }
            let class = &traffic[class];
            let cached = cached_share(&board.parts[part].props, class);
            let input = class.input_tokens as f64 * requests;
            self.tokens[part][0] += input * (1.0 - cached);
            self.tokens[part][1] += input * cached;
            self.tokens[part][2] += class.output_tokens as f64 * requests;
        }
    }

    /// Token invoice lines at the monthly rate of the run so far.
    pub fn lines(&self, board: &BoardSnapshot, data: &Resources, seconds: f64) -> Vec<CostLine> {
        let mut lines = vec![];
        if !self.enabled() || !self.billing || seconds <= 0.0 {
            return lines;
        }
        let month = MONTH_SECONDS / seconds;
        for (part, tokens) in self.tokens.iter().enumerate() {
            if self.role[part] != Role::Api || tokens.iter().all(|value| *value <= 0.0) {
                continue;
            }
            let tier = match text(&board.parts[part].props, "modelTier", "small") {
                "large" => "large",
                _ => "small",
            };
            let id = &board.parts[part].id;
            let input = format!("llm.{tier}.input");
            let output = format!("llm.{tier}.output");
            lines.push(crate::billing::line(
                &data.prices,
                &input,
                id,
                (tokens[0] + tokens[1] * CACHED_PRICE) * month / 1e6,
                "1M input tokens",
            ));
            lines.push(crate::billing::line(
                &data.prices,
                &output,
                id,
                tokens[2] * month / 1e6,
                "1M output tokens",
            ));
        }
        lines
    }

    pub fn cost(&self, board: &BoardSnapshot, data: &Resources, seconds: f64) -> f64 {
        self.lines(board, data, seconds)
            .iter()
            .map(|line| line.cost_usd_month)
            .sum()
    }

    pub fn metric(&self, metric: Metric, class: Option<usize>, aggregate: bool) -> f64 {
        if !self.enabled() {
            return 0.0;
        }
        let value = |class: usize| -> Option<f64> {
            match metric {
                Metric::Ttft if self.measured(class) => Some(if aggregate {
                    self.ttft[class].percentile(0.99)
                } else {
                    self.tick_ttft[class].percentile(0.99)
                }),
                Metric::TimeToFirstAudio if self.voice[class].is_some() => Some(if aggregate {
                    self.audio[class].percentile(0.99)
                } else {
                    self.tick_audio[class].percentile(0.99)
                }),
                Metric::TalkOver => self.voice[class]
                    .as_ref()
                    .and_then(|(_, barge)| barge.as_ref())
                    .map(|_| {
                        if self.interrupted[class] > 0.0 {
                            self.talked[class] / self.interrupted[class]
                        } else {
                            0.0
                        }
                    }),
                _ => None,
            }
        };
        match class {
            Some(class) => value(class).unwrap_or(0.0),
            None => (0..self.classes).filter_map(value).fold(0.0, f64::max),
        }
    }

    /// A postmortem stage for a failed first token or first audio target.
    pub fn cause(
        &self,
        metric: Metric,
        class: Option<usize>,
    ) -> Option<(Option<usize>, &'static str, f64)> {
        if !self.enabled() {
            return None;
        }
        let classes: Vec<usize> = match class {
            Some(class) => vec![class],
            None => (0..self.classes).collect(),
        };
        match metric {
            Metric::Ttft => {
                let unstreamed: f64 = classes.iter().map(|class| self.unstreamed[*class]).sum();
                (unstreamed > 0.0).then(|| {
                    let part = self
                        .role
                        .iter()
                        .position(|role| matches!(role, Role::Api | Role::Gpu));
                    (part, "noStream", unstreamed)
                })
            }
            Metric::TimeToFirstAudio => {
                let mut best: Option<(usize, f64)> = None;
                for part in 0..self.role.len() {
                    let value: f64 = classes
                        .iter()
                        .map(|class| self.slow_seen[part * self.classes + class])
                        .sum();
                    if value > 0.0 && best.is_none_or(|(_, old)| value > old) {
                        best = Some((part, value));
                    }
                }
                best.map(|(part, _)| (Some(part), "firstAudio", 0.0))
            }
            Metric::TalkOver => classes
                .iter()
                .any(|class| self.talked[*class] > 0.0)
                .then_some((None, "noCancel", 0.0)),
            _ => None,
        }
    }

    pub fn carry_from(&mut self, old: &Self) {
        if !self.enabled() || !old.enabled() {
            return;
        }
        self.ttft.clone_from(&old.ttft);
        self.audio.clone_from(&old.audio);
        self.interrupted.clone_from(&old.interrupted);
        self.talked.clone_from(&old.talked);
        self.unstreamed.clone_from(&old.unstreamed);
        for (part, id) in self.part_ids.iter().enumerate() {
            if let Some(previous) = old.part_ids.iter().position(|old| old == id) {
                self.tokens[part] = old.tokens[previous];
                for class in 0..self.classes.min(old.classes) {
                    self.slow_seen[part * self.classes + class] =
                        old.slow_seen[previous * old.classes + class];
                }
            }
        }
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Serving;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    fn finite(value: f64) -> Result<()> {
        if value.is_finite() {
            Ok(())
        } else {
            Err(CodecError::InvalidValue)
        }
    }

    /// A level with no LLM, voice or token billing facts writes no bytes.
    impl State for Serving {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for tokens in &self.tokens {
                for value in tokens {
                    out.f64(*value)?;
                }
            }
            for histograms in [&self.ttft, &self.tick_ttft, &self.audio, &self.tick_audio] {
                histograms.save(out)?;
            }
            for values in [
                &self.interrupted,
                &self.talked,
                &self.slow_seen,
                &self.unstreamed,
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
            for _ in 0..self.tokens.len() * 3 {
                finite(input.f64()?)?;
            }
            for histograms in [&self.ttft, &self.tick_ttft, &self.audio, &self.tick_audio] {
                histograms.validate(input)?;
            }
            let count = self.interrupted.len()
                + self.talked.len()
                + self.slow_seen.len()
                + self.unstreamed.len();
            for _ in 0..count {
                finite(input.f64()?)?;
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for tokens in &mut self.tokens {
                for value in tokens.iter_mut() {
                    *value = input.f64()?;
                }
            }
            for histograms in [
                &mut self.ttft,
                &mut self.tick_ttft,
                &mut self.audio,
                &mut self.tick_audio,
            ] {
                histograms.apply(input)?;
            }
            for values in [
                &mut self.interrupted,
                &mut self.talked,
                &mut self.slow_seen,
                &mut self.unstreamed,
            ] {
                for value in values.iter_mut() {
                    *value = input.f64()?;
                }
            }
            Ok(())
        }
    }
}

/// Share of a GPU server's own time before the first token: ttftMs plus the
/// prefill share of the token work (the same law as the GPU latency).
fn gpu_first_share(props: &cogore_content::Properties, class: &TrafficClass) -> f64 {
    let (input, cached) = match &class.llm {
        Some(llm) => (
            (class.input_tokens as f64).min(number(props, "contextTokens", 8192.0)),
            number(props, "prefixCacheRatio", 0.0).min(llm.prefix_share),
        ),
        None => (
            class.input_tokens as f64,
            number(props, "prefixCacheRatio", 0.0),
        ),
    };
    let prefill = input * 0.1 * (1.0 - cached);
    let tokens = class.output_tokens.max(1) as f64 + prefill;
    let batch = number(props, "batchSize", 32.0)
        .min(number(props, "maxBatch", 64.0))
        .max(1.0);
    let batching = (1.0 + libm::log2(batch)) / 6.0;
    let size = 8.0 / number(props, "modelBillions", 8.0).max(0.1);
    let quantization = 16.0 / number(props, "quantizationBits", 16.0).max(1.0);
    let throughput = number(props, "tokensPerSecond", 2500.0)
        * batching
        * size
        * libm::sqrt(quantization)
        * if flag(props, "continuousBatching", true) {
            1.0
        } else {
            0.65
        };
    let demand = tokens / throughput.max(0.001) * 1000.0 * batch;
    let ttft = number(props, "ttftMs", 150.0);
    ((ttft + demand * prefill / tokens) / (ttft + demand).max(1e-9)).clamp(0.0, 1.0)
}

fn check_class(class: &TrafficClass) -> Result<(), SimError> {
    let unit = |value: f64| value.is_finite() && (0.0..=1.0).contains(&value);
    let mut valid = class.llm.as_ref().is_none_or(|llm| unit(llm.prefix_share));
    if let Some(voice) = &class.voice {
        valid &=
            voice.chunk_share.is_finite() && voice.chunk_share > 0.0 && voice.chunk_share <= 1.0;
        if let Some(barge) = &voice.barge_in {
            valid &= unit(barge.share) && unit(barge.at);
        }
    }
    if valid {
        Ok(())
    } else {
        Err(SimError::Invalid(format!(
            "LLM or voice facts on traffic class {} have a value out of range",
            class.id
        )))
    }
}
