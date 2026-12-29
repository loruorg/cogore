//! Browser worker host for the same engine used by native verification.

use cogore_content::Event;
use cogore_sim::{
    Engine, SimInput, Simulator, VisualStream,
    session::ControlSession,
    visual::packet::{MAX_DENSITIES, MAX_PULSES, PacketMeta, PacketWriter},
};
use cogore_sim_core as cogore_sim;
mod density;
#[cfg(feature = "replay-state")]
mod keyframes;

use density::DensityWindow;
use wasm_bindgen::prelude::*;

fn error(value: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&value.to_string())
}

fn decode<T: serde::de::DeserializeOwned>(input: &str) -> Result<T, serde_json::Error> {
    serde_json::from_str(input)
}

#[wasm_bindgen]
pub fn sim_version() -> String {
    cogore_sim::SIM_VERSION.into()
}

/// True in the extended module, which also simulates the rarely used level blocks.
#[wasm_bindgen]
pub fn extended() -> bool {
    cogore_sim::EXTENDED
}

/// Version of both JSON link gauges and C-09 binary frames.
#[wasm_bindgen]
pub fn display_version() -> u16 {
    cogore_sim::visual::packet::VERSION
}

#[wasm_bindgen]
#[derive(Default)]
pub struct WasmSimulator {
    simulator: Simulator,
    session: Option<ControlSession>,
    engine: Option<Engine>,
    packet: Option<PacketWriter>,
    display: VisualStream,
    density_window: DensityWindow,
    epoch: u32,
    sequence: u32,
    window_overflow: bool,
    #[cfg(feature = "replay-state")]
    keyframes: keyframes::Keyframes,
}

#[wasm_bindgen]
impl WasmSimulator {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(
        &mut self,
        level: &str,
        prices: &str,
        catalog_version: &str,
    ) -> Result<(), JsValue> {
        let session = ControlSession::load(level, prices, catalog_version).map_err(error)?;
        self.simulator = session.simulator();
        self.session = Some(session);
        self.engine = None;
        self.reset_keyframes();
        self.density_window.reset();
        Ok(())
    }

    pub fn set_board(&mut self, board: &str) -> Result<String, JsValue> {
        let check = self
            .session
            .as_mut()
            .ok_or_else(|| error("Load a level first."))?
            .set_board(board)
            .map_err(error)?;
        self.engine = None;
        self.reset_keyframes();
        self.density_window.reset();
        serde_json::to_string(&check).map_err(error)
    }

    /// Serialize a bounded browser result before creating any JSON string.
    pub fn run_summary(&mut self, options: &str) -> Result<String, JsValue> {
        let input = self.input(options)?;
        self.prepare_display();
        let mut engine = self.new_engine(&input)?;
        engine.step(input.level.time.ticks).map_err(error)?;
        let result = engine.summary();
        self.engine = Some(engine);
        self.reset_keyframes();
        serde_json::to_string(&result).map_err(error)
    }

    pub fn start(&mut self, options: &str) -> Result<(), JsValue> {
        let mut input = self.input(options)?;
        input.options.visual = true;
        input.options.timeline = true;
        let engine = self.new_engine(&input)?;
        self.engine = Some(engine);
        self.reset_keyframes();
        self.epoch = self.epoch.wrapping_add(1);
        self.sequence = 0;
        self.packet.get_or_insert_with(PacketWriter::new);
        self.prepare_display();
        Ok(())
    }

