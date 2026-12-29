//! Mutable model records. The outer engine root must bind the compiled board
//! and include every queue before the shared-pool prepare pass is permitted.
#[path = "display.rs"]
mod display;
use super::{ClassStateData, Engine, LinkStateData, PartStateData, RootCause, Simulator};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{
    State, Value, nonnegative, nonnegative_fixed, option_state, state_fields,
};

const CAUSE_METRICS: &[&str] = &[
    "replay",
    "outOfOrder",
    "dataMismatches",
    "lostWrites",
    "freshness",
    "readYourWritesViolations",
    "splitBrainWrites",
    "replicaLag",
    "staleReads",
    "duplicates",
    "restore",
    "serviceLatency",
    "rpo",
    "cut",
    "pool",
    "bandwidth",
    "disk",
    "failure",
    "memory",
    "connections",
    "iops",
    "compaction",
    "diskBandwidth",
    "hotKey",
    "cpu",
    "coldStart",
    "networkLatency",
    "handshake",
    "lossRecovery",
    "errorRate",
];
impl Value for RootCause {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            tick,
            part,
            connection,
            metric,
            value,
            threshold,
            queue,
        } = self;
        out.u32(tick)?;
        out.u32(u32::try_from(part).map_err(|_| CodecError::InvalidValue)?)?;
        out.boolean(connection.is_some())?;
        if let Some(connection) = connection {
            out.u32(u32::try_from(connection).map_err(|_| CodecError::InvalidValue)?)?;
        }
        out.u8(CAUSE_METRICS
            .iter()
            .position(|entry| *entry == metric)
            .ok_or(CodecError::InvalidValue)? as u8)?;
        out.f64(value)?;
        out.f64(threshold)?;
        out.f64(queue)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            tick: input.u32()?,
            part: input.u32()? as usize,
            connection: if input.boolean()? {
                Some(input.u32()? as usize)
            } else {
                None
            },
            metric: CAUSE_METRICS
                .get(input.u8()? as usize)
                .copied()
                .ok_or(CodecError::InvalidValue)?,
            value: nonnegative(input)?,
            threshold: nonnegative(input)?,
            queue: nonnegative(input)?,
        })
    }
}

option_state!(crate::cache::CacheState);
option_state!(crate::storage::SearchIndex);
option_state!(crate::storage::Compaction);
option_state!(crate::backup::BackupState);
option_state!(crate::replay::ReplayState);
option_state!(crate::log_state::LogState);
option_state!(crate::retention::RetentionState);
option_state!(crate::replication::ReplicationState);
option_state!(crate::delivery::SubscriberDelivery);
option_state!(crate::delivery::RetryWheel);

