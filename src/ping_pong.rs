pub struct PingPongTexture {
   pub textures: [wgpu::Texture; 2],
   pub views: [wgpu::TextureView; 2],
   pub bind_groups: [wgpu::BindGroup; 2],
   pub index: usize,
}

pub fn create_pingpong_texture(
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
    sampler: &wgpu::Sampler,
    edge_bgl: &wgpu::BindGroupLayout,
) -> PingPongTexture {

    let make_texture = |label: &str| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: config.width.max(1),
                height: config.height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    };

    let tex_a = make_texture("pingpong A");
    let tex_b = make_texture("pingpong B");

    let view_a = tex_a.create_view(&Default::default());
    let view_b = tex_b.create_view(&Default::default());

    let make_bg = |view: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: edge_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
            label: Some("edge ping pong bind group"),
        })
    };

    let bg_a = make_bg(&view_a);
    let bg_b = make_bg(&view_b);

    PingPongTexture {
        textures: [tex_a, tex_b],
        views: [view_a, view_b],
        bind_groups: [bg_a, bg_b],
        index: 0,
    }
}

pub fn create_pingpong_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {

        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Edge Detection Bind Group Layout"),
        entries: &[
            // Binding 0: The rendered scene (Color)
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
            // Binding 1: Shared Sampler (Linear/Filtering)
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                count: None,
            },
            ],
    })
}