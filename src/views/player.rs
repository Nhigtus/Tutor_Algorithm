//! El perfil de la ejecución: un relieve que sube cuando el programa entra en una
//! función o en un ciclo, y baja cuando sale. También es la línea de tiempo.

use crate::doc::{Block, Program};
use crate::runner::trace::Trace;
use crate::theme::Theme;
use crate::viz::mix;
use eframe::egui::{self, epaint::Mesh, pos2, vec2, Color32, CursorIcon, Key, Pos2, Rect, Sense, Shape, Ui};

/// Altura del relieve en cada paso, de 0 a 1.
#[derive(Default)]
pub struct Profile(Vec<f32>, bool);

impl Profile {
    pub fn build(program: &Program, trace: &Trace) -> Profile {
        // Qué tan adentro está cada línea dentro de su función.
        fn nest(blocks: &[Block], level: u32, out: &mut Vec<u32>) {
            for b in blocks {
                let mut set = |l: usize, v: u32| {
                    if out.len() <= l {
                        out.resize(l + 1, 0);
                    }
                    out[l] = v;
                };
                b.lines.clone().for_each(|l| set(l, level));
                let inner = if b.category == crate::doc::Category::Function { 0 } else { level + 1 };
                b.sections.iter().for_each(|s| nest(&s.body, inner, out));
            }
        }
        let mut level = vec![];
        nest(&program.blocks, 0, &mut level);
        // Una llamada pesa más que un ciclo.
        let raw: Vec<f32> = trace
            .steps
            .iter()
            .map(|s| s.frames.len() as f32 * 2.0 + level.get(s.line).copied().unwrap_or(0) as f32)
            .collect();
        let lo = raw.iter().copied().fold(f32::MAX, f32::min);
        let hi = raw.iter().copied().fold(0.0, f32::max);
        let main = trace.steps.iter().map(|s| s.frames.len()).min().unwrap_or(0) + (program.lang == crate::lang::Lang::C) as usize;
        Profile(raw.iter().map(|x| (x - lo) / (hi - lo).max(1.0)).collect(), trace.steps.iter().any(|s| s.frames.len() > main))
    }

    /// ¿El programa llama a alguna función suya?
    pub fn has_calls(&self) -> bool {
        self.1
    }

    /// Altura en un punto de la línea de tiempo: el pico más alto de ese tramo.
    fn at(&self, x: f32, span: f32) -> f32 {
        let n = self.0.len();
        if span <= 1.0 {
            // Pocos pasos: se une un paso con otro en curva.
            let i = x.floor() as usize;
            let (a, b) = (self.0[i.min(n - 1)], self.0[(i + 1).min(n - 1)]);
            let f = x.fract();
            return a + (b - a) * (f * f * (3.0 - 2.0 * f));
        }
        let (a, b) = (x as usize, ((x + span) as usize).min(n - 1));
        self.0[a.min(b)..=b].iter().copied().fold(0.0, f32::max)
    }
}

