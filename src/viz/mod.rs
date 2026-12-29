//! Dibujos de datos. Cada uno es un `Visualizer` independiente.
//!
//! Para agregar uno nuevo (árboles, montículos, conjuntos disjuntos…):
//!   1. crea un archivo aquí e implementa `Visualizer`;
//!   2. súmalo a `registry()`.
//! La app lo elegirá sola cuando su `score` sea el mayor.

mod cells;
mod graph;
mod matrix;
mod table;

use crate::doc::hints::{Access, Index};
use crate::runner::trace::{Trace, Value};
use crate::theme::Theme;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, StrokeKind, Ui};

/// Lo que un dibujo sabe de la variable que muestra.
pub struct VarView<'a> {
    pub name: &'a str,
    pub value: &'a Value,
    /// Valor en el paso anterior, para resaltar lo que cambió.
    pub before: Option<&'a Value>,
    pub trace: &'a Trace,
    pub step: usize,
    pub depth: usize,
    /// Accesos a esta variable en la función activa.
    pub accesses: Vec<&'a Access>,
    /// Línea a punto de ejecutarse.
    pub line: usize,
    pub theme: &'a Theme,
    pub scale: f32,
}

impl<'a> VarView<'a> {
    /// Posiciones que usa la línea actual, ya calculadas: (índices, ¿escribe?).
    pub fn current(&self) -> Vec<(Vec<Value>, bool)> {
        let env = |n: &str| self.trace.lookup(self.step, n);
        self.accesses
            .iter()
            .filter(|a| a.line == self.line)
            .filter_map(|a| {
                Some((a.dims.iter().map(|d| d.eval(&env)).collect::<Option<Vec<_>>>()?, a.write))
            })
            .collect()
    }

    /// Variables sueltas usadas como índice en esa dimensión: («i», 3).
    pub fn pointers(&self, dim: usize) -> Vec<(String, i64)> {
        let mut out: Vec<(String, i64)> = vec![];
        for a in &self.accesses {
            if let Some(Index::Var(n)) = a.dims.get(dim) {
                if out.iter().all(|(m, _)| m != n) {
                    if let Some(v) = self.trace.lookup(self.step, n).and_then(Value::int) {
                        out.push((n.clone(), v));
                    }
                }
            }
        }
        out
    }

    pub fn font(&self, size: f32) -> FontId {
        FontId::monospace(size * self.scale)
    }
}

pub trait Visualizer {
    /// Nombre que ve el usuario al cambiar de dibujo.
    fn name(&self) -> &'static str;
    /// 0 si no sirve para este valor; gana el mayor.
    fn score(&self, name: &str, value: &Value) -> u8;
    fn draw(&self, ui: &mut Ui, v: &VarView);
}

pub fn registry() -> Vec<Box<dyn Visualizer>> {
    vec![
        Box::new(cells::Bars),
        Box::new(cells::Cells),
        Box::new(matrix::Matrix),
        Box::new(graph::Graph),
        Box::new(table::Table),
        Box::new(table::Text),
    ]
}

// ---- Piezas comunes para dibujar ----

pub struct CellStyle {
    pub fill: Color32,
    pub text: Color32,
    pub outline: Option<Color32>,
}

impl CellStyle {
    /// Cambió → relleno; se escribe → borde de acento; se lee → borde azul.
    pub fn new(t: &Theme, changed: bool, access: Option<bool>) -> Self {
        CellStyle {
            fill: if changed { t.cambia.into() } else { t.casilla.into() },
            text: if changed { Color32::from_rgb(28, 22, 8) } else { t.texto.into() },
            outline: access.map(|w| if w { t.acento.into() } else { t.lee.into() }),
        }
    }
}

pub fn paint_cell(p: &Painter, r: Rect, text: &str, font: FontId, s: &CellStyle) {
    p.rect_filled(r, 3.0, s.fill);
    if let Some(c) = s.outline {
        p.rect_stroke(r, 3.0, (2.0, c), StrokeKind::Inside);
    }
    p.with_clip_rect(r.intersect(p.clip_rect())).text(r.center(), Align2::CENTER_CENTER, text, font, s.text);
}

pub fn text_width(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE).size().x)
}

/// Reserva espacio y devuelve el pintor con el origen.
pub fn canvas(ui: &mut Ui, size: egui::Vec2) -> (Painter, Pos2) {
    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    (ui.painter_at(r), r.min)
}
