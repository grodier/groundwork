mod gpu;
mod picture;
mod window;

use std::error::Error;

use ash::vk;

pub use gpu::VULKAN_LIBRARY;
pub use picture::{Picture, draw_picture};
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
