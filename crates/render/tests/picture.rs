use render::draw_picture;

#[test]
fn every_pixel_is_sky() {
    let picture = draw_picture(64, 36).unwrap();
    assert_eq!(picture.rgba_pixels.len(), 64 * 36 * 4);
    for pixel in picture.rgba_pixels.as_chunks().0 {
        assert_eq!(pixel, &[135, 206, 235, 255]);
    }
}

#[test]
fn rejects_a_size_the_driver_cannot_draw() {
    for (width, height) in [(0, 36), (64, 0), (u32::MAX, 36)] {
        let Err(error) = draw_picture(width, height) else {
            panic!("drew {width}x{height}");
        };
        assert!(
            error
                .to_string()
                .starts_with(&format!("A picture can't be {width}x{height}.")),
            "{error}"
        );
    }
}
