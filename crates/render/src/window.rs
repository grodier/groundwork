use std::{
    ffi::CString,
    rc::Rc,
    time::{Duration, Instant},
};

use ash::{khr, vk};
use egui::{ClippedPrimitive, ColorImage};
use world::Entity;

use crate::{
    Result, WHOLE_IMAGE,
    gpu::{Gpu, Image, Surface, ValidationMessages, Vulkan},
    graphics_timer::GraphicsTimer,
    scene::{Camera, PreparedFrame, SceneRenderer},
    text::TextRenderer,
};

/// Debug builds check every Vulkan call and return an error if one is wrong.
pub struct WindowRenderer {
    messages: ValidationMessages,
    gpu: Rc<Gpu>,
    format: vk::SurfaceFormatKHR,
    swapchain_loader: khr::swapchain::Device,
    swapchain: Option<Swapchain>,
    scene_renderer: SceneRenderer,
    text_renderer: TextRenderer,
    frame_slots: [FrameSlot; 2],
    surface: Surface,
}

struct Swapchain {
    gpu: Rc<Gpu>,
    loader: khr::swapchain::Device,
    handle: vk::SwapchainKHR,
    images: Vec<WindowImage>,
    depth: Image,
    extent: vk::Extent2D,
    window_size: (u32, u32),
}

struct WindowImage {
    handle: vk::Image,
    view: vk::ImageView,
    drawn_semaphore: vk::Semaphore,
}

pub struct WindowDrawTimes {
    /// How long `draw` waited for the graphics chip and the screen, except for the moment it takes
    /// to copy a new font image.
    pub waited: Duration,
    /// By the graphics chip's own clock, for an earlier frame, as this one isn't finished yet.
    /// Leaves out waiting for the screen and for the frame before. `None` if there's no recent
    /// usable time.
    pub graphics: Option<Duration>,
}

#[derive(Default)]
struct FrameSlot {
    commands: vk::CommandBuffer,
    image_free_semaphore: vk::Semaphore,
    finished_fence: vk::Fence,
    frame: Option<PreparedFrame>,
    timer: Option<GraphicsTimer>,
    before_submit: Option<Instant>,
}

impl WindowRenderer {
    /// `create_surface` is given a `VkInstance` and returns a `VkSurfaceKHR`.
    ///
    /// # Safety
    /// The surface must belong to the instance passed to `create_surface`. The renderer destroys it,
    /// so nothing else may. Its window must stay open until the renderer is closed or dropped.
    pub unsafe fn new(
        instance_extensions: Vec<String>,
        create_surface: impl FnOnce(u64) -> Result<u64>,
    ) -> Result<Self> {
        let messages = ValidationMessages::default();
        let renderer = Self::start(&messages, instance_extensions, create_surface);
        messages.check(renderer)
    }

    fn start(
        messages: &ValidationMessages,
        instance_extensions: Vec<String>,
        create_surface: impl FnOnce(u64) -> Result<u64>,
    ) -> Result<Self> {
        let extensions = instance_extensions
            .into_iter()
            .map(CString::new)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let vulkan = Vulkan::new(messages, &extensions)?;
        let surface = Surface::new(vulkan.clone(), create_surface)?;
        let gpu = Gpu::new(vulkan.clone(), Some(&surface))?;
        let format = unsafe {
            surface
                .loader
                .get_physical_device_surface_formats(gpu.physical, surface.handle)?
        }
        .into_iter()
        .find(|format| {
            [vk::Format::B8G8R8A8_SRGB, vk::Format::R8G8B8A8_SRGB].contains(&format.format)
        })
        .ok_or("The graphics driver can't show sRGB colours in a window.")?;

        let frame_slots = <[FrameSlot; 2]>::default();
        let mut renderer = Self {
            messages: messages.clone(),
            swapchain_loader: khr::swapchain::Device::new(&vulkan.instance, &gpu.device),
            scene_renderer: SceneRenderer::new(&gpu, format.format)?,
            text_renderer: TextRenderer::new(&gpu, format.format, frame_slots.len())?,
            gpu,
            surface,
            format,
            swapchain: None,
            frame_slots,
        };
        for slot in &mut renderer.frame_slots {
            slot.commands = renderer.gpu.allocate_command_buffer()?;
            slot.timer = GraphicsTimer::new(&renderer.gpu)?;
            unsafe {
                slot.image_free_semaphore = renderer
                    .gpu
                    .device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
                slot.finished_fence = renderer.gpu.device.create_fence(
                    &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                    None,
                )?;
            }
        }
        Ok(renderer)
    }

