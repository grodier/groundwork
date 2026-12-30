use std::slice;

use ash::vk;
use world::Entity;

use crate::{
    Result, WHOLE_IMAGE,
    gpu::{Gpu, ValidationMessages, Vulkan},
    scene::{Camera, SceneRenderer},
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
    let messages = ValidationMessages::default();
    let picture = Vulkan::new(&messages, &[])
        .and_then(|vulkan| Gpu::new(vulkan, None))
        .and_then(|gpu| {
            Ok(Picture {
                rgba_pixels: draw_pixels(&gpu, entities, camera, vk::Extent2D { width, height })?,
                driver: gpu.driver.clone(),
            })
        });
    messages.check(picture)
}

fn draw_pixels(
    gpu: &Gpu,
    entities: &[Entity],
    camera: &Camera,
    extent: vk::Extent2D,
) -> Result<Vec<u8>> {
    let device = &gpu.device;
    let vk::Extent2D { width, height } = extent;
    let sides = 1..=gpu.max_image_side();
    if !sides.contains(&width) || !sides.contains(&height) {
        return Err(format!(
            "A picture can't be {width}x{height}. {} draws 1 to {} pixels each way.",
            gpu.driver,
            sides.end()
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
    let renderer = SceneRenderer::new(gpu, format)?;
    let frame = renderer.prepare(entities, camera, extent)?;
    let byte_count = u64::from(width) * u64::from(height) * 4;
    let buffer = gpu.create_buffer(byte_count, vk::BufferUsageFlags::TRANSFER_DST)?;

    gpu.run_commands(|commands| unsafe {
        renderer.draw(commands, &frame, &image);

        let ready_to_copy = [vk::ImageMemoryBarrier2::default()
            .image(image.handle)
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
            image.handle,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            buffer.handle,
            &[vk::BufferImageCopy::default()
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .layer_count(1),
                )
                .image_extent(extent.into())],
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

    unsafe {
        let mapped =
            device.map_memory(buffer.memory, 0, byte_count, vk::MemoryMapFlags::empty())?;
        Ok(slice::from_raw_parts(mapped.cast::<u8>(), byte_count as usize).to_vec())
    }
}
