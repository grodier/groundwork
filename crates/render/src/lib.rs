mod gpu;
mod picture;
mod scene;
mod window;

use std::error::Error;

use ash::vk;

pub use gpu::{VULKAN_LIBRARY, check_vulkan};
pub use picture::{Picture, draw_picture};
pub use scene::Camera;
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
