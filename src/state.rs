use std::sync::Arc;

use instant::Instant;
use winit::{event_loop::ActiveEventLoop, keyboard::KeyCode, window::Window};

use crate::{camera::{Camera, CameraController, CameraUniform, bind_group_for_camera_uniform, create_camera_buffer}, depth_stencil::{self, StencilTexture}, extra::{ColorTexture, Spin, SpinUniform, create_edge_bind_group, create_edge_bind_group_layout}, model::{DrawModel, Instance, Model, create_instance_buffer}, pipeline::Pipeline, resources};


pub struct State {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub is_surface_configured: bool,
    pub render_pipeline: wgpu::RenderPipeline,
        is_paused: bool,
    pub diffuse_bind_group: wgpu::BindGroup,
    obj_model: Model,
    camera: Camera,
    camera_uniform: CameraUniform,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    camera_controller: CameraController,
    instances: Vec<Instance>,
    instance_buffer: wgpu::Buffer,
    last_frame: Instant,
    spin: Spin,
    spin_uniform: SpinUniform,
    spin_buffer: wgpu::Buffer,
    spin_bind_group: wgpu::BindGroup,
    depth_stencil: StencilTexture,
    stencil_pipeline: wgpu::RenderPipeline,
//    depth_texture: crate::texture::Texture,
    sample_count: u32,
    outline_pipeline: wgpu::RenderPipeline,
    normal_texture: crate::texture::Texture,
    normal_resolve_texture: crate::texture::Texture,
    color_texture: Option<ColorTexture>,
    edge_bind_group: Option<wgpu::BindGroup>,
    edge_pipeline:  wgpu::RenderPipeline,
    resolve_texture: Option<ColorTexture>,
    parallel_depth_texture: crate::texture::Texture,
    parallel_pass_pipeline: wgpu::RenderPipeline,
   // ping_pong_textures: ping_pong::PingPongTexture,
    pub window: Arc<Window>,


}




impl State {
    pub async fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let size = window.inner_size();

