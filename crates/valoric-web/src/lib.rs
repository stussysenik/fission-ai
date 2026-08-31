//! valoric-web — WASM bridge for the Sovereign Microkernel Engine.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
// winit web platform support

use valoric_core::scenes;
use valoric_render::Renderer;

/// The web-facing renderer handle.
#[wasm_bindgen]
pub struct WebRenderer {
    renderer: Rc<RefCell<Renderer>>,
    #[allow(dead_code)]
    window: Arc<winit::window::Window>,
    #[allow(dead_code)]
    event_loop: winit::event_loop::EventLoop<()>,
    camera: Rc<RefCell<CameraState>>,
    stats: Rc<RefCell<FrameStats>>,
}

#[derive(Debug, Clone, Copy, Default)]
struct CameraState {
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    drag_start: Option<(f32, f32)>,
    drag_pan_start: Option<(f32, f32)>,
}

#[derive(Debug, Clone, Copy, Default)]
struct FrameStats {
    last_time: f64,
    frame_count: u32,
    fps: f64,
    frame_time_ms: f64,
}

#[wasm_bindgen]
impl WebRenderer {
    /// Create a new renderer bound to the given canvas element.
    #[wasm_bindgen(constructor)]
    pub async fn new(canvas: web_sys::HtmlCanvasElement) -> Result<WebRenderer, JsValue> {
        console_error_panic_hook::set_once();

        let event_loop = winit::event_loop::EventLoop::new()
            .map_err(|e| JsValue::from_str(&format!("Event loop error: {e}")))?;

        // Use the web platform extension to bind the canvas
        use winit::platform::web::WindowAttributesExtWebSys;
        let attrs = winit::window::WindowAttributes::default().with_canvas(Some(canvas.clone()));
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .map_err(|e| JsValue::from_str(&format!("Window build error: {e}")))?,
        );

        let mut renderer = Renderer::new(window.clone())
            .await
            .map_err(|e| JsValue::from_str(&format!("Renderer init error: {e}")))?;

        renderer.load_snapshot(scenes::grid_scene(500, 200, 20.0, 4.0));

        let renderer = Rc::new(RefCell::new(renderer));
        let camera = Rc::new(RefCell::new(CameraState::default()));
        let stats = Rc::new(RefCell::new(FrameStats::default()));

        // --- Mouse event listeners ---
        Self::setup_mouse_listeners(&canvas, &camera)?;

        // --- Animation frame loop (leaked intentionally to run forever) ---
        Self::start_anim_loop(renderer.clone(), camera.clone(), stats.clone());

