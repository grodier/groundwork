// The scene: pipeline, geometry and the commands that draw one frame.
use crate::Result;
use crate::gpu::{Buffer, Gpu, whole_image};
use ash::vk;
use glam::camera::rh;
use glam::{Mat4, Vec3, vec3};
use std::io::Cursor;

pub const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;

const SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cube.spv"));

/// Matches `PushData` in cube.slang.
#[repr(C)]
struct PushData {
    mvp: [f32; 16],
    color: [f32; 4],
}

// `'g` says a Renderer cannot outlive the Gpu it was made from; the compiler checks it.
pub struct Renderer<'g> {
    gpu: &'g Gpu,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    vertices: Buffer,
}

const VERTICES_PER_FACE: u32 = 6;

/// Two triangles for each face: the ground first, then the six sides of the cube.
fn geometry() -> Vec<Vec3> {
    let quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| [a, b, c, a, c, d];
    let mut v = Vec::new();

    let g = 3.0;
    v.extend(quad(
        vec3(-g, 0.0, -g),
        vec3(-g, 0.0, g),
        vec3(g, 0.0, g),
        vec3(g, 0.0, -g),
    ));

    // A 1x1x1 cube resting on y = 0. Corner bits: 1 = +x, 2 = top, 4 = +z.
    let corner = |i: u32| {
        vec3(
            if i & 1 != 0 { 0.5 } else { -0.5 },
            if i & 2 != 0 { 1.0 } else { 0.0 },
            if i & 4 != 0 { 0.5 } else { -0.5 },
        )
    };
    // top, bottom, front, back, right, left
    for [a, b, c, d] in [
        [2, 6, 7, 3],
        [0, 1, 5, 4],
        [4, 5, 7, 6],
        [1, 0, 2, 3],
        [5, 1, 3, 7],
        [0, 4, 6, 2],
    ] {
        v.extend(quad(corner(a), corner(b), corner(c), corner(d)));
    }
    v
}

impl<'g> Renderer<'g> {
    pub fn new(gpu: &'g Gpu, color_format: vk::Format) -> Result<Renderer<'g>> {
        let device = &gpu.device;
        unsafe {
            let points = geometry();
            let size = size_of_val(points.as_slice()) as u64;
            let vertices = gpu.create_buffer(size, vk::BufferUsageFlags::VERTEX_BUFFER)?;
            let mapped =
                device.map_memory(vertices.memory, 0, size, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(points.as_ptr(), mapped.cast(), points.len());
            device.unmap_memory(vertices.memory);

            let push_range = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
                .size(size_of::<PushData>() as u32)];
            let layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&push_range),
                None,
            )?;

            let code = ash::util::read_spv(&mut Cursor::new(SHADER))?;
            let module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)?;
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(module)
                    .name(c"vertexMain"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(module)
                    .name(c"fragmentMain"),
            ];

