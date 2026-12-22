//! The project file for JavaScript: `engine.save()` gives the open project as a `.toile` file
//! (bytes), `engine.load(bytes)` opens one. The engine owns the format (`toile_engine`,
//! `document.rs`); the app only stores and moves the bytes. `engine.sample(key, names)` gives the
//! file of a sample project (ticket 16, `toile_engine::sample`) with the names in the language of
//! the user (ticket 39).

use wasm_bindgen::prelude::*;

use crate::{Engine, message_error, to_js};

#[wasm_bindgen(typescript_custom_section)]
const SAMPLE_TYPES: &'static str = r#"
/** The names in a sample project, in the language of the user (ticket 39). */
export interface SampleNames {
  project: string;
  front: string;
  back: string;
}
"#;

#[wasm_bindgen]
impl Engine {
    /// The open project as the bytes of a `.toile` file (UTF-8 JSON), or `undefined` if no
    /// project is open. No undo history and no UI state.
    pub fn save(&self) -> Option<Vec<u8>> {
        self.core.borrow().save()
    }

    /// Opens the bytes of a `.toile` file: they replace the open project and clear the undo
    /// history (not an undo step). Throws an `Error` if the file cannot open: its `key` and
    /// `values` are the message for the user (ticket 39, the app's catalogs), its `message` and
    /// `detail` (a string) are for the console. Then the state does not change.
    #[wasm_bindgen(unchecked_return_type = "Snapshot")]
    pub fn load(&mut self, bytes: &[u8]) -> Result<JsValue, JsValue> {
        let result = self.core.borrow_mut().load(bytes);
        match result {
            Ok(snapshot) => {
                // Another project: its designs have no drape yet (v2 ticket 12).
                self.drapes.borrow_mut().clear();
                to_js(&snapshot).map_err(JsValue::from)
            }
            Err(error) => {
                let js = message_error(&error.message());
                js_sys::Reflect::set(&js, &"detail".into(), &error.detail().into())?;
                Err(js)
            }
        }
    }

    /// The bytes of a `.toile` file of the sample project `key` (`"bodice"`: a front and a back
    /// sewn at the shoulders and the sides) with these names, or `undefined` if there is no such
    /// sample. Open it with `load`. It does not change this engine. Throws if `names` is not a
    /// SampleNames.
    pub fn sample(
        &self,
        key: &str,
        #[wasm_bindgen(unchecked_param_type = "SampleNames")] names: JsValue,
    ) -> Result<Option<Vec<u8>>, JsError> {
        let names: toile_engine::sample::SampleNames = serde_wasm_bindgen::from_value(names)
            .map_err(|e| JsError::new(&format!("The sample names are not valid: {e}")))?;
        Ok(toile_engine::sample::sample(key, &names))
    }
}
