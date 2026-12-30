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
    for new_letter in ["0", "1"] {
        let laid_out = panel.lay_out(new_letter, 1.0).unwrap();
        assert!(laid_out.new_font_image.unwrap().is_whole());
    }
    assert!(panel.lay_out("0", 1.0).unwrap().new_font_image.is_none());
}
