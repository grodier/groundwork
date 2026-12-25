// The window, its swapchain and the frame loop.
use crate::Result;
use crate::gpu::{Gpu, Image, whole_image};
use crate::renderer::{DEPTH_FORMAT, Renderer};
use ash::{khr, vk};
use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::Keycode;
use std::time::{Duration, Instant};

pub fn run() -> Result<()> {
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let window = video
        .window("cube (Rust)", 1280, 720)
        .vulkan()
        .resizable()
        .high_pixel_density()
        .build()?;

    // Locals are dropped in reverse order: swapchain, renderer, gpu, then the window.
    let gpu = Gpu::new(Some(&window))?;
    let format = surface_format(&gpu)?;
    let renderer = Renderer::new(&gpu, format.format)?;
    let mut swapchain = Swapchain::new(&gpu, format)?;

    let start = Instant::now();
    let mut events = sdl.event_pump()?;
    'running: loop {
        for event in events.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => {
                    break 'running;
                }
                Event::Window {
                    win_event: WindowEvent::PixelSizeChanged(..),
                    ..
                } => {
                    swapchain.stale = true;
                }
                _ => {}
            }
        }
        let drew = swapchain.draw(&renderer, &window, start.elapsed().as_secs_f32())?;
        if !drew {
            // Minimised or mid-resize: don't spin the CPU.
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    Ok(())
}

fn surface_format(gpu: &Gpu) -> Result<vk::SurfaceFormatKHR> {
    let surfaces = khr::surface::Instance::new(&gpu.entry, &gpu.instance);
    let surface = gpu.surface.ok_or("no surface")?;
    let formats = unsafe { surfaces.get_physical_device_surface_formats(gpu.physical, surface)? };
    // SRGB: the shader works in linear light and the hardware converts it for the screen.
    let preferred = formats
        .iter()
        .find(|f| f.format == vk::Format::B8G8R8A8_SRGB || f.format == vk::Format::R8G8B8A8_SRGB);
    Ok(*preferred
        .or(formats.first())
        .ok_or("surface has no formats")?)
}

/// The images the window shows, plus what is needed to draw one frame at a time into them.
struct Swapchain<'g> {
    gpu: &'g Gpu,
    loader: khr::swapchain::Device,
    format: vk::SurfaceFormatKHR,
    handle: vk::SwapchainKHR,
    extent: vk::Extent2D,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    depth: Option<Image>,
    /// Signalled when drawing into image `i` is done; one per image.
    render_done: Vec<vk::Semaphore>,
    image_ready: vk::Semaphore,
    frame_done: vk::Fence,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    /// Set when the swapchain no longer matches the window.
    stale: bool,
}

