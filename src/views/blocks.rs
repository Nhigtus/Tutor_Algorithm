//! Dibuja el programa como piezas que encajan y permite editarlas.
//! No cambia nada por su cuenta: devuelve una `Action` y la app la aplica.

use crate::doc::edit::{self, Slot};
use crate::doc::{palette, Block, Category, Part, Program};
use crate::theme::Theme;
use eframe::egui::{
    self, pos2, vec2, Color32, CornerRadius, FontId, Id, Key, LayerId, Order, Painter, Pos2, Rect, Sense,
    StrokeKind, Ui, Vec2,
};
use std::ops::Range;

pub enum Action {
    /// Llevar el cursor del código a esa línea.
    GoTo(usize),
    Replace(Range<usize>, String),
    Move(Range<usize>, Slot),
    Insert(&'static str, Slot),
    Delete(Range<usize>),
    Duplicate(Range<usize>),
    /// Agregar «si no» (false) o «si no, si» (true).
    Branch(Range<usize>, bool),
}

enum Dragged {
    Existing(Range<usize>),
    New(&'static str),
}

struct Drag {
    what: Dragged,
    /// Copia para dibujar lo que se lleva en la mano.
    ghost: Block,
    grab: Vec2,
}

struct Editing {
    range: Range<usize>,
    text: String,
    rect: Rect,
    fresh: bool,
}

/// Lo que se recuerda entre cuadros: qué se arrastra y qué se está escribiendo.
#[derive(Default)]
pub struct Interaction {
    drag: Option<Drag>,
    editing: Option<Editing>,
}

impl Interaction {
    pub fn cancel(&mut self) {
        *self = Self::default();
    }
    pub fn typing(&self) -> bool {
        self.editing.is_some()
    }
}

/// Resultados que se van juntando mientras se dibuja.
#[derive(Default)]
struct Pass {
    action: Option<Action>,
    slots: Vec<(Pos2, Slot)>,
    /// Profundidad dentro del bloque que se arrastra.
    lifted: bool,
}

pub struct BlocksView<'a> {
    pub src: &'a str,
    /// Falso si el código está incompleto: los rangos ya no corresponden.
    pub editable: bool,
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
    pub fn show(&self, ui: &mut Ui, program: &Program, it: &mut Interaction) -> Option<Action> {
        if !self.editable {
            it.cancel();
            ui.set_opacity(0.55);
        }
        let size = self.stack_size(ui.painter(), &program.blocks);
        let space = vec2(size.x + 60.0, (size.y + 70.0).max(ui.available_height() - 4.0));
        let (area, _) = ui.allocate_exact_size(space, Sense::hover());
        let mut pass = Pass::default();
        self.stack(ui, area.min, &program.blocks, true, it, &mut pass);
        self.editor(ui, it, &mut pass);
        self.dragging(ui, it, &mut pass);
        pass.action
    }

