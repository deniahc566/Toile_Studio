//! The graphics API of the app (ticket 40): WebGPU when the browser has it, else WebGL2 through
//! wgpu's GL backend.
//!
//! - WebGPU: one adapter and device for every canvas (the 2D pattern, the 3D view) and the cloth
//!   solver (ticket 13), so they can share buffers.
//! - WebGL2: a wgpu device is tied to the WebGL2 context of the canvas it came from (the GL
//!   backend gives an adapter only for a surface, and draws a surface's frames with its device's
//!   context). So each canvas opens its own adapter and device from its own context
//!   ([`Gpu::for_canvas`]). The 2D and 3D canvases share no GPU resource, so nothing is made
//!   twice; WebGL2 has no compute, so there is no GPU solver to share either.
//!
//! JavaScript chooses (`app/src/wasm-gpu.ts`): `Gpu.init()` (WebGPU) first, `Gpu.initWebGl2()`
//! when the browser has no `navigator.gpu` or WebGPU gives no adapter or device.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use wasm_bindgen::prelude::*;

use crate::console_error;

/// The graphics API that the canvases draw with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Api {
    WebGpu,
    WebGl2,
}

impl Api {
    /// The name that JavaScript gets (`Gpu.api`).
    pub(crate) fn name(self) -> &'static str {
        match self {
            Api::WebGpu => "webgpu",
            Api::WebGl2 => "webgl2",
        }
    }
}

/// The GPU objects of a canvas: with WebGPU the one device of the app, with WebGL2 the canvas's
/// own.
#[derive(Debug)]
pub(crate) struct GpuShared {
    pub(crate) api: Api,
    pub(crate) adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
}

impl GpuShared {
    /// True if the cloth simulates on the CPU, in the cloth worker (ticket 41): WebGL2 has no
    /// compute shaders.
    pub(crate) fn cpu_solver(&self) -> bool {
        self.api == Api::WebGl2
    }
}

thread_local! {
    // wgpu needs a `Send` device-lost callback, so it cannot hold a JS function. It sets this
    // flag and calls the function that JavaScript gave with `Gpu.onLost`.
    static LOST: Cell<bool> = const { Cell::new(false) };
    static ON_LOST: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
}

#[derive(Debug)]
enum Opened {
    /// The one WebGPU device, and the instance that makes the canvases' surfaces.
    WebGpu {
        instance: wgpu::Instance,
        shared: Rc<GpuShared>,
    },
    /// WebGL2 works here (a probe canvas gave an adapter and a device); each canvas opens its own.
    WebGl2 {
        instance: wgpu::Instance,
        max_texture: u32,
        adapter: String,
    },
}

/// The graphics API of the app. In JavaScript: `await Gpu.init()` (WebGPU) or
/// `Gpu.initWebGl2()`, once.
#[wasm_bindgen]
pub struct Gpu {
    opened: Opened,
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
            opened: Opened::WebGpu {
                instance,
                shared: Rc::new(GpuShared {
                    api: Api::WebGpu,
                    adapter,
                    device,
                    queue,
                }),
            },
        })
    }

    /// WebGL2 through wgpu's GL backend, for a browser without WebGPU (Safari 17). Opens an
    /// adapter and a device on a canvas that is not on the page, to check that they work and to
    /// read the limits, then lets that context go; each canvas then opens its own. Throws an
    /// `Error` whose `name` is "NoWebGl2" if the browser gives no WebGL2 context, or another
    /// `Error` if wgpu cannot use the context.
    #[wasm_bindgen(js_name = initWebGl2)]
    pub fn init_webgl2() -> Result<Gpu, JsValue> {
        let instance = webgl2_instance();
        let canvas = probe_canvas().map_err(JsValue::from)?;
        if !has_webgl2(&canvas) {
            let error = js_sys::Error::new("This browser gives no WebGL2 context.");
            error.set_name("NoWebGl2");
            return Err(error.into());
        }
        let (shared, surface) = open_webgl2(&instance, canvas.clone()).map_err(JsValue::from)?;
        let max_texture = shared.device.limits().max_texture_dimension_2d;
        let adapter = adapter_name(&shared.adapter);
        drop(surface);
        drop(shared);
        lose_context(&canvas);
        Ok(Gpu {
            opened: Opened::WebGl2 {
                instance,
                max_texture,
                adapter,
            },
        })
    }

    /// The graphics API: "webgpu" or "webgl2".
    #[wasm_bindgen(getter, unchecked_return_type = "\"webgpu\" | \"webgl2\"")]
    pub fn api(&self) -> String {
        match self.opened {
            Opened::WebGpu { .. } => Api::WebGpu,
            Opened::WebGl2 { .. } => Api::WebGl2,
        }
        .name()
        .to_owned()
    }

    /// The largest canvas width or height, in device pixels.
    #[wasm_bindgen(getter, js_name = maxTextureDimension)]
    pub fn max_texture_dimension(&self) -> u32 {
        match &self.opened {
            Opened::WebGpu { shared, .. } => shared.device.limits().max_texture_dimension_2d,
            Opened::WebGl2 { max_texture, .. } => *max_texture,
        }
    }

    /// The adapter name and backend, for diagnostics.
    #[wasm_bindgen(getter)]
    pub fn adapter(&self) -> String {
        match &self.opened {
            Opened::WebGpu { shared, .. } => adapter_name(&shared.adapter),
            Opened::WebGl2 { adapter, .. } => adapter.clone(),
        }
    }

    /// True after the browser lost the WebGPU device (driver reset, GPU process crash, memory
    /// pressure). Then the canvases cannot draw; reload the page. (A lost WebGL2 context fires
    /// `webglcontextlost` on its canvas.)
    #[wasm_bindgen(getter)]
    pub fn lost(&self) -> bool {
        LOST.with(Cell::get)
    }

    /// Calls `callback` once if the WebGPU device is lost.
    #[wasm_bindgen(js_name = onLost)]
    pub fn on_lost(&self, callback: js_sys::Function) {
        ON_LOST.with(|f| *f.borrow_mut() = Some(callback));
    }
}