    /// Draws this on top of every frame until the next call. With no new font image, the last one
    /// stays.
    pub fn set_text(
        &mut self,
        primitives: Vec<ClippedPrimitive>,
        new_font_image: Option<ColorImage>,
        pixels_per_point: f32,
    ) {
        self.text_renderer
            .set(primitives, new_font_image, pixels_per_point);
    }

    pub fn driver(&self) -> &str {
        &self.gpu.driver
    }

    /// Takes the window's size in pixels. Leaves out models, which can't be drawn yet. Waits for the
    /// screen's refresh.
    ///
    /// `None` means nothing was drawn: the window just changed, or no image came free within a tenth
    /// of a second, as can happen on the Mac while the window is covered.
    pub fn draw(
        &mut self,
        entities: &[Entity],
        camera: &Camera,
        width: u32,
        height: u32,
    ) -> Result<Option<WindowDrawTimes>> {
        let result = self.draw_frame(entities, camera, (width, height));
        self.messages.check(result)
    }

    /// Returns `result`, the outcome of the drawing so far, plus any errors Vulkan reports while
    /// closing. Dropping the renderer closes it too, but hides those errors.
    pub fn close(self, result: Result<()>) -> Result<()> {
        let messages = self.messages.clone();
        drop(self);
        messages.check(result)
    }

