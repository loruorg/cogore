//! Lazy Path module. The worker build owns pack authority.
mod bootstrap;
mod chunks;
mod host;
use host::PathHost;
use wasm_bindgen::prelude::*;
fn failure(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}
#[wasm_bindgen]
pub struct WasmPathHost {
    inner: PathHost,
}
#[wasm_bindgen]
impl WasmPathHost {
    #[wasm_bindgen(constructor)]
    pub fn new(
        authority: &str,
        manifest: &[u8],
        index: &str,
        payload: &[u8],
        generation: u32,
    ) -> Result<Self, JsValue> {
        PathHost::new(authority, manifest, index, payload, generation)
            .map(|inner| Self { inner })
            .map_err(failure)
    }
    pub fn select_level(&mut self, level: &str) -> Result<(), JsValue> {
        self.inner.select_level(level).map_err(failure)
    }
    pub fn open(&mut self, level: &str, request: &str, path_set: &str) -> Result<String, JsValue> {
        self.inner.open(level, request, path_set).map_err(failure)
    }
    pub fn open_for_choice(
        &mut self,
        level: &str,
        request: &str,
        path_set: &str,
    ) -> Result<String, JsValue> {
        self.inner
            .open_for_choice(level, request, path_set)
            .map_err(failure)
    }
    #[wasm_bindgen(unchecked_return_type = "string")]
    pub fn run(&self, level: &str, request: &str, detail: &str) -> Result<JsValue, JsValue> {
        let output = OutputChunks::new();
        let mut writer = chunks::Utf8Chunks::new(|text| {
            output.push(text).map(|_| ()).map_err(|error| {
                std::io::Error::other(format!("Path output storage failed: {error:?}"))
            })
        })
        .map_err(failure)?;
        self.inner
            .write_run(level, request, detail, &mut writer)
            .map_err(failure)?;
        writer.finish().map_err(failure)?;
        output.join("")
    }
    /// Used only by the fixed checked grade loader.
    #[wasm_bindgen(unchecked_return_type = "string")]
    pub fn run_for_grade(&self, level: &str, request: &str) -> Result<JsValue, JsValue> {
        let output = OutputChunks::new();
        let mut writer = chunks::Utf8Chunks::new(|text| {
            output.push(text).map(|_| ()).map_err(|error| {
                std::io::Error::other(format!("Path output storage failed: {error:?}"))
            })
        })
        .map_err(failure)?;
        self.inner
            .write_run_for_grade(level, request, &mut writer)
            .map_err(failure)?;
        writer.finish().map_err(failure)?;
        output.join("")
    }
    #[wasm_bindgen(unchecked_return_type = "string")]
    pub fn command(&mut self, raw: &str) -> Result<JsValue, JsValue> {
        let output = OutputChunks::new();
        let mut writer = chunks::Utf8Chunks::new(|text| {
            output.push(text).map(|_| ()).map_err(|error| {
                std::io::Error::other(format!("Path output storage failed: {error:?}"))
            })
        })
        .map_err(failure)?;
        if self
            .inner
            .try_write_scrub(raw, &mut writer)
            .map_err(failure)?
        {
            writer.finish().map_err(failure)?;
            output.join("")
        } else {
            self.inner.command(raw).map(JsValue::from).map_err(failure)
        }
    }
}
#[wasm_bindgen]
pub fn sim_version() -> String {
    cogore_sim::SIM_VERSION.into()
}

// Standard JS storage receives only private, complete UTF-8 chunks. A failed
// write drops this array; the final string is visible only after join succeeds.
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = Array)]
    type OutputChunks;
    #[wasm_bindgen(constructor, js_class = Array)]
    fn new() -> OutputChunks;
    #[wasm_bindgen(method, catch)]
    fn push(this: &OutputChunks, value: &str) -> Result<u32, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn join(this: &OutputChunks, separator: &str) -> Result<JsValue, JsValue>;
}
