use wgpu::util::DeviceExt;

use crate::utils;


// S P I N   U N I F O R M 
//
// object rotation
#[repr(C)]
// This is so we can store this in a buffer
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpinUniform {
    // We can't use cgmath with bytemuck directly, so we'll have
    // to convert the Matrix4 into a 4x4 f32 array
    model: [[f32; 4]; 4],
}

impl Default for SpinUniform {
    fn default() -> Self {
        Self::new()
    }
}

impl SpinUniform {
    // initialize
    pub fn new() -> Self {
        use cgmath::SquareMatrix;
        Self {
            model: cgmath::Matrix4::identity().into(),
        }
    }

    // create a buffer uniforn
    pub fn create_spin_uniform_buffer(&self, device: &wgpu::Device) -> wgpu::Buffer {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Spin Uniform Buffer"),
            contents: bytemuck::bytes_of(&[*self]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        })
    }

    pub fn update_from_angle(&mut self, angle: f32) {
        let rotation = cgmath::Matrix4::from_angle_y(cgmath::Rad(angle));

        self.model = rotation.into();
    }

    pub fn bind_group_for_spin_uniform(
        spin_uniform_buffer: &wgpu::Buffer,
        device: &wgpu::Device,
    ) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
        let spin_bind_group_layout =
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
                label: Some("spin_bind_group_layout"),
            });

        let spin_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &spin_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: spin_uniform_buffer.as_entire_binding(),
            }],
            label: Some("spin_bind_group"),
        });

        (spin_bind_group_layout, spin_bind_group)
    }
}

// S P I N 
pub struct Spin {
    angle: f32,
    speed: f32, // radians per second
}

impl Spin {
    pub fn new(speed: f32) -> Self {
        Self { angle: 0.0, speed }
    }

    pub fn update(&mut self, dt: f32) {
        self.angle += dt * self.speed;

        // Keep angle bounded
        if self.angle > std::f32::consts::TAU {
            self.angle -= std::f32::consts::TAU;
        }
    }

    pub fn angle(&self) -> f32 {
        self.angle
    }
}
// /
// / M I R R O R  P L A N E  U N I F O R M 
// / Mirror plane Uniform

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MirrorPlaneUniform {
    normal: [f32; 3], // normal: world-space mirror normal
    _pad1: f32,
    point: [f32; 3], // point: world-space point on the mirror plane
    _pad2: f32,
}

impl MirrorPlaneUniform {
    pub fn new(
        mirror_transform: &cgmath::Matrix4<f32>,
        local_normal: cgmath::Vector3<f32>,
    ) -> MirrorPlaneUniform {
        Self {
            normal: utils::normal_from_transform(mirror_transform, local_normal).into(),
            _pad1: 0.0,
            point: utils::point_from_transform(mirror_transform).into(),
            _pad2: 0.0,
        }
    }

    pub fn create_bind_group_layout(
        device: &wgpu::Device,
        mirror_plane_buffer: &wgpu::Buffer,
    ) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
        let mirror_plane_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("mirror_plane_bind_group_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: Some(
                            std::num::NonZeroU64::new(
                                std::mem::size_of::<MirrorPlaneUniform>() as u64
                            )
                            .unwrap(),
                        ),
                    },
                    count: None,
                }],
            });

        let mirror_plane_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mirror_plane_bind_group"),
            layout: &mirror_plane_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: mirror_plane_buffer.as_entire_binding(),
            }],
        });

        (mirror_plane_bind_group_layout, mirror_plane_bind_group)
    }

    pub fn mirror_plane_buffer(&self, device: &wgpu::Device) -> wgpu::Buffer {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Mirror Plane Buffer"),
            contents: bytemuck::cast_slice(&[*self]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        })
    }
}

// /
// / E D G E   B I N D G R O U P 


pub fn create_edge_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {

            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Edge Detection Bind Group Layout"),
                entries: &[
                    // Binding 0: The intermediate color texture scne (Color)
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        },
                        count: None,
                    },
                    // Binding 1: Shared Sampler (Linear/nonFiltering)
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                        count: None,
                    },
                    // Binding 2: Depth Texture (Special type for Depth)
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            // Depth textures have a unique sample type
                            sample_type: wgpu::TextureSampleType::Depth,
                        },
                        count: None,
                    },
                    // Binding 3: Normal Texture (Vectors)
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        },
                        count: None,
                    },
                ],
            })
}

// Bind group 
pub fn create_edge_bind_group(
    device: &wgpu::Device,
    edge_bind_group_layout: &wgpu::BindGroupLayout,
    color_texture_view: &wgpu::TextureView,
    edge_sampler: &wgpu::Sampler,
    depth_view: &wgpu::TextureView,
    normal_view: &wgpu::TextureView,
) -> wgpu::BindGroup {

    device.create_bind_group(&wgpu::BindGroupDescriptor {
        layout: &edge_bind_group_layout, 
        entries: &[

            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(color_texture_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(edge_sampler),
            },
            // Binding 2: The Depth Texture
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&depth_view),
            },
            // Binding 3: The Normal Texture
            // If using MSAA, this must be the RESOLVED normal texture view
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&normal_view),
            },
        ],
        label: Some("Edge Detection Bind Group"),
    })
}




// /
// /  C O L O R   T E X T U R E 
// /
// / Intermediate/offscreen texture 
pub struct ColorTexture {
    #[allow(unused)]
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl ColorTexture {
    pub fn create_color_texture(
            device: &wgpu::Device,
            config: &wgpu::SurfaceConfiguration,
            label: &str,
            sample_count: u32,
        ) 
        -> Self {

        let size = wgpu::Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
        };


        let usage = if sample_count == 1 {wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING} else {wgpu::TextureUsages::RENDER_ATTACHMENT};
        // This is your internal "canvas"
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count, 
            dimension: wgpu::TextureDimension::D2,
            // Use the same format as your surface (e.g., Bgra8UnormSrgb)
            format: config.format,
            //format: wgpu::TextureFormat::Rgba16Float,
            // USAGE IS KEY: 
            // RENDER_ATTACHMENT so we can draw to it in Pass 1.
            // TEXTURE_BINDING so the Edge Shader can read it in Pass 2.
            usage: usage,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        Self { texture, view }
    }
}