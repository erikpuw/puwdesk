use puwdesk::scene::{Scene, SceneUniform};
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use std::num::NonZeroIsize;
use wgpu::util::DeviceExt;

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    particle_pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    views: Vec<wgpu::TextureView>,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    binding: wgpu::BindGroup,
    pub adapter_name: String,
    pub frames: u64,
}

impl Renderer {
    /// HWND must outlive this surface; Wall drops its renderer before DestroyWindow.
    pub unsafe fn new(
        hwnd: isize,
        width: u32,
        height: u32,
        shared: Option<&Self>,
    ) -> Result<Self, String> {
        let instance = if let Some(r) = shared {
            r.instance.clone()
        } else {
            let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
            d.backends = wgpu::Backends::DX12;
            d.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
            d.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
            d.backend_options.dx12.agility_sdk = None;
            wgpu::Instance::new(d)
        };
        let handle = Win32WindowHandle::new(NonZeroIsize::new(hwnd).ok_or("Null HWND")?);
        // SAFETY: the native event loop owns HWND for the renderer's entire lifetime.
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(RawDisplayHandle::Windows(WindowsDisplayHandle::new())),
                raw_window_handle: RawWindowHandle::Win32(handle),
            })
        }
        .map_err(|e| e.to_string())?;
        let adapter = if let Some(r) = shared {
            r.adapter.clone()
        } else {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                ..Default::default()
            }))
            .map_err(|e| e.to_string())?
        };
        let adapter_name = adapter.get_info().name;
        let (device, queue) = if let Some(r) = shared {
            (r.device.clone(), r.queue.clone())
        } else {
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("PuwDesk"),
                memory_hints: wgpu::MemoryHints::Manual {
                    suballocated_device_memory_block_size: 4 * 1024 * 1024..8 * 1024 * 1024,
                },
                ..Default::default()
            }))
            .map_err(|e| e.to_string())?
        };
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or("Display is unsupported by the selected adapter")?;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&device, &config);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = if let Some(r) = shared {
            r.layout.clone()
        } else {
            let mut entries = vec![
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ];
            for binding in 2..6 {
                entries.push(wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                });
            }
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Garden layers"),
                entries: &entries,
            })
        };
        let views = if let Some(r) = shared {
            r.views.clone()
        } else {
            let layers: [&[u8]; 4] = [
                include_bytes!("../assets/scene/background.png"),
                include_bytes!("../assets/scene/island.png"),
                include_bytes!("../assets/scene/tree.png"),
                include_bytes!("../assets/scene/clouds.png"),
            ];
            let mut views = Vec::with_capacity(4);
            for data in layers {
                let image = image::load_from_memory_with_format(data, image::ImageFormat::Png)
                    .map_err(|e| e.to_string())?
                    .into_rgba8();
                let size = wgpu::Extent3d {
                    width: image.width(),
                    height: image.height(),
                    depth_or_array_layers: 1,
                };
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("Embedded illustration"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    image.as_raw(),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4 * image.width()),
                        rows_per_image: Some(image.height()),
                    },
                    size,
                );
                views.push(texture.create_view(&Default::default()));
            }
            views
        };
        let sampler = shared.map(|r| r.sampler.clone()).unwrap_or_else(|| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Illustration filtering"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Scene state"),
            contents: bytemuck::bytes_of(&Scene::new().uniform(width, height)),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Scene"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&views[3]),
                },
            ],
        });
        let (pipeline, particle_pipeline) = if let Some(r) =
            shared.filter(|r| r.config.format == config.format)
        {
            (r.pipeline.clone(), r.particle_pipeline.clone())
        } else {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Floating garden"),
                source: wgpu::ShaderSource::Wgsl(
                    include_str!("../assets/shaders/scene.wgsl").into(),
                ),
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Garden"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            let make = |vertex, fragment, blend| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Garden"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(vertex),
                        buffers: &[],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(fragment),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: config.format,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
            };
            (
                make("vs_main", "fs_main", None),
                make(
                    "vs_particle",
                    "fs_particle",
                    Some(wgpu::BlendState::ALPHA_BLENDING),
                ),
            )
        };
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(e.to_string());
        }
        Ok(Self {
            surface,
            instance,
            adapter,
            device,
            queue,
            config,
            pipeline,
            particle_pipeline,
            layout,
            views,
            sampler,
            uniform,
            binding,
            adapter_name,
            frames: 0,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&self.device, &self.config);
    }

    pub fn draw(&mut self, scene: &Scene) -> Result<(), String> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("Surface validation failed".into());
            }
        };
        let state: SceneUniform = scene.uniform(self.config.width, self.config.height);
        self.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&state));
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Garden"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.binding, &[]);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.particle_pipeline);
            pass.draw(0..6, 0..96);
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        self.frames += 1;
        Ok(())
    }
}
