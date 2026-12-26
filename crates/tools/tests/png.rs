use std::{
    fs::{self, File},
    io::BufReader,
    path::Path,
};

use tools::save_png;

#[test]
fn saves_every_pixel() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("two.png");
    let _ = fs::remove_file(&path);
    let red_then_blue = [255, 0, 0, 255, 0, 0, 255, 255];
    save_png(&path, 2, 1, &red_then_blue).unwrap();

    let file = BufReader::new(File::open(path).unwrap());
    let mut picture = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; picture.output_buffer_size().unwrap()];
    let info = picture.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (2, 1));
    assert_eq!(pixels, red_then_blue);
}

#[test]
fn names_a_file_it_cannot_save() {
    let error = save_png(Path::new("/nowhere/a.png"), 1, 1, &[0; 4]).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("Couldn't save /nowhere/a.png: "),
        "{error}"
    );
}
