use std::rc::Rc;

use ash::vk;
use egui::{ClippedPrimitive, TextureId, epaint::ImageDelta};
use egui_ash_renderer::{
    DynamicRendering, Options, RenderMode, Renderer, allocator::DefaultAllocator,
};

use crate::{Result, WHOLE_IMAGE, gpu::Gpu};

pub struct TextRenderer {
    renderer: Renderer<DefaultAllocator>,
    gpu: Rc<Gpu>,
    new_font_image: Option<ImageDelta>,
    primitives: Vec<ClippedPrimitive>,
    pixels_per_point: f32,
}

impl TextRenderer {
    pub fn new(gpu: &Rc<Gpu>, color_format: vk::Format, frames_at_once: usize) -> Result<Self> {
        Ok(Self {
            renderer: Renderer::with_default_allocator(
                &gpu.vulkan.instance,
                gpu.physical,
                gpu.device.clone(),
                RenderMode::DynamicRendering(DynamicRendering {
                    color_attachment_format: color_format,
                    depth_attachment_format: None,
                    stencil_attachment_format: None,
                }),
                Options {
                    in_flight_frames: frames_at_once,
                    srgb_framebuffer: true,
                    ..Default::default()
                },
            )?,
            gpu: gpu.clone(),
            new_font_image: None,
            primitives: vec![],
            pixels_per_point: 1.0,
        })
    }

    pub fn set(
        &mut self,
        primitives: Vec<ClippedPrimitive>,
        new_font_image: Option<ImageDelta>,
        pixels_per_point: f32,
    ) {
        self.primitives = primitives;
        self.new_font_image = new_font_image.or(self.new_font_image.take());
        self.pixels_per_point = pixels_per_point;
    }

    /// Call this before recording a frame. A new font image waits for every earlier frame to finish,
    /// as they may still use the old one.
    pub fn upload_font_image(&mut self) -> Result<()> {
        if let Some(image) = self.new_font_image.take() {
            self.renderer.set_texture(
                self.gpu.queue,
                self.gpu.command_pool,
                TextureId::default(),
                &image,
            )?;
        }
        Ok(())
    }

    /// Draws on top of a colour image in `ATTACHMENT_OPTIMAL`, and leaves it there. Call this once
    /// for each frame sent to the graphics chip, as every call moves on to the next frame's memory.
    pub fn draw(
        &mut self,
        commands: vk::CommandBuffer,
        color: vk::Image,
        color_view: vk::ImageView,
        extent: vk::Extent2D,
    ) -> Result<()> {
        let device = &self.gpu.device;
        let ready_to_draw = [vk::ImageMemoryBarrier2::default()
            .image(color)
            .subresource_range(WHOLE_IMAGE)
            .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .dst_access_mask(
                vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            )
            .old_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL)];
        unsafe {
            device.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().image_memory_barriers(&ready_to_draw),
            );
            device.cmd_begin_rendering(
                commands,
                &vk::RenderingInfo::default()
                    .render_area(extent.into())
                    .layer_count(1)
                    .color_attachments(&[vk::RenderingAttachmentInfo::default()
                        .image_view(color_view)
                        .image_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::LOAD)
                        .store_op(vk::AttachmentStoreOp::STORE)]),
            );
            self.renderer
                .cmd_draw(commands, extent, self.pixels_per_point, &self.primitives)?;
            device.cmd_end_rendering(commands);
        }
        Ok(())
    }
}
