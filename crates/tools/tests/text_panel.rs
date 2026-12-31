use tools::TextPanel;

#[test]
fn lays_out_again_only_when_the_text_or_pixel_density_changes() {
    let mut panel = TextPanel::default();
    assert!(panel.lay_out("0.4 ms", 1.0).is_some());
    assert!(panel.lay_out("0.4 ms", 1.0).is_none());
    assert!(panel.lay_out("0.5 ms", 1.0).is_some());
    assert!(panel.lay_out("0.5 ms", 2.0).is_some());
    assert!(panel.lay_out("0.5 ms", 2.0).is_none());
}

#[test]
fn a_new_letter_comes_with_the_whole_font_image() {
    let mut panel = TextPanel::default();
    let mut new_font_image = |text| panel.lay_out(text, 1.0).unwrap().new_font_image;
    let first = new_font_image("0").unwrap();
    let second = new_font_image("1").unwrap();
    assert_eq!(first.size, second.size);
    assert!(new_font_image("0").is_none());
}
