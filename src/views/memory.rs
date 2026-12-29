//! La memoria de un programa en C: a la izquierda la pila, con las variables de cada
//! función; a la derecha el montón, con lo que se pidió con malloc. Las flechas son punteros.

use super::kit::soft;
use crate::runner::trace::{Block, Trace, Zone};
use crate::theme::{strong, Theme};
use crate::viz::{mix, text_width};
use eframe::egui::{self, epaint::CubicBezierShape, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use std::collections::HashMap;

pub struct MemoryView<'a> {
    pub trace: &'a Trace,
    pub step: usize,
    pub theme: &'a Theme,
    pub scale: f32,
    pub t: f32,
}

/// Un bloque ya acomodado, con el lugar de cada casilla.
struct Placed<'a> {
    b: &'a Block,
    at: Rect,
    cells: Vec<Rect>,
}

impl MemoryView<'_> {
    fn font(&self) -> FontId {
        FontId::monospace(13.0 * self.scale)
    }
    fn small(&self) -> FontId {
        FontId::monospace(10.5 * self.scale)
    }

    /// Ancho de cada casilla y si llevan un rótulo encima.
    fn widths(&self, ui: &Ui, b: &Block) -> (Vec<f32>, bool) {
        let s = self.scale;
        let w = |c: &crate::runner::trace::Cell| {
            let inner = text_width(ui, &c.text, &self.font()) + 14.0 * s;
            inner.max(text_width(ui, &c.label, &self.small()) + 8.0 * s).max(30.0 * s)
        };
        (b.cells.iter().map(w).collect::<Vec<_>>(), b.cells.iter().any(|c| !c.label.is_empty()))
    }

    fn size(&self, ui: &Ui, b: &Block) -> Vec2 {
        let s = self.scale;
        let (w, labels) = self.widths(ui, b);
        let more = if b.more > 0 { 34.0 * s } else { 0.0 };
        // En el montón, el rótulo de arriba también necesita su espacio.
        let title = match b.zone {
            Zone::Freed => text_width(ui, &format!("{} bytes, ya liberados", b.bytes), &FontId::proportional(11.0 * s)),
            _ => 0.0,
        };
        vec2((w.iter().sum::<f32>() + more).max(if b.cells.is_empty() { 64.0 * s } else { 0.0 }).max(title), if labels { 40.0 * s } else { 26.0 * s })
    }

    fn cells(&self, ui: &Ui, b: &Block, o: Pos2) -> Vec<Rect> {
        let s = self.scale;
        let (w, labels) = self.widths(ui, b);
        let top = if labels { 14.0 * s } else { 0.0 };
        let mut x = o.x;
        w.iter()
            .map(|w| {
                let r = Rect::from_min_size(pos2(x, o.y + top), vec2(*w, 26.0 * s));
                x += w;
                r
            })
            .collect()
    }

    pub fn show(&self, ui: &mut Ui) {
        let (t, s) = (self.theme, self.scale);
        let blocks = self.trace.memory(self.step);
        let old: HashMap<u64, &Block> = self.step.checked_sub(1).map(|p| self.trace.memory(p)).unwrap_or_default().into_iter().map(|b| (b.base, b)).collect();
        let first = self.step == 0;
        let width = ui.available_width();
        // Sin malloc en todo el programa, la pila ocupa todo el ancho.
        let uses_heap = self.trace.blocks.iter().any(|b| matches!(b.zone, Zone::Heap(_)));
        let left_w = if uses_heap { (width * 0.46).max(190.0 * s).min(width) } else { width };
        let right_x = left_w + 34.0 * s;

        // Primero se acomoda todo y luego se pinta: las flechas necesitan saber dónde quedó cada cosa.
        let mut placed: Vec<Placed> = vec![];
        let mut titles: Vec<(Pos2, String, bool)> = vec![];
        let mut y = 24.0 * s;
        let mut zones: Vec<Zone> = blocks.iter().map(|b| b.zone).filter(|z| matches!(z, Zone::Stack(_) | Zone::Global)).collect();
        zones.dedup();
        // La función activa queda arriba, como la tapa de una pila.
        zones.sort_by_key(|z| if let Zone::Stack(d) = z { usize::MAX - d } else { usize::MAX });
        let top = self.trace.steps[self.step].frames.len() - 1;
        let shown = zones.len().min(9);
        for z in &zones[..shown] {
            let title = match z {
                Zone::Stack(d) => self.trace.frame(self.step, *d).map_or(String::new(), |f| format!("{}()", f.name)),
                _ => "globales".into(),
            };
            titles.push((pos2(0.0, y), title, *z == Zone::Stack(top)));
            y += 22.0 * s;
            // Las variables de una función van seguidas, como en un renglón de texto.
            let (mut x, mut row) = (0.0, 0.0f32);
            for b in blocks.iter().filter(|b| b.zone == *z) {
                let name_w = text_width(ui, &b.name, &self.font()) + 18.0 * s;
                let size = self.size(ui, b);
                if x > 0.0 && x + name_w + size.x > left_w {
                    x = 0.0;
                    y += row + 9.0 * s;
                    row = 0.0;
                }
                // Una fila con rótulos es más alta: todas las casillas quedan a la misma altura.
                let tall = if size.y > 30.0 * s { 0.0 } else { 14.0 * s };
                let o = pos2(x + name_w, y + tall);
                placed.push(Placed { b, at: Rect::from_min_size(o, size), cells: self.cells(ui, b, o) });
                x += name_w + size.x + 6.0 * s;
                row = row.max(size.y + tall);
            }
            y += row + 6.0 * s;
            y += 10.0 * s;
        }
        let hidden = zones.len() - shown;
        if hidden > 0 {
            titles.push((pos2(0.0, y), format!("y {hidden} llamadas más"), false));
            y += 22.0 * s;
        }

        // El montón se llena de izquierda a derecha, en renglones.
        let mut heap: Vec<&Block> = blocks.iter().copied().filter(|b| matches!(b.zone, Zone::Heap(_) | Zone::Freed)).collect();
        heap.sort_by_key(|b| b.base);
        let (mut x, mut hy, mut row) = (right_x, 46.0 * s, 0.0f32);
        for b in &heap {
            let size = self.size(ui, b);
            if x > right_x && x + size.x > width {
                x = right_x;
                hy += row + 34.0 * s;
                row = 0.0;
            }
            let o = pos2(x, hy);
            placed.push(Placed { b, at: Rect::from_min_size(o, size), cells: self.cells(ui, b, o) });
            x += size.x + 26.0 * s;
            row = row.max(size.y);
        }
        let height = y.max(hy + row + 20.0 * s);
        let reach = placed.iter().map(|p| p.at.max.x).fold(width, f32::max);

        egui::ScrollArea::horizontal().id_salt("memoria").show(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(reach + 4.0, height), Sense::hover());
            let o = area.min.to_vec2();
            let p = ui.painter().clone();
            let head = FontId::new(14.0 * s, strong());
            p.text(area.min, Align2::LEFT_TOP, "Pila", head.clone(), t.texto.into());
            if uses_heap {
                p.text(area.min + vec2(right_x, 0.0), Align2::LEFT_TOP, "Montón (malloc)", head, t.texto.into());
                p.vline(area.min.x + left_w + 14.0 * s, area.y_range(), (1.0, Color32::from(t.borde)));
            }
            if uses_heap && heap.is_empty() {
                p.text(area.min + vec2(right_x, 24.0 * s), Align2::LEFT_TOP, "Todavía vacío", FontId::proportional(12.5 * s), t.texto_suave.into());
            }
            for (at, title, active) in &titles {
                if *active {
                    p.rect_filled(Rect::from_min_size(*at + o + vec2(0.0, 3.0 * s), vec2(3.0, 14.0 * s)), 1.0, Color32::from(t.acento));
                }
                let ink = if *active { t.texto } else { t.texto_suave };
                p.text(*at + o + vec2(9.0 * s, 1.0), Align2::LEFT_TOP, title, self.font(), ink.into());
            }
            let pointed: Vec<u64> = blocks.iter().flat_map(|b| &b.cells).filter_map(|c| c.to).map(|t| t.0).collect();
            // Las flechas pasan por detrás de las casillas: nunca tapan un dato.
            self.arrows(&p, &placed, o, &old, first);
            for q in &placed {
                self.block(ui, &p, q, o, old.get(&q.b.base).copied(), first, pointed.contains(&q.b.base));
            }
        });
        ui.add_space(4.0);
        ui.add(egui::Label::new(soft(t, "Cada flecha es un puntero: guarda la dirección de otra casilla. Pasa el cursor para verla.").size(11.5 * s)).wrap());
    }

    #[allow(clippy::too_many_arguments)]
    fn block(&self, ui: &mut Ui, p: &egui::Painter, q: &Placed, o: Vec2, old: Option<&Block>, first: bool, pointed: bool) {
        let (t, s) = (self.theme, self.scale);
        let (b, at) = (q.b, q.at.translate(o));
        let heap = matches!(b.zone, Zone::Heap(_) | Zone::Freed);
        let fresh = !first && old.is_none();
        let y = q.cells.first().map_or(at.center().y, |c| c.center().y + o.y);
        if !heap {
            p.text(pos2(at.min.x - 9.0 * s, y), Align2::RIGHT_CENTER, &b.name, self.font(), t.texto.into());
        } else {
            let (text, ink) = match b.zone {
                Zone::Freed => (format!("{} bytes, ya liberados", b.bytes), t.error),
                _ if !pointed => (format!("{} bytes sin puntero: perdidos", b.bytes), t.error),
                _ => (format!("{} bytes", b.bytes), t.texto_suave),
            };
            p.text(at.left_top() - vec2(0.0, 2.0), Align2::LEFT_BOTTOM, text, FontId::proportional(11.0 * s), ink.into());
        }
        let grow = if fresh { 0.6 + 0.4 * self.t } else { 1.0 };
        if b.cells.is_empty() {
            let r = Rect::from_center_size(at.center(), at.size() * grow);
            p.rect_filled(r, 5.0, Color32::from(t.casilla).gamma_multiply(0.5));
            let ink = if b.zone == Zone::Freed { t.error } else { t.borde };
            p.rect_stroke(r, 5.0, (1.0, Color32::from(ink)), StrokeKind::Inside);
            if b.zone == Zone::Freed {
                p.line_segment([r.left_bottom(), r.right_top()], (1.0, Color32::from(t.error)));
            }
        }
        for (k, (c, r)) in b.cells.iter().zip(&q.cells).enumerate() {
            let r = r.translate(o);
            let changed = !first && old.map_or(!c.empty, |w| w.cells.get(k).is_none_or(|w| w.text != c.text || w.to != c.to));
            let base = if c.empty { Color32::from(t.casilla).gamma_multiply(0.5) } else { t.casilla.into() };
            let fill = if changed { t.cambia.into() } else { base };
            let r = Rect::from_center_size(r.center(), r.size() * grow).shrink(1.0);
            p.rect_filled(r, 4.0, fill);
            let ink = if changed { Color32::from_rgb(28, 22, 8) } else if c.empty { t.texto_suave.into() } else { t.texto.into() };
            if c.to.is_some() {
                p.circle_filled(r.center(), 4.0 * s, if changed { ink } else { t.lee.into() });
            } else {
                p.text(r.center(), Align2::CENTER_CENTER, &c.text, self.font(), ink);
            }
            if !c.label.is_empty() {
                p.text(r.center_top() - vec2(0.0, 2.0), Align2::CENTER_BOTTOM, &c.label, self.small(), t.texto_suave.into());
            }
        }
        if b.more > 0 {
            p.text(pos2(at.max.x - 4.0 * s, y), Align2::RIGHT_CENTER, format!("+{}", b.more), self.small(), t.texto_suave.into());
        }
        let resp = ui.interact(at, ui.id().with(("bloque", b.base)), Sense::hover());
        resp.on_hover_ui(|ui| {
            ui.label(RichText::new(format!("Dirección 0x{:x}", b.base)).monospace());
            let kind = if b.ty == "void" { String::new() } else { format!(", tipo {}", b.ty) };
            ui.label(soft(t, format!("{} bytes{kind}", b.bytes)));
            if let Zone::Heap(l) = b.zone {
                ui.label(soft(t, format!("Se pidió en la línea {l}")));
            }
        });
    }

    fn arrows(&self, p: &egui::Painter, placed: &[Placed], o: Vec2, old: &HashMap<u64, &Block>, first: bool) {
        let (t, s) = (self.theme, self.scale);
        for q in placed {
            for (k, (c, r)) in q.b.cells.iter().zip(&q.cells).enumerate() {
                let Some((base, cell)) = c.to else { continue };
                let Some(d) = placed.iter().find(|d| d.b.base == base) else { continue };
                let from = (r.translate(o)).center();
                let target = d.cells.get(cell).copied().unwrap_or(d.at).translate(o);
                let whole = d.at.translate(o);
                let stack = |b: &Block| matches!(b.zone, Zone::Stack(_) | Zone::Global);
                let label = if d.b.cells.iter().any(|c| !c.label.is_empty()) { 14.0 * s } else { 0.0 };
                // `out` es hacia dónde sale la flecha y `pull` desde dónde entra.
                let (end, out, pull) = if stack(d.b) {
                    let x = if d.b.cells.len() > 1 { target.center().x } else { whole.center().x };
                    if target.min.y > from.y {
                        (pos2(x, target.min.y - label - 2.0), vec2(0.0, 24.0 * s), vec2(0.0, -26.0 * s))
                    } else {
                        (pos2(x, target.max.y + 3.0), vec2(0.0, 26.0 * s), vec2(0.0, 26.0 * s))
                    }
                } else if from.x < whole.min.x && cell == 0 {
                    (pos2(whole.min.x - 3.0, target.center().y), vec2(34.0 * s, 0.0), vec2(-30.0 * s, 0.0))
                } else if cell > 0 || (whole.center().y - from.y).abs() < 20.0 * s {
                    (pos2(target.center().x, whole.max.y + 3.0), vec2(0.0, 26.0 * s), vec2(0.0, 26.0 * s))
                } else {
                    // En la misma columna: da la vuelta por la derecha.
                    (pos2(whole.max.x + 3.0, target.center().y), vec2(46.0 * s, 0.0), vec2(40.0 * s, 0.0))
                };
                let changed = !first && old.get(&q.b.base).is_none_or(|w| w.cells.get(k).is_none_or(|w| w.to != c.to));
                let bad = d.b.zone == Zone::Freed;
                let color = if bad { Color32::from(t.error) } else if changed { t.acento.into() } else { mix(t.fondo, t.lee, 0.85) };
                let line = CubicBezierShape::from_points_stroke([from, from + out, end + pull, end], false, Color32::TRANSPARENT, Stroke::new(if changed { 2.5_f32 } else { 1.6 }, color));
                p.add(line);
                let dir = -pull.normalized();
                let side = vec2(-dir.y, dir.x);
                let k = 7.0 * s;
                p.add(Shape::convex_polygon(vec![end, end - dir * k + side * k * 0.55, end - dir * k - side * k * 0.55], color, Stroke::NONE));
            }
        }
    }
}
