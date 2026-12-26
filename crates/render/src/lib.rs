mod gpu;

use std::{error::Error, fs, path::Path, slice};

use ash::vk;

use gpu::{Gpu, with_gpu};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const SKY_LINEAR: [f32; 4] = [0.2423, 0.6172, 0.8308, 1.0];
const WHOLE_IMAGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};

/// Draws the sky without a window, saves it as a PNG and returns the name of the graphics driver.
///
/// Debug builds check every Vulkan call and return an error if one is wrong.
pub fn save_picture(path: &Path, width: u32, height: u32) -> Result<String> {
    let (driver, pixels) = with_gpu(|gpu| Ok((gpu.driver.clone(), draw_sky(gpu, width, height)?)))?;

    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    fs::write(path, file).map_err(|error| format!("Couldn't save {}: {error}", path.display()))?;
    Ok(driver)
}

fn draw_sky(gpu: &Gpu, width: u32, height: u32) -> Result<Vec<u8>> {
    let device = gpu.device;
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

    unsafe {
        let image = device.create_image(
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk::Format::R8G8B8A8_SRGB)
                .extent(extent)
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC),
            None,
        )?;
        let image_memory = gpu.allocate(
            device.get_image_memory_requirements(image),
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )?;
        device.bind_image_memory(image, image_memory, 0)?;

        let buffer = device.create_buffer(
            &vk::BufferCreateInfo::default()
                .size(byte_count)
                .usage(vk::BufferUsageFlags::TRANSFER_DST),
            None,
        )?;
        let buffer_memory = gpu.allocate(
            device.get_buffer_memory_requirements(buffer),
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;
        device.bind_buffer_memory(buffer, buffer_memory, 0)?;

        gpu.run_commands(|commands| {
            let ready_to_fill = [vk::ImageMemoryBarrier2::default()
                .image(image)
                .subresource_range(WHOLE_IMAGE)
                .dst_stage_mask(vk::PipelineStageFlags2::CLEAR)
                .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)];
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

            let ready_to_copy = [vk::ImageMemoryBarrier2::default()
                .image(image)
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
                image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                buffer,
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

        let mapped =
            device.map_memory(buffer_memory, 0, byte_count, vk::MemoryMapFlags::empty())?;
        let pixels = slice::from_raw_parts(mapped.cast::<u8>(), byte_count as usize).to_vec();

        device.destroy_buffer(buffer, None);
        device.free_memory(buffer_memory, None);
        device.destroy_image(image, None);
        device.free_memory(image_memory, None);
        Ok(pixels)
    }
}