impl<'g> Swapchain<'g> {
    fn new(gpu: &'g Gpu, format: vk::SurfaceFormatKHR) -> Result<Swapchain<'g>> {
        let device = &gpu.device;
        unsafe {
            let pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(gpu.queue_family)
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                None,
            )?;
            let cmd = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .command_buffer_count(1),
            )?[0];
            Ok(Swapchain {
                gpu,
                loader: khr::swapchain::Device::new(&gpu.instance, device),
                format,
                handle: vk::SwapchainKHR::null(),
                extent: vk::Extent2D::default(),
                images: Vec::new(),
                views: Vec::new(),
                depth: None,
                render_done: Vec::new(),
                image_ready: device.create_semaphore(&Default::default(), None)?,
                // Starts signalled so the first frame does not wait forever.
                frame_done: device.create_fence(
                    &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                    None,
                )?,
                pool,
                cmd,
                stale: true,
            })
        }
    }

    /// Builds a swapchain for the window's current size. Does nothing if that size is zero.
    fn recreate(&mut self, window: &sdl3::video::Window) -> Result<()> {
        let gpu = self.gpu;
        let surfaces = khr::surface::Instance::new(&gpu.entry, &gpu.instance);
        let surface = gpu.surface.ok_or("no surface")?;
        unsafe {
            let caps = surfaces.get_physical_device_surface_capabilities(gpu.physical, surface)?;
            // u32::MAX means "you choose" (Wayland).
            let extent = if caps.current_extent.width != u32::MAX {
                caps.current_extent
            } else {
                let (width, height) = window.size_in_pixels();
                let (min, max) = (caps.min_image_extent, caps.max_image_extent);
                vk::Extent2D {
                    width: width.clamp(min.width, max.width),
                    height: height.clamp(min.height, max.height),
                }
            };
            if extent.width == 0 || extent.height == 0 {
                return Ok(());
            }

            gpu.device.device_wait_idle()?;
            let mut count = caps.min_image_count + 1;
            if caps.max_image_count != 0 {
                count = count.min(caps.max_image_count);
            }
            let info = vk::SwapchainCreateInfoKHR::default()
                .surface(surface)
                .min_image_count(count)
                .image_format(self.format.format)
                .image_color_space(self.format.color_space)
                .image_extent(extent)
                .image_array_layers(1)
                .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                .pre_transform(caps.current_transform)
                .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                .present_mode(vk::PresentModeKHR::FIFO)
                .clipped(true)
                .old_swapchain(self.handle);
            let new = self.loader.create_swapchain(&info, None)?;
            self.destroy_images();
            self.handle = new;
            self.extent = extent;

            self.images = self.loader.get_swapchain_images(new)?;
            for &image in &self.images {
                let view =
                    gpu.create_view(image, self.format.format, vk::ImageAspectFlags::COLOR)?;
                self.views.push(view);
                self.render_done
                    .push(gpu.device.create_semaphore(&Default::default(), None)?);
            }
            self.depth = Some(gpu.create_image(
                extent,
                DEPTH_FORMAT,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                vk::ImageAspectFlags::DEPTH,
            )?);
        }
        self.stale = false;
        Ok(())
    }

    /// Draws and presents one frame. Returns `false` if there was nothing to draw into.
    fn draw(&mut self, renderer: &Renderer, window: &sdl3::video::Window, t: f32) -> Result<bool> {
        if self.stale {
            self.recreate(window)?;
            if self.stale {
                return Ok(false);
            }
        }
        let device = &self.gpu.device;
        unsafe {
            device.wait_for_fences(&[self.frame_done], true, u64::MAX)?;

            let acquired = self.loader.acquire_next_image(
                self.handle,
                u64::MAX,
                self.image_ready,
                vk::Fence::null(),
            );
            let index = match acquired {
                Ok((index, suboptimal)) => {
                    self.stale = suboptimal;
                    index
                }
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.stale = true;
                    return Ok(false);
                }
                Err(error) => return Err(error.into()),
            };
            // Reset only now that we are sure to submit, or the next wait would hang.
            device.reset_fences(&[self.frame_done])?;

            let i = index as usize;
            let depth = self.depth.as_ref().ok_or("no depth image")?;
            device.begin_command_buffer(self.cmd, &Default::default())?;
            renderer.record(
                self.cmd,
                (self.images[i], self.views[i]),
                (depth.image, depth.view),
                self.extent,
                t,
            );
            let to_present = [vk::ImageMemoryBarrier2::default()
                .image(self.images[i])
                .subresource_range(whole_image(vk::ImageAspectFlags::COLOR))
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)];
            device.cmd_pipeline_barrier2(
                self.cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&to_present),
            );
            device.end_command_buffer(self.cmd)?;

            let wait = [vk::SemaphoreSubmitInfo::default()
                .semaphore(self.image_ready)
                .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
            let signal = [vk::SemaphoreSubmitInfo::default()
                .semaphore(self.render_done[i])
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            let cmds = [vk::CommandBufferSubmitInfo::default().command_buffer(self.cmd)];
            let submit = vk::SubmitInfo2::default()
                .wait_semaphore_infos(&wait)
                .command_buffer_infos(&cmds)
                .signal_semaphore_infos(&signal);
            device.queue_submit2(self.gpu.queue, &[submit], self.frame_done)?;

            let present = vk::PresentInfoKHR::default()
                .wait_semaphores(std::slice::from_ref(&self.render_done[i]))
                .swapchains(std::slice::from_ref(&self.handle))
                .image_indices(std::slice::from_ref(&index));
            match self.loader.queue_present(self.gpu.queue, &present) {
                Ok(false) => {}
                Ok(true) | Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.stale = true,
                Err(error) => return Err(error.into()),
            }
        }
        Ok(true)
    }

    /// Frees everything that depends on the window size. The GPU must be idle.
    fn destroy_images(&mut self) {
        unsafe {
            for view in self.views.drain(..) {
                self.gpu.device.destroy_image_view(view, None);
            }
            for semaphore in self.render_done.drain(..) {
                self.gpu.device.destroy_semaphore(semaphore, None);
            }
            if let Some(depth) = self.depth.take() {
                self.gpu.destroy_image(&depth);
            }
            self.loader.destroy_swapchain(self.handle, None);
        }
    }
}

impl Drop for Swapchain<'_> {
    fn drop(&mut self) {
        // Nothing to report if this fails: we are on the way out.
        let _ = unsafe { self.gpu.device.device_wait_idle() };
        self.destroy_images();
        unsafe {
            self.gpu.device.destroy_semaphore(self.image_ready, None);
            self.gpu.device.destroy_fence(self.frame_done, None);
            self.gpu.device.destroy_command_pool(self.pool, None);
        }
    }
}
