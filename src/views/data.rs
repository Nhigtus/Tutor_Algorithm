//! Panel de datos: pila de llamadas y variables de cada función.

use crate::doc::Program;
use crate::runner::trace::{Event, FrameSnap, Trace, Value};
use crate::theme::Theme;
use crate::viz::{VarView, Visualizer};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Ui};
use std::collections::HashMap;

/// Dibujo elegido a mano para una variable: (función, variable) → nombre.
pub type Choices = HashMap<(String, String), String>;

pub struct DataView<'a> {
    pub trace: &'a Trace,
    pub step: usize,
    pub program: &'a Program,
    pub theme: &'a Theme,
    pub scale: f32,
    pub visualizers: &'a [Box<dyn Visualizer>],
}

const MAX_WAITING: usize = 14;

impl DataView<'_> {
    pub fn show(&self, ui: &mut Ui, choices: &mut Choices) {
        let step = &self.trace.steps[self.step];
        let top = step.frames.len() - 1;
        if let (Event::Return, Some(id)) = (step.event, step.returned) {
            let v = &self.trace.values[id];
            ui.label(
                RichText::new(format!("Devuelve {}", v.text_max(60)))
                    .size(15.0 * self.scale)
                    .strong()
                    .color(self.theme.acento),
            );
        }
        self.frame(ui, top, choices, true);
        if top == 0 {
            return;
        }
        if top > 1 {
            ui.add_space(6.0);
            ui.label(self.soft(format!("Llamadas en espera ({})", top - 1)));
            for d in (1..top).rev().take(MAX_WAITING) {
                let f = self.trace.frame(self.step, d).unwrap();
                egui::CollapsingHeader::new(RichText::new(self.title(f)).monospace().size(12.5 * self.scale))
                    .id_salt(("marco", d))
                    .show(ui, |ui| self.variables(ui, d, choices));
            }
            if top - 1 > MAX_WAITING {
                ui.label(self.soft(format!("… y {} más", top - 1 - MAX_WAITING)));
            }
        }
        ui.add_space(6.0);
        self.frame(ui, 0, choices, false);
    }

    fn soft(&self, s: String) -> RichText {
        RichText::new(s).size(12.0 * self.scale).color(self.theme.texto_suave)
    }

    fn title(&self, f: &FrameSnap) -> String {
        if f.name.is_empty() {
            return "Programa principal".into();
        }
        let args: Vec<_> = f.vars[..f.args.min(f.vars.len())]
            .iter()
            .map(|(n, id)| format!("{n}={}", self.trace.values[*id].text_max(16)))
            .collect();
        format!("{}({})", f.name, args.join(", "))
    }

    fn frame(&self, ui: &mut Ui, depth: usize, choices: &mut Choices, active: bool) {
        let t = self.theme;
        let f = self.trace.frame(self.step, depth).unwrap();
        egui::Frame::new()
            .fill(t.fondo.into())
            .stroke((if active { 1.5 } else { 1.0 }, Color32::from(if active { t.acento } else { t.borde })))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let title = RichText::new(self.title(f)).monospace().size(13.0 * self.scale);
                ui.add(egui::Label::new(if active { title.strong() } else { title.color(t.texto_suave) }).truncate());
                ui.add_space(2.0);
                self.variables(ui, depth, choices);
            });
    }

    fn variables(&self, ui: &mut Ui, depth: usize, choices: &mut Choices) {
        let t = self.theme;
        let f = self.trace.frame(self.step, depth).unwrap();
        if f.vars.is_empty() {
            ui.label(self.soft("Todavía no hay variables".into()));
            return;
        }
        // Solo se compara si el paso anterior tenía esa misma llamada abierta.
        let prev = self.step.checked_sub(1).filter(|p| {
            self.trace.frame(*p, depth).is_some_and(|g| g.name == f.name)
                && self.trace.steps[self.step].event != Event::Call
        });
        let before = |name: &str| prev.and_then(|p| self.trace.var(p, depth, name));
        let all = || f.vars.iter().map(|(n, id)| (n.as_str(), &self.trace.values[*id]));

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
            for (name, v) in all().filter(|(_, v)| v.is_scalar()) {
                let changed = prev.is_some() && before(name) != Some(v);
                let (fill, ink): (Color32, Color32) = if changed {
                    (t.cambia.into(), Color32::from_rgb(28, 22, 8))
                } else {
                    (t.casilla.into(), t.texto.into())
                };
                let quote = if matches!(v, Value::Str { .. }) { "'" } else { "" };
                let text = format!("{name} = {quote}{}{quote}", v.text_max(40));
                let font = egui::FontId::monospace(13.0 * self.scale);
                let g = ui.painter().layout_no_wrap(text, font, ink);
                let (r, _) = ui.allocate_exact_size(g.size() + egui::vec2(14.0, 6.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 4.0, fill);
                ui.painter().galley(r.min + egui::vec2(7.0, 3.0), g, ink);
            }
        });

        let steps = &self.trace.steps[self.step];
        let active_name = self.trace.frame(self.step, steps.frames.len() - 1).map_or("", |f| &f.name);
        // Matrices y grafos primero: suelen ser el centro del algoritmo.
        let mut big: Vec<_> = all().filter(|(_, v)| !v.is_scalar()).collect();
        big.sort_by_key(|(n, v)| !self.visualizers.iter().any(|d| d.score(n, v) >= 80));
        for (name, v) in big {
            // La lista global «grafo» también se ilumina si la función activa la usa
            // y no tiene una variable propia con ese nombre.
            let visible = depth == steps.frames.len() - 1
                || (depth == 0 && self.trace.var(self.step, steps.frames.len() - 1, name).is_none());
            let accesses = self
                .program
                .accesses
                .iter()
                .filter(|a| visible && a.base == name && a.func == active_name)
                .collect();
            let view = VarView {
                name,
                value: v,
                before: before(name),
                trace: self.trace,
                step: self.step,
                depth,
                accesses,
                line: if steps.event == Event::Line { steps.line } else { 0 },
                theme: t,
                scale: self.scale,
            };
            ui.add_space(7.0);
            self.drawing(ui, &view, (f.name.clone(), name.to_string()), choices);
        }
    }

    fn drawing(&self, ui: &mut Ui, view: &VarView, key: (String, String), choices: &mut Choices) {
        let mut options: Vec<&dyn Visualizer> = self
            .visualizers
            .iter()
            .map(|b| b.as_ref())
            .filter(|d| d.score(view.name, view.value) > 0)
            .collect();
        options.sort_by_key(|d| std::cmp::Reverse(d.score(view.name, view.value)));
        let chosen = choices.get(&key).and_then(|c| options.iter().find(|d| d.name() == c));
        let draw = *chosen.unwrap_or(&options[0]);
        let size = match view.value {
            Value::Seq { len, .. } | Value::Map { len, .. } => format!("{len} elementos"),
            Value::Obj { c, .. } => c.clone(),
            _ => String::new(),
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(view.name).monospace().strong().size(13.0 * self.scale));
            ui.label(self.soft(size));
            ui.menu_button(self.soft(format!("{} ⏷", draw.name())), |ui| {
                for d in &options {
                    if ui.selectable_label(d.name() == draw.name(), d.name()).clicked() {
                        choices.insert(key.clone(), d.name().into());
                        ui.close_menu();
                    }
                }
            });
        });
        draw.draw(ui, view);
    }
}
