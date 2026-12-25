//! Renoise-style controls, each drawn into a given rectangle: buttons, popups, the segmented
//! switch, value boxes, checkboxes and group panels.

use super::paint;
use super::theme::{self, *};
use egui::emath::GuiRounding;
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui,
    UiBuilder, pos2, vec2,
};

/// The height of one control row.
pub const CTRL_H: f32 = 18.0;

pub fn text_width(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x)
}

/// The text, cut with an ellipsis so it fits `width`.
pub fn fit_text(ui: &Ui, text: &str, font: FontId, width: f32) -> String {
    if text_width(ui, text, font.clone()) <= width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    while n > 0 {
        n -= 1;
        let cut: String = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
        if text_width(ui, &cut, font.clone()) <= width {
            return cut;
        }
    }
    String::new()
}

/// A box with a one-pixel edge, snapped to whole screen pixels. A stroke at a display scale such
/// as 125% can fall between two screen pixels and fade away; a filled edge one screen pixel wide
/// stays sharp at any scale. Returns the snapped rectangle.
pub fn framed(ui: &Ui, rect: Rect, radius: CornerRadius, fill: Color32, edge: Color32) -> Rect {
    let ppp = ui.ctx().pixels_per_point();
    let r = rect.round_to_pixels(ppp);
    // No two boxes share a place, so the place names the box.
    let place = paint::rect_key(r);
    paint::cached(ui, place, (place, radius, fill, edge), |p| {
        p.rect_filled(r, radius, edge);
        p.rect_filled(r.shrink(1.0 / ppp), radius, fill);
    });
    r
}

/// A group panel: the darker inset box around the circle and the pad editor.
pub fn group(ui: &Ui, rect: Rect) {
    framed(ui, rect, 3.into(), GROUP, GROUP_EDGE);
}

/// A text label, left- or right-aligned in its rectangle, centred vertically. Its hover area is
/// the text itself, so labels that share a row never show two tooltips at once.
pub fn label(
    ui: &Ui,
    rect: Rect,
    text: &str,
    font: FontId,
    color: Color32,
    align: Align2,
) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let size = galley.size();
    let x = match align.x() {
        egui::Align::Min => rect.left(),
        egui::Align::Center => rect.center().x - size.x / 2.0,
        egui::Align::Max => rect.right() - size.x,
    };
    let min = pos2(x, rect.center().y - size.y / 2.0);
    ui.painter().galley(min, galley, color);
    let hover = Rect::from_min_size(min, size);
    ui.interact(
        hover,
        ui.scope_id().with(("label", rect.min.x as i32, rect.min.y as i32, align.x() as u8)),
        Sense::hover(),
    )
}

/// Paint a button face: fill, dark edge and a faint top highlight.
pub fn button_face(ui: &Ui, rect: Rect, fill: Color32, radius: f32) {
    let r = framed(ui, rect, (radius as u8).into(), fill, BUTTON_EDGE);
    let px = 1.0 / ui.ctx().pixels_per_point();
    let top = Rect::from_min_size(r.min + vec2(2.0 * px, px), vec2(r.width() - 4.0 * px, px));
    ui.painter().rect_filled(top, 0.0, fill.gamma_multiply(1.08));
}

/// A push button. `fill` is `None` for the theme's button colour.
pub fn button(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    text: &str,
    fill: Option<Color32>,
    font: FontId,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click_and_drag() } else { Sense::hover() };
    let resp = ui.interact(rect, ui.scope_id().with(id), sense);
    let mut fill = fill.unwrap_or(BUTTON);
    if !enabled {
        fill = Color32::from_rgb(66, 66, 66);
    } else if resp.is_pointer_button_down_on() {
        fill = fill.gamma_multiply(0.85);
    } else if resp.hovered() {
        fill = fill.gamma_multiply(1.1);
    }
    button_face(ui, rect, fill, 2.0);
    let color = if enabled { theme::text_on(fill) } else { Color32::from_rgb(140, 140, 140) };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    resp
}

