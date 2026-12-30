use std::{
    f32::consts::FRAC_PI_3,
    io::Cursor,
    mem::{offset_of, size_of},
};

use ash::{util::read_spv, vk};
use glam::{DVec3, Mat4, Quat, Vec3, Vec3Swizzles, camera::rh::proj, dcamera::rh::view};
use world::{Appearance, Entity};

use crate::{
    Result, SKY_LINEAR, WHOLE_IMAGE,
    gpu::{Buffer, Gpu, Image},
};

const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;
const VERTICAL_FIELD_OF_VIEW: f32 = FRAC_PI_3;
const NEAREST_METRES: f32 = 0.05;

pub struct Camera {
    pub position: DVec3,
    pub look_at: DVec3,
}

struct Corner {
    position: Vec3,
    normal: Vec3,
}

struct DrawnEntity {
    position_from_camera: Vec3,
    rotation: Quat,
    size: Vec3,
    srgb_color: [u8; 4],
}

pub struct SceneRenderer<'gpu> {
    gpu: &'gpu Gpu,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    box_corners: Buffer<'gpu>,
    box_triangles: Buffer<'gpu>,
    box_index_count: u32,
}

/// Everything one picture needs, which must outlive the commands that draw it.
pub struct Frame<'gpu> {
    clip_from_camera: Mat4,
    boxes: Buffer<'gpu>,
    box_count: u32,
    depth: Image<'gpu>,
    extent: vk::Extent2D,
}

