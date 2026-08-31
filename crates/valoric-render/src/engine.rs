//! The render engine — wgpu context, instance buffer, single-pass draw.

use std::mem;

use wgpu::util::DeviceExt;

use valoric_core::types::NodeInstance;

use crate::shader;

/// The camera/transform uniform uploaded per frame.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CameraUniform {
    pan: [f32; 2],
    zoom: f32,
    _pad: f32,
}

/// The render engine. Owns the GPU context and instance buffer.
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    render_pipeline: wgpu::RenderPipeline,
    instance_buffer: wgpu::Buffer,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    instance_capacity: usize,
    /// Node data on CPU side (mirror of GPU buffer).
    nodes: Vec<NodeInstance>,
    /// Dirty tracker: indices that need re-upload.
    dirty_min: usize,
    dirty_max: usize,
    camera: CameraUniform,
    /// Surface width in pixels.
    width: u32,
    /// Surface height in pixels.
    height: u32,
}

impl Renderer {
    /// Create a new renderer bound to a window surface.
    pub async fn new(window: std::sync::Arc<winit::window::Window>) -> Result<Self, RenderError> {
        let size = window.inner_size();

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());

        let surface = instance.create_surface(window)?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or(RenderError::NoAdapter)?;

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    label: Some("valoric-device"),
                    memory_hints: wgpu::MemoryHints::Performance,
                },
                None,
            )
            .await?;

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode: wgpu::PresentMode::Mailbox, // uncapped tear-free
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
        };
        surface.configure(&device, &config);

        // Camera uniform buffer
        let camera_uniform = CameraUniform {
            pan: [0.0, 0.0],
            zoom: 1.0,
            _pad: 0.0,
        };
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera-uniform"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
                label: Some("camera-bind-group-layout"),
            });

        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
            label: Some("camera-bind-group"),
        });

        // Shader
        let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("core-shader"),
            source: wgpu::ShaderSource::Wgsl(shader::CORE_SHADER.into()),
        });

        let render_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("render-pipeline-layout"),
                bind_group_layouts: &[&camera_bind_group_layout],
                push_constant_ranges: &[],
            });

        // Vertex buffer layout: one instanced buffer containing NodeInstance structs.
        // The vertex shader reads these per-instance attributes at locations 0-6.
        let instance_buffer_layout = wgpu::VertexBufferLayout {
            // NodeInstance: 4×vec4 + 3×u32 = 68 bytes
            array_stride: mem::size_of::<NodeInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // location 0: bounds (vec4)
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // location 1: color (vec4)
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // location 2: border_radii (vec4)
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // location 3: clip_rect (vec4)
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // location 4: z_index (u32)
                wgpu::VertexAttribute {
                    offset: 56,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Uint32,
                },
                // location 5: node_flags (u32)
                wgpu::VertexAttribute {
                    offset: 60,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Uint32,
                },
                // location 6: primitive_type (u32)
                wgpu::VertexAttribute {
                    offset: 64,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Uint32,
                },
                // Note: vertex shader location 5 (node_flags) is passed
                // through to fragment output location 7 (flags) in VertexOutput.
            ],
        };

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("render-pipeline"),
            layout: Some(&render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[instance_buffer_layout],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Instance buffer (starts with capacity for 256k nodes)
        let instance_capacity = 256_000;
        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instance-buffer"),
            size: (instance_capacity * mem::size_of::<NodeInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Ok(Self {
            surface,
            device,
            queue,
            config,
            render_pipeline,
            instance_buffer,
            camera_buffer,
            camera_bind_group,
            instance_capacity,
            nodes: Vec::new(),
            dirty_min: 0,
            dirty_max: 0,
            camera: camera_uniform,
            width: size.width,
            height: size.height,
        })
    }

    /// Load a full snapshot of nodes.
    pub fn load_snapshot(&mut self, nodes: Vec<NodeInstance>) {
        self.nodes = nodes;
        self.dirty_min = 0;
        self.dirty_max = self.nodes.len();
        self.ensure_capacity(self.nodes.len());
        self.upload_dirty();
    }

    /// Apply a patch of delta updates.
    pub fn apply_patch(&mut self, ops: &[valoric_core::patch::PatchOp]) {
        for op in ops {
            match op {
                valoric_core::patch::PatchOp::Bounds { id, val } => {
                    if *id < self.nodes.len() {
                        self.nodes[*id].bounds = *val;
                        self.mark_dirty(*id);
                    }
                }
                valoric_core::patch::PatchOp::Color { id, val } => {
                    if *id < self.nodes.len() {
                        self.nodes[*id].color = *val;
                        self.mark_dirty(*id);
                    }
                }
                valoric_core::patch::PatchOp::Visibility { id, visible } => {
                    if *id < self.nodes.len() {
                        if *visible {
                            self.nodes[*id].flags |= 1;
                        } else {
                            self.nodes[*id].flags &= !1;
                        }
                        self.mark_dirty(*id);
                    }
                }
            }
        }
        self.upload_dirty();
    }

    /// Update the camera (pan/zoom).
    pub fn set_camera(&mut self, pan_x: f32, pan_y: f32, zoom: f32) {
        self.camera.pan = [pan_x, pan_y];
        self.camera.zoom = zoom;
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::cast_slice(&[self.camera]));
    }

    /// Render one frame.
    pub fn render(&mut self) -> Result<(), RenderError> {
        let frame = self.surface.get_current_texture()?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame-encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.05,
                            b: 0.07,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            let visible_count = self.nodes.iter().filter(|n| n.is_visible()).count();
            if visible_count > 0 {
                // Upload dirty ranges before drawing
                self.upload_dirty();

                render_pass.set_pipeline(&self.render_pipeline);
                render_pass.set_bind_group(0, &self.camera_bind_group, &[]);
                // Instance buffer: stride = size_of<NodeInstance>, step per instance
                render_pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
                render_pass.draw(0..6, 0..visible_count as u32);
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
        Ok(())
    }

    /// Resize the surface.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.width = width;
            self.height = height;
        }
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    // --- Internal ---

    fn mark_dirty(&mut self, idx: usize) {
        if self.dirty_min > self.dirty_max {
            self.dirty_min = idx;
            self.dirty_max = idx;
        } else {
            self.dirty_min = self.dirty_min.min(idx);
            self.dirty_max = self.dirty_max.max(idx);
        }
    }

    fn upload_dirty(&mut self) {
        if self.dirty_min <= self.dirty_max && !self.nodes.is_empty() {
            let start = self.dirty_min;
            let end = (self.dirty_max + 1).min(self.nodes.len());
            let byte_start = start * mem::size_of::<NodeInstance>();
            let data = bytemuck::cast_slice(&self.nodes[start..end]);
            self.queue
                .write_buffer(&self.instance_buffer, byte_start as u64, data);
        }
        self.dirty_min = usize::MAX;
        self.dirty_max = 0;
    }

    fn ensure_capacity(&mut self, count: usize) {
        if count > self.instance_capacity {
            let new_capacity = count.next_power_of_two();
            self.instance_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instance-buffer"),
                size: (new_capacity * mem::size_of::<NodeInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instance_capacity = new_capacity;
        }
    }
}

#[derive(Debug)]
pub enum RenderError {
    NoAdapter,
    SurfaceError(wgpu::CreateSurfaceError),
    DeviceError(wgpu::RequestDeviceError),
    SurfaceLost(wgpu::SurfaceError),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoAdapter => write!(f, "No suitable GPU adapter found"),
            Self::SurfaceError(e) => write!(f, "Surface creation failed: {e}"),
            Self::DeviceError(e) => write!(f, "Device request failed: {e}"),
            Self::SurfaceLost(e) => write!(f, "Surface error: {e}"),
        }
    }
}

impl std::error::Error for RenderError {}

impl From<wgpu::CreateSurfaceError> for RenderError {
    fn from(e: wgpu::CreateSurfaceError) -> Self {
        Self::SurfaceError(e)
    }
}

impl From<wgpu::RequestDeviceError> for RenderError {
    fn from(e: wgpu::RequestDeviceError) -> Self {
        Self::DeviceError(e)
    }
}

impl From<wgpu::SurfaceError> for RenderError {
    fn from(e: wgpu::SurfaceError) -> Self {
        Self::SurfaceLost(e)
    }
}