/// The arrow box at the right end of a popup.
fn popup_arrow(ui: &Ui, rect: Rect) {
    let b =
        Rect::from_min_max(pos2(rect.right() - 16.0, rect.top() + 1.0), rect.max - vec2(1.0, 1.0));
    ui.painter().rect_filled(b, 1.0, BUTTON);
    let c = b.center();
    let tri = vec![pos2(c.x - 4.0, c.y - 2.0), pos2(c.x + 4.0, c.y - 2.0), pos2(c.x, c.y + 3.0)];
    ui.painter().add(Shape::convex_polygon(tri, TEXT_STRONG, Stroke::NONE));
}

/// A popup: a dark field with the chosen item and an arrow box. Returns the index chosen this
/// frame. `None` in `items` is a separator.
pub fn popup(
    ui: &mut Ui,
    id: &str,
    rect: Rect,
    shown: &str,
    items: &[Option<String>],
    current: Option<usize>,
) -> (Option<usize>, Response) {
    let mut chosen = None;
    let inner = ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().interact_size.y = rect.height();
        ui.spacing_mut().combo_width = rect.width();
        egui::ComboBox::from_id_salt(id)
            .width(rect.width())
            .height(420.0)
            .selected_text(egui::RichText::new(shown).color(TEXT_STRONG))
            .icon(|_, _, _, _| {})
            .show_ui(ui, |ui| {
                ui.style_mut().visuals.widgets.hovered.weak_bg_fill = ACCENT;
                ui.style_mut().visuals.widgets.hovered.bg_fill = ACCENT;
                for (i, item) in items.iter().enumerate() {
                    match item {
                        Some(text) => {
                            if ui.selectable_label(current == Some(i), text.as_str()).clicked() {
                                chosen = Some(i);
                            }
                        }
                        None => {
                            ui.separator();
                        }
                    }
                }
            })
    });
    let resp = inner.inner.response;
    popup_arrow(ui, resp.rect);
    (chosen, resp)
}

/// A segmented switch. Returns the segment clicked this frame.
pub fn switch(
    ui: &mut Ui,
    id: &str,
    rect: Rect,
    items: &[&str],
    selected: usize,
) -> (Option<usize>, Response) {
    let n = items.len() as f32;
    let w = rect.width() / n;
    let mut clicked = None;
    let whole = ui.interact(rect, ui.scope_id().with(id), Sense::hover());
    for (i, item) in items.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(rect.left() + w * i as f32, rect.top()),
            vec2(w, rect.height()),
        );
        let resp = ui.interact(r, ui.scope_id().with((id, i)), Sense::click());
        let on = i == selected;
        let mut fill = if on { ACCENT } else { BUTTON };
        if resp.hovered() && !on {
            fill = fill.gamma_multiply(1.1);
        }
        let radius = CornerRadius {
            nw: if i == 0 { 2 } else { 0 },
            sw: if i == 0 { 2 } else { 0 },
            ne: if i + 1 == items.len() { 2 } else { 0 },
            se: if i + 1 == items.len() { 2 } else { 0 },
        };
        framed(ui, r, radius, fill, BUTTON_EDGE);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *item, font(SIZE), TEXT_STRONG);
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    (clicked, whole)
}