            let bindings = [vk::VertexInputBindingDescription::default()
                .stride(size_of::<Vec3>() as u32)
                .input_rate(vk::VertexInputRate::VERTEX)];
            let attributes =
                [vk::VertexInputAttributeDescription::default()
                    .format(vk::Format::R32G32B32_SFLOAT)];
            let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(&bindings)
                .vertex_attribute_descriptions(&attributes);
            let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            // Viewport and scissor are set per frame, so a resize keeps the pipeline.
            let viewport = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let dynamic =
                vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
            let raster = vk::PipelineRasterizationStateCreateInfo::default()
                .polygon_mode(vk::PolygonMode::FILL)
                .cull_mode(vk::CullModeFlags::NONE)
                .line_width(1.0);
            let multisample = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let depth = vk::PipelineDepthStencilStateCreateInfo::default()
                .depth_test_enable(true)
                .depth_write_enable(true)
                .depth_compare_op(vk::CompareOp::LESS);
            let blend_attachments = [vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(vk::ColorComponentFlags::RGBA)];
            let blend =
                vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachments);
            let color_formats = [color_format];
            let mut rendering = vk::PipelineRenderingCreateInfo::default()
                .color_attachment_formats(&color_formats)
                .depth_attachment_format(DEPTH_FORMAT);

            let info = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(&vertex_input)
                .input_assembly_state(&assembly)
                .viewport_state(&viewport)
                .dynamic_state(&dynamic)
                .rasterization_state(&raster)
                .multisample_state(&multisample)
                .depth_stencil_state(&depth)
                .color_blend_state(&blend)
                .layout(layout)
                .push_next(&mut rendering);
            let pipeline = device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[info], None)
                .map_err(|(_, error)| error)?[0];
            device.destroy_shader_module(module, None);

            Ok(Renderer {
                gpu,
                layout,
                pipeline,
                vertices,
            })
        }
    }

    /// Records the scene at time `t` (seconds) into `color` and `depth`.
    ///
    /// Leaves `color` in the COLOR_ATTACHMENT_OPTIMAL layout.
    pub fn record(
        &self,
        cmd: vk::CommandBuffer,
        color: (vk::Image, vk::ImageView),
        depth: (vk::Image, vk::ImageView),
        extent: vk::Extent2D,
        t: f32,
    ) {
        let device = &self.gpu.device;
        unsafe {
            // Both images are cleared, so their old contents can be thrown away (UNDEFINED).
            let depth_stages = vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS;
            let barriers = [
                vk::ImageMemoryBarrier2::default()
                    .image(color.0)
                    .subresource_range(whole_image(vk::ImageAspectFlags::COLOR))
                    // Same stage the submit waits on for the swapchain image.
                    .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                    .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                    .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL),
                vk::ImageMemoryBarrier2::default()
                    .image(depth.0)
                    .subresource_range(whole_image(vk::ImageAspectFlags::DEPTH))
                    // The previous frame used the same depth image.
                    .src_stage_mask(depth_stages)
                    .src_access_mask(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE)
                    .dst_stage_mask(depth_stages)
                    .dst_access_mask(
                        vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                            | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
                    )
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL),
            ];
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&barriers),
            );

            let sky = vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [0.45, 0.65, 0.85, 1.0],
                },
            };
            let far = vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: 1.0,
                    stencil: 0,
                },
            };
            let color_attachment = [vk::RenderingAttachmentInfo::default()
                .image_view(color.1)
                .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(sky)];
            let depth_attachment = vk::RenderingAttachmentInfo::default()
                .image_view(depth.1)
                .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::DONT_CARE)
                .clear_value(far);
            device.cmd_begin_rendering(
                cmd,
                &vk::RenderingInfo::default()
                    .render_area(extent.into())
                    .layer_count(1)
                    .color_attachments(&color_attachment)
                    .depth_attachment(&depth_attachment),
            );

            device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            device.cmd_bind_vertex_buffers(cmd, 0, &[self.vertices.buffer], &[0]);
            let viewport = vk::Viewport {
                x: 0.0,
                y: 0.0,
                width: extent.width as f32,
                height: extent.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            };
            device.cmd_set_viewport(cmd, 0, &[viewport]);
            device.cmd_set_scissor(cmd, 0, &[extent.into()]);

            let aspect = extent.width as f32 / extent.height as f32;
            // glam's Vulkan version handles y pointing down the screen (unlike OpenGL).
            let fov = 45f32.to_radians();
            let projection = rh::proj::vulkan::perspective(fov, aspect, 0.1, 100.0);
            let view = rh::view::look_at_mat4(vec3(0.0, 2.5, 5.0), vec3(0.0, 0.4, 0.0), Vec3::Y);
            let camera = projection * view;
            let spin = Mat4::from_rotation_y(t * 0.6);

            // The shader has one flat colour per draw, so each face is its own draw;
            // different shades are what make the cube read as a cube.
            let green = [0.25, 0.5, 0.2];
            self.draw_face(cmd, 0, camera, green, 1.0);
            let orange = [0.95, 0.55, 0.15];
            for (i, shade) in [1.0, 0.3, 0.8, 0.5, 0.65, 0.4].into_iter().enumerate() {
                self.draw_face(cmd, 1 + i as u32, camera * spin, orange, shade);
            }

            device.cmd_end_rendering(cmd);
        }
    }

    unsafe fn draw_face(
        &self,
        cmd: vk::CommandBuffer,
        face: u32,
        mvp: Mat4,
        rgb: [f32; 3],
        shade: f32,
    ) {
        let data = PushData {
            mvp: mvp.to_cols_array(),
            color: [rgb[0] * shade, rgb[1] * shade, rgb[2] * shade, 1.0],
        };
        unsafe {
            // ash takes push constants as raw bytes.
            let bytes =
                std::slice::from_raw_parts((&raw const data).cast::<u8>(), size_of::<PushData>());
            self.gpu.device.cmd_push_constants(
                cmd,
                self.layout,
                vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                0,
                bytes,
            );
            self.gpu
                .device
                .cmd_draw(cmd, VERTICES_PER_FACE, 1, face * VERTICES_PER_FACE, 0);
        }
    }
}

impl Drop for Renderer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.gpu.device.destroy_pipeline(self.pipeline, None);
            self.gpu.device.destroy_pipeline_layout(self.layout, None);
        }
        self.gpu.destroy_buffer(&self.vertices);
    }
}