        // The instance is a handle to our GPU
        // BackendBit::PRIMARY => Vulkan + Metal + DX12 + Browser WebGPU
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            #[cfg(not(target_arch = "wasm32"))]
            backends: wgpu::Backends::PRIMARY,
            #[cfg(target_arch = "wasm32")]
            backends: wgpu::Backends::GL,
            ..Default::default()
        });

        // Surface
        let surface = instance.create_surface(window.clone())?;

        // Adapter

        let adapter = if cfg!(target_arch = "wasm32") {
            instance //  TODO select the most relevant adapter
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::default(),
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: false,
                })
                .await?
        } else {
            instance // TODO select the most relevant adapter
                .enumerate_adapters(wgpu::Backends::all())
                .await
                .into_iter()
                .find(|adapter| adapter.is_surface_supported(&surface))
                .ok_or(anyhow::anyhow!("No adapter found"))?
        };

        // Device & Queue
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                // WebGL doesn't support all of wgpu's features, so if
                // we're building for the web we'll have to disable some.
                required_limits: if cfg!(target_arch = "wasm32") {
                    wgpu::Limits::downlevel_webgl2_defaults()
                } else {
                    wgpu::Limits::default()
                },
                memory_hints: Default::default(),
                trace: wgpu::Trace::Off,
            })
            .await?;

        let surface_caps = surface.get_capabilities(&adapter);
        // Shader code in this tutorial assumes an sRGB surface texture. Using a different
        // one will result in all the colors coming out darker. If you want to support non
        // sRGB surfaces, you'll need to account for that when drawing to the frame.
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode: surface_caps.present_modes[0],
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        // /
        let sample_count: u32 = 4;

        // /  
        // /
        // / C U B E   M O D E L  

        //  Texture for Cube
        let url = "images/wgpu-logo.png";
        let diffuse_texture =
            crate::texture::Texture::get_texture_from_image(&device, &queue, url).await?;

        let (diffuse_bind_group_layout, diffuse_bind_group) =
            diffuse_texture.bind_group_for_texture(&device);  

        // Load Mesh for Cube
        let obj_model = resources::load_model(
            "models/cube.obj",
            &device,
            &queue,
            &diffuse_bind_group_layout,
        )
        .await
        .unwrap();

        // /
        // / I N S T A N C E S
        // /

        let instances = Instance::generate_instances();
        let instance_data = instances.iter().map(Instance::to_raw).collect::<Vec<_>>();
        let instance_buffer = create_instance_buffer(&device, &instance_data);

        // / C A M E R A
        // /
        let camera = Camera::new(
            // position the camera 1 unit up and 2 units back
            // +z is out of the screen
            (0.0, 1.0, 2.0),
            // have it look at the origin
            (0.0, 0.0, 0.0),
            // which way is "up"
            cgmath::Vector3::unit_y(),
            config.width as f32 / config.height as f32,
            45.0,
            0.1,
            100.0,
        );

        let mut camera_uniform = CameraUniform::new();
        camera_uniform.update_view_proj(&camera);

        let camera_buffer = create_camera_buffer(&camera_uniform, &device);
        let (camera_bind_group_layout, camera_bind_group) =
            bind_group_for_camera_uniform(&camera_buffer, &device);

        let camera_controller = CameraController::new(0.1);

        // / D E P T H   T E X T U R E 
        // /

        // let depth_texture = crate::texture::Texture::create_depth_texture(&device, &config, "depth_texture");



        // / S T E N C I L  T E X T U R E
        // /

        let depth_stencil = depth_stencil::StencilTexture::create_stencil_texture(
            &device,
            &config,
            "depth_stencil",
            sample_count,
        );
        
        //let depth_only_view = depth_stencil.create_depth_only_view("depth only view");

        // / N O R M A L  T E X T U R E 

        let normal_texture = crate::texture::Texture::create_normal_texture(
            &device,
            &config, 
            "normal texture",
            sample_count,
        );

        let normal_resolve_texture = crate::texture::Texture::create_normal_texture(
            &device,
            &config, 
            "normal resolve texture",
            1,
        );
        // / C O L O R  T E X T U R E 

        //let color_texture = ColorTexture::create_color_texture(&device, &config, "Color Texture", sample_count);
        let color_texture = None;
        // / D E P T H  P R E P A S S

        let parallel_depth_texture = crate::texture::Texture::create_depth_texture(&device, &config, "pre pass depth_texture");
    

        // / P O S T - P R O C E S S I N G  :  E D G E  D E T E C T I O N

        let edge_bind_group_layout = create_edge_bind_group_layout(&device);

        //let resolve_texture = ColorTexture::create_color_texture(&device, &config, "Color Resolve Texture", 1); 
        let resolve_texture = None;
        // let edge_color_view = if sample_count == 1 {&color_texture.view} else {&resolve_texture.view};
        // let edge_bind_group = create_edge_bind_group(
        //     &device, 
        //     &edge_bind_group_layout,
        //     &edge_color_view,
        //     &normal_resolve_texture.sampler,
        //     &parallel_depth_texture.view, 
        //     &normal_resolve_texture.view
        // );
        let edge_bind_group = None;
        // /  P I N G - P O N G  T E X T U R E 