impl Gpu {
    /// The device and a surface for `canvas`: with WebGPU the app's one device, with WebGL2 a
    /// device of the canvas's own context.
    pub(crate) fn for_canvas(
        &self,
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<(Rc<GpuShared>, wgpu::Surface<'static>), JsError> {
        match &self.opened {
            Opened::WebGpu { instance, shared } => {
                Ok((shared.clone(), canvas_surface(instance, canvas)?))
            }
            Opened::WebGl2 { instance, .. } => open_webgl2(instance, canvas),
        }
    }
}

fn adapter_name(adapter: &wgpu::Adapter) -> String {
    let info = adapter.get_info();
    format!("{} ({:?})", info.name, info.backend)
        .trim()
        .to_owned()
}

fn webgl2_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::GL,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

/// An adapter and a device on `canvas`'s WebGL2 context, and the canvas's surface.
fn open_webgl2(
    instance: &wgpu::Instance,
    canvas: web_sys::HtmlCanvasElement,
) -> Result<(Rc<GpuShared>, wgpu::Surface<'static>), JsError> {
    let surface = canvas_surface(instance, canvas)?;
    // The GL backend answers at once (its futures are ready); nothing waits.
    let adapter = now(instance.request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..Default::default()
    }))
    .map_err(|e| JsError::new(&format!("WebGL2 gives no adapter: {e}")))?;
    // All that the adapter has: the WebGL2 defaults would clamp canvases to 2048 px.
    let (device, queue) = now(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("toile webgl2"),
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .map_err(|e| JsError::new(&format!("WebGL2 gives no device: {e}")))?;
    device.on_uncaptured_error(Arc::new(|error| {
        console_error(&format!("WebGL2 error: {error}"));
    }));
    Ok((
        Rc::new(GpuShared {
            api: Api::WebGl2,
            adapter,
            device,
            queue,
        }),
        surface,
    ))
}

/// The output of a future that is ready at its first poll (wgpu's GL backend). A future that is
/// not ready is an error: the GL backend never waits.
fn now<T, E: std::fmt::Display>(future: impl Future<Output = Result<T, E>>) -> Result<T, String> {
    let mut future = std::pin::pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(result) => result.map_err(|e| e.to_string()),
        Poll::Pending => Err("the GL backend did not answer at once".to_owned()),
    }
}

/// A surface on `canvas`. Canvases are only in the browser (wasm32); native builds (clippy,
/// `cargo test`) compile this crate without them.
#[cfg(target_arch = "wasm32")]
fn canvas_surface(
    instance: &wgpu::Instance,
    canvas: web_sys::HtmlCanvasElement,
) -> Result<wgpu::Surface<'static>, JsError> {
    instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
        .map_err(|e| JsError::new(&format!("The canvas cannot draw: {e}")))
}

#[cfg(not(target_arch = "wasm32"))]
fn canvas_surface(
    _instance: &wgpu::Instance,
    _canvas: web_sys::HtmlCanvasElement,
) -> Result<wgpu::Surface<'static>, JsError> {
    Err(JsError::new("Canvases need the browser (wasm32)."))
}

/// A canvas that is not on the page, for the WebGL2 probe.
fn probe_canvas() -> Result<web_sys::HtmlCanvasElement, JsError> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| JsError::new("WebGL2 needs a page (no document)."))?;
    document
        .create_element("canvas")
        .map_err(|_| JsError::new("Cannot make a canvas."))?
        .dyn_into()
        .map_err(|_| JsError::new("Cannot make a canvas."))
}

/// True if the canvas gives a WebGL2 context (the context stays on the canvas for wgpu).
fn has_webgl2(canvas: &web_sys::HtmlCanvasElement) -> bool {
    matches!(canvas.get_context("webgl2"), Ok(Some(_)))
}

/// Lets the probe's WebGL2 context go at once (browsers keep only a few contexts per page).
fn lose_context(canvas: &web_sys::HtmlCanvasElement) {
    let Ok(Some(context)) = canvas.get_context("webgl2") else {
        return;
    };
    let get_extension = js_sys::Reflect::get(&context, &"getExtension".into())
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok());
    let extension = get_extension
        .and_then(|f| f.call1(&context, &"WEBGL_lose_context".into()).ok())
        .filter(|e| e.is_object());
    if let Some(extension) = extension
        && let Some(lose) = js_sys::Reflect::get(&extension, &"loseContext".into())
            .ok()
            .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
    {
        let _ = lose.call0(&extension);
    }
}