    /// Bloques para crear: se arrastran, o se hace clic para ponerlos tras la línea del cursor.
    pub fn palette(&self, ui: &mut Ui, program: &Program, it: &mut Interaction) -> Option<Action> {
        let mut action = None;
        let area = ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            for t in palette::ALL {
                let color = Program::parse(t.source).map_or(Category::Code, |p| p.blocks[0].category);
                let g = ui.painter().layout_no_wrap(
                    t.name.into(),
                    FontId::proportional(13.0 * self.scale),
                    self.theme.texto_bloque.into(),
                );
                let (r, resp) = ui.allocate_exact_size(g.size() + vec2(16.0, 7.0), Sense::click_and_drag());
                let resp = resp.on_hover_text(t.source);
                ui.painter().rect_filled(r, 5.0, self.theme.category(color));
                if resp.hovered() {
                    ui.painter().rect_stroke(r, 5.0, (1.5, Color32::from(self.theme.texto)), StrokeKind::Outside);
                }
                ui.painter().galley(r.min + vec2(8.0, 3.5), g, self.theme.texto_bloque.into());
                if !self.editable {
                    continue;
                }
                if resp.drag_started() {
                    let ghost = Program::parse(t.source).unwrap().blocks.remove(0);
                    *it = Interaction {
                        drag: Some(Drag { what: Dragged::New(t.source), ghost, grab: vec2(12.0, 10.0) }),
                        editing: None,
                    };
                } else if resp.clicked() {
                    action = self.after_cursor(&program.blocks).map(|s| Action::Insert(t.source, s));
                }
            }
        });
        let rect = area.response.rect;
        // Soltar un bloque del programa sobre la paleta lo borra.
        if let Some(Drag { what: Dragged::Existing(range), .. }) = &it.drag {
            let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| rect.contains(p));
            let c = Color32::from(self.theme.error);
            ui.painter().rect_filled(rect, 5.0, Color32::from(self.theme.panel).gamma_multiply(0.85));
            ui.painter().rect_stroke(rect, 5.0, (if over { 3.0 } else { 1.0 }, c), StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Suelta aquí para borrar",
                FontId::proportional(14.0 * self.scale),
                c,
            );
            if over && ui.input(|i| i.pointer.any_released()) {
                action = Some(Action::Delete(range.clone()));
                it.drag = None;
            }
        }
        action
    }

    /// Hueco justo después del bloque donde está el cursor, o al final.
    fn after_cursor(&self, top: &[Block]) -> Option<Slot> {
        fn go(v: &BlocksView, body: &[Block], top: bool) -> Option<Slot> {
            let i = body.iter().position(|b| b.lines.contains(&v.cursor_line))?;
            let inner = body[i].sections.iter().find_map(|s| {
                // En el encabezado: entra como primera instrucción del cuerpo.
                if s.lines.contains(&v.cursor_line) && s.body.first().is_some_and(|b| b.lines.start > v.cursor_line) {
                    return edit::slot(v.src, &s.body, 0, false);
                }
                go(v, &s.body, false)
            });
            inner.or_else(|| edit::slot(v.src, body, i + 1, top))
        }
        go(self, top, true).or_else(|| edit::slot(self.src, top, top.len(), true))
    }

    /// Casilla de texto sobre la expresión que se está cambiando.
    fn editor(&self, ui: &mut Ui, it: &mut Interaction, pass: &mut Pass) {
        let Some(e) = &mut it.editing else { return };
        let font = FontId::monospace(12.5 * self.scale);
        let width = ui.fonts(|f| f.layout_no_wrap(e.text.clone(), font.clone(), Color32::WHITE).size().x);
        let rect = Rect::from_min_size(e.rect.min, vec2((width + 24.0).max(e.rect.width()).max(60.0), e.rect.height()));
        ui.painter().rect_filled(rect.expand(1.0), 4.0, Color32::from(self.theme.fondo));
        ui.painter().rect_stroke(rect.expand(1.0), 4.0, (2.0, Color32::from(self.theme.acento)), StrokeKind::Outside);
        let mut out = {
            let field = egui::TextEdit::singleline(&mut e.text)
                .id(Id::new("expresion"))
                .font(font)
                .frame(false)
                .margin(egui::Margin::symmetric(5, 0))
                .vertical_align(egui::Align::Center);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            child.set_opacity(1.0);
            field.desired_width(rect.width() - 10.0).min_size(rect.size()).show(&mut child)
        };
        if e.fresh {
            e.fresh = false;
            out.response.request_focus();
            let all = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(e.text.chars().count()),
            );
            out.state.cursor.set_char_range(Some(all));
            out.state.store(ui.ctx(), out.response.id);
        } else if ui.input(|i| i.key_pressed(Key::Escape)) {
            it.editing = None;
        } else if out.response.lost_focus() || !out.response.has_focus() {
            let e = it.editing.take().unwrap();
            if self.src[e.range.clone()] != e.text {
                pass.action = Some(Action::Replace(e.range, e.text));
            }
        }
    }

    fn dragging(&self, ui: &mut Ui, it: &mut Interaction, pass: &mut Pass) {
        let Some(d) = &it.drag else { return };
        let Some(pointer) = ui.input(|i| i.pointer.latest_pos()) else { return };
        let view = ui.clip_rect();
        let corner = pointer - d.grab;
        let nearest = pass
            .slots
            .iter()
            .min_by_key(|(p, _)| ((p.y - corner.y).abs() * 2.0 + (p.x - corner.x).abs()) as i64)
            .filter(|_| view.contains(pointer));
        if let Some((p, _)) = nearest {
            let r = Rect::from_min_size(*p - vec2(0.0, 2.5), vec2(150.0 * self.scale, 5.0));
            ui.painter().rect_filled(r, 2.0, self.theme.acento);
        }
        let layer = LayerId::new(Order::Tooltip, Id::new("arrastre"));
        let mut top = ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(ui.ctx().screen_rect()));
        top.set_clip_rect(ui.ctx().screen_rect());
        top.set_opacity(0.85);
        self.ghost(&top, corner, &d.ghost);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);

        // Cerca del borde, el panel se desplaza solo.
        if view.contains(pointer) {
            let edge = 36.0;
            let push = (edge - (pointer.y - view.min.y)).max(0.0) - (edge - (view.max.y - pointer.y)).max(0.0);
            if push != 0.0 {
                ui.scroll_with_delta_animation(vec2(0.0, push * 0.4), egui::style::ScrollAnimation::none());
                ui.ctx().request_repaint();
            }
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            it.drag = None;
        } else if !ui.input(|i| i.pointer.primary_down()) {
            let slot = nearest.map(|(_, s)| s.clone());
            pass.action = slot.map(|s| match &d.what {
                Dragged::Existing(r) => Action::Move(r.clone(), s),
                Dragged::New(t) => Action::Insert(t, s),
            });
            it.drag = None;
        }
    }

    fn ghost(&self, ui: &Ui, at: Pos2, b: &Block) {
        let parts = b.sections.first().map_or(&b.parts, |s| &s.header);
        let size = self.header(ui.painter(), at, parts, None);
        let color = self.theme.category(b.category);
        ui.painter().rect_filled(Rect::from_min_size(at, size), 5.0, color);
        self.header(ui.painter(), at, parts, Some(&mut vec![]));
        if !b.sections.is_empty() {
            let arm = Rect::from_min_size(at, vec2(self.arm(), size.y * 1.9));
            ui.painter().rect_filled(arm, 5.0, color);
            let foot = pos2(at.x, at.y + size.y * 1.9 - 9.0 * self.scale);
            ui.painter().rect_filled(Rect::from_min_size(foot, vec2(70.0, 9.0) * self.scale), 5.0, color);
        }
    }

    fn h(&self) -> f32 {
        27.0 * self.scale
    }

    fn arm(&self) -> f32 {
        12.0 * self.scale
    }

    /// Mide un encabezado. Si recibe `pills`, también lo dibuja y anota dónde quedó
    /// cada expresión.
    fn header(&self, p: &Painter, at: Pos2, parts: &[Part], mut pills: Option<&mut Vec<(Rect, Range<usize>)>>) -> Vec2 {
        let s = self.scale;
        let ink: Color32 = self.theme.texto_bloque.into();
        let mut x = at.x + 9.0 * s;
        for part in parts {
            match part {
                Part::Word(w) => {
                    let g = p.layout_no_wrap(w.to_string(), FontId::proportional(14.0 * s), ink);
                    let y = at.y + (self.h() - g.size().y) / 2.0;
                    let w = g.size().x;
                    if pills.is_some() {
                        p.galley(pos2(x, y), g, ink);
                    }
                    x += w + 6.0 * s;
                }
                Part::Expr { text, range } => {
                    let mut text = text.clone();
                    if text.chars().count() > 52 {
                        text = text.chars().take(51).collect::<String>() + "…";
                    }
                    let g = p.layout_no_wrap(text, FontId::monospace(12.5 * s), ink);
                    let r = Rect::from_min_size(
                        pos2(x, at.y + 4.0 * s),
                        vec2(g.size().x + 10.0 * s, self.h() - 8.0 * s),
                    );
                    if let Some(out) = &mut pills {
                        out.push((r, range.clone()));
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
            return self.header(p, Pos2::ZERO, &b.parts, None);
        }
        let mut size = vec2(0.0, 9.0 * self.scale);
        for s in &b.sections {
            let head = self.header(p, Pos2::ZERO, &s.header, None);
            let body = self.stack_size(p, &s.body);
            size.x = size.x.max(head.x).max(body.x + self.arm());
            size.y += head.y + self.mouth_height(body);
        }
        size
    }

    fn stack(&self, ui: &mut Ui, at: Pos2, blocks: &[Block], top: bool, it: &mut Interaction, pass: &mut Pass) {
        let mut y = at.y;
        let mut bumps = vec![];
        let collect = it.drag.is_some() && !pass.lifted;
        let add_slot = |i: usize, y: f32, pass: &mut Pass| {
            if collect {
                if let Some(s) = edit::slot(self.src, blocks, i, top) {
                    pass.slots.push((pos2(at.x, y - GAP / 2.0), s));
                }
            }
        };
        for (i, b) in blocks.iter().enumerate() {
            add_slot(i, y, pass);
            let mine = matches!(&it.drag, Some(Drag { what: Dragged::Existing(r), .. }) if *r == b.range);
            let opacity = ui.opacity();
            if mine {
                ui.set_opacity(opacity * 0.35);
                pass.lifted = true;
            }
            y += self.block(ui, pos2(at.x, y), b, it, pass);
            if mine {
                ui.set_opacity(opacity);
                pass.lifted = false;
            }
            bumps.push((y, b.category));
            y += GAP;
        }
        add_slot(blocks.len(), y, pass);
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

    fn block(&self, ui: &mut Ui, at: Pos2, b: &Block, it: &mut Interaction, pass: &mut Pass) -> f32 {
        let color = self.theme.category(b.category);
        let r = CornerRadius::same(5);
        if b.sections.is_empty() {
            return self.piece(ui, at, b, &b.parts, &b.lines, it, pass);
        }
        let total = self.block_size(ui.painter(), b).y;
        let arm = Rect::from_min_size(at, vec2(self.arm(), total));
        ui.painter().rect_filled(arm, r, color);
        let mut y = at.y;
        for s in &b.sections {
            y += self.piece(ui, pos2(at.x, y), b, &s.header, &s.lines, it, pass);
            // La sección «según» no tiene cuerpo propio.
            if !s.body.is_empty() {
                self.stack(ui, pos2(at.x + self.arm(), y + GAP), &s.body, false, it, pass);
            }
            y += self.mouth_height(self.stack_size(ui.painter(), &s.body));
        }
        let foot = Rect::from_min_size(pos2(at.x, y), vec2(70.0 * self.scale, 9.0 * self.scale));
        ui.painter().rect_filled(foot, r, color);
        total
    }

    /// Un encabezado o bloque simple, con todo lo que se puede hacer sobre él.
    #[allow(clippy::too_many_arguments)]
    fn piece(
        &self,
        ui: &mut Ui,
        at: Pos2,
        b: &Block,
        parts: &[Part],
        lines: &Range<usize>,
        it: &mut Interaction,
        pass: &mut Pass,
    ) -> f32 {
        let t = self.theme;
        let size = self.header(ui.painter(), at, parts, None);
        let rect = Rect::from_min_size(at, size);
        ui.painter().rect_filled(rect, CornerRadius::same(5), t.category(b.category));
        let mut pills = vec![];
        self.header(ui.painter(), at, parts, Some(&mut pills));

        let id = ui.id().with(("bloque", lines.start, at.x as i32));
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        if resp.clicked() {
            pass.action = Some(Action::GoTo(lines.start));
        }
        if self.editable {
            if resp.drag_started() && edit::movable(self.src, &b.range) {
                let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(at);
                it.editing = None;
                it.drag = Some(Drag { what: Dragged::Existing(b.range.clone()), ghost: b.clone(), grab: from - at });
            }
            resp.context_menu(|ui| self.menu(ui, b, pass));
            for (n, (r, range)) in pills.iter().enumerate() {
                let pill = ui.interact(*r, id.with(n), Sense::click());
                if let Some(e) = it.editing.as_mut().filter(|e| e.range == *range) {
                    e.rect = *r;
                }
                if pill.hovered() && it.drag.is_none() {
                    ui.painter().rect_stroke(*r, 6.0, (1.0, Color32::from(t.texto_bloque)), StrokeKind::Inside);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
                }
                if pill.clicked() {
                    let text = &self.src[range.clone()];
                    if text.contains('\n') {
                        pass.action = Some(Action::GoTo(lines.start));
                    } else {
                        it.editing = Some(Editing { range: range.clone(), text: text.into(), rect: *r, fresh: true });
                    }
                }
                pill.context_menu(|ui| self.menu(ui, b, pass));
            }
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
        if n > 0 && b.category != Category::Comment {
            ui.painter().text(
                pos2(rect.max.x + 7.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                format!("×{n}"),
                FontId::monospace(11.0 * self.scale),
                t.texto_suave.into(),
            );
        }
        size.y
    }

    fn menu(&self, ui: &mut Ui, b: &Block, pass: &mut Pass) {
        let r = || b.range.clone();
        let mut item = |ui: &mut Ui, text: &str, a: Action| {
            if ui.button(text).clicked() {
                pass.action = Some(a);
                ui.close_menu();
            }
        };
        if edit::is_if(b) {
            if !edit::has_else(b) {
                item(ui, "Agregar «si no»", Action::Branch(r(), false));
            }
            item(ui, "Agregar «si no, si»", Action::Branch(r(), true));
            ui.separator();
        }
        item(ui, "Duplicar", Action::Duplicate(r()));
        item(ui, "Ver en el código", Action::GoTo(b.lines.start));
        item(ui, "Borrar", Action::Delete(r()));
    }
}
