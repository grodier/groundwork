// Renders one frame into an off-screen image and writes it as a PPM. No window, no display.
use crate::Result;
use crate::gpu::{Gpu, whole_image};
use crate::renderer::{DEPTH_FORMAT, Renderer};
use ash::vk;
use std::io::Write;

const SIZE: vk::Extent2D = vk::Extent2D {
    width: 1280,
    height: 720,
};
const FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;

pub fn save(path: &str) -> Result<()> {
    let gpu = Gpu::new(None)?;
    let renderer = Renderer::new(&gpu, FORMAT)?;
    let device = &gpu.device;

    let color = gpu.create_image(
        SIZE,
        FORMAT,
        vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        vk::ImageAspectFlags::COLOR,
    )?;
    let depth = gpu.create_image(
        SIZE,
        DEPTH_FORMAT,
        vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
        vk::ImageAspectFlags::DEPTH,
    )?;
    let bytes = (SIZE.width * SIZE.height * 4) as u64;
    let readback = gpu.create_buffer(bytes, vk::BufferUsageFlags::TRANSFER_DST)?;

    // An error below skips the clean-up; the process is about to exit anyway.
    unsafe {
        let pool = device.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(gpu.queue_family),
            None,
        )?;
        let cmd = device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(pool)
                .command_buffer_count(1),
        )?[0];
        device.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())?;

        renderer.record(
            cmd,
            (color.image, color.view),
            (depth.image, depth.view),
            SIZE,
            1.0,
        );

        let to_source = [vk::ImageMemoryBarrier2::default()
            .image(color.image)
            .subresource_range(whole_image(vk::ImageAspectFlags::COLOR))
            .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
            .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)];
        device.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().image_memory_barriers(&to_source),
        );

        let region = vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(SIZE.into());
        device.cmd_copy_image_to_buffer(
            cmd,
            color.image,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            readback.buffer,
            &[region],
        );

        // Make the copy visible to the CPU.
        let to_host = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)];
        device.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().memory_barriers(&to_host),
        );

        device.end_command_buffer(cmd)?;
        let cmds = [vk::CommandBufferSubmitInfo::default().command_buffer(cmd)];
        let submit = vk::SubmitInfo2::default().command_buffer_infos(&cmds);
        device.queue_submit2(gpu.queue, &[submit], vk::Fence::null())?;
        device.queue_wait_idle(gpu.queue)?;

        let mapped = device.map_memory(readback.memory, 0, bytes, vk::MemoryMapFlags::empty())?;
        let rgba = std::slice::from_raw_parts(mapped.cast::<u8>(), bytes as usize);
        let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
        write!(file, "P6\n{} {}\n255\n", SIZE.width, SIZE.height)?;
        for pixel in rgba.chunks_exact(4) {
            file.write_all(&pixel[..3])?;
        }
        file.flush()?;

        device.unmap_memory(readback.memory);
        device.destroy_command_pool(pool, None);
    }
    gpu.destroy_buffer(&readback);
    gpu.destroy_image(&depth);
    gpu.destroy_image(&color);
    println!("wrote {path}");
    Ok(())
}
