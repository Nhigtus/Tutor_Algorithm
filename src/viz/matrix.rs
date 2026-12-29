//! Matrices: tablas de programación dinámica, tableros y mapas.

use super::*;
use crate::doc::hints::position;
use eframe::egui::{pos2, vec2};

pub struct Matrix;

fn rows(v: &Value) -> Option<Vec<&[Value]>> {
    let rows: Vec<&[Value]> = v.items()?.iter().map(Value::items).collect::<Option<_>>()?;
    let w = rows.first()?.len();
    (w > 0 && rows.iter().all(|r| r.len() == w && r.iter().all(Value::is_scalar))).then_some(rows)
}

fn w_len(m: &[&[Value]]) -> usize {
    m[0].len().min(40)
}

impl Visualizer for Matrix {
    fn name(&self) -> &'static str {
        "Matriz"
    }
    fn score(&self, _: &str, v: &Value) -> u8 {
        let Some(r) = rows(v) else { return 0 };
        // Una lista de parejas se lee mejor como lista.
        let tuples = v.items().unwrap().iter().any(|x| matches!(x, Value::Seq { t, .. } if t != "list"));
        if tuples || r.len() == 1 { 20 } else { 80 }
    }
    fn draw(&self, ui: &mut Ui, v: &VarView) {
        let Some(m) = rows(v.value) else { return };
        let t = v.theme;
        let (h, w) = (m.len().min(40), m[0].len().min(40));
        let font = v.font(13.0);
        let widest = m[..h]
            .iter()
            .flat_map(|r| &r[..w])
            .map(|x| x.text_max(10))
            .max_by_key(|s| s.chars().count())
            .map_or(0.0, |s| text_width(ui, &s, &font));
        let head = 24.0 * v.scale;
        let min = widest + 8.0 * v.scale;
        let fit = (ui.available_width() - head) / w as f32 - 2.0;
        let cw = fit.clamp(min.max(20.0 * v.scale), min.max(38.0 * v.scale));
        let ch = 25.0 * v.scale;

        let before = v.before.and_then(rows);
        let mut access = std::collections::HashMap::new();
        for (idx, write) in v.current() {
            let Some(r) = position(&idx[0], m.len()) else { continue };
            // Con un solo índice se usa la fila completa.
            let cols = match idx.get(1) {
                Some(c) => position(c, m[0].len()).map(|c| c..c + 1),
                None => Some(0..w),
            };
            for c in cols.into_iter().flatten() {
                *access.entry((r, c)).or_insert(write) |= write;
            }
        }
        let label = |dim: usize, n: usize| {
            let names: Vec<_> =
                v.pointers(dim).into_iter().filter(|(_, i)| *i == n as i64).map(|(s, _)| s).collect();
            // Si no caben todos los nombres, gana el primero que quepa.
            let room = ((if dim == 1 { cw } else { head - 4.0 }) / (6.6 * v.scale)) as usize;
            let all = names.join(" ");
            let fits = |s: &String| s.chars().count() <= room;
            match std::iter::once(all).chain(names).find(fits) {
                Some(s) if !s.is_empty() => (s, t.lee),
                _ => (n.to_string(), t.texto_suave),
            }
        };
        let draw = |ui: &mut Ui| {
            let (p, o) = canvas(ui, vec2(head + w as f32 * (cw + 2.0), head * 0.75 + h as f32 * (ch + 2.0)));
            let y0 = o.y + head * 0.75;
            for c in 0..w {
                let (s, color) = label(1, c);
                p.text(pos2(o.x + head + c as f32 * (cw + 2.0) + cw / 2.0, o.y), Align2::CENTER_TOP, s, v.font(11.0), color.into());
            }
            for r in 0..h {
                let y = y0 + r as f32 * (ch + 2.0);
                let (s, color) = label(0, r);
                p.text(pos2(o.x + head - 6.0, y + ch / 2.0), Align2::RIGHT_CENTER, s, v.font(11.0), color.into());
                for c in 0..w {
                    let changed = before
                        .as_ref()
                        .is_some_and(|b| b.get(r).and_then(|x| x.get(c)) != Some(&m[r][c]));
                    let cell = Rect::from_min_size(pos2(o.x + head + c as f32 * (cw + 2.0), y), vec2(cw, ch));
                    let style = CellStyle::new(t, changed, access.get(&(r, c)).copied());
                    paint_cell(&p, cell, &m[r][c].text_max(10), font.clone(), &style);
                }
            }
            // De qué casillas sale el valor que se está escribiendo.
            let center = |(r, c): (usize, usize)| {
                pos2(o.x + head + c as f32 * (cw + 2.0) + cw / 2.0, y0 + r as f32 * (ch + 2.0) + ch / 2.0)
            };
            let mut writes = access.iter().filter(|(_, w)| **w).map(|(k, _)| *k);
            if let (Some(to), None) = (writes.next(), writes.next()) {
                for (k, _) in access.iter().filter(|(k, w)| !**w && k.0 < h && k.1 < w_len(&m)) {
                    let (a, b) = (center(*k), center(to));
                    let tip = a.lerp(b, v.t);
                    p.line_segment([a, tip], (2.0, Color32::from(t.lee).gamma_multiply(0.8)));
                    p.circle_filled(tip, 3.5, Color32::from(t.lee));
                }
            }
        };
        egui::ScrollArea::horizontal().id_salt(("matriz", v.name, v.depth)).show(ui, draw);
        if m.len() > h || m[0].len() > w {
            ui.label(egui::RichText::new(format!("Se ven {h}×{w} de {}×{}", m.len(), m[0].len())).color(t.texto_suave));
        }
    }
}