    /// The worker copies these bytes before the next simulator call.
    pub fn frame_ptr(&self) -> *const u8 {
        self.packet
            .as_ref()
            .map_or(std::ptr::null(), |packet| packet.bytes().as_ptr())
    }
    pub fn frame_len(&self) -> usize {
        self.packet
            .as_ref()
            .map_or(0, |packet| packet.bytes().len())
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub fn part_ids(&self) -> Vec<String> {
        self.engine
            .as_ref()
            .map_or_else(Vec::new, |engine| engine.part_ids().to_vec())
    }
    pub fn connection_ids(&self) -> Vec<String> {
        self.engine
            .as_ref()
            .map_or_else(Vec::new, |engine| engine.connection_ids().to_vec())
    }

    /// Batch every tick's marks into one bounded display packet. No JSON.
    pub fn step_binary(&mut self, ticks: u32, missed_frame: bool) -> Result<bool, JsValue> {
        self.advance_binary(ticks, missed_frame, false)
    }

    #[cfg(feature = "replay-state")]
    pub fn step_binary_window(
        &mut self,
        ticks: u32,
        missed_frame: bool,
        continuing: bool,
    ) -> Result<bool, JsValue> {
        self.advance_binary(ticks, missed_frame, continuing)
    }

    #[cfg(any(not(target_arch = "wasm32"), not(feature = "replay-state")))]
    pub fn scrub_binary(&mut self, tick: u32) -> Result<(), JsValue> {
        self.scrub_binary_legacy(tick)
    }

    pub fn summary(&self) -> Result<String, JsValue> {
        let engine = self
            .engine
            .as_ref()
            .ok_or_else(|| error("Start a run first."))?;
        serde_json::to_string(&engine.summary()).map_err(error)
    }

    pub fn inject(&mut self, event: &str) -> Result<(), JsValue> {
        let event: Event = decode(event).map_err(error)?;
        self.engine
            .as_mut()
            .ok_or_else(|| error("Start a run first."))?
            .inject(event)
            .map_err(error)
    }
}

impl WasmSimulator {
    fn advance_binary(
        &mut self,
        ticks: u32,
        missed_frame: bool,
        continuing: bool,
    ) -> Result<bool, JsValue> {
        let engine = self
            .engine
            .as_mut()
            .ok_or_else(|| error("Start a run first."))?;
        let dt = self
            .session
            .as_ref()
            .ok_or_else(|| error("Load a level first."))?
            .level()
            .time
            .tick_seconds;
        let mut overflow = missed_frame || (continuing && self.window_overflow);
        let mut advanced = false;
        if !continuing {
            self.display.pulses.clear();
        }
        for _ in 0..ticks {
            if engine.complete() {
                break;
            }
            engine.step(1).map_err(error)?;
            if !advanced {
                if !continuing {
                    self.density_window.reset();
                }
                advanced = true;
            }
            let visual = engine.visual_frame();
            if self.density_window.add(
                &visual.densities,
                engine.frame().tick,
                engine.board_state_index(),
                dt,
            ) {
                // Keep only the newest board state's measured window.
                overflow |= !self.display.pulses.is_empty();
                self.display.pulses.clear();
            }
            for pulse in &visual.pulses {
                if self.display.pulses.len() < MAX_PULSES {
                    self.display.pulses.push(pulse.clone());
                } else {
                    overflow = true;
                }
            }
        }
        if !advanced && !self.density_window.valid {
            // Full run() can have no visual history. Read its final measured tick.
            engine.write_densities(&mut self.display.densities);
            if engine.tick() > 0 {
                self.density_window.add(
                    &self.display.densities,
                    engine.frame().tick,
                    engine.board_state_index(),
                    dt,
                );
            }
        }
        if self.density_window.valid {
            self.density_window.write_means(&mut self.display.densities);
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.window_overflow = overflow;
        let complete = engine.complete();
        self.packet
            .get_or_insert_with(PacketWriter::new)
            .write(
                PacketMeta {
                    epoch: self.epoch,
                    sequence: self.sequence,
                    layout_revision: 1,
                    first_tick: self.density_window.first_tick.min(engine.frame().tick),
                    simulation_time: if self.density_window.valid {
                        self.density_window.simulation_time
                    } else {
                        0.0
                    },
                    complete,
                    overflow,
                },
                engine.frame(),
                &self.display,
            )
            .map_err(error)?;
        Ok(complete)
    }

    #[cfg(any(not(target_arch = "wasm32"), not(feature = "replay-state")))]
    fn scrub_binary_legacy(&mut self, tick: u32) -> Result<(), JsValue> {
        let engine = self
            .engine
            .as_ref()
            .ok_or_else(|| error("Start a run first."))?;
        let complete = engine.complete();
        if tick >= engine.tick() {
            return Err(error("This tick has not run yet."));
        }
        let frame = if tick + 1 == engine.tick() {
            engine
                .snapshot_with_densities(tick, &mut self.display.densities)
                .map_err(error)?
        } else {
            let plan = self
                .engine
                .take()
                .expect("checked engine")
                .into_replay_plan();
            let frame = plan.snapshot_with_densities(tick, &mut self.display.densities);
            // Restore before reporting a display error. A failed scrub must not
            // replace the live cursor or leave the next step without its state.
            self.engine = Some(plan.restore().map_err(error)?);
            frame.map_err(error)?
        };
        let dt = self
            .session
            .as_ref()
            .ok_or_else(|| error("Load a level first."))?
            .level()
            .time
            .tick_seconds;
        self.sequence = self.sequence.wrapping_add(1);
        self.display.pulses.clear();
        self.packet
            .get_or_insert_with(PacketWriter::new)
            .write(
                PacketMeta {
                    epoch: self.epoch,
                    sequence: self.sequence,
                    layout_revision: 1,
                    first_tick: tick,
                    simulation_time: (tick + 1) as f64 * dt,
                    complete,
                    overflow: false,
                },
                &frame,
                &self.display,
            )
            .map_err(error)?;
        Ok(())
    }
}

impl WasmSimulator {
    fn new_engine(&self, input: &SimInput) -> Result<Engine, JsValue> {
        #[cfg(feature = "replay-state")]
        let engine = self.simulator.summary_engine(input);
        #[cfg(not(feature = "replay-state"))]
        let engine = self.simulator.live_engine(input);
        engine.map_err(error)
    }

