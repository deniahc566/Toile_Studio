//! The bridge from JavaScript to the Toile engine (wasm-bindgen, `--target web`).
//!
//! JavaScript gives a `Command` as a plain object and gets a `Snapshot` back as a plain
//! object (serde-wasm-bindgen, JSON-compatible). The engine itself stays free of web code.
//! Later this crate also owns the WebGPU canvases (wgpu).

use serde::Serialize;
use toile_engine::Command;
use wasm_bindgen::prelude::*;

// The TypeScript side of the wire format. Keep it equal to the serde shape of
// `toile_engine::Command` and `toile_engine::Snapshot`; the engine tests pin that shape.
#[wasm_bindgen(typescript_custom_section)]
const PROTOCOL: &'static str = r#"
/** A request to change the engine state. See toile_engine::Command. */
export type Command = { type: "newProject" };

/** A read-only copy of the engine state after a command. See toile_engine::Snapshot. */
export interface Snapshot {
  /** Increases by one for each command that the engine applies. */
  revision: number;
  /** The open project, or null before the first newProject. */
  project: ProjectSnapshot | null;
}

export interface ProjectSnapshot {
  name: string;
  pieceCount: number;
}
"#;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(message: &str);
}

/// Writes Rust panics to the browser console. Without this, a panic shows only as
/// "unreachable executed".
#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| console_error(&info.to_string())));
}

/// One Toile engine. `new Engine()` in JavaScript.
#[wasm_bindgen]
#[derive(Default)]
pub struct Engine {
    core: toile_engine::Engine,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Engine {
        Engine::default()
    }

    /// The current state.
    #[wasm_bindgen(unchecked_return_type = "Snapshot")]
    pub fn snapshot(&self) -> Result<JsValue, JsError> {
        to_js(&self.core.snapshot())
    }

    /// Applies one command and returns the snapshot after it. Throws an `Error` if the
    /// value is not a valid command; then the state does not change.
    #[wasm_bindgen(unchecked_return_type = "Snapshot")]
    pub fn dispatch(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Command")] command: JsValue,
    ) -> Result<JsValue, JsError> {
        let command: Command = serde_wasm_bindgen::from_value(command)
            .map_err(|e| JsError::new(&format!("The engine cannot read the command: {e}")))?;
        to_js(&self.core.apply(command))
    }
}

fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsError> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|e| JsError::new(&e.to_string()))
}
