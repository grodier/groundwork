use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use ash::vk;
use world::Entity;

use crate::{
    Result,
    gpu::{Gpu, Image, PICTURE_FORMAT, ValidationMessages, Vulkan},
    graphics_timer::GraphicsTimer,
    scene::{Camera, PreparedFrame, SceneRenderer},
};

/// Draws frames without a window, to time them. Debug builds check every Vulkan call and return an
/// error if one is wrong.
pub struct BenchRenderer {
    messages: ValidationMessages,
    gpu: Rc<Gpu>,
    scene_renderer: SceneRenderer,
    image: Image,
    depth: Image,
    extent: vk::Extent2D,
    commands: vk::CommandBuffer,
    finished: vk::Fence,
    timer: Option<GraphicsTimer>,
    last_frame: Option<PreparedFrame>,
}

pub struct FrameTimes {
    /// How long `draw` did nothing but wait for the graphics chip.
    pub waited: Duration,
    /// From just before the frame was handed over, so it can only read too high.
    pub submit_to_finished: Duration,
    /// By the graphics chip's own clock. `None` if the chip gave no time, or zero.
    pub graphics: Option<Duration>,
}

impl BenchRenderer {
    /// Takes the size of the frames in pixels.
    pub fn new(width: u32, height: u32) -> Result<Self> {
        let messages = ValidationMessages::default();
        let renderer = Self::start(&messages, vk::Extent2D { width, height });
        messages.check(renderer)
    }

    fn start(messages: &ValidationMessages, extent: vk::Extent2D) -> Result<Self> {
        let gpu = Gpu::new(Vulkan::new(messages, &[])?, None)?;
        let image = gpu.create_picture_image(extent)?;
        let scene_renderer = SceneRenderer::new(&gpu, PICTURE_FORMAT)?;
        Ok(Self {
            messages: messages.clone(),
            depth: scene_renderer.create_depth_image(extent)?,
            scene_renderer,
            image,
            extent,
            commands: gpu.allocate_command_buffer()?,
            timer: GraphicsTimer::new(&gpu)?,
            last_frame: None,
            finished: unsafe {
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
    pub fn draw(&mut self, entities: &[Entity], camera: &Camera) -> Result<FrameTimes> {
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

    fn draw_frame(&mut self, entities: &[Entity], camera: &Camera) -> Result<FrameTimes> {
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
            device.reset_fences(&[self.finished])?;

            // The graphics chip can start before the call that hands the frame over returns.
            let handing_over = Instant::now();
            device.queue_submit2(
                self.gpu.queue,
                &[vk::SubmitInfo2::default().command_buffer_infos(&[
                    vk::CommandBufferSubmitInfo::default().command_buffer(commands),
                ])],
                self.finished,
            )?;
            let handed_over = Instant::now();
            device.wait_for_fences(&[self.finished], true, u64::MAX)?;
            let finished = Instant::now();

            self.last_frame = Some(frame);
            Ok(FrameTimes {
                waited: finished - handed_over,
                submit_to_finished: finished - handing_over,
                graphics: match &self.timer {
                    Some(timer) => timer.read()?,
                    None => None,
                },
            })
        }
    }
}

impl Drop for BenchRenderer {
    fn drop(&mut self) {
        unsafe { self.gpu.device.destroy_fence(self.finished, None) };
    }
}