state_fields!(
    PartStateData {
        state: [
            model,
            rates,
            read_rates,
            codec_work,
            codec_factor,
            queued,
            wait,
            drop,
            served,
            state_reads,
            state_writes,
            cache,
            cache_effects,
            cache_origin_available,
            search_index,
            index_lag_s,
            derived_mismatch,
            derived_mapped,
            derived_freshness,
            mismatched_reads,
            compaction,
            backup,
            replay,
            log,
            log_capacity,
            log_dispatch,
            disk_work_mb_s,
            nic_work_mbps,
            quorum_wire_mbps,
            quorum_nic_mbps,
            retention,
            retained_gb,
            replication,
            replication_effects,
            replica_recoveries,
            partition_until,
            hot_until,
            hot_share,
            freshness_peak,
            replica_lag_peak,
            utilization,
            ram,
            failed_until,
            slow,
            slow_until,
            latency_rng,
            routing_rng,
            event_rng,
            cpu_factor,
            steal_until,
            last_active,
            cold_until,
            log_gb,
            disk_gb,
            tokens,
            connection_drop,
            rejects,
            usage,
            queues,
            queue_dispatch,
            queue_blocked,
            queue_service_weight,
            queue_lag_peak,
            delivery_time_ms,
            delivery_probability,
            mqtt,
            dead_letters,
            delivery_egress_mbps,
            breaker,
            breaker_allowance,
            breaker_rng,
            scaler,
            base_replicas,
            base_compute_cost
        ],
        // Power status is rebuilt from the bound event prefix before any tick reads it.
        fixed: [
            settings,
            backup_link,
            replay_link,
            base_cpu_factor,
            power_failed_until
        ],
    },
    |this, input| {
        // model
        this.model.validate(input)?;
        // rates
        nonnegative_fixed(input, this.rates.len())?;
        // read_rates
        nonnegative_fixed(input, this.read_rates.len())?;
        // codec_work
        nonnegative_fixed(input, this.codec_work.len())?;
        // codec_factor
        nonnegative_fixed(input, this.codec_factor.len())?;
        // queued
        nonnegative_fixed(input, this.queued.len())?;
        // wait
        nonnegative_fixed(input, this.wait.len())?;
        // drop
        fraction_fixed(input, this.drop.len())?;
        // served
        nonnegative_fixed(input, this.served.len())?;
        // state_reads
        nonnegative_fixed(input, this.state_reads.len())?;
        // state_writes
        nonnegative_fixed(input, this.state_writes.len())?;
        // cache
        this.cache.validate(input)?;
        // cache_effects
        this.cache_effects.validate(input)?;
        // cache_origin_available
        this.cache_origin_available.validate(input)?;
        // search_index
        this.search_index.validate(input)?;
        // index_lag_s
        nonnegative(input)?;
        // derived_mismatch
        fraction_fixed(input, this.derived_mismatch.len())?;
        // derived_mapped
        this.derived_mapped.validate(input)?;
        // derived_freshness
        nonnegative_fixed(input, this.derived_freshness.len())?;
        // mismatched_reads
        nonnegative(input)?;
        // compaction
        this.compaction.validate(input)?;
        // backup
        this.backup.validate(input)?;
        // replay
        this.replay.validate(input)?;
        // log
        this.log.validate(input)?;
        // log_capacity
        nonnegative_fixed(input, this.log_capacity.len())?;
        // log_dispatch
        nonnegative_fixed(input, this.log_dispatch.len())?;
        // disk_work_mb_s
        nonnegative(input)?;
        // nic_work_mbps
        nonnegative(input)?;
        // quorum_wire_mbps
        nonnegative(input)?;
        // quorum_nic_mbps
        nonnegative(input)?;
        // retention
        this.retention.validate(input)?;
        // retained_gb
        nonnegative(input)?;
        // replication
        this.replication.validate(input)?;
        // replication_effects
        this.replication_effects.validate(input)?;
        // replica_recoveries
        nonnegative_fixed(input, this.replica_recoveries.len())?;
        // partition_until
        nonnegative(input)?;
        // hot_until
        nonnegative_fixed(input, this.hot_until.len())?;
        // hot_share
        fraction_fixed(input, this.hot_share.len())?;
        // freshness_peak
        nonnegative_fixed(input, this.freshness_peak.len())?;
        // replica_lag_peak
        nonnegative_fixed(input, this.replica_lag_peak.len())?;
        // utilization
        nonnegative(input)?;
        // ram
        nonnegative(input)?;
        // failed_until
        nonnegative(input)?;
        // slow
        nonnegative(input)?;
        // slow_until
        nonnegative(input)?;
        // latency_rng
        this.latency_rng.validate(input)?;
        // routing_rng
        this.routing_rng.validate(input)?;
        // event_rng
        this.event_rng.validate(input)?;
        // cpu_factor
        nonnegative(input)?;
        // steal_until
        nonnegative(input)?;
        // last_active
        finite(input)?;
        // cold_until
        nonnegative(input)?;
        // log_gb
        nonnegative(input)?;
        // disk_gb
        nonnegative(input)?;
        // tokens
        nonnegative_fixed(input, this.tokens.len())?;
        // connection_drop
        fraction(input)?;
        // rejects
        nonnegative_fixed(input, this.rejects.len())?;
        // usage
        this.usage.validate(input)?;
        // queues
        this.queues.validate(input)?;
        // queue_dispatch
        nonnegative_fixed(input, this.queue_dispatch.len())?;
        // queue_blocked
        nonnegative_fixed(input, this.queue_blocked.len())?;
        // queue_service_weight
        nonnegative_fixed(input, this.queue_service_weight.len())?;
        // queue_lag_peak
        nonnegative_fixed(input, this.queue_lag_peak.len())?;
        // delivery_time_ms
        nonnegative_fixed(input, this.delivery_time_ms.len())?;
        // delivery_probability
        fraction_fixed(input, this.delivery_probability.len())?;
        // mqtt
        this.mqtt.validate(input)?;
        // dead_letters
        nonnegative(input)?;
        // delivery_egress_mbps
        nonnegative(input)?;
        // breaker
        this.breaker.validate(input)?;
        // breaker_allowance
        fraction(input)?;
        // breaker_rng
        this.breaker_rng.validate(input)?;
        // scaler
        this.scaler.validate(input)?;
        // base_replicas
        if nonnegative(input)? < 1.0 {
            return Err(CodecError::InvalidValue);
        }
        // base_compute_cost
        nonnegative(input)?;
        Ok(())
    }
);
state_fields!(
    LinkStateData {
        state: [
            model,
            rates,
            read_rates,
            wait_ms,
            queue,
            drop,
            utilization,
            cut_until,
            rng,
            visual_rng,
            visual_credit,
            route_weight,
            failed_for,
            loss_until,
            latency_penalty_ms,
            control_pending,
            backup_active,
            backup_delay_s,
            base_loss
        ],
        bounded: [latency_effects],
        fixed: [],
    },
    |this, input| {
        // model
        this.model.validate(input)?;
        // rates
        nonnegative_fixed(input, this.rates.len())?;
        // read_rates
        nonnegative_fixed(input, this.read_rates.len())?;
        // wait_ms
        nonnegative(input)?;
        // queue
        nonnegative(input)?;
        // drop
        fraction(input)?;
        // utilization
        nonnegative(input)?;
        // cut_until
        nonnegative(input)?;
        // rng
        this.rng.validate(input)?;
        // visual_rng
        this.visual_rng.validate(input)?;
        // visual_credit
        nonnegative(input)?;
        // route_weight
        nonnegative_fixed(input, this.route_weight.len())?;
        // failed_for
        nonnegative(input)?;
        // loss_until
        nonnegative(input)?;
        // latency_penalty_ms
        nonnegative(input)?;
        // control_pending
        this.control_pending.validate(input)?;
        // backup_active
        this.backup_active.validate(input)?;
        // backup_delay_s
        nonnegative(input)?;
        // base_loss
        fraction(input)?;
        let count = input.length(this.latency_effects.capacity())?;
        for _ in 0..count {
            nonnegative(input)?;
            nonnegative(input)?;
        }
        Ok(())
    }
);
state_fields!(
    ClassStateData {
        state: [
            histogram,
            tick_histogram,
            requests,
            served,
            errors,
            dropped,
            retries,
            green_ticks,
            retry,
            attempts,
            cache_hits,
            served_reads,
            tick_cache_hits,
            tick_served_reads,
            data_mismatches
        ],
        fixed: [source],
    },
    |this, input| {
        // histogram
        this.histogram.validate(input)?;
        // tick_histogram
        this.tick_histogram.validate(input)?;
        // requests
        nonnegative(input)?;
        // served
        nonnegative(input)?;
        // errors
        nonnegative(input)?;
        // dropped
        nonnegative(input)?;
        // retries
        nonnegative(input)?;
        // green_ticks
        this.green_ticks.validate(input)?;
        // retry
        this.retry.validate(input)?;
        // attempts
        nonnegative(input)?;
        // cache_hits
        nonnegative(input)?;
        // served_reads
        nonnegative(input)?;
        // tick_cache_hits
        nonnegative(input)?;
        // tick_served_reads
        nonnegative(input)?;
        // data_mismatches
        nonnegative(input)?;
        Ok(())
    }
);

