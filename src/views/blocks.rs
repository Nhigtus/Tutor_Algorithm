//! Dibuja el programa como piezas que encajan.

use crate::doc::{Block, Category, Part};
use crate::theme::Theme;
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, StrokeKind, Ui, Vec2};

pub struct BlocksView<'a> {
    pub theme: &'a Theme,
    pub scale: f32,
    /// Línea a punto de ejecutarse.
    pub active: Option<usize>,
    pub error: Option<usize>,
    pub cursor_line: usize,
    /// Veces que se ejecutó cada línea.
    pub counts: &'a [u32],
    pub scroll_to_active: bool,
}

const GAP: f32 = 3.0;

impl BlocksView<'_> {
    /// Devuelve la línea del bloque en el que se hizo clic.
    pub fn show(&self, ui: &mut Ui, blocks: &[Block]) -> Option<usize> {
        let size = self.stack_size(ui.painter(), blocks);
        let (area, _) = ui.allocate_exact_size(size + vec2(60.0, 20.0), Sense::hover());
        let mut clicked = None;
        self.stack(ui, area.min, blocks, &mut clicked);
        clicked
    }

    fn h(&self) -> f32 {
        27.0 * self.scale
    }

    fn arm(&self) -> f32 {
        12.0 * self.scale
    }

    /// Dibuja (o solo mide) las palabras y expresiones de un encabezado.
    fn header(&self, p: &Painter, at: Pos2, parts: &[Part], paint: bool) -> Vec2 {
        let s = self.scale;
        let ink: Color32 = self.theme.texto_bloque.into();
        let mut x = at.x + 9.0 * s;
        for part in parts {
            match part {
                Part::Word(w) => {
                    let g = p.layout_no_wrap(w.to_string(), FontId::proportional(14.0 * s), ink);
                    let y = at.y + (self.h() - g.size().y) / 2.0;
                    let w = g.size().x;
                    if paint {
                        p.galley(pos2(x, y), g, ink);
                    }
                    x += w + 6.0 * s;
                }
                Part::Expr { text, .. } => {
                    let mut text = text.clone();
                    if text.chars().count() > 52 {
                        text = text.chars().take(51).collect::<String>() + "…";
                    }
                    let g = p.layout_no_wrap(text, FontId::monospace(12.5 * s), ink);
                    let r = Rect::from_min_size(
                        pos2(x, at.y + 4.0 * s),
                        vec2(g.size().x + 10.0 * s, self.h() - 8.0 * s),
                    );
                    if paint {
                        p.rect_filled(r, 6.0 * s, Color32::from_black_alpha(70));
                        p.galley(pos2(x + 5.0 * s, r.center().y - g.size().y / 2.0), g, ink);
                    }
                    x = r.max.x + 6.0 * s;
                }
            }
        }
        vec2((x - at.x + 3.0 * s).max(70.0 * s), self.h())
    }

    fn stack_size(&self, p: &Painter, blocks: &[Block]) -> Vec2 {
        blocks.iter().fold(Vec2::ZERO, |acc, b| {
            let s = self.block_size(p, b);
            vec2(acc.x.max(s.x), acc.y + s.y + GAP)
        })
    }

    fn mouth_height(&self, stack: Vec2) -> f32 {
        stack.y.max(self.h() * 0.5) + GAP
    }

    fn block_size(&self, p: &Painter, b: &Block) -> Vec2 {
        if b.sections.is_empty() {
            return self.header(p, Pos2::ZERO, &b.parts, false);
        }
        let mut size = vec2(0.0, 9.0 * self.scale);
        for s in &b.sections {
            let head = self.header(p, Pos2::ZERO, &s.header, false);
            let body = self.stack_size(p, &s.body);
            size.x = size.x.max(head.x).max(body.x + self.arm());
            size.y += head.y + self.mouth_height(body);
        }
        size
    }

    fn stack(&self, ui: &mut Ui, at: Pos2, blocks: &[Block], clicked: &mut Option<usize>) {
        let mut y = at.y;
        let mut bumps = vec![];
        for b in blocks {
            y += self.block(ui, pos2(at.x, y), b, clicked);
            bumps.push((y, b.category));
            y += GAP;
        }
        // La pestaña de cada pieza entra en la siguiente, por eso se pinta después.
        for (y, c) in bumps {
            let s = self.scale;
            let x = at.x + 16.0 * s;
            let points = vec![
                pos2(x, y - 1.0),
                pos2(x + 20.0 * s, y - 1.0),
                pos2(x + 16.0 * s, y + GAP + 2.0),
                pos2(x + 4.0 * s, y + GAP + 2.0),
            ];
            ui.painter().add(egui::Shape::convex_polygon(points, self.theme.category(c), egui::Stroke::NONE));
        }
    }

    fn block(&self, ui: &mut Ui, at: Pos2, b: &Block, clicked: &mut Option<usize>) -> f32 {
        let color = self.theme.category(b.category);
        let r = CornerRadius::same(5);
        if b.sections.is_empty() {
            let size = self.header(ui.painter(), at, &b.parts, false);
            let rect = Rect::from_min_size(at, size);
            ui.painter().rect_filled(rect, r, color);
            self.header(ui.painter(), at, &b.parts, true);
            self.decorate(ui, rect, &b.lines, b.category, clicked);
            return size.y;
        }
        let total = self.block_size(ui.painter(), b).y;
        let arm = Rect::from_min_size(at, vec2(self.arm(), total));
        ui.painter().rect_filled(arm, r, color);
        let mut y = at.y;
        for s in &b.sections {
            let size = self.header(ui.painter(), at, &s.header, false);
            let rect = Rect::from_min_size(pos2(at.x, y), size);
            ui.painter().rect_filled(rect, r, color);
            self.header(ui.painter(), rect.min, &s.header, true);
            self.decorate(ui, rect, &s.lines, b.category, clicked);
            y += size.y;
            self.stack(ui, pos2(at.x + self.arm(), y + GAP), &s.body, clicked);
            y += self.mouth_height(self.stack_size(ui.painter(), &s.body));
        }
        let foot = Rect::from_min_size(pos2(at.x, y), vec2(70.0 * self.scale, 9.0 * self.scale));
        ui.painter().rect_filled(foot, r, color);
        total
    }

    fn decorate(
        &self,
        ui: &mut Ui,
        rect: Rect,
        lines: &std::ops::Range<usize>,
        category: Category,
        clicked: &mut Option<usize>,
    ) {
        let t = self.theme;
        let resp = ui.interact(rect, ui.id().with(("bloque", lines.start, rect.min.x as i32)), Sense::click());
        if resp.clicked() {
            *clicked = Some(lines.start);
        }
        let has = |l: Option<usize>| l.is_some_and(|l| lines.contains(&l));
        let outline = if has(self.error) {
            Some((3.0, t.error))
        } else if has(self.active) {
            Some((3.0, t.acento))
        } else if resp.hovered() || (self.active.is_none() && lines.contains(&self.cursor_line)) {
            Some((1.5, t.texto_suave))
        } else {
            None
        };
        if let Some((w, c)) = outline {
            ui.painter().rect_stroke(rect.expand(1.0), 6.0, (w, Color32::from(c)), StrokeKind::Outside);
        }
        if has(self.active) && self.scroll_to_active {
            ui.scroll_to_rect(rect.expand(40.0), None);
        }
        let n = self.counts.get(lines.start).copied().unwrap_or(0);
        if n > 0 && category != Category::Comment {
            let font = FontId::monospace(11.0 * self.scale);
            ui.painter().text(
                pos2(rect.max.x + 7.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                format!("×{n}"),
                font,
                t.texto_suave.into(),
            );
        }
    }
}