    fn reset_keyframes(&mut self) {
        #[cfg(feature = "replay-state")]
        {
            self.keyframes = keyframes::Keyframes::default();
        }
    }

    fn prepare_display(&mut self) {
        self.display.pulses.clear();
        self.display.densities.clear();
        self.density_window.reset();
        self.window_overflow = false;
        self.display.pulses.reserve(MAX_PULSES);
        self.display.densities.reserve(MAX_DENSITIES);
        self.density_window.densities.reserve(MAX_DENSITIES);
    }

    fn input(&self, options: &str) -> Result<SimInput, JsValue> {
        self.session
            .as_ref()
            .ok_or_else(|| error("Load a level first."))?
            .input(options)
            .map_err(error)
    }
}

/// Internal candidate ABI. All state bytes are borrowed until the next host
/// call. The worker must copy them before an await or a transfer.
#[cfg(feature = "replay-state")]
#[wasm_bindgen]
impl WasmSimulator {
    /// Start a scored run without changing its input options. The worker
    /// advances in keyframe-sized groups and reads only the bounded summary.
    pub fn begin_summary(&mut self, options: &str) -> Result<(), JsValue> {
        let input = self.input(options)?;
        let engine = self.new_engine(&input)?;
        self.engine = Some(engine);
        self.reset_keyframes();
        self.epoch = self.epoch.wrapping_add(1);
        self.sequence = 0;
        self.prepare_display();
        Ok(())
    }

    /// Unlike live step(1), a scored batch respects stopOnFail.
    pub fn advance_summary(&mut self, ticks: u32) -> Result<bool, JsValue> {
        let engine = self
            .engine
            .as_mut()
            .ok_or_else(|| error("Start a run first."))?;
        let complete = engine.step(ticks).map_err(error)?;
        Ok(complete || engine.batch_stopped())
    }

    pub fn current_tick(&self) -> Result<u32, JsValue> {
        self.engine
            .as_ref()
            .map(Engine::tick)
            .ok_or_else(|| error("Restore the current state first."))
    }

    pub fn queue_storage(&self) -> Result<Vec<u32>, JsValue> {
        self.engine
            .as_ref()
            .map(|engine| {
                engine
                    .queue_flight_storage()
                    .into_iter()
                    .map(|value| value as u32)
                    .collect()
            })
            .ok_or_else(|| error("Restore the current state first."))
    }

    pub fn keyframes_begin(&mut self, run: &[u8], maximum_bytes: usize) -> Result<(), JsValue> {
        if self.engine.is_none() {
            return Err(error("Start a run first."));
        }
        self.keyframes.begin(run, maximum_bytes).map_err(error)
    }

    pub fn keyframe_save(&mut self) -> Result<usize, JsValue> {
        let engine = self
            .engine
            .as_ref()
            .ok_or_else(|| error("Restore the current state first."))?;
        self.keyframes.save(engine).map_err(error)?;
        Ok(self.keyframes.bytes().len())
    }

