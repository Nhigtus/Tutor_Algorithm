//! Piezas propias de la interfaz: mosaicos, botones de icono e interruptores.

use crate::theme::{strong, Theme};
use crate::viz::mix;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Rect, Response, RichText, Sense,
    StrokeKind, Ui,
};

/// Separación entre mosaicos.
pub const GAP: i8 = 8;

/// Un mosaico: el contenedor de cada parte de la ventana.
pub fn tile(t: &Theme) -> Frame {
    Frame::new()
        .fill(t.panel.into())
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin { left: 14, right: 14, top: 10, bottom: 10 })
}

/// Título de un mosaico y, a la derecha, sus herramientas.
pub fn header(ui: &mut Ui, title: &str, tools: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_height(28.0);
        ui.label(RichText::new(title).family(strong()).size(14.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            tools(ui);
        });
    });
}

/// Botón de solo icono. `on` lo deja marcado.
pub fn icon(ui: &mut Ui, t: &Theme, glyph: &str, tip: &str, on: bool) -> Response {
    icon_sized(ui, t, glyph, tip, on, 28.0, 17.0)
}

pub fn icon_sized(ui: &mut Ui, t: &Theme, glyph: &str, tip: &str, on: bool, side: f32, size: f32) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    let enabled = ui.is_enabled();
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() && enabled, 0.12);
    let base = if on { Color32::from(t.elevado) } else { Color32::TRANSPARENT };
    ui.painter().rect_filled(r, 8.0, mix(base, t.elevado, hover));
    if resp.has_focus() {
        ui.painter().rect_stroke(r, 8.0, (1.5, Color32::from(t.lee)), StrokeKind::Inside);
    }
    let ink = if on { Color32::from(t.texto) } else { mix(t.texto_suave, t.texto, hover) };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(size), ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tip));
    resp.on_hover_text(tip)
}

/// Opciones en una sola pieza; la marca se desliza hasta la elegida.
/// Si `current` no es ninguna, no se marca nada.
pub fn segmented(ui: &mut Ui, t: &Theme, id: &str, current: usize, labels: &[&str]) -> Option<usize> {
    let font = FontId::new(13.0, strong());
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| ui.fonts(|f| f.layout_no_wrap(l.to_string(), font.clone(), Color32::WHITE).size().x) + 24.0)
        .collect();
    let h = 28.0;
    let (r, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 6.0, h), Sense::hover());
    ui.painter().rect_filled(r, 9.0, Color32::from(t.fondo));
    ui.painter().rect_stroke(r, 9.0, (1.0, Color32::from(t.borde)), StrokeKind::Inside);
    let left = |n: usize| r.min.x + 3.0 + widths[..n].iter().sum::<f32>();
    let id = ui.id().with(id);
    if current < labels.len() {
        let x = ui.ctx().animate_value_with_time(id, left(current), 0.16);
        let w = ui.ctx().animate_value_with_time(id.with("ancho"), widths[current], 0.16);
        ui.painter().rect_filled(Rect::from_min_size(pos2(x, r.min.y + 3.0), vec2(w, h - 6.0)), 7.0, Color32::from(t.elevado));
    }
    let mut chosen = None;
    for (n, l) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(left(n), r.min.y), vec2(widths[n], h));
        let resp = ui.interact(cell, id.with(n), Sense::click());
        let ink = if n == current {
            t.texto.into()
        } else {
            mix(t.texto_suave, t.texto, ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12))
        };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, l, font.clone(), ink);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, n == current, *l));
        if resp.clicked() && n != current {
            chosen = Some(n);
        }
    }
    chosen
}

/// El botón redondo principal: ejecutar, pausar, continuar o detener.
pub fn round_button(ui: &mut Ui, t: &Theme, glyph: &str, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let press = if resp.is_pointer_button_down_on() { 1.5 } else { 0.0 };
    ui.painter().circle_filled(r.center(), 21.0 + hover * 1.5 - press, mix(t.acento, t.texto, hover * 0.25));
    if resp.has_focus() {
        ui.painter().circle_stroke(r.center(), 24.0, (1.5, Color32::from(t.lee)));
    }
    let font = FontId::new(20.0, FontFamily::Name("llenos".into()));
    let ink = if t.oscuro { t.fondo } else { t.panel };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, font, ink.into());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    resp.on_hover_text(tip)
}

/// Botón principal con texto: lo primero que hay que pulsar en cada pantalla.
pub fn main_button(ui: &mut Ui, t: &Theme, glyph: &str, label: &str, tip: &str) -> Response {
    let ink = Color32::from(if t.oscuro { t.fondo } else { t.panel });
    let text = ui.painter().layout_no_wrap(label.into(), FontId::new(15.0, strong()), ink);
    let (r, resp) = ui.allocate_exact_size(vec2(text.size().x + 52.0, 38.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    ui.painter().rect_filled(r, 19.0, mix(t.acento, t.texto, hover * 0.25));
    if resp.has_focus() {
        ui.painter().rect_stroke(r.expand(3.0), 21.0, (1.5, Color32::from(t.lee)), StrokeKind::Inside);
    }
    let icon = FontId::new(16.0, FontFamily::Name("llenos".into()));
    ui.painter().text(pos2(r.min.x + 21.0, r.center().y), Align2::CENTER_CENTER, glyph, icon, ink);
    ui.painter().galley(pos2(r.min.x + 35.0, r.center().y - text.size().y / 2.0), text, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// La marca de la app: dos cumbres, como el perfil de una ejecución.
pub fn mark(ui: &mut Ui, t: &Theme, size: f32) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let at = |x: f32, y: f32| pos2(r.min.x + x * size, r.min.y + y * size);
    let peak = |a: f32, top: f32, b: f32, y: f32, c: Color32| {
        egui::Shape::convex_polygon(vec![at(a, 0.86), at(top, y), at(b, 0.86)], c, egui::Stroke::NONE)
    };
    ui.painter().add(peak(0.36, 0.68, 1.0, 0.36, t.lee.into()));
    ui.painter().add(peak(0.0, 0.38, 0.78, 0.12, t.acento.into()));
    resp
}

/// Texto secundario.
pub fn soft(t: &Theme, s: impl Into<String>) -> RichText {
    RichText::new(s).color(t.texto_suave)
}
