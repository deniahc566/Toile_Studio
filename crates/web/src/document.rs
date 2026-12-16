//! The project file for JavaScript: `engine.save()` gives the open project as a `.toile` file
//! (bytes), `engine.load(bytes)` opens one. The engine owns the format (`toile_engine`,
//! `document.rs`); the app only stores and moves the bytes. `engine.sample(key)` gives the file of a
//! sample project (ticket 16, `toile_engine::sample`).

use wasm_bindgen::prelude::*;

use crate::{Engine, to_js};

#[wasm_bindgen]
impl Engine {
    /// The open project as the bytes of a `.toile` file (UTF-8 JSON), or `undefined` if no
    /// project is open. No undo history and no UI state.
    pub fn save(&self) -> Option<Vec<u8>> {
        self.core.borrow().save()
    }

    /// Opens the bytes of a `.toile` file: they replace the open project and clear the undo
    /// history (not an undo step). Throws an `Error` if the file cannot open: its `message` is
    /// for the user, its `detail` (a string) for the console. Then the state does not change.
    #[wasm_bindgen(unchecked_return_type = "Snapshot")]
    pub fn load(&mut self, bytes: &[u8]) -> Result<JsValue, JsValue> {
        let result = self.core.borrow_mut().load(bytes);
        match result {
            Ok(snapshot) => to_js(&snapshot).map_err(JsValue::from),
            Err(error) => {
                let js = js_sys::Error::new(&error.to_string());
                js_sys::Reflect::set(&js, &"detail".into(), &error.detail().into())?;
                Err(js.into())
            }
        }
    }

    /// The bytes of a `.toile` file of the sample project `key` (`"bodice"`: a front and a back
    /// sewn at the shoulders and the sides), or `undefined` if there is no such sample. Open it
    /// with `load`. It does not change this engine.
    pub fn sample(&self, key: &str) -> Option<Vec<u8>> {
        toile_engine::sample::sample(key)
    }
}