/// Devuelve el paso al que se quiere ir.
pub fn show(ui: &mut Ui, t: &Theme, p: &Profile, step: usize, tip: impl FnOnce(usize) -> String) -> Option<usize> {
    let size = vec2(ui.available_width(), ui.available_height().min(52.0));
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let n = p.0.len();
    let area = r.shrink2(vec2(7.0, 2.0));
    let base = area.max.y - 8.0;
    if n < 2 {
        ui.painter().line_segment([pos2(area.min.x, base), pos2(area.max.x, base)], (2.0, Color32::from(t.borde)));
        return None;
    }
    let last = (n - 1) as f32;
    let x_of = |s: f32| area.min.x + s / last * area.width();
    let head = x_of(step as f32);

    // El relieve se pinta como una malla con degradado, columna por columna.
    let cols = (area.width() / 2.0).max(2.0) as usize;
    let span = last / cols as f32;
    let mut done = Mesh::default();
    let mut rest = Mesh::default();
    let mut ridge: Vec<Pos2> = Vec::with_capacity(cols + 1);
    for c in 0..=cols {
        let s = last * c as f32 / cols as f32;
        let h = 3.0 + p.at(s, span) * (base - area.min.y - 5.0);
        ridge.push(pos2(x_of(s), base - h));
    }
    let strip = |m: &mut Mesh, a: Pos2, b: Pos2, top: Color32, low: Color32| {
        let i = m.vertices.len() as u32;
        m.colored_vertex(a, top);
        m.colored_vertex(b, top);
        m.colored_vertex(pos2(a.x, base), low);
        m.colored_vertex(pos2(b.x, base), low);
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i + 1, i + 2, i + 3);
    };
    let (warm, cold) = (Color32::from(t.acento), mix(t.panel, t.texto_suave, 0.42));
    for w in ridge.windows(2) {
        let (a, b) = (w[0], w[1]);
        let cut = head.clamp(a.x, b.x);
        let mid = pos2(cut, a.y + (b.y - a.y) * if b.x > a.x { (cut - a.x) / (b.x - a.x) } else { 0.0 });
        if cut > a.x {
            strip(&mut done, a, mid, warm.gamma_multiply(0.75), warm.gamma_multiply(0.12));
        }
        if cut < b.x {
            strip(&mut rest, mid, b, cold.gamma_multiply(0.75), cold.gamma_multiply(0.15));
        }
    }
    ui.painter().add(Shape::mesh(rest));
    ui.painter().add(Shape::mesh(done));
    ui.painter().line_segment([pos2(area.min.x, base), pos2(area.max.x, base)], (2.0, Color32::from(t.borde)));
    ui.painter().line_segment([pos2(area.min.x, base), pos2(head, base)], (2.0, warm));
    let top = base - 3.0 - p.0[step.min(n - 1)] * (base - area.min.y - 5.0);
    ui.painter().line_segment([pos2(head, top), pos2(head, base)], (1.5, Color32::from(t.texto)));
    ui.painter().circle_filled(pos2(head, base), 5.5, Color32::from(t.texto));

    let near = |x: f32| (((x - area.min.x) / area.width()).clamp(0.0, 1.0) * last).round() as usize;
    if let Some(m) = resp.hover_pos() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        if !resp.dragged() {
            let x = x_of(near(m.x) as f32);
            ui.painter().line_segment([pos2(x, area.min.y), pos2(x, base)], (1.0, Color32::from(t.texto_suave)));
        }
    }
    let mut go = None;
    if resp.dragged() || resp.clicked() {
        resp.request_focus();
        go = resp.interact_pointer_pos().map(|m| near(m.x));
    }
    if resp.has_focus() {
        ui.input(|i| {
            if i.key_pressed(Key::ArrowLeft) {
                go = Some(step.saturating_sub(1));
            } else if i.key_pressed(Key::ArrowRight) {
                go = Some(step + 1);
            }
        });
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() })
        });
    }
    if let Some(m) = resp.hover_pos().filter(|_| !resp.dragged()) {
        let s = near(m.x);
        let text = format!("Paso {}\n{}", s + 1, tip(s));
        resp.on_hover_text_at_pointer(text);
    }
    go.filter(|g| *g != step)
}

/// El mismo relieve, chico y sin interacción, para adornar pantallas vacías.
pub fn ghost(ui: &mut Ui, t: &Theme, size: egui::Vec2) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let ridge = |k: f32, x: f32| {
        let v = (x * 5.0 + k).sin() * 0.45 + (x * 11.0 + k * 2.0).sin() * 0.3 + (x * 23.0 + k * 3.0).sin() * 0.12;
        0.5 + v * 0.5
    };
    for (k, c, h) in [(1.7, t.elevado, 1.0), (4.1, t.borde, 0.66)] {
        let mut m = Mesh::default();
        let n = (r.width() / 3.0) as usize;
        for i in 0..=n {
            let x = i as f32 / n as f32;
            let y = r.max.y - ridge(k, x) * r.height() * h;
            m.colored_vertex(pos2(r.min.x + x * r.width(), y), c.into());
            m.colored_vertex(pos2(r.min.x + x * r.width(), r.max.y), c.into());
            if i > 0 {
                let j = 2 * i as u32;
                m.add_triangle(j - 2, j - 1, j);
                m.add_triangle(j - 1, j, j + 1);
            }
        }
        ui.painter_at(Rect::from_min_max(r.min, r.max)).add(Shape::mesh(m));
    }
}
