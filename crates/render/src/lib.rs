mod gpu;
mod window;

use std::{error::Error, slice};

use ash::vk;

pub use gpu::VULKAN_LIBRARY;
use gpu::{Gpu, Instance, Messages};
pub use window::WindowRenderer;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const SKY_LINEAR: [f32; 4] = [0.2423, 0.6172, 0.8308, 1.0];
const WHOLE_IMAGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};

pub struct Picture {
    pub rgba_pixels: Vec<u8>,
    pub driver: String,
}

/// Debug builds check every Vulkan call and return an error if one is wrong.
pub fn draw_picture(width: u32, height: u32) -> Result<Picture> {
    let messages = Messages::default();
    let picture = Instance::new(&messages, &[])
        .and_then(|instance| Gpu::new(instance, None))
        .and_then(|gpu| {
            Ok(Picture {
                rgba_pixels: draw_sky(&gpu, width, height)?,
                driver: gpu.driver.clone(),
            })
        });
    messages.check(picture)
}

fn draw_sky(gpu: &Gpu, width: u32, height: u32) -> Result<Vec<u8>> {
    let device = &gpu.device;
    let sides = 1..=gpu.max_image_side();
    if !sides.contains(&width) || !sides.contains(&height) {
        return Err(format!(
            "A picture can't be {width}x{height}. {} draws 1 to {} pixels each way.",
            gpu.driver,
            sides.end()
        )
        .into());
    }
    let extent = vk::Extent3D {
        width,
        height,
        depth: 1,
    };
    let byte_count = u64::from(width) * u64::from(height) * 4;
    let image = gpu.create_image(
        extent,
        vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC,
    )?;
    let buffer = gpu.create_readable_buffer(byte_count)?;

    gpu.run_commands(|commands| unsafe {
        fill_with_sky(device, commands, image.handle);

        let ready_to_copy = [vk::ImageMemoryBarrier2::default()
            .image(image.handle)
            .subresource_range(WHOLE_IMAGE)
            .src_stage_mask(vk::PipelineStageFlags2::CLEAR)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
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
                .image_extent(extent)],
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

/// Leaves the image in the `TRANSFER_DST_OPTIMAL` layout, written by the `CLEAR` stage.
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
