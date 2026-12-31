use egui::{
    ClippedPrimitive, Color32, ColorImage, Context, Frame, Margin, RawInput, RichText, ViewportId,
};

/// Sits at the window's top left corner.
#[derive(Default)]
pub struct TextPanel {
    context: Context,
    last_laid_out: Option<(String, f32)>,
}

pub struct LaidOutText {
    pub primitives: Vec<ClippedPrimitive>,
    /// Every letter laid out so far.
    pub new_font_image: Option<ColorImage>,
}

impl TextPanel {
    /// `None` if this is what it laid out last time.
    pub fn lay_out(&mut self, text: &str, pixels_per_point: f32) -> Option<LaidOutText> {
        let is_shown = self
            .last_laid_out
            .as_ref()
            .is_some_and(|(last_text, density)| last_text == text && *density == pixels_per_point);
        if is_shown {
            return None;
        }
        self.last_laid_out = Some((text.to_owned(), pixels_per_point));

        let mut input = RawInput::default();
        let window = input.viewports.entry(ViewportId::ROOT).or_default();
        window.native_pixels_per_point = Some(pixels_per_point);
        let mut output = self.context.run_ui(input, |ui| {
            Frame::new()
                .outer_margin(8)
                .inner_margin(Margin::symmetric(8, 6))
                .corner_radius(4)
                .fill(Color32::from_black_alpha(217))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(text)
                            .monospace()
                            .size(13.0)
                            .color(Color32::WHITE),
                    )
                });
        });

        let has_new_letters = !output.textures_delta.is_empty();
        output.textures_delta.clear();
        Some(LaidOutText {
            primitives: self.context.tessellate(output.shapes, pixels_per_point),
            new_font_image: has_new_letters.then(|| self.context.fonts(|fonts| fonts.image())),
        })
    }
}