state_fields!(crate::routing::ConnectionLoad {
    state: [active, seconds, eligible],
    fixed: []
});

// The compiled graph and its archives are separate from mutable execution.
// Event records are an append-only run log. Inject rejects a past event, so
// later additions cannot change ticks before their admission time.
state_fields!(
    Engine {
        state: [
            tick,
            checkpoint_cursor,
            check,
            parts,
            links,
            classes,
            derived,
            named_delivery,
            sagas,
            schedulers,
            queue_weights,
            queue_path_time,
            routing_loads,
            routing_rates,
            routing_active,
            isolation_seen,
            frame,
            first_failed,
            correctness,
            event_cursor,
            spike_factor,
            spike_until,
            first_cause,
            fallback_latency_cause,
            visual_frame,
            resource_peaks,
            external_attempts,
            signed_attempts,
            sample_read,
            sample_hit,
            sample_mismatch,
            sample_mismatch_part,
            sample_latency_cause,
            quality,
            monitoring,
            rollout,
            destinations,
            serving,
            chain,
            client,
            flow,
            integrity,
            bots,
            sessions,
            lake,
            access,
            ids
        ],
        fixed: [
            input,
            data,
            // Host facts come from the bound board zones only.
            hosting,
            // Per-broker work scratch is filled before each read. Its bytes
            // do not affect later ticks and are not part of replay state.
            queue_work,
            // Exact ownership is derived from the bound given and submitted
            // boards. It has no mutable tick state or private replay bytes.
            key_placement,
            power_domains,
            // Route weights come from the bound board props only.
            route_rules,
            outgoing,
            invalidations,
            order,
            frames,
            frame_stride,
            visual_stride,
            retain_visual,
            retain_frames,
            events,
            injected_events,
            visual,
            fixed_cost,
            initial_board,
            timeline_parts,
            timeline_links,
            part_layout,
            link_layout,
            isolation_classes
        ],
    },
    |this, input| {
        // tick
        let next_tick = input.u32()?;
        if next_tick > this.input.level.time.ticks {
            return Err(CodecError::InvalidValue);
        }
        // checkpoint_cursor
        if input.u32()? as usize != this.checkpoint_cursor {
            return Err(CodecError::InvalidValue);
        }
        // check
        this.check.validate(input)?;
        // parts
        this.parts.validate(input)?;
        // links
        this.links.validate(input)?;
        // classes
        this.classes.validate(input)?;
        // derived
        this.derived.validate(input)?;
        // named_delivery
        this.named_delivery.validate(input)?;
        // sagas
        this.sagas.validate(input)?;
        // schedulers
        this.schedulers.validate(input)?;
        // queue_weights
        nonnegative_fixed(input, this.queue_weights.len())?;
        // queue_path_time
        nonnegative_fixed(input, this.queue_path_time.len())?;
        // routing_loads
        this.routing_loads.validate(input)?;
        // routing_rates
        nonnegative_fixed(input, this.routing_rates.len())?;
        // routing_active
        nonnegative_fixed(input, this.routing_active.len())?;
        // isolation_seen: two bits for each fixed rule, in stable part-ID order.
        if input.length(this.isolation_seen.len())? != this.isolation_seen.len() {
            return Err(CodecError::InvalidValue);
        }
        let allowed = (1_u16 << (this.input.level.isolation_rules.len() * 2)) - 1;
        for _ in 0..this.isolation_seen.len() {
            if input.u16()? & !allowed != 0 {
                return Err(CodecError::InvalidValue);
            }
        }
        // frame
        display::validate_frame(&this.frame, input, next_tick, this.input.level.time.ticks)?;
        // first_failed
        if input.length(this.first_failed.len())? != this.first_failed.len() {
            return Err(CodecError::InvalidValue);
        }
        for _ in 0..this.first_failed.len() {
            if input.boolean()? && input.u32()? >= this.input.level.time.ticks {
                return Err(CodecError::InvalidValue);
            }
        }
        // correctness
        this.correctness.validate(input)?;
        // event_cursor
        if input.u32()? as usize > this.events.len() {
            return Err(CodecError::InvalidValue);
        }
        // spike_factor
        nonnegative_fixed(input, this.spike_factor.len())?;
        // spike_until
        nonnegative_fixed(input, this.spike_until.len())?;
        // first_cause
        cause(input, this)?;
        // fallback_latency_cause
        cause(input, this)?;
        // visual_frame
        display::validate_stream(
            &this.visual_frame,
            input,
            next_tick.saturating_sub(1),
            this.timeline_links.len(),
            this.classes.len(),
        )?;
        // resource_peaks
        for _ in 0..4 {
            nonnegative(input)?;
        }
        // external_attempts
        nonnegative(input)?;
        // signed_attempts
        nonnegative(input)?;
        // sample_read
        this.sample_read.validate(input)?;
        // sample_hit
        this.sample_hit.validate(input)?;
        // sample_mismatch
        fraction(input)?;
        // sample_mismatch_part
        if input.boolean()? && input.u32()? as usize >= this.parts.len() {
            return Err(CodecError::InvalidValue);
        }
        // sample_latency_cause
        cause(input, this)?;
        // quality: no bytes for a level with no labels
        this.quality.validate(input)?;
        // monitoring: no bytes for a level with no monitoring
        this.monitoring.validate(input)?;
        // rollout: no bytes for a level with no change event
        this.rollout.validate(input)?;
        // destinations: no bytes for a level with no request destination
        this.destinations.validate(input)?;
        // serving: no bytes for a level with no LLM, voice or token billing facts
        this.serving.validate(input)?;
        // chain: no bytes for a level with no chain facts
        this.chain.validate(input)?;
        // client: no bytes for a level with no client or key facts
        this.client.validate(input)?;
        // flow: no bytes for a level with no stream facts
        this.flow.validate(input)?;
        // integrity: no bytes for a level with no corrupt event
        this.integrity.validate(input)?;
        // bots: no bytes for a level with no automated class
        this.bots.validate(input)?;
        // sessions: no bytes for a level with no session facts
        this.sessions.validate(input)?;
        // lake: no bytes for a level with no table or top-K facts
        this.lake.validate(input)?;
        // access: no bytes for a level with no identity, grant or compromise facts
        this.access.validate(input)?;
        // ids: no bytes for a level with no id or claim facts
        this.ids.validate(input)?;
        Ok(())
    }
);

