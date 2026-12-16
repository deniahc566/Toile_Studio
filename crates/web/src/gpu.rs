//! The one WebGPU adapter and device of the app. Every canvas (the 2D pattern now, the 3D view
//! in ticket 12) and the cloth solver (ticket 13) use this device, so they can share buffers.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use wasm_bindgen::prelude::*;

use crate::console_error;

/// The GPU objects that the canvases share.
#[derive(Debug)]
pub(crate) struct GpuShared {
    pub(crate) instance: wgpu::Instance,
    pub(crate) adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
}

thread_local! {
    // wgpu needs a `Send` device-lost callback, so it cannot hold a JS function. It sets this
    // flag and calls the function that JavaScript gave with `Gpu.onLost`.
    static LOST: Cell<bool> = const { Cell::new(false) };
    static ON_LOST: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
}

/// WebGPU for the app. `await Gpu.init()` in JavaScript, once.
#[wasm_bindgen]
pub struct Gpu {
    pub(crate) shared: Rc<GpuShared>,
}

#[wasm_bindgen]
impl Gpu {
    /// Gets a WebGPU adapter and device. Throws an `Error` if the browser has no WebGPU, or
    /// gives no adapter or no device. Check `navigator.gpu` first for a clear message.
    pub async fn init() -> Result<Gpu, JsError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        // The cloth solver (ticket 13) runs on this device, so ask for the fast GPU.
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .map_err(|e| JsError::new(&format!("WebGPU gives no adapter: {e}")))?;
        // The WebGPU default limits work on every device (iPad included).
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("toile"),
                required_limits: wgpu::Limits::default(),
                ..Default::default()
            })
            .await
            .map_err(|e| JsError::new(&format!("WebGPU gives no device: {e}")))?;

        device.on_uncaptured_error(Arc::new(|error| {
            console_error(&format!("WebGPU error: {error}"));
        }));
        LOST.with(|lost| lost.set(false));
        // Any reason counts: the app never destroys the device, and Chrome also reports
        // "destroyed" when it cannot give a canvas texture to the device.
        device.set_device_lost_callback(|reason, message| {
            console_error(&format!(
                "The WebGPU device is lost ({reason:?}): {message}"
            ));
            LOST.with(|lost| lost.set(true));
            if let Some(callback) = ON_LOST.with(|f| f.borrow().clone()) {
                let _ = callback.call0(&JsValue::NULL);
            }
        });

        Ok(Gpu {
            shared: Rc::new(GpuShared {
                instance,
                adapter,
                device,
                queue,
            }),
        })
    }

    /// The largest canvas width or height, in device pixels.
    #[wasm_bindgen(getter, js_name = maxTextureDimension)]
    pub fn max_texture_dimension(&self) -> u32 {
        self.shared.device.limits().max_texture_dimension_2d
    }

    /// The adapter name and backend, for diagnostics.
    #[wasm_bindgen(getter)]
    pub fn adapter(&self) -> String {
        let info = self.shared.adapter.get_info();
        format!("{} ({:?})", info.name, info.backend)
            .trim()
            .to_owned()
    }

    /// True after the browser lost the device (driver reset, GPU process crash, memory
    /// pressure). Then the canvases cannot draw; reload the page.
    #[wasm_bindgen(getter)]
    pub fn lost(&self) -> bool {
        LOST.with(Cell::get)
    }

    /// Calls `callback` once if the device is lost.
    #[wasm_bindgen(js_name = onLost)]
    pub fn on_lost(&self, callback: js_sys::Function) {
        ON_LOST.with(|f| *f.borrow_mut() = Some(callback));
    }
}
