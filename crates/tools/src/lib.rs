mod debug_text;
mod stress_test_shapes;
mod text_panel;

use std::{error::Error, fs, path::Path, time::Duration};

pub use debug_text::DebugText;
pub use stress_test_shapes::StressTestShapes;
pub use text_panel::{LaidOutText, TextPanel};

/// Like "1.2 ms", or "n/a" for `None`.
pub fn format_time(time: Option<Duration>) -> String {
    time.map_or("n/a".to_owned(), |time| {
        format!("{:.1} ms", time.as_secs_f64() * 1000.0)
    })
}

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