/*         let ping_pong_bind_group_layout = create_pingpong_bind_group_layout(&device);
        let ping_pong_textures = create_pingpong_texture(
            &device,
            &config,
            &normal_texture.sampler,
            &ping_pong_bind_group_layout
        ) ;
 */
        // / S P I N

        let last_frame = Instant::now();
        let spin = Spin::new(1.5);
        let spin_uniform = SpinUniform::new();
        let spin_buffer = spin_uniform.create_spin_uniform_buffer(&device);
        let (spin_bind_group_layout, spin_bind_group) =
            SpinUniform::bind_group_for_spin_uniform(&spin_buffer, &device);

        // /
        // /      P I P E L I N E S
        // /

        // Pipeline
        let pipeline_struct = Pipeline::build_render_pipeline(
            &device,
            &config,
            sample_count,
            &diffuse_bind_group_layout,
            &camera_bind_group_layout,
            &spin_bind_group_layout,
        )?;
        let render_pipeline = pipeline_struct.pipeline;        

        // Stencil Pipeline
        let stencil_pipeline_struct =
            Pipeline::mask_render_pipeline(&device, &camera_bind_group_layout, &spin_bind_group_layout, sample_count)?;

        let stencil_pipeline = stencil_pipeline_struct.pipeline;


        // Outline Stencil pipeline

        let outline_pipeline_struct =
            Pipeline::outline_pipeline(&device, &config, &camera_bind_group_layout, &spin_bind_group_layout, sample_count)?;

        let outline_pipeline = outline_pipeline_struct.pipeline;

        // Edge pipeline 
        let edge_pipeline_struct =Pipeline::edge_pipeline(&device, &config, &edge_bind_group_layout)?;

        let edge_pipeline = edge_pipeline_struct.pipeline;

        // Parallel pipeline 

        let parallel_pass_pipeline_struct = Pipeline::parallel_depth_pipeline(&device, &diffuse_bind_group_layout, &camera_bind_group_layout, &spin_bind_group_layout)?;

        let parallel_pass_pipeline = parallel_pass_pipeline_struct.pipeline;


        Ok(Self {
            surface,
            device,
            queue,
            config,
            is_surface_configured: false,
            render_pipeline,
            is_paused: false,
            diffuse_bind_group,
            obj_model,
            instances,
            instance_buffer,
            camera,
            camera_uniform,
            camera_bind_group,
            camera_buffer,
            camera_controller,
            depth_stencil,
            stencil_pipeline,
            last_frame,
            spin,
            spin_uniform,
            spin_bind_group,
            spin_buffer,
            sample_count,
            outline_pipeline,
            normal_texture,
            normal_resolve_texture,
            color_texture,
            edge_bind_group,
            edge_pipeline,
            resolve_texture,
            parallel_depth_texture,
            parallel_pass_pipeline,
           // ping_pong_textures,
            window,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
                log::info!("Resize: {}x{}", width, height);

                if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.is_surface_configured = true;
            self.camera.aspect = width as f32 / height as f32;

            // This is a fix from chatgpt otherwise it only works for desktop not for browser.
            self.camera_uniform.update_view_proj(&self.camera);
            //self.depth_texture = crate::texture::Texture::create_depth_texture(&self.device, &self.config, "depth_texture");
            
            self.depth_stencil = depth_stencil::StencilTexture::create_stencil_texture(
                &self.device,
                &self.config,
                "depth_stencil",
                self.sample_count,
            );

            self.normal_texture = crate::texture::Texture::create_normal_texture(
                &self.device, 
                &self.config, 
                "normal_texture", 
                self.sample_count);

            self.normal_resolve_texture = crate::texture::Texture::create_normal_texture(
                &self.device,
                &self.config, 
                "normal resolve texture",
                1,
             );

            self.color_texture = Some(ColorTexture::create_color_texture(
                &self.device, 
                &self.config, 
                "Color Texture",
                self.sample_count));
            
            self.resolve_texture = Some(ColorTexture::create_color_texture(&self.device, &self.config, "Color Resolve Texture", 1)); 
            self.parallel_depth_texture = crate::texture::Texture::create_depth_texture(&self.device, &self.config, "pre pass depth_texture");

            let edge_bind_group_layout = create_edge_bind_group_layout(&self.device);
            
            let edge_color_view = if self.sample_count == 1 {&self.color_texture.as_ref().ok_or("Value not found").unwrap().view} else {&self.resolve_texture.as_ref().ok_or("Value not found").unwrap().view};

            self.edge_bind_group = Some(create_edge_bind_group(
                    &self.device, 
                    &edge_bind_group_layout,
                    &edge_color_view,
                    &self.normal_resolve_texture.sampler,
                    &self.parallel_depth_texture.view, 
                    &self.normal_resolve_texture.view
            ));

            // let ping_pong_bind_group_layout = create_pingpong_bind_group_layout(&self.device);

/*             self.ping_pong_textures = create_pingpong_texture(
                &self.device,
                &self.config,
                &self.normal_texture.sampler,
                &ping_pong_bind_group_layout
            ) ; */
        

        let edge_pipeline_struct = Pipeline::edge_pipeline(&self.device, &self.config, &edge_bind_group_layout).expect("failed to resize pipeline");

        self.edge_pipeline = edge_pipeline_struct.pipeline;

        } 
    }

    pub fn update(&mut self) {
                // Delta time
        let now = Instant::now();
        let mut dt = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;

        // Clamp for browser tab resume
        dt = dt.min(0.1);

        if !self.is_paused {

            // Update logic
            self.spin.update(dt);

            // Update GPU data
            self.spin_uniform.update_from_angle(self.spin.angle());

            self.queue.write_buffer(
                &self.spin_buffer,
                0,
                bytemuck::bytes_of(&[self.spin_uniform]),
            );
        }

        // Camera
        self.camera_controller.update_camera(&mut self.camera);
    }

    pub fn render(&mut self) -> Result<(), wgpu::SurfaceError> {

        self.window.request_redraw();

        log::info!("Render size: {}x{}", self.config.width, self.config.height);
        if self.config.width == 0 || self.config.height == 0 {
        return Ok(()); // skip frame
    }
        // We can't render unless the surface is configured
        if !self.is_surface_configured {
            return Ok(());
        }

        // Framebuffer / swapchain
        let output = self.surface.get_current_texture()?;

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());


        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        // Camera uniform normal mode (for non-reflected mode)

        self.camera_uniform.update_view_proj(&self.camera);

        // / W R I T E  C A M E R A  B U F F E R 

        self.queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::cast_slice(&[self.camera_uniform]),
        );

    
        // P A R A L L E L  P A S S - D E P T H   O N L Y 

        let mut parallel_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Depth Prepass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(
                wgpu::RenderPassDepthStencilAttachment {
                    view: &self.parallel_depth_texture.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }
            ),
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });

        parallel_pass.set_pipeline(&self.parallel_pass_pipeline);
        parallel_pass.set_bind_group(0, &self.diffuse_bind_group, &[]);
        parallel_pass.set_bind_group(1, &self.camera_bind_group, &[]);
        parallel_pass.set_bind_group(2, &self.spin_bind_group, &[]);
        parallel_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));

        parallel_pass.draw_mesh_instanced(&self.obj_model.meshes[0], 0..self.instances.len() as u32);       


        drop(parallel_pass);    
        // /
        //
        // S T E N C I L   P A S S
        //


        let mut stencil_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("stencil pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_stencil.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0),
                    store: wgpu::StoreOp::Store,
                }),
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        stencil_pass.set_stencil_reference(1);
        stencil_pass.set_pipeline(&self.stencil_pipeline);
        stencil_pass.set_bind_group(0, &self.camera_bind_group, &[]);
        stencil_pass.set_bind_group(1, &self.spin_bind_group, &[]);
        stencil_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));

        stencil_pass.draw_mesh_instanced(&self.obj_model.meshes[0], 0..self.instances.len() as u32);

        drop(stencil_pass);

        // /
        // /   O U T L I N E   S T E N C I L
        // /


        let outline_pass_color_attachments = 
            wgpu::RenderPassColorAttachment {
                    view: &self.color_texture.as_ref().ok_or(wgpu::SurfaceError::Lost)?.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color{ 
                            r: 0.67, 
                            g: 0.27, 
                            b: 0.15, 
                            a: 1. }),
                        store: wgpu::StoreOp::Store,
                    },
                };

        let outline_depth_stencil_attachment = wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_stencil.view,
              //  view: &self.depth_texture.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.), // <- clear depth again
                    store: wgpu::StoreOp::Store,
                }),

                stencil_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load, // <- keep mask
                store: wgpu::StoreOp::Store,
                }) ,
            };

        let mut outline_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("outline Pass"),
                color_attachments: &[Some(outline_pass_color_attachments)],
                depth_stencil_attachment: Some(outline_depth_stencil_attachment),
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
        });

        outline_pass.set_pipeline(&self.outline_pipeline);
        outline_pass.set_stencil_reference(1);
        outline_pass.set_bind_group(0, &self.camera_bind_group, &[]);
        outline_pass.set_bind_group(1, &self.spin_bind_group, &[]);
        outline_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));

        outline_pass.draw_mesh_instanced(&self.obj_model.meshes[0], 0..self.instances.len() as u32);

        drop(outline_pass);

        // /
        // T O T A L  S C E N E
        // /


        // Start Ping Pong Here 

        //let write_idx = self.ping_pong_textures.index;
        //let read_idx  = write_idx; // same texture this frame
        
        //let ping_pong_textures_view = &self.ping_pong_textures.views[write_idx];
        //
        let render_pass_color_attachments = if self.sample_count == 1 {
                wgpu::RenderPassColorAttachment {
                    view: &self.color_texture.as_ref().ok_or(wgpu::SurfaceError::Lost)?.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                }
        } else {
                wgpu::RenderPassColorAttachment {
                    view: &self.color_texture.as_ref().ok_or(wgpu::SurfaceError::Lost)?.view,
                    depth_slice: None,
                    resolve_target: Some(&self.resolve_texture.as_ref().ok_or(wgpu::SurfaceError::Lost)?.view),
                    //resolve_target: Some(&view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load, 
                        store: wgpu::StoreOp::Discard,
                    },
                }
            };
    

        let normal_color_attachments = if self.sample_count == 1 // 
           { 
                wgpu::RenderPassColorAttachment {
                    view: &self.normal_resolve_texture.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::RED),
                        store: wgpu::StoreOp::Store, // We need this for the next pass!
                    },
                }
            } else {
                wgpu::RenderPassColorAttachment {
                    view: &self.normal_texture.view,
                    depth_slice: None,
                    resolve_target: Some(&self.normal_resolve_texture.view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::RED),
                        store: wgpu::StoreOp::Store, 
                    },
                }
            };

        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Render Total Scene Pass"),
            color_attachments: &[Some(render_pass_color_attachments), Some(normal_color_attachments)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_stencil.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load, // <- Load from previous pass
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load, // <- keep mask
                store: wgpu::StoreOp::Store,
                }) ,
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
           
        });

        render_pass.set_pipeline(&self.render_pipeline);
        render_pass.set_stencil_reference(1);
        render_pass.set_bind_group(0, &self.diffuse_bind_group, &[]);
        render_pass.set_bind_group(1, &self.camera_bind_group, &[]);
        render_pass.set_bind_group(2, &self.spin_bind_group, &[]);
        render_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));

        render_pass.draw_mesh_instanced(&self.obj_model.meshes[0], 0..self.instances.len() as u32);

        drop(render_pass);


        //  E D G E  P A S S

        // Ping pong continues here

        //let ping_pong_texture_bind_group = &self.ping_pong_textures.bind_groups[read_idx];

        let mut edge_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view, // The actual scene - swapchain
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard },
                depth_slice: None,
            })],
            depth_stencil_attachment:  None,
            ..Default::default()
        });
        edge_pass.set_pipeline(&self.edge_pipeline);
        //edge_pass.set_bind_group(0, ping_pong_texture_bind_group, &[]);
        edge_pass.set_bind_group(0, &self.edge_bind_group, &[]); // Uses your textures
        edge_pass.draw(0..3, 0..1);
    
        drop(edge_pass);

        // submit will accept anything that implements IntoIter
        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();

        //self.ping_pong_textures.index ^= 1;

        Ok(())
    }

    pub fn handle_key(&mut self, event_loop: &ActiveEventLoop, code: KeyCode, is_pressed: bool) {
        match (code, is_pressed) {
            (KeyCode::Space, is_pressed) => {
                            if is_pressed
                            {self.is_paused = !self.is_paused;
                            self.last_frame = Instant::now();}
                        }
            (
                KeyCode::KeyW
                | KeyCode::ArrowUp
                | KeyCode::KeyA
                | KeyCode::ArrowLeft
                | KeyCode::KeyS
                | KeyCode::ArrowDown
                | KeyCode::KeyD
                | KeyCode::ArrowRight,
                is_pressed,
            ) => self.camera_controller.handle_key(code, is_pressed),
            (KeyCode::Escape, true) => event_loop.exit(),
            _ => {}
        }
    }
}