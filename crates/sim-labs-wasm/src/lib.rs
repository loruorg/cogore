//! Lazy browser module for transaction, Raft, and clock labs.
use cogore_content::{Event, LabSpec, PriceTable};
use cogore_sim::{LabResult, SimInput, SimOutput};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

/// Typed lab control state. The worker never rebuilds a native input in JavaScript.
#[wasm_bindgen]
pub struct WasmLabSession {
    session: cogore_sim::session::ControlSession,
    queue: Option<cogore_sim::labs::checked_queue::CheckedQueueSession>,
}

#[wasm_bindgen]
impl WasmLabSession {
    /// Use only the six V2 role definitions from the checked content pack.
    /// The original constructor keeps the fixed V1 resource path.
    pub fn work_queue_v2(
        level: &str,
        prices: &str,
        catalog_json: &str,
    ) -> Result<WasmLabSession, JsValue> {
        let session =
            cogore_sim::session::ControlSession::load_work_queue_v2(level, prices, catalog_json)
                .map_err(failure)?;
        Ok(Self {
            session,
            queue: None,
        })
    }

    #[wasm_bindgen(constructor)]
    pub fn new(
        level: &str,
        prices: &str,
        catalog_version: &str,
    ) -> Result<WasmLabSession, JsValue> {
        let session = cogore_sim::session::ControlSession::load(level, prices, catalog_version)
            .map_err(failure)?;
        if session.level().lab.is_none() {
            return Err(failure("This level has no lab."));
        }
        Ok(Self {
            session,
            queue: None,
        })
    }

    pub fn set_board(&mut self, board: &str) -> Result<String, JsValue> {
        self.queue = None;
        let check = self.session.set_board(board).map_err(failure)?;
        serde_json::to_string(&check).map_err(failure)
    }

    pub fn queue_start(&mut self, options: &str) -> Result<String, JsValue> {
        // A failed new input must not leave the previous run available.
        self.queue = None;
        let session = self.session.checked_work_queue(options).map_err(failure)?;
        let view = session
            .view()
            .map_err(failure)?
            .encode_json()
            .map_err(failure)?;
        self.queue = Some(session);
        Ok(view)
    }

    pub fn queue_step(&mut self, count: f64) -> Result<String, JsValue> {
        let session = self
            .queue
            .as_mut()
            .ok_or_else(|| failure("Start the queue run first."))?;
        if !count.is_finite() || count.fract() != 0.0 || !(1.0..=256.0).contains(&count) {
            return Err(failure(
                "Queue step count must be an integer from 1 to 256.",
            ));
        }
        session.step(count as u16).map_err(failure)?;
        session
            .view()
            .map_err(failure)?
            .encode_json()
            .map_err(failure)
    }

    pub fn queue_finish(&mut self) -> Result<String, JsValue> {
        let session = self
            .queue
            .as_mut()
            .ok_or_else(|| failure("Start the queue run first."))?;
        session.finish().map_err(failure)?;
        session
            .view()
            .map_err(failure)?
            .encode_json()
            .map_err(failure)
    }

    pub fn queue_scrub(&self, cursor: f64) -> Result<String, JsValue> {
        let session = self
            .queue
            .as_ref()
            .ok_or_else(|| failure("Start the queue run first."))?;
        if !cursor.is_finite()
            || cursor.fract() != 0.0
            || cursor.is_sign_negative()
            || !(0.0..=8192.0).contains(&cursor)
        {
            return Err(failure("Queue cursor must be an integer from 0 to 8192."));
        }
        session
            .scrub(cursor as u32)
            .map_err(failure)?
            .encode_json()
            .map_err(failure)
    }

    pub fn input_json(&self, options: &str) -> Result<String, JsValue> {
        let input = self.session.input(options).map_err(failure)?;
        let value = serde_json::to_value(input).map_err(failure)?;
        serde_json::to_string(&value).map_err(failure)
    }

    pub fn run(&self, options: &str) -> Result<String, JsValue> {
        let output = self.session.run_lab(options).map_err(failure)?;
        serde_json::to_string(&output).map_err(failure)
    }

    pub fn run_summary(&self, options: &str) -> Result<String, JsValue> {
        let output = self
            .session
            .run_lab(options)
            .map_err(failure)?
            .into_summary();
        serde_json::to_string(&output).map_err(failure)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LabInput {
    spec: LabSpec,
    #[serde(with = "cogore_content::seed")]
    seed: u64,
    #[serde(default)]
    events: Vec<Event>,
}

fn failure(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

fn lab(input: &str) -> Result<LabResult, String> {
    let request: LabInput = serde_json::from_str(input).map_err(|error| error.to_string())?;
    cogore_sim::labs::run(&request.spec, request.seed, &request.events)
        .map_err(|error| error.to_string())
}

fn report(input: &str, prices: &str) -> Result<SimOutput, String> {
    let input: SimInput = serde_json::from_str(input).map_err(|error| error.to_string())?;
    let prices: PriceTable = serde_json::from_str(prices).map_err(|error| error.to_string())?;
    if input.level.price_table != prices.version {
        return Err("Price table does not match the level.".into());
    }
    cogore_sim::run_lab_with_prices(&input, prices).map_err(|error| error.to_string())
}

#[wasm_bindgen]
pub fn lab_json(input: &str) -> Result<String, JsValue> {
    serde_json::to_string(&lab(input).map_err(failure)?).map_err(failure)
}

#[wasm_bindgen]
pub fn run_json(input: &str, prices: &str) -> Result<String, JsValue> {
    serde_json::to_string(&report(input, prices).map_err(failure)?).map_err(failure)
}

#[wasm_bindgen]
pub fn sim_version() -> String {
    cogore_sim::SIM_VERSION.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lazy_entry_keeps_native_lab_state_and_lossless_seed() {
        let request = serde_json::json!({
            "spec":{"kind":"tx","isolation":"serializable","rows":{"balance":100},"transactions":[
                {"id":"a","operations":[{"kind":"add","row":"balance","value":-10},{"kind":"commit"}]},
                {"id":"b","operations":[{"kind":"add","row":"balance","value":20},{"kind":"commit"}]}
            ],"schedule":[]},
            "seed":"18446744073709551615",
            "events":[]
        });
        let request: LabInput = serde_json::from_value(request).unwrap();
        let native = cogore_sim::labs::run(&request.spec, request.seed, &request.events).unwrap();
        let encoded = serde_json::json!({"spec":request.spec,"seed":request.seed.to_string(),"events":request.events}).to_string();
        let loaded = lab(&encoded).unwrap();
        assert_eq!(loaded, native);
        assert!(loaded.complete);
        assert!(loaded.pass);
    }
}