        Ok(Self {
            renderer,
            window,
            event_loop,
            camera,
            stats,
        })
    }

    /// Load a scene by name.
    pub fn load_scene(&mut self, scene_name: &str) -> Result<(), JsValue> {
        let scene = match scene_name {
            "stress" | "grid" => scenes::grid_scene(500, 200, 20.0, 4.0),
            "scatter" => scenes::scatter_scene(50_000, 8000.0, 8000.0),
            "dashboard" => scenes::dashboard_scene(),
            "datagrid" => scenes::data_grid_scene(250, 200),
            _ => scenes::grid_scene(500, 200, 20.0, 4.0),
        };
        self.renderer.borrow_mut().load_snapshot(scene);
        Ok(())
    }

    #[wasm_bindgen(getter)]
    pub fn node_count(&self) -> usize {
        self.renderer.borrow().node_count()
    }

    #[wasm_bindgen(getter)]
    pub fn fps(&self) -> f64 {
        self.stats.borrow().fps
    }

    #[wasm_bindgen(getter)]
    pub fn frame_time_ms(&self) -> f64 {
        self.stats.borrow().frame_time_ms
    }

    #[wasm_bindgen(getter)]
    pub fn zoom(&self) -> f64 {
        self.camera.borrow().zoom as f64
    }

    pub fn pan(&self) -> Vec<f64> {
        let cam = self.camera.borrow();
        vec![cam.pan_x as f64, cam.pan_y as f64]
    }

    pub fn reset_camera(&self) {
        let mut cam = self.camera.borrow_mut();
        cam.pan_x = 0.0;
        cam.pan_y = 0.0;
        cam.zoom = 1.0;
    }

    // --- Internal ---

    fn setup_mouse_listeners(
        canvas: &web_sys::HtmlCanvasElement,
        camera: &Rc<RefCell<CameraState>>,
    ) -> Result<(), JsValue> {
        let canvas_el = canvas.clone();

        // Mouse down
        {
            let camera = camera.clone();
            let c = canvas_el.clone();
            let closure = Closure::wrap(Box::new(move |event: web_sys::MouseEvent| {
                let rect = c.get_bounding_client_rect();
                let x = event.client_x() as f32 - rect.left() as f32;
                let y = event.client_y() as f32 - rect.top() as f32;
                let mut cam = camera.borrow_mut();
                cam.drag_start = Some((x, y));
                cam.drag_pan_start = Some((cam.pan_x, cam.pan_y));
            }) as Box<dyn FnMut(_)>);
            canvas_el
                .add_event_listener_with_callback("mousedown", closure.as_ref().unchecked_ref())
                .map_err(|_| JsValue::from_str("mousedown listener failed"))?;
            closure.forget();
        }

        // Mouse move
        {
            let camera = camera.clone();
            let c = canvas_el.clone();
            let closure = Closure::wrap(Box::new(move |event: web_sys::MouseEvent| {
                let cam = camera.borrow();
                if let (Some((start_x, start_y)), Some((pan_start_x, pan_start_y))) =
                    (cam.drag_start, cam.drag_pan_start)
                {
                    let rect = c.get_bounding_client_rect();
                    let x = event.client_x() as f32 - rect.left() as f32;
                    let y = event.client_y() as f32 - rect.top() as f32;
                    drop(cam);
                    let mut cam = camera.borrow_mut();
                    cam.pan_x = pan_start_x + (x - start_x);
                    cam.pan_y = pan_start_y + (y - start_y);
                }
            }) as Box<dyn FnMut(_)>);
            canvas_el
                .add_event_listener_with_callback("mousemove", closure.as_ref().unchecked_ref())
                .map_err(|_| JsValue::from_str("mousemove listener failed"))?;
            closure.forget();
        }

        // Mouse up / leave
        for event_name in &["mouseup", "mouseleave"] {
            let camera = camera.clone();
            let closure = Closure::wrap(Box::new(move |_event: web_sys::MouseEvent| {
                let mut cam = camera.borrow_mut();
                cam.drag_start = None;
                cam.drag_pan_start = None;
            }) as Box<dyn FnMut(_)>);
            canvas_el
                .add_event_listener_with_callback(event_name, closure.as_ref().unchecked_ref())
                .map_err(|_| JsValue::from_str("mouse release listener failed"))?;
            closure.forget();
        }

        // Wheel zoom
        {
            let camera = camera.clone();
            let closure = Closure::wrap(Box::new(move |event: web_sys::WheelEvent| {
                event.prevent_default();
                let delta = event.delta_y();
                let mut cam = camera.borrow_mut();
                if delta > 0.0 {
                    cam.zoom /= 1.1;
                } else {
                    cam.zoom *= 1.1;
                }
                cam.zoom = cam.zoom.clamp(0.1, 50.0);
            }) as Box<dyn FnMut(_)>);
            canvas_el
                .add_event_listener_with_callback("wheel", closure.as_ref().unchecked_ref())
                .map_err(|_| JsValue::from_str("wheel listener failed"))?;
            closure.forget();
        }

        Ok(())
    }

    fn start_anim_loop(
        renderer: Rc<RefCell<Renderer>>,
        camera: Rc<RefCell<CameraState>>,
        stats: Rc<RefCell<FrameStats>>,
    ) {
        fn frame_step(
            renderer: Rc<RefCell<Renderer>>,
            camera: Rc<RefCell<CameraState>>,
            stats: Rc<RefCell<FrameStats>>,
        ) {
            let window = web_sys::window().expect("no window");

            // Update camera
            {
                let cam = camera.borrow();
                renderer.borrow_mut().set_camera(cam.pan_x, cam.pan_y, cam.zoom);
            }

            // Render
            let _ = renderer.borrow_mut().render();

            // Update stats
            {
                let mut s = stats.borrow_mut();
                let now = window.performance().unwrap().now();
                if s.last_time > 0.0 {
                    let dt = (now - s.last_time) / 1000.0;
                    if dt > 0.0001 {
                        s.frame_time_ms = dt * 1000.0;
                        s.fps = 1.0 / dt;
                    }
                    s.frame_count += 1;
                }
                s.last_time = now;
            }

            // Schedule next frame
            let cb = Closure::wrap(Box::new(move |_: f64| {
                frame_step(renderer.clone(), camera.clone(), stats.clone());
            }) as Box<dyn FnMut(f64)>);
            let _ = window.request_animation_frame(cb.as_ref().unchecked_ref());
            cb.forget();
        }

        frame_step(renderer, camera, stats);
    }
}

/// Initialize the WASM module.
#[wasm_bindgen(start)]
pub fn init() {
    console_error_panic_hook::set_once();
}
