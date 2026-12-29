//! Tablas hash con encadenamiento: una fila por casilla y sus elementos en fila.
//! Sirve para arreglos de listas enlazadas (C) y para listas de listas (Python).

use super::tree::read_chain;
use super::*;
use eframe::egui::{pos2, vec2, Shape};

pub struct Buckets;

struct Item {
    key: Option<u64>,
    label: String,
}

fn rows(name: &str, v: &Value) -> Option<Vec<Vec<Item>>> {
    let i = v.items().filter(|i| (2..=64).contains(&i.len()))?;
    let l = name.to_lowercase();
    let hinted = ["hash", "tabla", "cubet", "bucket"].iter().any(|w| l.contains(w));
    let mut any = false;
    let rows = i
        .iter()
        .map(|x| match x {
            Value::Atom { v } if v == "NULL" || v == "None" => Some(vec![]),
            Value::Obj { .. } => {
                any = true;
                Some(read_chain(x)?.into_iter().map(|(k, label)| Item { key: Some(k), label }).collect())
            }
            Value::Seq { i, .. } if hinted => {
                any |= !i.is_empty();
                // Una matriz de números no es una tabla hash.
                if i.iter().any(|x| x.num().is_some()) && !l.contains("hash") {
                    return None;
                }
                Some(i.iter().map(|x| Item { key: None, label: x.text_max(16) }).collect())
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    (any || hinted).then_some(rows)
}

impl Visualizer for Buckets {
    fn name(&self) -> &'static str {
        "Tabla hash"
    }
    fn score(&self, name: &str, v: &Value) -> u8 {
        if rows(name, v).is_some() { 88 } else { 0 }
    }
    fn draw(&self, ui: &mut Ui, v: &VarView) {
        let Some(now) = rows(v.name, v.value) else { return };
        let before = v.before.and_then(|b| rows(v.name, b));
        let t = v.theme;
        let font = v.font(13.0);
        let w = now.iter().flatten().map(|i| text_width(ui, &i.label, &font) + 16.0).fold(36.0 * v.scale, f32::max);
        let (h, row, head, link) = (26.0 * v.scale, 34.0 * v.scale, 34.0 * v.scale, 24.0 * v.scale);
        let longest = now.iter().map(Vec::len).max().unwrap_or(0) as f32;
        let names = super::tree::pointers(v);
        let marks = v.pointers(0);
        let touched: Vec<(usize, bool)> = v
            .current()
            .iter()
            .filter_map(|(i, w)| Some((crate::doc::hints::position(&i[0], now.len())?, *w)))
            .collect();
        // El nombre del índice va a la izquierda de su casilla.
        let side = marks.iter().map(|(n, _)| text_width(ui, n, &v.font(12.0)) + 8.0).fold(0.0, f32::max);
        let size = vec2(side + head + link + (longest + 1.0) * (w + link), now.len() as f32 * row + 10.0);
        egui::ScrollArea::horizontal().id_salt(("tabla", v.name, v.depth)).show(ui, |ui| {
            let (p, o) = canvas(ui, size);
            for (k, items) in now.iter().enumerate() {
                let y = o.y + 8.0 + k as f32 * row;
                let here: Vec<&str> = marks.iter().filter(|(_, i)| *i == k as i64).map(|(n, _)| n.as_str()).collect();
                if !here.is_empty() {
                    let at = pos2(o.x + side - 6.0, y + h / 2.0);
                    p.text(at, Align2::RIGHT_CENTER, here.join(" "), v.font(12.0), t.lee.into());
                }
                let access = touched.iter().find(|(i, _)| *i == k).map(|(_, w)| *w);
                let cell = Rect::from_min_size(pos2(o.x + side, y), vec2(head, h));
                paint_cell(&p, cell, &k.to_string(), font.clone(), &CellStyle::new(t, false, access));
                let old = before.as_ref().and_then(|b| b.get(k));
                let mut x = cell.max.x;
                for (n, item) in items.iter().enumerate() {
                    let fresh = old.is_some_and(|o| match item.key {
                        Some(key) => !o.iter().any(|i| i.key == Some(key)),
                        None => o.get(n).is_none_or(|i| i.label != item.label),
                    });
                    // Un elemento nuevo entra deslizándose.
                    let slide = if fresh { (1.0 - v.t) * link } else { 0.0 };
                    let c = Color32::from(t.texto_suave);
                    let (a, b) = (pos2(x + 2.0, y + h / 2.0), pos2(x + link - 3.0 + slide, y + h / 2.0));
                    p.line_segment([a, b - vec2(4.0, 0.0)], (1.5, c));
                    p.add(Shape::convex_polygon(vec![b, b - vec2(7.0, 4.0), b - vec2(7.0, -4.0)], c, egui::Stroke::NONE));
                    let r = Rect::from_min_size(pos2(x + link + slide, y), vec2(w, h));
                    let mut style = CellStyle::new(t, fresh, None);
                    let name = item.key.and_then(|k| names.get(&k));
                    style.outline = name.map(|_| t.acento.into());
                    paint_cell(&p, r, &item.label, font.clone(), &style);
                    if let Some(s) = name {
                        p.text(r.center_top() - vec2(0.0, 0.0), Align2::CENTER_BOTTOM, s, v.font(10.0), t.acento.into());
                    }
                    x += link + w;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::run_blocking;

    #[test]
    fn reconoce_tablas() {
        let py = "tabla = [[], [('a', 1)], []]\ndp = [[0, 1], [2, 3]]\ntablero = [['.', 'R'], ['R', '.']]\n";
        let (t, _) = run_blocking(crate::lang::Lang::Python, py, &[]);
        let v = |n: &str| t.lookup(t.steps.len() - 1, n).unwrap();
        assert_eq!(rows("tabla", v("tabla")).unwrap()[1][0].label, "('a', 1)");
        assert!(rows("tabla", v("dp")).is_none() && rows("tablero", v("tablero")).is_none());
        let e = crate::examples::ALL.iter().find(|e| e.name == "Tabla hash").unwrap();
        let (t, _) = run_blocking(e.lang, e.source, &[]);
        let most = (0..t.steps.len()).filter_map(|s| rows("tabla", t.lookup(s, "tabla")?)).map(|r| r[2].len()).max();
        assert_eq!(most, Some(3));
    }
}
