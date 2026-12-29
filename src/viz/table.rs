//! Diccionarios y objetos como tabla; cualquier otra cosa como texto.

use super::*;
use eframe::egui::{pos2, vec2, RichText};

pub struct Table;
pub struct Text;

fn pairs(v: &Value) -> Option<Vec<(String, &Value)>> {
    match v {
        Value::Map { i, .. } => Some(i.iter().map(|(k, x)| (k.text_max(24), x)).collect()),
        Value::Obj { f, .. } => Some(f.iter().map(|(k, x)| (k.clone(), x)).collect()),
        _ => None,
    }
}

impl Visualizer for Table {
    fn name(&self) -> &'static str {
        "Tabla"
    }
    fn score(&self, _: &str, v: &Value) -> u8 {
        if pairs(v).is_some() { 40 } else { 0 }
    }
    fn draw(&self, ui: &mut Ui, v: &VarView) {
        let Some(all) = pairs(v.value) else { return };
        let t = v.theme;
        if all.is_empty() {
            ui.label(RichText::new("vacío").color(t.texto_suave).size(12.0 * v.scale));
            return;
        }
        let before = v.before.and_then(pairs);
        let current: Vec<(String, bool)> =
            v.current().into_iter().map(|(i, w)| (i[0].text_max(24), w)).collect();
        let font = v.font(13.0);
        let shown = &all[..all.len().min(60)];
        let kw = shown.iter().map(|(k, _)| text_width(ui, k, &font)).fold(20.0, f32::max) + 12.0;
        let values: Vec<String> = shown.iter().map(|(_, x)| x.text_max(48)).collect();
        let vw = values.iter().map(|s| text_width(ui, s, &font)).fold(24.0, f32::max) + 12.0;
        // Valores cortos (distancias, memoria): fichas en fila. Largos: una por renglón.
        let (cw, h) = (kw + vw + 8.0, 25.0 * v.scale);
        let per_row = ((ui.available_width() / cw) as usize).max(1);
        let rows = shown.len().div_ceil(per_row);
        let (p, o) = canvas(ui, vec2(per_row.min(shown.len()) as f32 * cw, rows as f32 * (h + 3.0)));
        for (n, (k, x)) in shown.iter().enumerate() {
            let at = pos2(o.x + (n % per_row) as f32 * cw, o.y + (n / per_row) as f32 * (h + 3.0));
            let changed = before
                .as_ref()
                .is_some_and(|b| b.iter().find(|(q, _)| q == k).map(|(_, y)| *y) != Some(*x));
            let access = current.iter().find(|(q, _)| q == k).map(|(_, w)| *w);
            p.text(pos2(at.x + kw - 6.0, at.y + h / 2.0), Align2::RIGHT_CENTER, k, font.clone(), t.texto_suave.into());
            let cell = Rect::from_min_size(pos2(at.x + kw, at.y), vec2(vw, h));
            paint_cell(&p, cell, &values[n], font.clone(), &CellStyle::new(t, changed, access));
        }
        if all.len() > shown.len() {
            ui.label(RichText::new(format!("… y {} más", all.len() - shown.len())).color(t.texto_suave));
        }
    }
}

impl Visualizer for Text {
    fn name(&self) -> &'static str {
        "Texto"
    }
    fn score(&self, _: &str, _: &Value) -> u8 {
        1
    }
    fn draw(&self, ui: &mut Ui, v: &VarView) {
        ui.label(RichText::new(v.value.text_max(400)).font(v.font(13.0)));
    }
}
