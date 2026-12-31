use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use ash::vk;
use world::Entity;

use crate::{
    Result, WHOLE_IMAGE,
    gpu::{Gpu, Image, ValidationMessages, Vulkan},
    graphics_timer::GraphicsTimer,
    scene::{Camera, PreparedFrame, SceneRenderer},
};

pub struct Picture {
    pub rgba_pixels: Vec<u8>,
    pub driver: String,
}

/// Leaves out models, which can't be drawn yet. Debug builds check every Vulkan call and return an
/// error if one is wrong.
pub fn draw_picture(
    entities: &[Entity],
    camera: &Camera,
    width: u32,
    height: u32,
) -> Result<Picture> {
    let mut renderer = PictureRenderer::new(width, height)?;
    let picture = renderer.draw(entities, camera).and_then(|_| {
        Ok(Picture {
            rgba_pixels: renderer.read_pixels()?,
            driver: renderer.driver().to_owned(),
        })
    });
    renderer.close(picture)
}

/// Debug builds check every Vulkan call and return an error if one is wrong.
pub struct PictureRenderer {
    messages: ValidationMessages,
    gpu: Rc<Gpu>,
    scene_renderer: SceneRenderer,
    image: Image,
    depth: Image,
    extent: vk::Extent2D,
    commands: vk::CommandBuffer,
    finished_fence: vk::Fence,
    timer: Option<GraphicsTimer>,
    last_frame: Option<PreparedFrame>,
}

pub struct PictureDrawTimes {
    /// How long `draw` did nothing but wait for the graphics chip.
    pub waited: Duration,
    /// From just before the frame was handed over, so it can only read too high.
    pub submit_to_finished: Duration,
    /// By the graphics chip's own clock. `None` if it gave no usable time.
    pub graphics: Option<Duration>,
}

impl PictureRenderer {
    pub fn new(width: u32, height: u32) -> Result<Self> {
        let messages = ValidationMessages::default();
        let renderer = Self::start(&messages, vk::Extent2D { width, height });
        messages.check(renderer)
    }

    fn start(messages: &ValidationMessages, extent: vk::Extent2D) -> Result<Self> {
        let gpu = Gpu::new(Vulkan::new(messages, &[])?, None)?;
        let vk::Extent2D { width, height } = extent;
        let allowed_sides = 1..=gpu.limits().max_image_dimension2_d;
        if !allowed_sides.contains(&width) || !allowed_sides.contains(&height) {
            return Err(format!(
                "A picture can't be {width}x{height}. {} draws 1 to {} pixels each way.",
                gpu.driver,
                allowed_sides.end()
            )
            .into());
        }
        let format = vk::Format::R8G8B8A8_SRGB;
        let image = gpu.create_image(
            extent,
            format,
            vk::ImageAspectFlags::COLOR,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        )?;
        let scene_renderer = SceneRenderer::new(&gpu, format)?;
        Ok(Self {
            messages: messages.clone(),
            depth: scene_renderer.create_depth_image(extent)?,
            scene_renderer,
            image,
            extent,
            commands: gpu.allocate_command_buffer()?,
            timer: GraphicsTimer::new(&gpu)?,
            last_frame: None,
            finished_fence: unsafe {
                gpu.device
                    .create_fence(&vk::FenceCreateInfo::default(), None)?
            },
            gpu,
        })
    }

    pub fn driver(&self) -> &str {
        &self.gpu.driver
    }

    /// Returns once the graphics chip has finished the frame. Leaves out models, which can't be
    /// drawn yet.
    pub fn draw(&mut self, entities: &[Entity], camera: &Camera) -> Result<PictureDrawTimes> {
        let result = self.draw_frame(entities, camera);
        self.messages.check(result)
    }

    /// Returns `result`, the outcome of the drawing so far, plus any errors Vulkan reports while
    /// closing. Dropping the renderer closes it too, but hides those errors.
    pub fn close<T>(self, result: Result<T>) -> Result<T> {
        let messages = self.messages.clone();
        drop(self);
        messages.check(result)
    }

    fn draw_frame(&mut self, entities: &[Entity], camera: &Camera) -> Result<PictureDrawTimes> {
        let device = &self.gpu.device;
        let commands = self.commands;
        let frame =
            self.scene_renderer
                .prepare(self.last_frame.take(), entities, camera, self.extent)?;
        unsafe {
            device.begin_command_buffer(
                commands,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            if let Some(timer) = &self.timer {
                timer.start(commands);
            }
            self.scene_renderer.draw(
                commands,
                &frame,
                self.image.handle,
                self.image.view,
                &self.depth,
            );
            if let Some(timer) = &self.timer {
                timer.stop(commands);
            }
            device.end_command_buffer(commands)?;
            device.reset_fences(&[self.finished_fence])?;

            // The graphics chip can start before the call that hands the frame over returns.
            let before_submit = Instant::now();
            device.queue_submit2(
                self.gpu.queue,
                &[vk::SubmitInfo2::default().command_buffer_infos(&[
                    vk::CommandBufferSubmitInfo::default().command_buffer(commands),
                ])],
                self.finished_fence,
            )?;
            let after_submit = Instant::now();
            device.wait_for_fences(&[self.finished_fence], true, u64::MAX)?;
            let finished = Instant::now();

            self.last_frame = Some(frame);
            let submit_to_finished = finished - before_submit;
            Ok(PictureDrawTimes {
                waited: finished - after_submit,
                submit_to_finished,
                graphics: match &self.timer {
                    Some(timer) => timer.read(submit_to_finished)?,
                    None => None,
                },
            })
        }
    }

    fn read_pixels(&self) -> Result<Vec<u8>> {
        let device = &self.gpu.device;
        let byte_count = self.extent.width as usize * self.extent.height as usize * 4;
        let buffer = self
            .gpu
            .create_buffer(byte_count, vk::BufferUsageFlags::TRANSFER_DST)?;

        self.gpu.run_commands(|commands| unsafe {
            let ready_to_copy = [vk::ImageMemoryBarrier2::default()
                .image(self.image.handle)
                .subresource_range(WHOLE_IMAGE)
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::COPY)
                .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
                .old_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL)
                .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)];
            device.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().image_memory_barriers(&ready_to_copy),
            );
            device.cmd_copy_image_to_buffer(
                commands,
                self.image.handle,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                buffer.handle,
                &[vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_extent(self.extent.into())],
            );

            let ready_to_read = [vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COPY)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                .dst_access_mask(vk::AccessFlags2::HOST_READ)];
            device.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().memory_barriers(&ready_to_read),
            );
        })?;

        Ok(buffer.read())
    }
}

impl Drop for PictureRenderer {
    fn drop(&mut self) {
        unsafe { self.gpu.device.destroy_fence(self.finished_fence, None) };
    }
}
