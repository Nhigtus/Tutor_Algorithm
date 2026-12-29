//! Dibuja el árbol de llamadas recursivas.

use crate::runner::calls::CallTree;
use crate::theme::Theme;
use crate::viz::{mix, text_width, tidy};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, StrokeKind, Ui};

/// Con más llamadas se muestra solo el camino hasta la activa y sus hermanas.
const MAX: usize = 160;

/// Devuelve el paso al que se quiere ir al hacer clic en una llamada.
pub fn show(ui: &mut Ui, tree: &CallTree, step: usize, t: f32, theme: &Theme, scale: f32, moved: bool) -> Option<usize> {
    let active = tree.active(step);
    let mut on_path = vec![false; tree.calls.len()];
    let mut a = active;
    while let Some(n) = a {
        on_path[n] = true;
        a = tree.calls[n].parent;
    }
    let all = tree.calls.len() <= MAX;
    let visible = |n: usize| {
        let c = &tree.calls[n];
        all || (c.start <= step && (on_path[n] || c.parent.is_none_or(|p| on_path[p])))
    };
    let mut list: Vec<usize> = (0..tree.calls.len()).filter(|n| visible(*n)).collect();
    list.truncate(MAX * 2);
    let index = |n: &usize| list.binary_search(n).ok();
    let kids: Vec<Vec<Option<usize>>> = list
        .iter()
        .map(|n| tree.calls[*n].children.iter().map(index).filter(Option::is_some).collect())
        .collect();
    let roots: Vec<usize> = tree.roots.iter().filter_map(index).collect();

    // Si es muy ancho se achica un poco; después, se desplaza.
    let measure = |ui: &Ui, s: f32| -> (Vec<(f32, usize)>, f32, Vec<f32>) {
        let font = FontId::monospace(12.5 * s);
        let widths: Vec<f32> = list
            .iter()
            .map(|n| {
                let c = &tree.calls[*n];
                let r = c.returned.as_ref().map_or(0, |r| r.chars().count() + 2);
                let longest = if c.label.chars().count() >= r { c.label.clone() } else { "0".repeat(r) };
                text_width(ui, &longest, &font) + 14.0 * s
            })
            .collect();
        let (at, w) = tidy::layout(&roots, &kids, &widths, 10.0 * s);
        (at, w, widths)
    };
    let avail = ui.available_width();
    let full = measure(ui, scale);
    let s = scale * (avail / full.1.max(1.0)).clamp(0.62, 1.0);
    let (at, width, widths) = if s < scale { measure(ui, s) } else { full };
    let font = FontId::monospace(12.5 * s);
    let (h, row) = (34.0 * s, 58.0 * s);
    // Solo cuenta lo que ya se llamó: el dibujo crece hacia abajo.
    let started = list.iter().zip(&at).filter(|(n, _)| tree.calls[**n].start <= step);
    let levels = started.map(|(_, a)| a.1).max().unwrap_or(0) + 1;
    let mut go = None;

    egui::ScrollArea::both().id_salt("llamadas").max_height(ui.clip_rect().height() * 0.6).show(ui, |ui| {
        let extra = ((avail - width) / 2.0).max(0.0);
        let (area, _) = ui.allocate_exact_size(vec2(width + extra, levels as f32 * row), Sense::hover());
        let o = area.min + vec2(extra, 2.0);
        let rect = |i: usize| {
            let (x, l) = at[i];
            Rect::from_center_size(pos2(o.x + x, o.y + l as f32 * row + h / 2.0), vec2(widths[i], h))
        };
        for (i, n) in list.iter().enumerate() {
            let c = &tree.calls[*n];
            if c.start > step {
                continue;
            }
            let r = rect(i);
            let entering = c.start == step;
            let leaving = c.end == Some(step);
            if let Some(p) = c.parent.as_ref().and_then(index) {
                let from = rect(p).center_bottom();
                let to = r.center_top();
                let color = if on_path[*n] { theme.acento } else { theme.texto_suave };
                let tip = if entering { from.lerp(to, t) } else { to };
                ui.painter().line_segment([from, tip], (if on_path[*n] { 2.5 } else { 1.5 }, Color32::from(color)));
                // El resultado sube hacia quien hizo la llamada.
                if leaving && t < 1.0 {
                    ui.painter().circle_filled(to.lerp(from, t), 5.0 * s, Color32::from(theme.visitado));
                }
            }
            let done = c.end.is_some_and(|e| e <= step);
            let ended = mix(theme.casilla, theme.visitado, 0.55);
            let fill = match (done, leaving) {
                (true, true) => mix(theme.casilla, ended, t),
                (true, false) => ended,
                _ => theme.casilla.into(),
            };
            let resp = ui.interact(r, ui.id().with(("llamada", *n)), Sense::click());
            if resp.clicked() {
                go = Some(c.start);
            }
            let r = if entering { Rect::from_center_size(r.center(), r.size() * (0.5 + 0.5 * t)) } else { r };
            ui.painter().rect_filled(r, 8.0, fill);
            let ring = if active == Some(*n) {
                (2.0, Color32::from(theme.acento))
            } else if on_path[*n] {
                (1.5, Color32::from(theme.acento))
            } else {
                (1.0, Color32::from(if resp.hovered() { theme.texto } else { theme.borde }))
            };
            ui.painter().rect_stroke(r, 8.0, ring, StrokeKind::Inside);
            let result = c.returned.as_ref().filter(|_| done);
            let up = if result.is_some() { 7.0 * s } else { 0.0 };
            let ink = Color32::from(theme.texto);
            ui.painter().text(r.center() - vec2(0.0, up), Align2::CENTER_CENTER, &c.label, font.clone(), ink);
            if let Some(x) = result {
                let at = r.center() + vec2(0.0, up);
                ui.painter().text(at, Align2::CENTER_CENTER, format!("→ {x}"), font.clone(), ink);
            }
            if moved && active == Some(*n) {
                ui.scroll_to_rect(r.expand(30.0), None);
            }
        }
    });
    if !all {
        let m = format!("Son {} llamadas: se ve el camino hasta la actual.", tree.calls.len());
        ui.label(egui::RichText::new(m).size(11.5 * scale).color(theme.texto_suave));
    }
    go
}