impl Engine {
    /// Exact bytes for the current compact state, with no allocation.
    pub fn replay_state_bytes(&self) -> Result<usize> {
        crate::replay_codec::encoded_size(|out| self.save(out))
    }
    /// Count candidate scalar forms without allocating or changing state.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn replay_state_profile(&self) -> Result<crate::replay_codec::EncodingProfile> {
        crate::replay_codec::profile(|out| self.save(out))
    }
    /// Internal candidate API. The host must bind `run` to this exact input
    /// and build. No public worker or WASM path uses this codec yet.
    pub fn save_replay_state(
        &self,
        run: [u8; 32],
        output: &mut crate::replay_codec::StateBuffer,
    ) -> Result<()> {
        let identity = crate::replay_codec::Identity {
            run,
            board_state: u32::try_from(self.checkpoint_cursor)
                .map_err(|_| CodecError::InvalidValue)?,
            tick: self.tick,
        };
        output.encode(identity, |out| self.save(out))
    }
    /// Restore only against the same compiled checkpoint layout. The future
    /// host must select that layout before this atomic three-pass operation.
    pub fn restore_replay_state(
        &mut self,
        run: [u8; 32],
        bytes: &[u8],
        maximum: usize,
    ) -> Result<()> {
        let view = crate::replay_codec::StateView::open(bytes, &run, maximum)?;
        if view.identity.board_state as usize != self.checkpoint_cursor
            || view.identity.tick > self.input.level.time.ticks
            || self
                .input
                .checkpoints
                .iter()
                .filter(|checkpoint| checkpoint.tick < view.identity.tick)
                .count()
                != self.checkpoint_cursor
        {
            return Err(CodecError::InvalidValue);
        }
        let mut header = view.reader();
        if header.u32()? != view.identity.tick || header.u32()? != view.identity.board_state {
            return Err(CodecError::Corrupt);
        }
        crate::replay_fields::restore(self, view.reader())?;
        // Settings are fixed fields. A restored config change sets them again.
        self.refresh_config_settings();
        Ok(())
    }
}

