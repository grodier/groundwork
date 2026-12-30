use egui::{
    ClippedPrimitive, Color32, Context, CornerRadius, FontId, RawInput, ViewportId,
    epaint::{ImageDelta, TextureAtlas},
    pos2, vec2,
};

/// Lays out lines of text in a panel at the window's top left corner.
#[derive(Default)]
pub struct TextPanel {
    context: Context,
    shown: Option<(String, f32)>,
}

pub struct LaidOutText {
    pub primitives: Vec<ClippedPrimitive>,
    /// The picture of every letter laid out so far, when it has changed.
    pub new_font_image: Option<ImageDelta>,
    pub pixels_per_point: f32,
}

impl TextPanel {
    /// `None` if this is what it laid out last time.
    pub fn lay_out(&mut self, text: &str, pixels_per_point: f32) -> Option<LaidOutText> {
        let is_shown = self
            .shown
            .as_ref()
            .is_some_and(|(shown, density)| shown == text && *density == pixels_per_point);
        if is_shown {
            return None;
        }
        self.shown = Some((text.to_owned(), pixels_per_point));

        let mut input = RawInput::default();
        let window = input.viewports.entry(ViewportId::ROOT).or_default();
        window.native_pixels_per_point = Some(pixels_per_point);
        let mut output = self.context.run_ui(input, |ui| {
            let painter = ui.painter();
            let lines =
                painter.layout_no_wrap(text.to_owned(), FontId::monospace(13.0), Color32::WHITE);
            let corner = pos2(16.0, 14.0);
            painter.rect_filled(
                lines
                    .rect
                    .translate(corner.to_vec2())
                    .expand2(vec2(8.0, 6.0)),
                CornerRadius::same(4),
                Color32::from_black_alpha(217),
            );
            painter.galley(corner, lines, Color32::WHITE);
        });

        // `egui` offers only the part of the font image that changed, but updating part of an image
        // in `egui-ash-renderer` lets Vulkan throw away the rest.
        let has_new_letters = !output.textures_delta.is_empty();
        output.textures_delta.clear();
        let new_font_image = has_new_letters.then(|| {
            let whole_image = self.context.fonts(|fonts| fonts.image());
            ImageDelta::full(whole_image, TextureAtlas::texture_options())
        });
        Some(LaidOutText {
            primitives: self.context.tessellate(output.shapes, pixels_per_point),
            new_font_image,
            pixels_per_point,
        })
    }
}
