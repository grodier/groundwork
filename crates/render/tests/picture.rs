use std::{
    fs::{self, File},
    io::BufReader,
    path::Path,
};

use render::save_picture;

#[test]
fn every_pixel_is_sky() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("sky.png");
    let _ = fs::remove_file(&path);
    save_picture(&path, 64, 36).unwrap();

    let file = BufReader::new(File::open(path).unwrap());
    let mut picture = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; picture.output_buffer_size().unwrap()];
    let info = picture.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (64, 36));
    assert_eq!(pixels.len(), 64 * 36 * 4);
    for pixel in pixels.as_chunks().0 {
        assert_eq!(pixel, &[135, 206, 235, 255]);
    }
}

#[test]
fn rejects_a_size_the_driver_cannot_draw() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("impossible.png");
    let _ = fs::remove_file(&path);
    for (width, height) in [(0, 36), (64, 0), (u32::MAX, 36)] {
        let error = save_picture(&path, width, height).unwrap_err().to_string();
        assert!(
            error.starts_with(&format!("A picture can't be {width}x{height}.")),
            "{error}"
        );
    }
    assert!(!path.exists());
}
