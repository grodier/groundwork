use std::ffi::CString;

use ash::{khr, vk};

use crate::{
    Result, SKY_LINEAR, WHOLE_IMAGE,
    gpu::{Gpu, Surface, ValidationMessages, Vulkan},
};

/// Debug builds check every Vulkan call and return an error if one is wrong.
pub struct WindowRenderer {
    messages: ValidationMessages,
    gpu: Gpu,
    surface: Surface,
    format: vk::SurfaceFormatKHR,
    swapchain_loader: khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
    images: Vec<WindowImage>,
    swapchain_size: Option<(u32, u32)>,
    frame_slots: [FrameSlot; 2],
}

struct WindowImage {
    handle: vk::Image,
    drawn: vk::Semaphore,
}

#[derive(Default)]
struct FrameSlot {
    commands: vk::CommandBuffer,
    image_free: vk::Semaphore,
    finished: vk::Fence,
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

        let mut renderer = Self {
            messages: messages.clone(),
            swapchain_loader: khr::swapchain::Device::new(&vulkan.instance, &gpu.device),
            gpu,
            surface,
            format,
            swapchain: vk::SwapchainKHR::null(),
            images: vec![],
            swapchain_size: None,
            frame_slots: Default::default(),
        };
        for slot in &mut renderer.frame_slots {
            slot.commands = renderer.gpu.allocate_command_buffer()?;
            unsafe {
                slot.image_free = renderer
                    .gpu
                    .device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
                slot.finished = renderer.gpu.device.create_fence(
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

    /// Takes the window's size in pixels. Waits for the screen's refresh. `Ok` can mean nothing was
    /// drawn: the window just changed, or no image came free within a tenth of a second, as can
    /// happen on the Mac while the window is covered.
    pub fn draw(&mut self, width: u32, height: u32) -> Result<()> {
        let result = self.draw_frame((width, height));
        self.messages.check(result)
    }

    /// Returns `result`, the outcome of the drawing so far, plus any errors Vulkan reports while
    /// closing. Dropping the renderer closes it too, but hides those errors.
    pub fn close(self, result: Result<()>) -> Result<()> {
        let messages = self.messages.clone();
        drop(self);
        messages.check(result)
    }

    fn draw_frame(&mut self, size: (u32, u32)) -> Result<()> {
        if self.swapchain_size != Some(size) {
            self.rebuild_swapchain(size)?;
        }
        let device = &self.gpu.device;
        let slot = &self.frame_slots[0];
        unsafe {
            device.wait_for_fences(&[slot.finished], true, u64::MAX)?;

            const A_TENTH_OF_A_SECOND: u64 = 100_000_000;
            let (index, mut outdated) = match self.swapchain_loader.acquire_next_image(
                self.swapchain,
                A_TENTH_OF_A_SECOND,
                slot.image_free,
                vk::Fence::null(),
            ) {
                Ok(image) => image,
                Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => return Ok(()),
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.swapchain_size = None;
                    return Ok(());
                }
                Err(error) => return Err(error.into()),
            };
            let image = &self.images[index as usize];

            device.begin_command_buffer(
                slot.commands,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            fill_with_sky(device, slot.commands, image.handle);
            let ready_to_show = [vk::ImageMemoryBarrier2::default()
                .image(image.handle)
                .subresource_range(WHOLE_IMAGE)
                .src_stage_mask(vk::PipelineStageFlags2::CLEAR)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)];
            device.cmd_pipeline_barrier2(
                slot.commands,
                &vk::DependencyInfo::default().image_memory_barriers(&ready_to_show),
            );
            device.end_command_buffer(slot.commands)?;

            device.reset_fences(&[slot.finished])?;
            device.queue_submit2(
                self.gpu.queue,
                &[vk::SubmitInfo2::default()
                    .wait_semaphore_infos(&[vk::SemaphoreSubmitInfo::default()
                        .semaphore(slot.image_free)
                        .stage_mask(vk::PipelineStageFlags2::CLEAR)])
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(slot.commands)
                    ])
                    .signal_semaphore_infos(&[vk::SemaphoreSubmitInfo::default()
                        .semaphore(image.drawn)
                        .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)])],
                slot.finished,
            )?;
            outdated |= match self.swapchain_loader.queue_present(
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
                self.swapchain_size = None;
            }
        }
        self.frame_slots.rotate_left(1);
        Ok(())
    }

    fn rebuild_swapchain(&mut self, size: (u32, u32)) -> Result<()> {
        self.destroy_swapchain()?;
        unsafe {
            let surface = self
                .surface
                .loader
                .get_physical_device_surface_capabilities(self.gpu.physical, self.surface.handle)?;
            let mut extent = surface.current_extent;
            if extent.width == u32::MAX {
                (extent.width, extent.height) = size;
            }
            let slots = self.frame_slots.len() as u32;
            self.swapchain = self.swapchain_loader.create_swapchain(
                &vk::SwapchainCreateInfoKHR::default()
                    .surface(self.surface.handle)
                    .min_image_count(surface.min_image_count.max(slots + 1))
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
            for handle in self.swapchain_loader.get_swapchain_images(self.swapchain)? {
                let drawn = self
                    .gpu
                    .device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
                self.images.push(WindowImage { handle, drawn });
            }
        }
        self.swapchain_size = Some(size);
        Ok(())
    }

    fn destroy_swapchain(&mut self) -> Result<()> {
        unsafe {
            let waited = self.gpu.device.device_wait_idle();
            self.swapchain_loader
                .destroy_swapchain(self.swapchain, None);
            self.swapchain = vk::SwapchainKHR::null();
            for image in self.images.drain(..) {
                self.gpu.device.destroy_semaphore(image.drawn, None);
            }
            Ok(waited?)
        }
    }
}

impl Drop for WindowRenderer {
    fn drop(&mut self) {
        let _ = self.destroy_swapchain();
        for slot in &self.frame_slots {
            unsafe {
                self.gpu.device.destroy_semaphore(slot.image_free, None);
                self.gpu.device.destroy_fence(slot.finished, None);
            }
        }
    }
}

fn fill_with_sky(device: &ash::Device, commands: vk::CommandBuffer, image: vk::Image) {
    let ready_to_fill = [vk::ImageMemoryBarrier2::default()
        .image(image)
        .subresource_range(WHOLE_IMAGE)
        .src_stage_mask(vk::PipelineStageFlags2::CLEAR)
        .dst_stage_mask(vk::PipelineStageFlags2::CLEAR)
        .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
        .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)];
    unsafe {
        device.cmd_pipeline_barrier2(
            commands,
            &vk::DependencyInfo::default().image_memory_barriers(&ready_to_fill),
        );
        device.cmd_clear_color_image(
            commands,
            image,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &vk::ClearColorValue {
                float32: SKY_LINEAR,
            },
            &[WHOLE_IMAGE],
        );
    }
}