    fn draw_frame(
        &mut self,
        entities: &[Entity],
        camera: &Camera,
        window_size: (u32, u32),
    ) -> Result<Option<WindowDrawTimes>> {
        let mut waited = Duration::ZERO;
        let swapchain = match self.swapchain.take() {
            Some(swapchain) if swapchain.window_size == window_size => swapchain,
            old => {
                if let Some(old) = old {
                    count_wait(&mut waited, || unsafe {
                        self.gpu.device.device_wait_idle()
                    })?;
                    drop(old);
                }
                self.create_swapchain(window_size)?
            }
        };
        let device = &self.gpu.device;
        let slot = &mut self.frame_slots[0];
        let graphics;
        unsafe {
            count_wait(&mut waited, || {
                device.wait_for_fences(&[slot.finished_fence], true, u64::MAX)
            })?;

            const A_TENTH_OF_A_SECOND: u64 = 100_000_000;
            let next_image = count_wait(&mut waited, || {
                swapchain.loader.acquire_next_image(
                    swapchain.handle,
                    A_TENTH_OF_A_SECOND,
                    slot.image_free_semaphore,
                    vk::Fence::null(),
                )
            });
            let (index, mut outdated) = match next_image {
                Ok(image) => image,
                Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => {
                    self.swapchain = Some(swapchain);
                    return Ok(None);
                }
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Ok(None),
                Err(error) => return Err(error.into()),
            };
            graphics = match (&slot.timer, slot.before_submit) {
                // After a long gap, such as a minimised window, the slot holds a time from before it.
                (Some(timer), Some(before_submit))
                    if before_submit.elapsed() < Duration::from_secs(1) =>
                {
                    timer.read(before_submit.elapsed())?
                }
                _ => None,
            };
            let image = &swapchain.images[index as usize];
            let frame = self.scene_renderer.prepare(
                slot.frame.take(),
                entities,
                camera,
                swapchain.extent,
            )?;
            if let Some(font_image) = self.text_renderer.new_font_image.take() {
                count_wait(&mut waited, || device.queue_wait_idle(self.gpu.queue))?;
                self.text_renderer.upload_font_image(font_image)?;
            }

            device.begin_command_buffer(
                slot.commands,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            if let Some(timer) = &slot.timer {
                timer.start(slot.commands);
            }
            self.scene_renderer.draw(
                slot.commands,
                &frame,
                image.handle,
                image.view,
                &swapchain.depth,
            );
            slot.frame = Some(frame);
            self.text_renderer
                .draw(slot.commands, image.handle, image.view, swapchain.extent)?;
            let ready_to_show = [vk::ImageMemoryBarrier2::default()
                .image(image.handle)
                .subresource_range(WHOLE_IMAGE)
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .old_layout(vk::ImageLayout::ATTACHMENT_OPTIMAL)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)];
            device.cmd_pipeline_barrier2(
                slot.commands,
                &vk::DependencyInfo::default().image_memory_barriers(&ready_to_show),
            );
            if let Some(timer) = &slot.timer {
                timer.stop(slot.commands);
            }
            device.end_command_buffer(slot.commands)?;

            device.reset_fences(&[slot.finished_fence])?;
            slot.before_submit = Some(Instant::now());
            device.queue_submit2(
                self.gpu.queue,
                &[vk::SubmitInfo2::default()
                    .wait_semaphore_infos(&[vk::SemaphoreSubmitInfo::default()
                        .semaphore(slot.image_free_semaphore)
                        .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)])
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(slot.commands)
                    ])
                    .signal_semaphore_infos(&[vk::SemaphoreSubmitInfo::default()
                        .semaphore(image.drawn_semaphore)
                        .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)])],
                slot.finished_fence,
            )?;
            let shown = count_wait(&mut waited, || {
                swapchain.loader.queue_present(
                    self.gpu.queue,
                    &vk::PresentInfoKHR::default()
                        .wait_semaphores(&[image.drawn_semaphore])
                        .swapchains(&[swapchain.handle])
                        .image_indices(&[index]),
                )
            });
            outdated |= match shown {
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => true,
                result => result?,
            };
            if outdated {
                count_wait(&mut waited, || device.device_wait_idle())?;
                drop(swapchain);
            } else {
                self.swapchain = Some(swapchain);
            }
        }
        self.frame_slots.rotate_left(1);
        Ok(Some(WindowDrawTimes { waited, graphics }))
    }

    fn create_swapchain(&self, window_size: (u32, u32)) -> Result<Swapchain> {
        unsafe {
            let surface = self
                .surface
                .loader
                .get_physical_device_surface_capabilities(self.gpu.physical, self.surface.handle)?;
            let mut extent = surface.current_extent;
            if extent.width == u32::MAX {
                (extent.width, extent.height) = window_size;
            }
            let slots = self.frame_slots.len() as u32;
            let mut swapchain = Swapchain {
                gpu: self.gpu.clone(),
                depth: self.scene_renderer.create_depth_image(extent)?,
                handle: self.swapchain_loader.create_swapchain(
                    &vk::SwapchainCreateInfoKHR::default()
                        .surface(self.surface.handle)
                        .min_image_count(surface.min_image_count.max(slots + 1))
                        .image_format(self.format.format)
                        .image_color_space(self.format.color_space)
                        .image_extent(extent)
                        .image_array_layers(1)
                        .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                        .pre_transform(surface.current_transform)
                        .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                        .present_mode(vk::PresentModeKHR::FIFO)
                        .clipped(true),
                    None,
                )?,
                loader: self.swapchain_loader.clone(),
                images: vec![],
                extent,
                window_size,
            };
            for handle in swapchain.loader.get_swapchain_images(swapchain.handle)? {
                swapchain.images.push(WindowImage {
                    handle,
                    view: self.gpu.create_view(
                        handle,
                        self.format.format,
                        vk::ImageAspectFlags::COLOR,
                    )?,
                    drawn_semaphore: self
                        .gpu
                        .device
                        .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?,
                });
            }
            Ok(swapchain)
        }
    }
}

/// Wait here before calling anything that waits by itself. Otherwise its work counts as waiting.
fn count_wait<T>(waited: &mut Duration, wait: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let result = wait();
    *waited += started.elapsed();
    result
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        unsafe {
            let _ = self.gpu.device.device_wait_idle();
            for image in &self.images {
                self.gpu.device.destroy_image_view(image.view, None);
                self.gpu
                    .device
                    .destroy_semaphore(image.drawn_semaphore, None);
            }
            self.loader.destroy_swapchain(self.handle, None);
        }
    }
}

impl Drop for WindowRenderer {
    fn drop(&mut self) {
        self.swapchain = None;
        for slot in &self.frame_slots {
            unsafe {
                self.gpu
                    .device
                    .destroy_semaphore(slot.image_free_semaphore, None);
                self.gpu.device.destroy_fence(slot.finished_fence, None);
            }
        }
    }
}