impl Simulator {
    /// Rebuild the exact compiled layout without replaying elapsed ticks.
    /// The caller owns the immutable initial input and the admitted event log.
    /// This internal constructor does not enable storage in a public host.
    pub fn engine_from_replay_state(
        &self,
        input: &crate::SimInput,
        injected_events: &[cogore_content::Event],
        run: [u8; 32],
        bytes: &[u8],
        maximum: usize,
    ) -> std::result::Result<Engine, crate::SimError> {
        self.engine_from_state_storage(input, injected_events, run, bytes, maximum, true)
    }

    fn engine_from_state_storage(
        &self,
        input: &crate::SimInput,
        injected_events: &[cogore_content::Event],
        run: [u8; 32],
        bytes: &[u8],
        maximum: usize,
        retain_frames: bool,
    ) -> std::result::Result<Engine, crate::SimError> {
        let invalid = |error: CodecError| crate::SimError::Invalid(error.to_string());
        let view = crate::replay_codec::StateView::open(bytes, &run, maximum).map_err(invalid)?;
        let applied = input
            .checkpoints
            .iter()
            .filter(|board| board.tick < view.identity.tick)
            .count();
        if view.identity.tick > input.level.time.ticks
            || view.identity.board_state as usize != applied
        {
            return Err(invalid(CodecError::InvalidValue));
        }
        let mut engine = if retain_frames {
            self.live_engine(input)?
        } else {
            self.summary_engine(input)?
        };
        for event in injected_events {
            engine.queue_event(event.clone());
        }
        // Checkpoint construction preserves some earlier model settings. Use
        // the same ordered transitions, with no service ticks, so those fixed
        // settings and the complete report/layout shapes remain exact.
        for board in input.checkpoints.iter().take(applied) {
            engine.apply_board(
                board.board.clone(),
                f64::from(board.tick) * input.level.time.tick_seconds,
            )?;
            engine.checkpoint_cursor += 1;
        }
        engine
            .restore_replay_state(run, bytes, maximum)
            .map_err(invalid)?;
        Ok(engine)
    }
}