    pub fn keyframe_ptr(&self) -> *const u8 {
        self.keyframes.bytes().as_ptr()
    }

    /// The returned area is initialized and bounded. The worker copies its
    /// owned buffer here; restore validates the complete bytes before apply.
    pub fn keyframe_prepare(&mut self, length: usize) -> Result<*mut u8, JsValue> {
        self.keyframes.prepare(length).map_err(error)
    }

    pub fn keyframe_restore(&mut self) -> Result<(), JsValue> {
        self.keyframes.restore(&mut self.engine).map_err(error)
    }

    /// Read a frame from its preceding saved frame. At most 49 ticks run.
    /// This does not reset the live display window, epoch, or sequence.
    pub fn keyframe_frame(&mut self, tick: u32, complete: bool) -> Result<(), JsValue> {
        let engine = self
            .engine
            .as_mut()
            .ok_or_else(|| error("Restore a keyframe first."))?;
        let target = tick
            .checked_add(1)
            .ok_or_else(|| error("Tick is out of range."))?;
        if target < engine.tick() || target - engine.tick() > 49 {
            return Err(error("Tick is outside the saved keyframe window."));
        }
        while engine.tick() < target {
            if engine.complete() {
                return Err(error("This tick has not run yet."));
            }
            engine.step(1).map_err(error)?;
        }
        engine.write_densities(&mut self.display.densities);
        self.display.pulses.clear();
        let dt = self
            .session
            .as_ref()
            .ok_or_else(|| error("Load a level first."))?
            .level()
            .time
            .tick_seconds;
        self.sequence = self.sequence.wrapping_add(1);
        self.packet
            .get_or_insert_with(PacketWriter::new)
            .write(
                PacketMeta {
                    epoch: self.epoch,
                    sequence: self.sequence,
                    layout_revision: 1,
                    first_tick: tick,
                    simulation_time: f64::from(target) * dt,
                    complete,
                    overflow: false,
                },
                engine.frame(),
                &self.display,
            )
            .map(|_| ())
            .map_err(error)
    }
}

#[cfg(test)]
mod decoder_contract_tests {
    use super::decode;
    use cogore_content::{BoardSnapshot, LevelSpec};

    #[test]
    fn struct_duplicates_reject_but_property_maps_keep_the_native_rule() {
        let duplicate = r#"{"parts":[{"id":"first","id":"second","type":"db.kv"}]}"#;
        assert!(decode::<BoardSnapshot>(duplicate).is_err());
        // Parsing into a JSON Value first erases this structural error.
        let value: serde_json::Value = serde_json::from_str(duplicate).unwrap();
        assert!(serde_json::from_value::<BoardSnapshot>(value).is_ok());
        let map = r#"{"parts":[{"id":"db","type":"db.kv","props":{"replicas":2,"replicas":3}}]}"#;
        let board = decode::<BoardSnapshot>(map).unwrap();
        assert_eq!(board.parts[0].props["replicas"].number(), Some(3.0));
    }

    #[test]
    fn unknown_fields_integer_shapes_and_seed_precision_stay_strict() {
        for raw in [
            r#"{"extra":true}"#,
            r#"{"schema":1.5}"#,
            r#"{"schema":1e0}"#,
            r#"{"schema":4294967296}"#,
            r#"{"schema":-1}"#,
            r#"{"parts":[{"id":"a","type":"db.kv","extra":0}]}"#,
        ] {
            assert!(decode::<BoardSnapshot>(raw).is_err(), "{raw}");
        }
        let mut value: serde_json::Value = serde_json::from_str(include_str!(
            "../../../packages/content/levels/signal/signal-01.json"
        ))
        .unwrap();
        value["seed"] = serde_json::json!("18446744073709551615");
        assert_eq!(
            decode::<LevelSpec>(&value.to_string()).unwrap().seed,
            u64::MAX
        );
        for seed in [
            serde_json::json!(18446744073709551615u64),
            serde_json::json!("18446744073709551616"),
            serde_json::json!("01"),
        ] {
            value["seed"] = seed;
            assert!(decode::<LevelSpec>(&value.to_string()).is_err());
        }
    }
}
