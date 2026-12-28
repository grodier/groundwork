use std::ffi::CString;

use ash::{khr, vk};

use crate::{
    Result, WHOLE_IMAGE, fill_with_sky,
    gpu::{Gpu, Instance, Messages, Surface},
};

/// Draws in a window that another crate opened. Debug builds check every Vulkan call and return
/// an error if one is wrong.
pub struct WindowRenderer {
    messages: Messages,
    gpu: Gpu,
    surface: Surface,
    format: vk::SurfaceFormatKHR,
    loader: khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
    images: Vec<WindowImage>,
    fits: Option<(u32, u32)>,
    frames: [Frame; 2],
    next_frame: usize,
}

struct WindowImage {
    handle: vk::Image,
    drawn: vk::Semaphore,
}

#[derive(Default)]
struct Frame {
    commands: vk::CommandBuffer,
    image_free: vk::Semaphore,
    drawn: vk::Fence,
}

impl WindowRenderer {
    /// `create_surface` is given a `VkInstance` and returns a `VkSurfaceKHR`.
    ///
    /// # Safety
    /// The surface must belong to that instance, and its window must stay open until the renderer
    /// is closed.
    pub unsafe fn new(
        instance_extensions: Vec<String>,
        create_surface: impl FnOnce(u64) -> Result<u64>,
    ) -> Result<Self> {
        let messages = Messages::default();
        let renderer = Self::start(&messages, instance_extensions, create_surface);
        messages.check(renderer)
    }

    fn start(
        messages: &Messages,
        instance_extensions: Vec<String>,
        create_surface: impl FnOnce(u64) -> Result<u64>,
    ) -> Result<Self> {
        let extensions = instance_extensions
            .into_iter()
            .map(CString::new)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let instance = Instance::new(messages, &extensions)?;
        let surface = Surface::new(instance.clone(), create_surface)?;
        let gpu = Gpu::new(instance.clone(), Some(&surface))?;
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

        let mut renderer = Self {
            messages: messages.clone(),
            loader: gpu.swapchain_loader(),
            gpu,
            surface,
            format,
            swapchain: vk::SwapchainKHR::null(),
            images: vec![],
            fits: None,
            frames: Default::default(),
            next_frame: 0,
        };
        for frame in &mut renderer.frames {
            frame.commands = renderer.gpu.allocate_command_buffer()?;
            unsafe {
                frame.image_free = renderer
                    .gpu
                    .device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
                frame.drawn = renderer.gpu.device.create_fence(
                    &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                    None,
                )?;
            }
        }
        Ok(renderer)
    }

    pub fn driver(&self) -> &str {
        &self.gpu.driver
    }

    /// Takes the window's size in pixels. Waits for the screen's refresh.
    pub fn draw(&mut self, width: u32, height: u32) -> Result<()> {
        let result = self.draw_frame((width, height));
        self.messages.check(result)
    }

    /// Dropping the renderer closes it too, but hides anything Vulkan complains about.
    pub fn close(self) -> Result<()> {
        let messages = self.messages.clone();
        drop(self);
        messages.check(Ok(()))
    }

    fn draw_frame(&mut self, size: (u32, u32)) -> Result<()> {
        if self.fits != Some(size) {
            self.fit(size)?;
        }
        let device = &self.gpu.device;
        let frame = &self.frames[self.next_frame];
        unsafe {
            device.wait_for_fences(&[frame.drawn], true, u64::MAX)?;

            // On the Mac, a covered window may have no free image until it's uncovered.
            const A_TENTH_OF_A_SECOND: u64 = 100_000_000;
            let (index, mut outdated) = match self.loader.acquire_next_image(
                self.swapchain,
                A_TENTH_OF_A_SECOND,
                frame.image_free,
                vk::Fence::null(),
            ) {
                Ok(image) => image,
                Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => return Ok(()),
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.fits = None;
                    return Ok(());
                }
                Err(error) => return Err(error.into()),
            };
            let image = &self.images[index as usize];

            device.begin_command_buffer(
                frame.commands,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            fill_with_sky(device, frame.commands, image.handle);
            let ready_to_show = [vk::ImageMemoryBarrier2::default()
                .image(image.handle)
                .subresource_range(WHOLE_IMAGE)
                .src_stage_mask(vk::PipelineStageFlags2::CLEAR)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)];
            device.cmd_pipeline_barrier2(
                frame.commands,
                &vk::DependencyInfo::default().image_memory_barriers(&ready_to_show),
            );
            device.end_command_buffer(frame.commands)?;

            device.reset_fences(&[frame.drawn])?;
            device.queue_submit2(
                self.gpu.queue,
                &[vk::SubmitInfo2::default()
                    .wait_semaphore_infos(&[vk::SemaphoreSubmitInfo::default()
                        .semaphore(frame.image_free)
                        .stage_mask(vk::PipelineStageFlags2::CLEAR)])
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(frame.commands)
                    ])
                    .signal_semaphore_infos(&[vk::SemaphoreSubmitInfo::default()
                        .semaphore(image.drawn)
                        .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)])],
                frame.drawn,
            )?;
            outdated |= match self.loader.queue_present(
                self.gpu.queue,
                &vk::PresentInfoKHR::default()
                    .wait_semaphores(&[image.drawn])
                    .swapchains(&[self.swapchain])
                    .image_indices(&[index]),
            ) {
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => true,
                result => result?,
            };
            if outdated {
                self.fits = None;
            }
        }
        self.next_frame = (self.next_frame + 1) % self.frames.len();
        Ok(())
    }

    fn fit(&mut self, size: (u32, u32)) -> Result<()> {
        self.destroy_images()?;
        unsafe {
            let surface = self
                .surface
                .loader
                .get_physical_device_surface_capabilities(self.gpu.physical, self.surface.handle)?;
            let mut extent = surface.current_extent;
            if extent.width == u32::MAX {
                (extent.width, extent.height) = size;
            }
            self.swapchain = self.loader.create_swapchain(
                &vk::SwapchainCreateInfoKHR::default()
                    .surface(self.surface.handle)
                    // One on screen, one being drawn and one being prepared.
                    .min_image_count(surface.min_image_count.max(3))
                    .image_format(self.format.format)
                    .image_color_space(self.format.color_space)
                    .image_extent(extent)
                    .image_array_layers(1)
                    .image_usage(vk::ImageUsageFlags::TRANSFER_DST)
                    .pre_transform(surface.current_transform)
                    .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                    .present_mode(vk::PresentModeKHR::FIFO)
                    .clipped(true),
                None,
            )?;
            for handle in self.loader.get_swapchain_images(self.swapchain)? {
                let drawn = self
                    .gpu
                    .device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
                self.images.push(WindowImage { handle, drawn });
            }
        }
        self.fits = Some(size);
        Ok(())
    }

    fn destroy_images(&mut self) -> Result<()> {
        unsafe {
            let finished = self.gpu.device.device_wait_idle();
            self.loader.destroy_swapchain(self.swapchain, None);
            self.swapchain = vk::SwapchainKHR::null();
            for image in self.images.drain(..) {
                self.gpu.device.destroy_semaphore(image.drawn, None);
            }
            Ok(finished?)
        }
    }
}

impl Drop for WindowRenderer {
    fn drop(&mut self) {
        let _ = self.destroy_images();
        for frame in &self.frames {
            unsafe {
                self.gpu.device.destroy_semaphore(frame.image_free, None);
                self.gpu.device.destroy_fence(frame.drawn, None);
            }
        }
    }
}
