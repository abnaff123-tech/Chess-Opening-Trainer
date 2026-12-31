//! Themed pieces shared by the opening screens.

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use super::{
    icons::{self, Icon},
    theme::{Palette, Theme, hex},
};

pub const DUE: u32 = 0xffb347ff;

pub fn radius(theme: Theme) -> CornerRadius {
    CornerRadius::same(if theme == Theme::Bleach { 2 } else { 9 })
}

/// A theme's heading: its title font, in capitals for Bleach.
pub fn title(theme: Theme, p: &Palette, text: &str, size: f32) -> RichText {
    let text = if theme == Theme::Bleach { text.to_uppercase() } else { text.to_string() };
    RichText::new(text).font(FontId::new(size, theme.title_font())).strong().color(p.ink)
}

/// Solid accent when `primary`, otherwise tinted with an outline.
pub fn button_at(
    ui: &mut Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    theme: Theme,
    p: &Palette,
    primary: bool,
) -> Response {
    let response = ui
        .interact(rect, ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hot = response.hovered();
    let (fill, border, ink) = if primary {
        let fill = if hot { p.primary.lerp_to_gamma(Color32::WHITE, 0.16) } else { p.primary };
        (fill, fill, p.primary_ink)
    } else {
        let fill = p.accent.gamma_multiply(if hot { 0.28 } else { 0.10 });
        (fill, p.accent.gamma_multiply(if hot { 1.0 } else { 0.65 }), p.ink)
    };
    ui.painter().rect(rect, radius(theme), fill, Stroke::new(1.0, border), StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), ink);
    response
}

/// Like `button_at`, placed by the layout.
pub fn button(ui: &mut Ui, label: &str, theme: Theme, p: &Palette, primary: bool) -> bool {
    let text = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.0), p.ink);
    let (rect, _) = ui.allocate_exact_size(vec2(text.size().x + 28.0, 32.0), Sense::hover());
    button_at(ui, rect, label, label, theme, p, primary).clicked()
}

pub fn progress(ui: &mut Ui, share: f32, p: &Palette) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    ui.painter().rect_filled(bar, 3.0, hex(0xffffff24));
    if share > 0.0 {
        let size = vec2((bar.width() * share).max(6.0), bar.height());
        ui.painter().rect_filled(Rect::from_min_size(bar.min, size), 3.0, p.accent);
    }
}

/// A small rounded label, such as the side to move.
pub fn pill(ui: &mut Ui, text: &str, fill: Color32, ink: Color32, border: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(12.0), ink);
    let (rect, _) = ui.allocate_exact_size(galley.size() + vec2(18.0, 8.0), Sense::hover());
    ui.painter().rect(rect, 10.0, fill, Stroke::new(1.0, border), StrokeKind::Inside);
    let at = rect.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, ink);
}

/// An outlined button holding only an icon.
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, theme: Theme, p: &Palette) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(52.0, 32.0), Sense::hover());
    let response = button_at(ui, rect, tip, "", theme, p, false);
    icons::paint(ui.painter(), rect.center(), icon, p.ink, 0.8);
    response.on_hover_text(tip).clicked()
}

/// An outlined button with an icon before its label.
pub fn labelled_icon_button(ui: &mut Ui, icon: Icon, label: &str, theme: Theme, p: &Palette) -> bool {
    let text = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.0), p.ink);
    let (rect, _) = ui.allocate_exact_size(vec2(text.size().x + 48.0, 32.0), Sense::hover());
    let response = button_at(ui, rect, label, "", theme, p, false);
    icons::paint(ui.painter(), pos2(rect.left() + 18.0, rect.center().y), icon, p.ink, 0.75);
    let at = pos2(rect.left() + 32.0, rect.center().y - text.size().y / 2.0);
    ui.painter().galley(at, text, p.ink);
    response.clicked()
}