impl<'gpu> SceneRenderer<'gpu> {
    pub fn new(gpu: &'gpu Gpu, color_format: vk::Format) -> Result<Self> {
        let (corners, triangles) = box_mesh();
        let mut this = Self {
            gpu,
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            box_corners: gpu.create_filled_buffer(&corners, vk::BufferUsageFlags::VERTEX_BUFFER)?,
            box_triangles: gpu
                .create_filled_buffer(&triangles, vk::BufferUsageFlags::INDEX_BUFFER)?,
            box_index_count: triangles.as_flattened().len() as u32,
        };
        let spirv = read_spv(&mut Cursor::new(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/scene.spv"
        ))))?;
        unsafe {
            this.layout = gpu.device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&[
                    vk::PushConstantRange::default()
                        .stage_flags(vk::ShaderStageFlags::VERTEX)
                        .size(size_of::<Mat4>() as u32),
                ]),
                None,
            )?;
            let shaders = gpu
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spirv), None)?;
            let pipeline = this.create_pipeline(shaders, color_format);
            gpu.device.destroy_shader_module(shaders, None);
            this.pipeline = pipeline?;
        }
        Ok(this)
    }

    fn create_pipeline(
        &self,
        shaders: vk::ShaderModule,
        color_format: vk::Format,
    ) -> Result<vk::Pipeline> {
        let stage = |stage, name| {
            vk::PipelineShaderStageCreateInfo::default()
                .stage(stage)
                .module(shaders)
                .name(name)
        };
        let stages = [
            stage(vk::ShaderStageFlags::VERTEX, c"vertex_main"),
            stage(vk::ShaderStageFlags::FRAGMENT, c"fragment_main"),
        ];

        const THREE_FLOATS: vk::Format = vk::Format::R32G32B32_SFLOAT;
        const FOUR_FLOATS: vk::Format = vk::Format::R32G32B32A32_SFLOAT;
        const FOUR_BYTES: vk::Format = vk::Format::R8G8B8A8_UNORM;
        // In the order `scene.slang` declares them, because Slang numbers them that way.
        let inputs = [
            (0, THREE_FLOATS, offset_of!(Corner, position)),
            (0, THREE_FLOATS, offset_of!(Corner, normal)),
            (
                1,
                THREE_FLOATS,
                offset_of!(DrawnEntity, position_from_camera),
            ),
            (1, FOUR_FLOATS, offset_of!(DrawnEntity, rotation)),
            (1, THREE_FLOATS, offset_of!(DrawnEntity, size)),
            (1, FOUR_BYTES, offset_of!(DrawnEntity, srgb_color)),
        ];
        let mut location = 0;
        let inputs = inputs.map(|(buffer, format, offset)| {
            let input = vk::VertexInputAttributeDescription::default()
                .location(location)
                .binding(buffer)
                .format(format)
                .offset(offset as u32);
            location += 1;
            input
        });
        let buffers = [
            vk::VertexInputBindingDescription::default()
                .binding(0)
                .stride(size_of::<Corner>() as u32)
                .input_rate(vk::VertexInputRate::VERTEX),
            vk::VertexInputBindingDescription::default()
                .binding(1)
                .stride(size_of::<DrawnEntity>() as u32)
                .input_rate(vk::VertexInputRate::INSTANCE),
        ];

        let pipeline = unsafe {
            self.gpu.device.create_graphics_pipelines(
                vk::PipelineCache::null(),
                &[vk::GraphicsPipelineCreateInfo::default()
                    .stages(&stages)
                    .vertex_input_state(
                        &vk::PipelineVertexInputStateCreateInfo::default()
                            .vertex_binding_descriptions(&buffers)
                            .vertex_attribute_descriptions(&inputs),
                    )
                    .input_assembly_state(
                        &vk::PipelineInputAssemblyStateCreateInfo::default()
                            .topology(vk::PrimitiveTopology::TRIANGLE_LIST),
                    )
                    .viewport_state(
                        &vk::PipelineViewportStateCreateInfo::default()
                            .viewport_count(1)
                            .scissor_count(1),
                    )
                    .rasterization_state(
                        &vk::PipelineRasterizationStateCreateInfo::default().line_width(1.0),
                    )
                    .multisample_state(
                        &vk::PipelineMultisampleStateCreateInfo::default()
                            .rasterization_samples(vk::SampleCountFlags::TYPE_1),
                    )
                    .depth_stencil_state(
                        &vk::PipelineDepthStencilStateCreateInfo::default()
                            .depth_test_enable(true)
                            .depth_write_enable(true)
                            .depth_compare_op(vk::CompareOp::GREATER),
                    )
                    .color_blend_state(
                        &vk::PipelineColorBlendStateCreateInfo::default()
                            .attachments(&[vk::PipelineColorBlendAttachmentState::default()
                                .color_write_mask(vk::ColorComponentFlags::RGBA)]),
                    )
                    .dynamic_state(
                        &vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[
                            vk::DynamicState::VIEWPORT,
                            vk::DynamicState::SCISSOR,
                        ]),
                    )
                    .layout(self.layout)
                    .push_next(
                        &mut vk::PipelineRenderingCreateInfo::default()
                            .color_attachment_formats(&[color_format])
                            .depth_attachment_format(DEPTH_FORMAT),
                    )],
                None,
            )
        };
        Ok(pipeline.map_err(|(_, error)| error)?[0])
    }

    pub fn prepare(
        &self,
        entities: &[Entity],
        camera: &Camera,
        extent: vk::Extent2D,
    ) -> Result<Frame<'gpu>> {
        let boxes: Vec<DrawnEntity> = entities
            .iter()
            .filter_map(|entity| match entity.appearance {
                Appearance::Box {
                    size,
                    srgb_color: [red, green, blue],
                } => Some(DrawnEntity {
                    position_from_camera: (entity.position - camera.position).as_vec3(),
                    rotation: entity.rotation.as_quat(),
                    size: size.as_vec3(),
                    srgb_color: [red, green, blue, 255],
                }),
                Appearance::Model { .. } => None,
            })
            .collect();
        Ok(Frame {
            clip_from_camera: clip_from_camera(camera, extent)?,
            boxes: self
                .gpu
                .create_filled_buffer(&boxes, vk::BufferUsageFlags::VERTEX_BUFFER)?,
            box_count: boxes.len() as u32,
            depth: self.gpu.create_image(
                extent,
                DEPTH_FORMAT,
                vk::ImageAspectFlags::DEPTH,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            )?,
            extent,
        })
    }

    /// Leaves `color` ready for more drawing.
    pub fn draw(&self, commands: vk::CommandBuffer, frame: &Frame, color: &Image) {
        let device = &self.gpu.device;
        let depth_stages = vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
            | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS;
        let ready_to_draw = [
            vk::ImageMemoryBarrier2::default()
                .image(color.handle)
                .subresource_range(WHOLE_IMAGE)
                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .new_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL),
            vk::ImageMemoryBarrier2::default()
                .image(frame.depth.handle)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::DEPTH,
                    ..WHOLE_IMAGE
                })
                .dst_stage_mask(depth_stages)
                .dst_access_mask(
                    vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                        | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
                )
                .new_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL),
        ];
        let sky = vk::ClearValue {
            color: vk::ClearColorValue {
                float32: SKY_LINEAR,
            },
        };
        let infinitely_far = vk::ClearValue {
            depth_stencil: vk::ClearDepthStencilValue {
                depth: 0.0,
                stencil: 0,
            },
        };
        let vk::Extent2D { width, height } = frame.extent;
        unsafe {
            device.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().image_memory_barriers(&ready_to_draw),
            );
            device.cmd_begin_rendering(
                commands,
                &vk::RenderingInfo::default()
                    .render_area(frame.extent.into())
                    .layer_count(1)
                    .color_attachments(&[vk::RenderingAttachmentInfo::default()
                        .image_view(color.view)
                        .image_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::CLEAR)
                        .store_op(vk::AttachmentStoreOp::STORE)
                        .clear_value(sky)])
                    .depth_attachment(
                        &vk::RenderingAttachmentInfo::default()
                            .image_view(frame.depth.view)
                            .image_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL)
                            .load_op(vk::AttachmentLoadOp::CLEAR)
                            .store_op(vk::AttachmentStoreOp::DONT_CARE)
                            .clear_value(infinitely_far),
                    ),
            );
            device.cmd_bind_pipeline(commands, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            device.cmd_set_viewport(
                commands,
                0,
                &[vk::Viewport::default()
                    .width(width as f32)
                    .height(height as f32)
                    .max_depth(1.0)],
            );
            device.cmd_set_scissor(commands, 0, &[frame.extent.into()]);
            device.cmd_push_constants(
                commands,
                self.layout,
                vk::ShaderStageFlags::VERTEX,
                0,
                frame
                    .clip_from_camera
                    .to_cols_array()
                    .map(f32::to_ne_bytes)
                    .as_flattened(),
            );
            device.cmd_bind_vertex_buffers(
                commands,
                0,
                &[self.box_corners.handle, frame.boxes.handle],
                &[0, 0],
            );
            device.cmd_bind_index_buffer(
                commands,
                self.box_triangles.handle,
                0,
                vk::IndexType::UINT32,
            );
            device.cmd_draw_indexed(commands, self.box_index_count, frame.box_count, 0, 0, 0);
            device.cmd_end_rendering(commands);
        }
    }
}

