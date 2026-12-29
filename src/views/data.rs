//! Panel de datos: la estructura principal, la función activa y las que esperan.

use super::kit::soft;
use crate::doc::Program;
use crate::lang::Lang;
use crate::runner::calls::CallTree;
use crate::runner::trace::{Event, Trace, Value};
use crate::theme::{strong, Theme};
use crate::viz::tree::{is_chain, node_ids};
use crate::viz::{text_width, VarView, Visualizer};
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, FontId, Margin, Rect, RichText, Sense, Ui};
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
    pub calls: &'a CallTree,
    /// Avance de la animación del paso, de 0 a 1.
    pub t: f32,
    pub stage: bool,
    pub moved: bool,
}

const MAX_WAITING: usize = 14;
/// La variable que ocupa el centro de la escena.
struct Star {
    depth: usize,
    name: String,
    /// Los nodos que contiene, si es una estructura enlazada.
    ids: Vec<u32>,
}

impl Star {
    fn is(&self, depth: usize, name: &str) -> bool {
        self.depth == depth && self.name == name
    }
}

/// Desde este puntaje, un dibujo es el centro del algoritmo: un grafo, una matriz, un árbol.
const MAIN: u8 = 80;

impl DataView<'_> {
    fn top(&self) -> usize {
        self.trace.steps[self.step].frames.len() - 1
    }

    fn vars(&self, depth: usize) -> impl Iterator<Item = (&str, &Value)> {
        let f = self.trace.frame(self.step, depth);
        f.into_iter().flat_map(|f| f.vars.iter().map(|(n, id)| (n.as_str(), &self.trace.values[*id])))
    }

    fn score(&self, name: &str, v: &Value) -> u8 {
        self.visualizers.iter().map(|d| d.score(name, v)).max().unwrap_or(0)
    }

    /// Variables que no merecen un dibujo propio.
    fn small(&self, depth: usize, star: Option<&Star>) -> Vec<String> {
        // Si «actual» es un nodo que ya se ve dentro de «raiz», no se dibuja dos veces.
        let linked: Vec<(&str, Vec<u32>)> =
            self.vars(depth).map(|(n, v)| (n, node_ids(v))).filter(|(_, i)| !i.is_empty()).collect();
        let nested = |name: &str| {
            let Some(me) = linked.iter().position(|(n, _)| *n == name) else { return false };
            let root = linked[me].1[0];
            let in_star = star.is_some_and(|s| !s.is(depth, name) && s.ids.contains(&root));
            in_star || linked.iter().enumerate().any(|(k, (_, ids))| k != me && ids.contains(&root) && (ids[0] != root || k < me))
        };
        let func = self.func(depth);
        self.vars(depth)
            .filter(|(n, v)| {
                // Un texto que se recorre letra por letra sí se dibuja, en casillas.
                let walked = matches!(v, Value::Str { v, .. } if v.chars().count() > 1)
                    && self.program.accesses.iter().any(|a| a.base == *n && a.func == func);
                (v.is_scalar() && !walked) || (matches!(v, Value::Obj { .. }) && nested(n))
            })
            .map(|(n, _)| n.to_string())
            .collect()
    }

    fn func(&self, depth: usize) -> &str {
        self.trace.frame(self.step, depth).map_or("", |f| &f.name)
    }

    /// La estructura principal, aunque sea de una función que está esperando: así el
    /// grafo no desaparece cuando el algoritmo entra en una función auxiliar, y un árbol
    /// se ve completo aunque la función reciba solo una rama.
    fn star(&self) -> Option<Star> {
        let top = self.top();
        let find = |min: u8, d: usize| {
            let small = self.small(d, None);
            let big = self.vars(d).filter(|(n, _)| !small.iter().any(|s| s == n));
            // Entre dos árboles, el más grande; las listas enlazadas se turnan, así que no cuentan.
            let nodes = |v: &Value| if is_chain(v) { 1 } else { node_ids(v).len() };
            let best = big.map(|(n, v)| (self.score(n, v), n, v)).filter(|b| b.0 >= min).max_by_key(|b| (b.0, nodes(b.2)))?;
            Some((best.0, Star { depth: d, name: best.1.into(), ids: node_ids(best.2) }))
        };
        // Gana el dibujo más importante; si empatan, el de la función más reciente.
        let main = (0..=top).filter_map(|d| find(MAIN, d)).max_by_key(|s| (s.0, s.1.depth));
        let mut star = main.or_else(|| (0..=top).rev().find_map(|d| find(2, d)))?.1;
        if let Some(root) = star.ids.first().copied() {
            for d in 0..=top {
                for (n, v) in self.vars(d) {
                    let ids = node_ids(v);
                    if ids.contains(&root) && ids.len() > star.ids.len() {
                        star = Star { depth: d, name: n.into(), ids };
                    }
                }
            }
        }
        Some(star)
    }

    /// ¿Hay un grafo, un árbol o una matriz en el centro?
    pub fn has_main(&self) -> bool {
        self.star().is_some_and(|s| self.vars(s.depth).any(|(n, v)| n == s.name && self.score(n, v) >= MAIN))
    }

    /// Solo la estructura principal, para mirar dos algoritmos a la vez.
    pub fn only_star(&self, ui: &mut Ui, choices: &mut Choices) {
        if let Some(s) = self.star() {
            let v = self.vars(s.depth).find(|(n, _)| *n == s.name).unwrap().1;
            self.variable(ui, s.depth, &s.name, v, "", choices);
        }
    }

    /// Una variable concreta. Si la función activa trabaja con ese mismo dato, se
    /// dibuja desde ella: así se ven sus índices.
    pub fn only(&self, ui: &mut Ui, depth: usize, name: &str, choices: &mut Choices) {
        let Some((_, id)) = self.trace.frame(self.step, depth).and_then(|f| f.vars.iter().find(|(n, _)| n == name)) else { return };
        let same = |d: usize| Some((d, self.trace.frame(self.step, d)?.vars.iter().find(|(_, i)| i == id)?.0.as_str()));
        let (d, n) = (depth..=self.top()).rev().find_map(same).unwrap_or((depth, name));
        self.variable(ui, d, n, &self.trace.values[*id], "", choices);
    }

    /// Devuelve un paso si el usuario eligió ir a una llamada del árbol.
    pub fn show(&self, ui: &mut Ui, choices: &mut Choices) -> Option<usize> {
        ui.spacing_mut().item_spacing.y = 8.0;
        let mut go = None;
        let star = self.star();
        // Con espacio, el dibujo principal va a la izquierda y las variables a la derecha.
        let main = star.as_ref().is_some_and(|s| self.vars(s.depth).any(|(n, v)| n == s.name && self.score(n, v) >= MAIN && !is_chain(v)));
        if self.stage && main && ui.available_width() > 820.0 {
            ui.spacing_mut().item_spacing.x = 18.0;
            let total = ui.available_width();
            ui.horizontal_top(|ui| {
                let part = |ui: &mut Ui, w: f32, draw: &mut dyn FnMut(&mut Ui)| {
                    ui.allocate_ui_with_layout(vec2(w, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(w);
                        ui.spacing_mut().item_spacing.y = 8.0;
                        draw(ui);
                    });
                };
                let left = (total * 0.6).round();
                part(ui, left, &mut |ui| go = self.center(ui, &star, choices));
                part(ui, total - left - 18.0, &mut |ui| self.frames(ui, &star, choices));
            });
            return go;
        }
        go = self.center(ui, &star, choices).or(go);
        self.frames(ui, &star, choices);
        go
    }

    /// La estructura principal y, debajo, el árbol de llamadas.
    fn center(&self, ui: &mut Ui, star: &Option<Star>, choices: &mut Choices) -> Option<usize> {
        let mut go = None;
        let top = self.top();
        if let Some(Star { depth: d, name, .. }) = star {
            let v = self.vars(*d).find(|(n, _)| n == name).unwrap().1;
            let note = if *d == top || (*d == 0 && self.program.lang == Lang::Python) {
                String::new()
            } else if *d == 0 {
                "global".into()
            } else {
                format!("de {}()", self.func(*d))
            };
            self.variable(ui, *d, name, v, &note, choices);
            ui.add_space(4.0);
        }
        if self.calls.calls.first().is_some_and(|c| c.start <= self.step) {
            let title = RichText::new("Árbol de llamadas").family(strong()).size(14.0 * self.scale.min(1.15));
            egui::CollapsingHeader::new(title).default_open(true).show_unindented(ui, |ui| {
                go = super::calls::show(ui, self.calls, self.step, self.t, self.theme, self.scale, self.moved);
            });
            ui.add_space(4.0);
        }
        go
    }

    /// La función activa, las que esperan y las variables globales.
    fn frames(&self, ui: &mut Ui, star: &Option<Star>, choices: &mut Choices) {
        let top = self.top();
        self.frame(ui, top, star, choices, true);
        let waiting = top.saturating_sub(1);
        if waiting > 0 {
            ui.add_space(2.0);
            ui.label(soft(self.theme, format!("Esperan a que termine ({waiting})")).size(12.5 * self.scale));
            for d in (1..top).rev().take(MAX_WAITING) {
                let title = RichText::new(self.trace.call_text(self.step, d)).monospace().size(12.5 * self.scale);
                egui::CollapsingHeader::new(title)
                    .id_salt(("marco", d))
                    .show(ui, |ui| self.variables(ui, d, star, choices));
            }
            if waiting > MAX_WAITING {
                ui.label(soft(self.theme, format!("… y {} más", waiting - MAX_WAITING)));
            }
        }
        if top > 0 && self.vars(0).any(|(n, _)| !star.as_ref().is_some_and(|s| s.is(0, n))) {
            self.frame(ui, 0, star, choices, false);
        }
    }

    fn title(&self, depth: usize) -> String {
        match (depth, self.program.lang) {
            (0, Lang::Python) => "Programa principal".into(),
            (0, Lang::C) => "Variables globales".into(),
            _ => self.trace.call_text(self.step, depth),
        }
    }

    fn frame(&self, ui: &mut Ui, depth: usize, star: &Option<Star>, choices: &mut Choices, active: bool) {
        let t = self.theme;
        let out = egui::Frame::new()
            .fill(Color32::from(t.fondo).gamma_multiply(0.55))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin { left: 14, right: 12, top: 9, bottom: 11 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let step = &self.trace.steps[self.step];
                ui.horizontal(|ui| {
                    let title = RichText::new(self.title(depth)).monospace().size(13.0 * self.scale);
                    ui.add(egui::Label::new(if active { title } else { title.color(t.texto_suave) }).truncate());
                });
                if let (true, Event::Return, Some(id)) = (active, step.event, step.returned) {
                    let v = self.trace.values[id].brief(60);
                    ui.label(RichText::new(format!("devuelve {v}")).monospace().size(14.0 * self.scale).color(t.acento));
                }
                self.variables(ui, depth, star, choices);
            });
        // La función activa lleva una barra de color, no otra caja más.
        if active {
            let r = out.response.rect;
            let bar = Rect::from_min_max(r.min + vec2(0.0, 10.0), pos2(r.min.x + 3.0, r.max.y - 10.0));
            ui.painter().rect_filled(bar, 2.0, Color32::from(t.acento));
        }
    }

    fn variables(&self, ui: &mut Ui, depth: usize, star: &Option<Star>, choices: &mut Choices) {
        let t = self.theme;
        let Some(f) = self.trace.frame(self.step, depth) else { return };
        let is_star = |n: &str| star.as_ref().is_some_and(|s| s.is(depth, n));
        if f.vars.is_empty() {
            ui.label(soft(t, "Todavía no hay variables").size(12.5 * self.scale));
            return;
        }
        let small = self.small(depth, star.as_ref());
        let is_small = |n: &str| small.iter().any(|s| s == n);
        let before = |name: &str| self.before(depth, name);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (name, v) in self.vars(depth).filter(|(n, _)| is_small(n)) {
                let changed = self.prev(depth).is_some() && before(name) != Some(v);
                self.chip(ui, name, v, changed);
            }
        });

        // Matrices y grafos primero: suelen ser el centro del algoritmo.
        let mut big: Vec<_> = self.vars(depth).filter(|(n, _)| !is_small(n) && !is_star(n)).collect();
        big.sort_by_key(|(n, v)| self.score(n, v) < MAIN);
        // Lo que ya se dibujó en la función activa no se repite abajo.
        let last = self.top();
        let shown: Vec<usize> = if depth == last {
            vec![]
        } else {
            let star_id = star.as_ref().and_then(|s| {
                self.trace.frame(self.step, s.depth)?.vars.iter().find(|(m, _)| *m == s.name).map(|(_, id)| *id)
            });
            let active = self.trace.frame(self.step, last).into_iter().flat_map(|f| f.vars.iter().map(|(_, id)| *id));
            active.chain(star_id).collect()
        };
        for (name, v) in big {
            if f.vars.iter().any(|(n, id)| n == name && shown.contains(id)) {
                ui.label(soft(t, format!("{name}: igual que arriba")).size(12.5 * self.scale));
                continue;
            }
            self.variable(ui, depth, name, v, "", choices);
        }
    }

    /// Paso anterior, si tenía abierta esa misma llamada.
    fn prev(&self, depth: usize) -> Option<usize> {
        let f = self.trace.frame(self.step, depth)?;
        self.step.checked_sub(1).filter(|p| {
            self.trace.frame(*p, depth).is_some_and(|g| g.name == f.name)
                && (self.trace.steps[self.step].event != Event::Call || depth < self.top())
        })
    }

    fn before(&self, depth: usize, name: &str) -> Option<&Value> {
        self.trace.var(self.prev(depth)?, depth, name)
    }

    /// Un dato simple: nombre en gris y valor en claro. Si cambió, se enciende.
    fn chip(&self, ui: &mut Ui, name: &str, v: &Value, changed: bool) {
        let t = self.theme;
        let font = FontId::monospace(13.0 * self.scale);
        let dark = Color32::from_rgb(30, 22, 6);
        let (soft, ink): (Color32, Color32) =
            if changed { (dark.gamma_multiply(0.75), dark) } else { (t.texto_suave.into(), t.texto.into()) };
        let label = ui.painter().layout_no_wrap(name.into(), font.clone(), soft);
        let value = ui.painter().layout_no_wrap(v.brief(40), font, ink);
        let gap = 8.0;
        let size = vec2(label.size().x + gap + value.size().x + 18.0, label.size().y + 8.0);
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        // El cambio entra con un pequeño salto.
        let pop = if changed { 1.0 - self.t } else { 0.0 };
        ui.painter().rect_filled(r.expand(pop * 3.0), 7.0, if changed { t.cambia } else { t.casilla });
        let left = label.size().x;
        ui.painter().galley(r.min + vec2(9.0, 4.0), label, soft);
        ui.painter().galley(r.min + vec2(9.0 + left + gap, 4.0), value, ink);
    }

    /// Una variable con dibujo propio.
    fn variable(&self, ui: &mut Ui, depth: usize, name: &str, v: &Value, note: &str, choices: &mut Choices) {
        let top = self.top();
        let step = &self.trace.steps[self.step];
        // Una variable global también se ilumina si la función activa la usa y no
        // tiene otra con ese nombre.
        let from_top = depth == 0 && self.trace.var(self.step, top, name).is_none();
        let func = self.func(if from_top { top } else { depth });
        let accesses = self.program.accesses.iter().filter(|a| a.base == name && a.func == func).collect();
        // Un texto se dibuja como sus letras.
        let letters = |v: &Value| match v {
            Value::Str { v, .. } => {
                let i: Vec<Value> = v.chars().take(120).map(|c| Value::Str { v: c.into(), d: false }).collect();
                Value::Seq { t: "texto".into(), len: v.chars().count(), i }
            }
            v => v.clone(),
        };
        let (now, old);
        let (value, before) = if matches!(v, Value::Str { .. }) {
            now = letters(v);
            old = self.before(depth, name).map(letters);
            (&now, old.as_ref())
        } else {
            (v, self.before(depth, name))
        };
        let view = VarView {
            name,
            value,
            before,
            trace: self.trace,
            step: self.step,
            depth,
            accesses,
            line: if step.event == Event::Line && (depth == top || from_top) { step.line } else { 0 },
            theme: self.theme,
            scale: self.scale,
            t: self.t,
            stage: self.stage,
        };
        let key = (self.func(depth).to_string(), name.to_string());
        self.drawing(ui, &view, key, note, choices);
    }

    fn drawing(&self, ui: &mut Ui, view: &VarView, key: (String, String), note: &str, choices: &mut Choices) {
        let t = self.theme;
        let mut options: Vec<&dyn Visualizer> = self
            .visualizers
            .iter()
            .map(|b| b.as_ref())
            .filter(|d| d.score(view.name, view.value) > 0)
            .collect();
        options.sort_by_key(|d| std::cmp::Reverse(d.score(view.name, view.value)));
        let chosen = choices.get(&key).and_then(|c| options.iter().find(|d| d.name() == c));
        let draw = *chosen.unwrap_or(&options[0]);
        let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let size = match view.value {
            Value::Seq { t, len, .. } if t == "texto" => count(*len, "letra", "letras"),
            Value::Seq { len, .. } | Value::Map { len, .. } => count(*len, "elemento", "elementos"),
            Value::Obj { c, .. } => c.clone(),
            _ => String::new(),
        };
        ui.horizontal(|ui| {
            let font = FontId::monospace(13.5 * self.scale);
            let w = text_width(ui, view.name, &font);
            let (r, _) = ui.allocate_exact_size(vec2(w, 22.0 * self.scale), Sense::hover());
            ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, view.name, font, t.texto.into());
            let info = [size.as_str(), note].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
            ui.label(soft(t, info).size(12.5 * self.scale));
            if options.len() > 2 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let text = soft(t, format!("{} {}", draw.name(), egui_phosphor::regular::CARET_DOWN));
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    ui.menu_button(text.size(12.5), |ui| {
                        for d in &options {
                            if ui.selectable_label(d.name() == draw.name(), d.name()).clicked() {
                                choices.insert(key.clone(), d.name().into());
                                ui.close_menu();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Dibujarlo de otra forma");
                });
            }
        });
        draw.draw(ui, view);
    }
}
