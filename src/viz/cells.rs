//! Listas, colas y tuplas: barras o casillas con sus índices.

use super::*;
use crate::doc::hints::position;
use eframe::egui::{pos2, vec2};

const LIMIT: usize = 60;

pub struct Bars;
pub struct Cells;

fn seq(v: &Value) -> Option<(&str, &[Value], usize)> {
    match v {
        Value::Seq { t, i, len } => Some((t, i, *len)),
        _ => None,
    }
}

impl Visualizer for Bars {
    fn name(&self) -> &'static str {
        "Barras"
    }
    fn score(&self, _: &str, v: &Value) -> u8 {
        match seq(v) {
            Some(("list" | "deque", i, _))
                if (2..=30).contains(&i.len())
                    && i.iter().all(|x| x.num().is_some_and(f64::is_finite)) => 60,
            _ => 0,
        }
    }
    fn draw(&self, ui: &mut Ui, v: &VarView) {
        draw(ui, v, true);
    }
}

impl Visualizer for Cells {
    fn name(&self) -> &'static str {
        "Casillas"
    }
    fn score(&self, _: &str, v: &Value) -> u8 {
        if seq(v).is_some() { 40 } else { 0 }
    }
    fn draw(&self, ui: &mut Ui, v: &VarView) {
        draw(ui, v, false);
    }
}

fn draw(ui: &mut Ui, v: &VarView, bars: bool) {
    let Some((kind, items, len)) = seq(v.value) else { return };
    let t = v.theme;
    if items.is_empty() {
        ui.label(egui::RichText::new("vacía").color(t.texto_suave).size(12.0 * v.scale));
        return;
    }
    let shown = items.len().min(LIMIT);
    let font = v.font(13.0);
    let texts: Vec<String> = items[..shown].iter().map(|x| x.text_max(24)).collect();
    let widest = texts.iter().map(|s| text_width(ui, s, &font)).fold(0.0, f32::max);
    let avail = ui.available_width().max(80.0);
    let cw = (widest + 12.0 * v.scale).max(28.0 * v.scale).min(avail);
    let gap = 3.0;
    // Con espacio de sobra, las casillas se ensanchan.
    let cw = if v.stage { cw.max((avail / shown as f32 - gap).min(54.0 * v.scale)) } else { cw };
    let per_row = (((avail + gap) / (cw + gap)).floor() as usize).max(1);
    let rows = shown.div_ceil(per_row);
    let bars = bars && rows == 1;

    let ordered = kind != "set";
    let before = v.before.and_then(seq).map(|(_, i, _)| i);
    let mut access = vec![None; shown];
    for (idx, write) in v.current() {
        if let Some(p) = position(&idx[0], len).filter(|p| *p < shown) {
            access[p] = Some(write || access[p] == Some(true));
        }
    }
    let mut marks = vec![String::new(); shown];
    if ordered {
        for (n, i) in v.pointers(0) {
            if let Some(m) = usize::try_from(i).ok().and_then(|i| marks.get_mut(i)) {
                if !m.is_empty() {
                    m.push(' ');
                }
                m.push_str(&n);
            }
        }
    }
    let has_marks = marks.iter().any(|m| !m.is_empty());

    let ch = 26.0 * v.scale;
    let index_h = if ordered { 13.0 * v.scale } else { 0.0 };
    let mark_h = if has_marks { 15.0 * v.scale } else { 0.0 };
    let bar_h = if bars { (if v.stage { 130.0 } else { 60.0 }) * v.scale } else { 0.0 };
    let row_h = bar_h + ch + index_h + mark_h + 4.0;
    let (p, o) = canvas(ui, vec2(per_row.min(shown) as f32 * (cw + gap), rows as f32 * row_h));

    let nums: Vec<f64> = items[..shown].iter().map(|x| x.num().unwrap_or(0.0)).collect();
    let hi = nums.iter().copied().fold(0.0, f64::max);
    let lo = nums.iter().copied().fold(0.0, f64::min);
    let span = (hi - lo).max(1e-9);

    let cell_at = |n: usize| {
        pos2(o.x + (n % per_row) as f32 * (cw + gap), o.y + (n / per_row) as f32 * row_h)
    };
    let from = if ordered { moves(before, items) } else { vec![None; items.len()] };
    for n in 0..shown {
        let x = o.x + (n % per_row) as f32 * (cw + gap);
        let y = o.y + (n / per_row) as f32 * row_h;
        let changed = match before {
            Some(b) if ordered => b.get(n) != Some(&items[n]),
            Some(b) => !b.contains(&items[n]),
            None => false,
        };
        let style = CellStyle::new(t, changed, access[n]);
        // Un intercambio se ve como dos casillas que se cruzan.
        let home = pos2(x, y);
        let at = match from[n].filter(|m| *m < shown) {
            Some(m) => cell_at(m).lerp(home, v.t),
            None => home,
        };
        if bars {
            let level = |q: f64| y + bar_h - 3.0 - ((q - lo) / span) as f32 * (bar_h - 6.0);
            // Si el valor cambió en su sitio, la barra crece o baja hasta el nuevo.
            let old = before.filter(|_| from[n].is_none()).and_then(|b| b.get(n)?.num()).filter(|x| x.is_finite());
            let h = old.map_or(nums[n], |o| o + (nums[n] - o) * v.t as f64);
            let (a, b) = (level(h.max(0.0)), level(h.min(0.0)));
            let color = match (changed, access[n]) {
                (true, _) => t.cambia,
                (_, Some(true)) => t.acento,
                (_, Some(false)) => t.lee,
                _ => t.barra,
            };
            p.rect_filled(Rect::from_min_max(pos2(at.x + 3.0, a), pos2(at.x + cw - 3.0, b.max(a + 2.0))), 2.0, color);
        }
        let cy = y + bar_h;
        let cell = pos2(at.x, at.y + bar_h);
        paint_cell(&p, Rect::from_min_size(cell, vec2(cw, ch)), &texts[n], font.clone(), &style);
        if ordered {
            p.text(pos2(x + cw / 2.0, cy + ch), Align2::CENTER_TOP, n, v.font(10.0), t.texto_suave.into());
            if !marks[n].is_empty() {
                p.text(pos2(x + cw / 2.0, cy + ch + index_h), Align2::CENTER_TOP, &marks[n], v.font(12.0), t.lee.into());
            }
        }
    }
    if len > shown {
        ui.label(egui::RichText::new(format!("… y {} más", len - shown)).color(t.texto_suave));
    }
}
