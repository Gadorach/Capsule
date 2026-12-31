use egui::{Color32, Context, CornerRadius, Frame, Margin, Stroke, Style, TextStyle, Vec2};

/// Size of the signs of the buttons.
pub const ICON_SIZE: f32 = 15.0;

const PANEL: Color32 = Color32::from_rgb(38, 39, 43);
const FIELD: Color32 = Color32::from_rgb(26, 27, 30);
const BUTTON: Color32 = Color32::from_rgb(58, 60, 66);
const HOVERED: Color32 = Color32::from_rgb(76, 79, 88);
const PRESSED: Color32 = Color32::from_rgb(92, 96, 108);
const ACCENT: Color32 = Color32::from_rgb(178, 98, 22);
const TEXT: Color32 = Color32::from_rgb(222, 224, 229);
const STRONG_TEXT: Color32 = Color32::WHITE;
const LINE: Color32 = Color32::from_rgb(22, 23, 26);
const CORNER: u8 = 4;
const BODY_SIZE: f32 = 13.0;
const SMALL_SIZE: f32 = 11.0;
const MARGIN: i8 = 8;
/// Width that the bar of a list has for itself.
const BAR_WIDTH: f32 = 10.0;

/// How the panels of the editor look.
#[derive(Debug, Clone, Copy)]
pub struct PanelStyle;

impl PanelStyle {
    /// Draws something with the look of the editor, which what is drawn afterwards does not have.
    pub fn with<T>(context: &Context, draw: impl FnOnce() -> T) -> T {
        let usual = context.global_style();
        context.global_style_mut(change);
        let drawn = draw();
        context.set_global_style(usual);
        drawn
    }

    /// What is behind a panel.
    pub fn frame() -> Frame {
        Frame::new()
            .fill(PANEL)
            .inner_margin(Margin::same(MARGIN))
            .stroke(Stroke::new(1.0, LINE))
    }
}

fn change(style: &mut Style) {
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(8.0, 3.0);
    style.spacing.scroll.floating_allocated_width = BAR_WIDTH;
    for (text, font) in &mut style.text_styles {
        match text {
            TextStyle::Body | TextStyle::Button | TextStyle::Monospace => font.size = BODY_SIZE,
            TextStyle::Small => font.size = SMALL_SIZE,
            _ => {}
        }
    }
    let visuals = &mut style.visuals;
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = FIELD;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke.color = STRONG_TEXT;
    let widgets = &mut visuals.widgets;
    let looks = [
        (&mut widgets.inactive, BUTTON, TEXT),
        (&mut widgets.hovered, HOVERED, STRONG_TEXT),
        (&mut widgets.active, PRESSED, STRONG_TEXT),
        (&mut widgets.open, HOVERED, STRONG_TEXT),
    ];
    for (look, fill, text) in looks {
        look.bg_fill = fill;
        look.weak_bg_fill = fill;
        look.bg_stroke = Stroke::NONE;
        look.fg_stroke.color = text;
        look.corner_radius = CornerRadius::same(CORNER);
        look.expansion = 0.0;
    }
    widgets.noninteractive.fg_stroke.color = TEXT;
    widgets.noninteractive.bg_stroke.color = BUTTON;
}
