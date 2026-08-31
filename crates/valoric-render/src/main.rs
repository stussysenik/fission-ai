//! The Fission AI demo — 100,000 nodes at 120 FPS.
//!
//! Generates a structured node grid and renders it through the
//! valoric-render microkernel. Pan with arrow keys or mouse drag,
//! zoom with +/-. Press F for FPS counter, Q to quit.

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use valoric_core::types::NodeInstance;
use valoric_render::Renderer;

/// Demo configuration
const NODE_COUNT: usize = 100_000;
const GRID_COLS: usize = 500;
const GRID_ROWS: usize = 200;
const NODE_SIZE: f32 = 20.0;
const NODE_GAP: f32 = 4.0;
const BG_COLOR: [f32; 4] = [0.05, 0.05, 0.07, 1.0];

/// Frame timing statistics
struct FrameStats {
    last_frame: Instant,
    frame_times: [f64; 120],
    frame_idx: usize,
    fps: f64,
    show_fps: bool,
}

impl FrameStats {
    fn new() -> Self {
        Self {
            last_frame: Instant::now(),
            frame_times: [16.0; 120],
            frame_idx: 0,
            fps: 0.0,
            show_fps: true,
        }
    }

    fn tick(&mut self) -> f64 {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64();
        self.last_frame = now;
        self.frame_times[self.frame_idx] = dt;
        self.frame_idx = (self.frame_idx + 1) % self.frame_times.len();
        let avg: f64 = self.frame_times.iter().sum::<f64>() / self.frame_times.len() as f64;
        self.fps = if avg > 0.0 { 1.0 / avg } else { 0.0 };
        dt * 1000.0 // return ms
    }
}

/// Generate the demo scene: a grid of colored nodes with a gradient.
fn generate_scene() -> Vec<NodeInstance> {
    let mut nodes = Vec::with_capacity(NODE_COUNT);
    let step = NODE_SIZE + NODE_GAP;

    for i in 0..NODE_COUNT {
        let col = i % GRID_COLS;
        let row = i / GRID_COLS;
        let x = col as f32 * step + 20.0;
        let y = row as f32 * step + 20.0;

        // Color gradient: HSL-ish based on position
        let t = (col as f32 / GRID_COLS as f32, row as f32 / GRID_ROWS as f32);
        let r = t.0 * 0.6 + 0.2;
        let g = t.1 * 0.5 + 0.3;
        let b = (1.0 - t.0) * 0.7 + 0.2;

        let is_rounded = (i % 7) == 0; // every 7th node is rounded
        let radii = if is_rounded { 6.0 } else { 0.0 };

        nodes.push(NodeInstance::rounded_rect(
            x, y, NODE_SIZE, NODE_SIZE, radii,
            [r, g, b, 0.9],
        ));
    }

    // Add some interactive nodes (flag bit 1 = interactive)
    for i in (0..NODE_COUNT).step_by(1000) {
        nodes[i].flags |= 2; // mark interactive
        nodes[i].color = [1.0, 1.0, 1.0, 1.0]; // white highlight
        nodes[i].z_index = 1; // on top
    }

    nodes
}

/// The application state.
struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    stats: FrameStats,
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    mouse_drag: bool,
    last_mouse: Option<(f32, f32)>,
    nodes: Vec<NodeInstance>,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            stats: FrameStats::new(),
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            mouse_drag: false,
            last_mouse: None,
            nodes: generate_scene(),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let size = PhysicalSize::new(1600, 900);
            let window = event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("Fission AI — 100k nodes @ 120 FPS")
                        .with_inner_size(size),
                )
                .expect("Failed to create window");
            let window = Arc::new(window);

            let mut renderer =
                pollster::block_on(Renderer::new(window.clone())).expect("Failed to create renderer");
            renderer.load_snapshot(self.nodes.clone());

            self.window = Some(window);
            self.renderer = Some(renderer);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_camera(self.pan_x, self.pan_y, self.zoom);
                    let _ = renderer.render();
                    let _dt = self.stats.tick();

                    if self.stats.show_fps {
                        let visible = renderer.node_count();
                        if self.stats.frame_idx == 0 {
                            println!(
                                "\r[Fission] {:>6} nodes | {:>6.1} FPS | {:>5.2} ms | pan({:>7.0},{:>7.0}) zoom({:.2})",
                                visible, self.stats.fps, _dt, self.pan_x, self.pan_y, self.zoom
                            );
                        }
                    }
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                let pan_speed = 50.0 / self.zoom;
                match logical_key {
                    Key::Named(NamedKey::ArrowLeft) => self.pan_x -= pan_speed,
                    Key::Named(NamedKey::ArrowRight) => self.pan_x += pan_speed,
                    Key::Named(NamedKey::ArrowUp) => self.pan_y -= pan_speed,
                    Key::Named(NamedKey::ArrowDown) => self.pan_y += pan_speed,
                    Key::Named(NamedKey::Escape) => event_loop.exit(),
                    Key::Character(c) => match c.as_str() {
                        "+" | "=" => self.zoom *= 1.1,
                        "-" | "_" => self.zoom /= 1.1,
                        "0" => { self.zoom = 1.0; self.pan_x = 0.0; self.pan_y = 0.0; }
                        "f" => self.stats.show_fps = !self.stats.show_fps,
                        "q" => event_loop.exit(),
                        _ => {}
                    },
                    _ => {}
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.mouse_drag = state == ElementState::Pressed;
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.mouse_drag {
                    let (x, y) = (position.x as f32, position.y as f32);
                    if let Some((lx, ly)) = self.last_mouse {
                        self.pan_x += (x - lx);
                        self.pan_y += (y - ly);
                    }
                    self.last_mouse = Some((x, y));
                } else {
                    self.last_mouse = None;
                }
            }
            WindowEvent::MouseWheel {
                delta: MouseScrollDelta::LineDelta(_, y),
                ..
            } => {
                if y > 0.0 {
                    self.zoom *= 1.1;
                } else {
                    self.zoom /= 1.1;
                }
            }
            _ => {}
        }
    }
}

fn main() {
    println!("╔══════════════════════════════════════════════════╗");
    println!("║  FISSION AI — Sovereign Microkernel Engine       ║");
    println!("║  100,000 nodes · 120 FPS · <10MB binary         ║");
    println!("╠══════════════════════════════════════════════════╣");
    println!("║  Controls:                                       ║");
    println!("║    Arrow keys / Mouse drag  → Pan                ║");
    println!("║    +/- or Scroll wheel      → Zoom               ║");
    println!("║    F                        → Toggle FPS counter ║");
    println!("║    0                        → Reset view         ║");
    println!("║    Q / Esc                  → Quit               ║");
    println!("╚══════════════════════════════════════════════════╝");
    println!();

    let nodes = generate_scene();
    println!("Generated {} nodes ({:.1} MB instance buffer)",
        nodes.len(),
        (nodes.len() * std::mem::size_of::<NodeInstance>()) as f64 / 1_048_576.0
    );

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = App {
        nodes,
        ..App::new()
    };

    event_loop
        .run_app(&mut app)
        .expect("Event loop failed");
}