impl Drop for SceneRenderer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.gpu.device.destroy_pipeline(self.pipeline, None);
            self.gpu.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}

fn clip_from_camera(camera: &Camera, extent: vk::Extent2D) -> Result<Mat4> {
    let forward = (camera.look_at - camera.position)
        .try_normalize()
        .ok_or("The camera is at the very point it looks at, so it faces no direction.")?;
    let straight_up_or_down = forward.y.abs() == 1.0;
    let up = if straight_up_or_down {
        DVec3::NEG_Z
    } else {
        DVec3::Y
    };
    let view = view::look_to_quat(forward, up).as_quat();
    let aspect_ratio = extent.width as f32 / extent.height as f32;
    Ok(proj::vulkan::perspective_infinite_reverse(
        VERTICAL_FIELD_OF_VIEW,
        aspect_ratio,
        NEAREST_METRES,
    ) * Mat4::from_quat(view))
}

/// A box one metre each way, standing on the origin. Each triangle is three indices into the
/// corners.
fn box_mesh() -> (Vec<Corner>, Vec<[u32; 3]>) {
    let (mut corners, mut triangles) = (vec![], vec![]);
    for axis in Vec3::AXES {
        for normal in [axis, -axis] {
            let right = normal.yzx();
            let up = normal.cross(right);
            let first = corners.len() as u32;
            corners.extend(
                [-right - up, right - up, right + up, up - right].map(|corner| Corner {
                    position: (normal + corner + Vec3::Y) / 2.0,
                    normal,
                }),
            );
            triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
        }
    }
    (corners, triangles)
}
