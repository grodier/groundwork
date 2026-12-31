mod gpu;
mod graphics_timer;
mod picture;
mod scene;
mod text;
mod window;

use std::error::Error;

use ash::vk;

pub use gpu::{VULKAN_LIBRARY, check_vulkan};
pub use picture::{Picture, PictureDrawTimes, PictureRenderer, draw_picture};
pub use scene::{Camera, VERTICAL_FIELD_OF_VIEW_RADIANS};
pub use window::{WindowDrawTimes, WindowRenderer};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const WHOLE_IMAGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};