/// A Renoise value box: two arrows and the value. Click an arrow or scroll to change it.
pub fn valuebox(
    ui: &mut Ui,
    id: &str,
    rect: Rect,
    value: i32,
    min: i32,
    max: i32,
    show: impl Fn(i32) -> String,
) -> (Option<i32>, Response) {
    let resp = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    framed(ui, rect, 2.into(), FIELD, FIELD_EDGE);
    let p = ui.painter();
    let c = pos2(rect.left() + 9.0, rect.center().y);
    let left = vec![pos2(c.x + 2.0, c.y - 4.0), pos2(c.x + 2.0, c.y + 4.0), pos2(c.x - 3.0, c.y)];
    let c2 = pos2(rect.left() + 20.0, rect.center().y);
    let right =
        vec![pos2(c2.x - 2.0, c2.y - 4.0), pos2(c2.x - 2.0, c2.y + 4.0), pos2(c2.x + 3.0, c2.y)];
    let arrow = Color32::from_rgb(170, 170, 170);
    p.add(Shape::convex_polygon(left, arrow, Stroke::NONE));
    p.add(Shape::convex_polygon(right, arrow, Stroke::NONE));
    p.text(
        pos2(rect.left() + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        show(value),
        font_mono(),
        TEXT_STRONG,
    );
    let mut new = None;
    if resp.clicked()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        if pos.x < rect.left() + 14.0 {
            new = Some(value - 1);
        } else if pos.x < rect.left() + 26.0 {
            new = Some(value + 1);
        }
    }
    if resp.hovered() {
        // One step per wheel notch: count the wheel events, not the smoothed scroll.
        let steps: i32 = ui.input(|i| {
            i.raw
                .events
                .iter()
                .map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } if delta.y > 0.0 => 1,
                    egui::Event::MouseWheel { delta, .. } if delta.y < 0.0 => -1,
                    _ => 0,
                })
                .sum()
        });
        if steps != 0 {
            new = Some(value + steps);
        }
    }
    (new.map(|v| v.clamp(min, max)).filter(|v| *v != value), resp)
}

/// A checkbox: an orange box with a tick when on. The label is drawn by the caller.
pub fn checkbox(ui: &mut Ui, id: &str, pos: Pos2, on: bool) -> Response {
    let rect = Rect::from_min_size(pos, vec2(14.0, 14.0));
    let resp = ui.interact(rect.expand(2.0), ui.scope_id().with(id), Sense::click());
    if on {
        framed(ui, rect, 2.into(), ACCENT, BUTTON_EDGE);
        let p = ui.painter();
        let tick = vec![
            pos2(rect.left() + 3.5, rect.center().y),
            pos2(rect.left() + 6.0, rect.bottom() - 4.0),
            pos2(rect.right() - 3.0, rect.top() + 3.5),
        ];
        p.add(Shape::line(tick, Stroke::new(1.6, TEXT_STRONG)));
    } else {
        framed(ui, rect, 2.into(), FIELD, FIELD_EDGE);
    }
    resp
}

/// A single-line text field.
pub fn textfield(ui: &mut Ui, rect: Rect, text: &mut String, hint: &str) -> Response {
    ui.painter().rect_filled(rect, 2.0, TEXT_FIELD);
    ui.put(
        rect.shrink2(vec2(3.0, 0.0)),
        egui::TextEdit::singleline(text)
            .frame(egui::Frame::NONE)
            .hint_text(hint)
            .font(font(SIZE))
            .text_color(TEXT_STRONG)
            .align(Align2::LEFT_CENTER),
    )
}

/// A cursor that places controls left to right on one row.
pub struct Row {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub spacing: f32,
}

impl Row {
    pub fn new(x: f32, y: f32) -> Self {
        Row { x, y, h: CTRL_H, spacing: 4.0 }
    }

    /// The next rectangle of width `w`.
    pub fn next(&mut self, w: f32) -> Rect {
        let r = Rect::from_min_size(pos2(self.x, self.y), vec2(w, self.h));
        self.x += w + self.spacing;
        r
    }

    pub fn space(&mut self, w: f32) {
        self.x += w;
    }

    /// A label sized to its text.
    pub fn label(&mut self, ui: &Ui, text: &str, color: Color32) -> Response {
        let w = text_width(ui, text, font(SIZE));
        let r = self.next(w);
        label(ui, r, text, font(SIZE), color, Align2::LEFT_CENTER)
    }
}
