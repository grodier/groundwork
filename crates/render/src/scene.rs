use std::{f32::consts::FRAC_PI_3, io::Cursor, mem::offset_of, rc::Rc};

use ash::{util::read_spv, vk};
use glam::{DQuat, DVec2, DVec3, EulerRot, Mat4, Quat, Vec3, Vec3Swizzles, camera::rh::proj};
use world::{Appearance, Entity};

use crate::{
    Result, WHOLE_IMAGE,
    gpu::{Buffer, Gpu, Image},
};

const SKY_LINEAR: [f32; 4] = [0.2423, 0.6172, 0.8308, 1.0];
const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;
/// In radians.
pub const VERTICAL_FIELD_OF_VIEW: f32 = FRAC_PI_3;
const NEAREST_METRES: f32 = 0.05;

pub struct Camera {
    pub position: DVec3,
    /// Radians left of -Z. Kept as an angle so that looking straight up or down still faces a way.
    pub yaw: f64,
    /// Radians above the horizon, from straight down at -π/2 to straight up at π/2.
    pub pitch: f64,
}

impl Camera {
    /// Straight up or down has no yaw of its own, so it gets 0, as if you'd tilted from -Z.
    pub fn looking_at(position: DVec3, target: DVec3) -> Result<Self> {
        let forward = (target - position)
            .try_normalize()
            .ok_or("The camera is at the very point it looks at, so it faces no direction.")?;
        let straight_up_or_down = forward.xz() == DVec2::ZERO;
        Ok(Self {
            position,
            yaw: if straight_up_or_down {
                0.0
            } else {
                f64::atan2(-forward.x, -forward.z)
            },
            pitch: f64::atan2(forward.y, forward.xz().length()),
        })
    }

    /// Turns the camera's own directions, where X is right, Y is up and -Z is ahead, into the
    /// world's.
    pub fn rotation(&self) -> DQuat {
        DQuat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }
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

pub struct SceneRenderer {
    gpu: Rc<Gpu>,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    box_corners: Buffer,
    box_indices: Buffer,
    box_index_count: u32,
}

pub struct PreparedFrame {
    clip_from_camera_relative: Mat4,
    boxes: Buffer,
    box_count: u32,
    extent: vk::Extent2D,
}

impl SceneRenderer {
    pub fn new(gpu: &Rc<Gpu>, color_format: vk::Format) -> Result<Self> {
        let (corners, indices) = one_metre_box_standing_on_origin();
        let mut this = Self {
            gpu: gpu.clone(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            box_corners: gpu.create_filled_buffer(&corners, vk::BufferUsageFlags::VERTEX_BUFFER)?,
            box_indices: gpu.create_filled_buffer(&indices, vk::BufferUsageFlags::INDEX_BUFFER)?,
            box_index_count: indices.len() as u32,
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
        let inputs_in_shader_order = [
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
        let inputs: Vec<_> = (0..)
            .zip(inputs_in_shader_order)
            .map(|(location, (buffer, format, offset))| {
                vk::VertexInputAttributeDescription::default()
                    .location(location)
                    .binding(buffer)
                    .format(format)
                    .offset(offset as u32)
            })
            .collect();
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
                        &vk::PipelineRasterizationStateCreateInfo::default()
                            .cull_mode(vk::CullModeFlags::BACK)
                            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
                            .line_width(1.0),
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

    pub fn create_depth_image(&self, extent: vk::Extent2D) -> Result<Image> {
        self.gpu.create_image(
            extent,
            DEPTH_FORMAT,
            vk::ImageAspectFlags::DEPTH,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
        )
    }

    /// Reuses the memory of a frame the graphics chip has finished with.
    pub fn prepare(
        &self,
        finished: Option<PreparedFrame>,
        entities: &[Entity],
        camera: &Camera,
        extent: vk::Extent2D,
    ) -> Result<PreparedFrame> {
        let mut boxes = Vec::with_capacity(entities.len());
        boxes.extend(
            entities
                .iter()
                .filter_map(|entity| match entity.appearance {
                    Appearance::Box {
                        size,
                        srgb_color: [red, green, blue],
                    } => {
                        debug_assert!(entity.rotation.is_normalized(), "{entity:?}");
                        Some(DrawnEntity {
                            position_from_camera: (entity.position - camera.position).as_vec3(),
                            rotation: entity.rotation.as_quat(),
                            size: size.as_vec3(),
                            srgb_color: [red, green, blue, 255],
                        })
                    }
                    Appearance::Model { .. } => None,
                }),
        );
        let buffer = match finished {
            Some(mut frame) if size_of_val(&boxes[..]) <= frame.boxes.byte_count => {
                frame.boxes.write(&boxes);
                frame.boxes
            }
            _ => self
                .gpu
                .create_filled_buffer(&boxes, vk::BufferUsageFlags::VERTEX_BUFFER)?,
        };
        Ok(PreparedFrame {
            clip_from_camera_relative: clip_from_camera_relative(camera, extent),
            boxes: buffer,
            box_count: boxes.len() as u32,
            extent,
        })
    }

    /// Leaves the colour image in `ATTACHMENT_OPTIMAL`. Frames can share `depth`, as each waits for
    /// the one before it.
    pub fn draw(
        &self,
        commands: vk::CommandBuffer,
        frame: &PreparedFrame,
        color: vk::Image,
        color_view: vk::ImageView,
        depth: &Image,
    ) {
        let device = &self.gpu.device;
        let depth_stages = vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
            | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS;
        let ready_to_draw = [
            vk::ImageMemoryBarrier2::default()
                .image(color)
                .subresource_range(WHOLE_IMAGE)
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .new_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL),
            vk::ImageMemoryBarrier2::default()
                .image(depth.handle)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::DEPTH,
                    ..WHOLE_IMAGE
                })
                .src_stage_mask(depth_stages)
                .src_access_mask(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE)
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
                        .image_view(color_view)
                        .image_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::CLEAR)
                        .store_op(vk::AttachmentStoreOp::STORE)
                        .clear_value(sky)])
                    .depth_attachment(
                        &vk::RenderingAttachmentInfo::default()
                            .image_view(depth.view)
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
                    .clip_from_camera_relative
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
                self.box_indices.handle,
                0,
                vk::IndexType::UINT32,
            );
            device.cmd_draw_indexed(commands, self.box_index_count, frame.box_count, 0, 0, 0);
            device.cmd_end_rendering(commands);
        }
    }
}

impl Drop for SceneRenderer {
    fn drop(&mut self) {
        unsafe {
            self.gpu.device.destroy_pipeline(self.pipeline, None);
            self.gpu.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}

fn clip_from_camera_relative(camera: &Camera, extent: vk::Extent2D) -> Mat4 {
    let aspect_ratio = extent.width as f32 / extent.height as f32;
    proj::vulkan::perspective_infinite_reverse(VERTICAL_FIELD_OF_VIEW, aspect_ratio, NEAREST_METRES)
        * Mat4::from_quat(camera.rotation().inverse().as_quat())
}

fn one_metre_box_standing_on_origin() -> (Vec<Corner>, Vec<u32>) {
    let (mut corners, mut indices) = (vec![], vec![]);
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
            indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
        }
    }
    (corners, indices)
}
