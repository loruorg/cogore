//! Grade module. Only the checked build loader can construct its executor.
#[path = "../../sim-path-wasm/src/bootstrap.rs"]
mod bootstrap;
use cogore_content::path::PathError;
use cogore_sim::labs::path::CheckedPathGradeHost;
use wasm_bindgen::prelude::*;
fn failure(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = Function)]
    pub type BuildExecutor;
    #[wasm_bindgen(method, catch, js_name = call)]
    fn execute(this: &BuildExecutor, context: &JsValue, request: &str) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen]
pub struct WasmPathGradeHost {
    inner: CheckedPathGradeHost,
}
#[wasm_bindgen]
impl WasmPathGradeHost {
    #[wasm_bindgen(constructor)]
    pub fn new(
        authority: &str,
        manifest: &[u8],
        index: &str,
        payload: &[u8],
        generation: u32,
        level: &str,
        execute: BuildExecutor,
    ) -> Result<Self, JsValue> {
        let pack = bootstrap::checked_pack(
            authority.as_bytes(),
            manifest,
            index.as_bytes(),
            payload,
            generation,
        )
        .map_err(failure)?;
        let inner = pack
            .grader_from_build(level, generation, move |request| {
                execute
                    .execute(&JsValue::UNDEFINED, request)
                    .map_err(|error| {
                        PathError::at("pathGrade", format!("The trusted engine failed: {error:?}"))
                    })?
                    .as_string()
                    .ok_or_else(|| {
                        PathError::at("pathGrade", "The trusted engine did not return text.")
                    })
            })
            .map_err(failure)?;
        Ok(Self { inner })
    }
    pub fn check_board(
        &self,
        level: &str,
        generation: u32,
        board: &str,
    ) -> Result<String, JsValue> {
        let checked = self
            .inner
            .check_board(level, generation, board.as_bytes())
            .map_err(failure)?;
        serde_json::to_string(&checked).map_err(failure)
    }
    pub fn grade(
        &self,
        level: &str,
        generation: u32,
        request: &str,
        answer: &str,
    ) -> Result<String, JsValue> {
        if answer.len() > cogore_content::path::MAX_PATH_INPUT_BYTES {
            return Err(failure("The answer exceeds its byte limit."));
        }
        let answer: Option<cogore_content::PlayerAnswer> =
            serde_json::from_str(answer).map_err(failure)?;
        let result = self
            .inner
            .grade(level, generation, request.as_bytes(), answer.as_ref())
            .map_err(failure)?
            .to_json()
            .map_err(failure)?;
        String::from_utf8(result).map_err(failure)
    }
}
#[wasm_bindgen]
pub fn sim_version() -> String {
    cogore_sim::SIM_VERSION.into()
}
