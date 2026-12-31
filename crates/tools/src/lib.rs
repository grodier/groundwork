mod added_shapes;
mod frame_times;
mod text_panel;

use std::{error::Error, fs, path::Path};

pub use added_shapes::AddedShapes;
pub use frame_times::FrameTimes;
pub use text_panel::{LaidOutText, TextPanel};

pub fn save_png(
    path: &Path,
    width: u32,
    height: u32,
    rgba_pixels: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba_pixels)?;
    writer.finish()?;
    fs::write(path, file).map_err(|error| format!("Couldn't save {}: {error}", path.display()))?;
    Ok(())
}