impl super::ReplayPlan {
    /// Restore a saved state after the old graph has been released. On error,
    /// the plan remains usable so the host can restore its saved current state.
    pub fn restore_state(
        &self,
        run: [u8; 32],
        bytes: &[u8],
        maximum: usize,
    ) -> std::result::Result<Engine, crate::SimError> {
        Simulator::from_resources(std::sync::Arc::clone(&self.data)).engine_from_state_storage(
            &self.input,
            &self.injected_events,
            run,
            bytes,
            maximum,
            self.retain_frames,
        )
    }
}

fn finite(input: &mut Reader<'_>) -> Result<f64> {
    let value = input.f64()?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CodecError::InvalidValue)
    }
}
fn fraction(input: &mut Reader<'_>) -> Result<f64> {
    let value = nonnegative(input)?;
    if value <= 1.0 {
        Ok(value)
    } else {
        Err(CodecError::InvalidValue)
    }
}
fn fraction_fixed(input: &mut Reader<'_>, count: usize) -> Result<()> {
    if input.length(count)? != count {
        return Err(CodecError::InvalidValue);
    }
    for _ in 0..count {
        fraction(input)?;
    }
    Ok(())
}
fn cause(input: &mut Reader<'_>, engine: &Engine) -> Result<()> {
    if input.boolean()? {
        let cause = RootCause::read(input)?;
        if cause.tick >= engine.input.level.time.ticks
            || cause.part >= engine.timeline_parts.len()
            || cause
                .connection
                .is_some_and(|index| index >= engine.timeline_links.len())
        {
            return Err(CodecError::InvalidValue);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SimInput, Simulator, replay_codec::StateBuffer};
    fn input() -> SimInput {
        let level = serde_json::from_str(include_str!(
            "../../../../packages/content/levels/wire/wire-17.json"
        ))
        .unwrap();
        let board = serde_json::from_str(include_str!(
            "../../../../packages/content/levels/wire/wire-17.ref.json"
        ))
        .unwrap();
        SimInput {
            seed: 1,
            level,
            board,
            options: Default::default(),
            answer: None,
            checkpoints: vec![],
            lab: None,
            par: None,
        }
    }
    fn saved(engine: &Engine) -> StateBuffer {
        let mut out = StateBuffer::new(2_000_000).unwrap();
        engine.save_replay_state([7; 32], &mut out).unwrap();
        out
    }
    #[test]
    fn invalid_numeric_and_late_index_records_reject_before_any_queue_changes() {
        let input = input();
        let mut reference = Simulator::default().live_engine(&input).unwrap();
        let mut target = Simulator::default().live_engine(&input).unwrap();
        reference.step(50).unwrap();
        target.step(50).unwrap();
        let original = saved(&reference);
        for kind in 0..15 {
            match kind {
                0 => reference.parts[0].model.vcpu = f64::INFINITY,
                1 => reference.links[0].model.loss = f64::NAN,
                2 => reference.parts[0].rates[0] = f64::NAN,
                3 => reference.parts[0].base_compute_cost = -1.0,
                4 => reference.links[0].base_loss = 2.0,
                5 => reference.classes[0].requests = f64::INFINITY,
                6 => reference.event_cursor = reference.events.len() + 1,
                7 => reference.sample_mismatch_part = Some(reference.parts.len()),
                8 => reference.resource_peaks[3] = f64::NAN,
                9 => reference.signed_attempts = -1.0,
                10 => {
                    reference.first_cause = Some(RootCause {
                        tick: 0,
                        part: reference.parts.len(),
                        connection: None,
                        metric: "cpu",
                        value: 1.0,
                        threshold: 0.5,
                        queue: 0.0,
                    })
                }
                11 => {
                    reference.first_cause = Some(RootCause {
                        tick: 0,
                        part: 0,
                        connection: Some(reference.links.len()),
                        metric: "cpu",
                        value: 1.0,
                        threshold: 0.5,
                        queue: 0.0,
                    })
                }
                12 => reference.frame.tick = input.level.time.ticks,
                13 => reference.frame.cost_usd_month = f64::NAN,
                _ => reference.visual_frame.densities.push(crate::StreamDensity {
                    tick: reference.tick.saturating_sub(1),
                    connection: reference.timeline_links.len() as u16,
                    class: 0,
                    density: 1,
                    outcome: crate::PulseOutcome::Ok,
                    kind: crate::PulseKind::Read,
                    dir: crate::PulseDirection::Request,
                    rate: 1.0,
                    flags: 0,
                }),
            }
            let invalid = saved(&reference);
            assert!(
                target
                    .restore_replay_state([7; 32], invalid.bytes(), invalid.capacity())
                    .is_err(),
                "case {kind}"
            );
            assert_eq!(original.bytes(), saved(&target).bytes(), "case {kind}");
            reference
                .restore_replay_state([7; 32], original.bytes(), original.capacity())
                .unwrap();
        }
        reference.step(1).unwrap();
        target.step(1).unwrap();
        assert_eq!(saved(&reference).bytes(), saved(&target).bytes());
    }
}
