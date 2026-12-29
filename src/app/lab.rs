//! Pantallas «Medir» y «Comparar».

use super::App;
use crate::doc::Program;
use crate::examples::{Example, ALL};
use crate::lab::fit::Growth;
use crate::lab::gen::{self, Order, Target};
use crate::lab::{Entry, Job, Msg, Runner, Series};
use crate::lang::Lang;
use crate::narrate::narrate;
use crate::theme::{strong, Theme};
use crate::views::chart::{self, whole};
use crate::views::data::{Choices, DataView};
use crate::views::kit::{self, soft};
use crate::views::player;
use eframe::egui::{self, vec2, Align, Color32, Label, Layout, Margin, RichText, ScrollArea, Sense, Ui};
use egui_phosphor::{fill, regular as i};

/// Qué algoritmo ocupa un lado de la comparación.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    /// Lo que está en el editor.
    Mine,
    Example(&'static str, Lang),
}

/// Qué se mira en cada carrera.
enum Focus {
    /// Un grafo, un árbol o una matriz.
    Star,
    /// La lista que el algoritmo va cambiando: (profundidad, nombre).
    Pinned(usize, String),
    Calls,
}

struct Racer {
    run: Runner,
    focus: Focus,
}

/// Parejas que vale la pena mirar juntas.
const PAIRS: &[(&str, &str, &str)] = &[
    ("Inserción", "Quicksort", "Ordenar vecino por vecino, o dividir el problema"),
    ("Quicksort", "Merge sort", "Dos formas de dividir. Prueba con datos ya ordenados"),
    ("Búsqueda lineal", "Búsqueda binaria", "Mirar todos, o descartar la mitad cada vez"),
    ("Fibonacci sin memoria", "Fibonacci con memoria", "Repetir cálculos, o recordarlos"),
    ("Árbol de búsqueda", "Árbol AVL", "Sin equilibrio, o equilibrado. Prueba con datos ya ordenados"),
];

pub struct Lab {
    // Medir
    job: Option<Job>,
    series: Vec<Series>,
    targets: Vec<Target>,
    at: usize,
    /// Orden de los datos que se mira; el número siguiente al último es «todos».
    pick: usize,
    fail: Option<String>,
    // Comparar
    race: Option<Job>,
    sides: [Option<Side>; 2],
    /// Lo que se está comparando de verdad, con los nombres.
    names: [String; 2],
    racers: [Option<Racer>; 2],
    curves: [Series; 2],
    race_fail: Option<String>,
    order: Order,
    orders: bool,
    /// Reciben un número y no una lista.
    number: bool,
    /// Tamaño pedido y tamaño en uso.
    size: Option<usize>,
    n: usize,
    /// Líneas que ya se corrieron, con fracción para animar.
    pos: f32,
    playing: bool,
    pace: usize,
}

impl Default for Lab {
    fn default() -> Self {
        Lab {
            job: None,
            series: vec![],
            targets: vec![],
            at: 0,
            pick: 0,
            fail: None,
            race: None,
            sides: [None; 2],
            names: Default::default(),
            racers: [None, None],
            curves: Default::default(),
            race_fail: None,
            order: Order::Random,
            orders: false,
            number: false,
            size: None,
            n: 0,
            pos: 0.0,
            playing: false,
            pace: 1,
        }
    }
}

impl Lab {
    /// El código cambió: lo medido ya no vale.
    pub fn forget(&mut self) {
        let sides = self.sides;
        *self = Lab { sides, pace: self.pace, ..Lab::default() };
    }

    fn length(&self) -> usize {
        self.racers.iter().flatten().map(|r| r.run.lines.len()).max().unwrap_or(0)
    }
}

fn find(name: &str, lang: Lang) -> Option<&'static Example> {
    ALL.iter().find(|e| e.name == name && e.lang == lang)
}

/// Un número con su palabra: «1 paso», «1.250 pasos».
fn steps(n: f64) -> String {
    format!("{} {}", whole(n), if n == 1.0 { "paso" } else { "pasos" })
}

impl App {
    // ---- Medir ----

    pub(super) fn start_measure(&mut self, ctx: &egui::Context, target: Option<Target>) {
        if self.python.is_none() {
            self.python = crate::runner::find_python();
        }
        let entry = self.mine();
        let l = &mut self.lab;
        l.series.clear();
        l.fail = None;
        l.pick = 0;
        if target.is_none() {
            l.targets.clear();
            l.at = 0;
        }
        let ctx = ctx.clone();
        l.job = Some(Job::measure(self.python.clone(), entry, target, move || ctx.request_repaint()));
    }

    pub(super) fn lab_busy(&self) -> bool {
        let job = |j: &Option<Job>| j.as_ref().is_some_and(|j| j.active);
        job(&self.lab.job) || job(&self.lab.race)
    }

    fn mine(&self) -> Entry {
        Entry { name: self.file_name(), lang: self.s.lang, src: self.s.text.clone(), file: self.s.file.clone() }
    }

    pub(super) fn poll_lab(&mut self) {
        let l = &mut self.lab;
        for m in l.job.as_mut().map(Job::poll).unwrap_or_default() {
            match m {
                Msg::Targets(t) => l.targets = t,
                Msg::Series(k, s) => {
                    l.series.resize_with(l.series.len().max(k + 1), Series::default);
                    l.series[k] = s;
                }
                Msg::Point(k, n, y) => l.series[k].points.push((n, y)),
                Msg::Fail(e) => l.fail = Some(e),
                Msg::Runner(..) | Msg::End => {}
            }
        }
        let mut arrived = vec![];
        for m in l.race.as_mut().map(Job::poll).unwrap_or_default() {
            match m {
                Msg::Targets(t) => {
                    l.orders = t[0].has_list() && !t[0].sorted;
                    l.number = t[0].is_number();
                }
                Msg::Runner(k, r, n) => {
                    l.n = n;
                    arrived.push((k, *r));
                }
                Msg::Series(k, s) => l.curves[k] = s,
                Msg::Point(k, n, y) => l.curves[k].points.push((n, y)),
                Msg::Fail(e) => l.race_fail = Some(e),
                Msg::End => {}
            }
        }
        for (k, run) in arrived {
            let focus = self.focus(&run);
            self.lab.racers[k] = Some(Racer { run, focus });
            if self.lab.racers.iter().all(Option::is_some) {
                self.lab.pos = 0.0;
                self.lab.playing = true;
            }
        }
    }

    pub(super) fn measure_view(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let running = self.lab.job.as_ref().is_some_and(|j| j.active);
        if self.lab.job.is_none() {
            self.intro(ui, "Mide cuánto trabaja tu algoritmo", "Lo ejecuto con 10, 20, 40… datos y cuento los pasos. Verás qué tan rápido crece el trabajo y a qué complejidad se parece.", |app, ui| {
                if app.is_blank() {
                    if kit::main_button(ui, &t, fill::BOOKS, "Elegir un algoritmo", "Todavía no hay código que medir").clicked() {
                        app.library = true;
                    }
                } else if kit::main_button(ui, &t, fill::CHART_BAR, "Medir", "Medir este código (F5)").clicked() {
                    app.start_measure(ui.ctx(), None);
                }
            });
            return;
        }

        let mut again: Option<Option<Target>> = None;
        let narrow = ui.available_width() < 460.0;
        ui.horizontal(|ui| {
            ui.set_height(38.0);
            if let Some(target) = self.lab.targets.get(self.lab.at) {
                let label = RichText::new(format!("{}  {}", target.call_text(), i::CARET_DOWN)).monospace().size(14.0).color(t.texto);
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                let targets = &self.lab.targets;
                let mut chosen = None;
                if targets.len() > 1 {
                    ui.menu_button(label, |ui| {
                        for (k, x) in targets.iter().enumerate() {
                            if ui.selectable_label(k == self.lab.at, RichText::new(x.call_text()).monospace()).clicked() {
                                chosen = Some(k);
                                ui.close_menu();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Elegir otra función");
                } else {
                    ui.label(RichText::new(target.call_text()).monospace().size(14.0));
                }
                if let Some(k) = chosen {
                    self.lab.at = k;
                    again = Some(Some(self.lab.targets[k].clone()));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if running {
                    if ui.button(format!("{}  Detener", i::STOP)).clicked() {
                        self.lab.job = None;
                    }
                    ui.spinner();
                    if !narrow {
                        ui.label(soft(&t, "Midiendo…"));
                    }
                } else if narrow && kit::icon(ui, &t, i::ARROW_CLOCKWISE, "Medir otra vez (F5)", false).clicked()
                    || !narrow && ui.button(format!("{}  Medir otra vez", i::ARROW_CLOCKWISE)).clicked()
                {
                    again = Some(self.lab.targets.get(self.lab.at).cloned());
                }
            });
        });

        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if let Some(e) = &self.lab.fail {
                ui.add_space(12.0);
                ui.add(Label::new(RichText::new("No pude medirlo").family(strong()).size(20.0)));
                ui.add(Label::new(RichText::new(e).size(14.5)).wrap());
                return;
            }
            if self.lab.series.is_empty() {
                return;
            }
            self.verdict(ui, &t, running);
            let l = &self.lab;
            let height = (ui.clip_rect().height() - 262.0).clamp(230.0, 640.0);
            let colors = [t.curva_1, t.curva_2, t.curva_3];
            let line = |k: usize| chart::Line {
                name: l.series[k].order.name().into(),
                color: colors[k % 3].into(),
                points: &l.series[k].points,
                model: l.series[k].model.as_ref(),
            };
            let lines: Vec<_> = if l.pick >= l.series.len() { (0..l.series.len()).map(line).collect() } else { vec![line(l.pick)] };
            ui.add_space(6.0);
            chart::show(ui, &t, &lines, true, vec2(ui.available_width(), height));
            ui.add_space(12.0);
            if let Some(s) = l.series.get(l.pick) {
                doubling(ui, &t, s);
            }
            ui.add_space(8.0);
            let mut notes = vec!["Un paso es una línea que se ejecuta dentro de tus funciones.".to_string()];
            let hidden = gen::hidden_work(&self.program, &self.s.text);
            if !hidden.is_empty() {
                let names: Vec<String> = hidden.iter().map(|h| h.trim_start_matches('.').trim_end_matches("(0)").trim_end_matches('(').to_string() + "()").collect();
                let many = names.len() > 1;
                notes.push(format!(
                    "{} {} por dentro, pero aquí {} como un solo paso.",
                    names.join(", "),
                    if many { "también trabajan" } else { "también trabaja" },
                    if many { "cada una cuenta" } else { "cuenta" }
                ));
            }
            notes.extend(l.series.get(l.pick).and_then(|s| s.end.clone()));
            for n in notes {
                ui.add(Label::new(soft(&t, n).size(12.5)).wrap());
            }
            ui.add_space(6.0);
            if let Some(changed) = self.test_data(ui, &t) {
                again = Some(Some(changed));
            }
            ui.add_space(16.0);
        });
        if let Some(target) = again {
            self.start_measure(ui.ctx(), target);
        }
    }

    /// La conclusión, en grande, y con qué orden de datos.
    fn verdict(&mut self, ui: &mut Ui, t: &Theme, running: bool) {
        let l = &mut self.lab;
        let count = l.series.len();
        let (big, small) = if l.pick >= count {
            ("Según cómo lleguen los datos".to_string(), "El mismo algoritmo con la misma cantidad de datos, en tres órdenes distintos.".to_string())
        } else {
            let s = &l.series[l.pick];
            match s.growth() {
                Some(g) => (format!("Crece como {}", g.name()), g.meaning()),
                None if s.done && s.points.len() < 4 => ("Crece demasiado rápido para medirlo".into(), "Con muy pocos datos ya pasa de tres millones de pasos.".into()),
                None if s.done => ("No sigue una curva sencilla".into(), "Los pasos dependen de los datos, y no solo de cuántos son.".into()),
                None => ("Midiendo…".into(), "La curva aparece mientras crecen los datos.".into()),
            }
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(big).family(strong()).size(26.0));
            if count > 1 || (running && l.targets.get(l.at).is_some_and(|t| t.has_list() && !t.sorted)) {
                ui.add_space(14.0);
                let mut names: Vec<&str> = l.series.iter().map(|s| s.order.name()).collect();
                if count == 3 {
                    names.push("Todos");
                }
                if let Some(k) = kit::segmented(ui, t, "orden", l.pick, &names) {
                    l.pick = k;
                }
            }
        });
        ui.add(Label::new(soft(t, small).size(14.0)).wrap());
    }

    /// Con qué datos se midió. Los números sueltos se pueden cambiar.
    fn test_data(&mut self, ui: &mut Ui, t: &Theme) -> Option<Target> {
        let lang = self.s.lang;
        let mut target = self.lab.targets.get(self.lab.at)?.clone();
        let mut changed = false;
        egui::CollapsingHeader::new(RichText::new("Datos de prueba").size(13.5)).show(ui, |ui| {
            ui.label(soft(t, "Esto deduje al ver cómo llamas a la función. Los datos son los mismos en cada medición.").size(12.5));
            for p in target.params.iter_mut().chain(&mut target.consts) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&p.name).monospace());
                    if p.options.len() < 2 {
                        ui.label(soft(t, p.kind.label(lang)));
                        return;
                    }
                    ui.menu_button(format!("{}  {}", p.kind.label(lang), i::CARET_DOWN), |ui| {
                        for o in &p.options {
                            if ui.selectable_label(*o == p.kind, o.label(lang)).clicked() {
                                changed |= *o != p.kind;
                                p.kind = o.clone();
                                ui.close_menu();
                            }
                        }
                    });
                });
            }
        });
        if !changed {
            return None;
        }
        if !target.grows() {
            self.notice = Some("Algún dato debe crecer con n; si no, no hay nada que medir.".into());
            return None;
        }
        self.lab.targets[self.lab.at] = target.clone();
        Some(target)
    }

    /// Pantalla de inicio de una herramienta: qué hace y un solo botón.
    fn intro(&mut self, ui: &mut Ui, title: &str, text: &str, action: impl FnOnce(&mut App, &mut Ui)) {
        let t = self.theme.clone();
        let size = ui.available_size();
        let ridge = vec2(size.x, (size.y * 0.3).min(190.0));
        let foot = egui::Rect::from_min_size(ui.max_rect().left_bottom() - vec2(0.0, ridge.y), ridge);
        player::ghost(&mut ui.new_child(egui::UiBuilder::new().max_rect(foot)), &t, ridge);
        ui.add_space(8.0);
        ui.label(RichText::new(title).family(strong()).size(24.0));
        ui.scope(|ui| {
            ui.set_max_width(620.0);
            ui.add(Label::new(soft(&t, text).size(14.5)).wrap());
        });
        ui.add_space(12.0);
        action(self, ui);
    }

    // ---- Comparar ----

    fn entry(&self, s: Side) -> Option<Entry> {
        match s {
            Side::Mine => Some(self.mine()),
            Side::Example(name, lang) => {
                let e = find(name, lang)?;
                // El mismo algoritmo en otro lenguaje se nombra con su lenguaje.
                let name = if lang == self.s.lang { e.name.to_string() } else { format!("{} en {}", e.name, lang.name()) };
                Some(Entry { name, lang, src: e.source.into(), file: None })
            }
        }
    }

    pub(super) fn start_race(&mut self, ctx: &egui::Context) {
        let [Some(a), Some(b)] = self.lab.sides else { return };
        let (Some(a), Some(b)) = (self.entry(a), self.entry(b)) else { return };
        let l = &mut self.lab;
        l.names = [a.name.clone(), b.name.clone()];
        l.racers = [None, None];
        l.curves = Default::default();
        l.race_fail = None;
        l.playing = false;
        l.pos = 0.0;
        let ctx = ctx.clone();
        l.race = Some(Job::compare(self.python.clone(), [a, b], l.size, l.order, move || ctx.request_repaint()));
    }

    /// Al entrar: si hay un programa abierto, se propone como el primero.
    pub(super) fn enter_compare(&mut self) {
        if self.lab.sides[0].is_none() && !self.is_blank() {
            self.lab.sides[0] = Some(Side::Mine);
        }
    }

    pub(super) fn compare_names(&mut self, a: &str, b: &str) {
        let get = |n: &str| ALL.iter().find(|e| e.name == n && e.lang == self.s.lang).map(|e| Side::Example(e.name, e.lang));
        self.lab.sides = [get(a), get(b)];
    }

    /// Qué mirar durante toda la carrera, para que el dibujo no cambie a cada rato.
    fn focus(&self, r: &Runner) -> Focus {
        let at = |step: usize| self.data_view(r, step, 1.0);
        let n = r.lines.len();
        if [n / 4, n / 2, n * 3 / 4].iter().any(|k| at(r.step(*k)).has_main()) {
            return Focus::Star;
        }
        let depth = if r.program.lang == Lang::C { 1 } else { 0 };
        let (first, last) = (r.trace.frame(r.step(0), depth), r.trace.frame(r.step(usize::MAX), depth));
        let list = |id: usize| r.trace.values[id].items().is_some_and(|i| i.len() > 1);
        if let (Some(f), Some(l)) = (first, last) {
            let hit = f.vars.iter().find(|(name, id)| list(*id) && l.vars.iter().any(|(m, x)| m == name && x != id));
            if let Some((name, _)) = hit {
                return Focus::Pinned(depth, name.clone());
            }
        }
        if r.calls.calls.is_empty() { Focus::Star } else { Focus::Calls }
    }

    /// La carrera se dibuja en grande, como en «Ver».
    fn data_view<'a>(&'a self, r: &'a Runner, step: usize, t: f32) -> DataView<'a> {
        DataView {
            trace: &r.trace,
            step,
            program: &r.program,
            theme: &self.theme,
            scale: self.s.scale,
            visualizers: &self.visualizers,
            calls: &r.calls,
            t,
            stage: true,
            moved: false,
        }
    }

    pub(super) fn compare_view(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let mut start = false;
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(34.0);
            start |= self.side_menu(ui, &t, 0);
            ui.label(soft(&t, "contra"));
            start |= self.side_menu(ui, &t, 1);
            if self.lab.race.is_some() && self.lab.race_fail.is_none() {
                ui.add_space(12.0);
                if self.lab.orders {
                    let at = Order::ALL.iter().position(|o| *o == self.lab.order).unwrap_or(0);
                    if let Some(k) = kit::segmented(ui, &t, "orden-carrera", at, &Order::ALL.map(Order::name)) {
                        self.lab.order = Order::ALL[k];
                        start = true;
                    }
                }
                let n = self.lab.n;
                if n > 0 {
                    ui.label(soft(&t, if self.lab.number { "n" } else { "Datos" }));
                    if kit::icon(ui, &t, i::MINUS, "Menos datos", false).clicked() && n > 3 {
                        self.lab.size = Some(n - 1);
                        start = true;
                    }
                    ui.label(RichText::new(n.to_string()).monospace());
                    if kit::icon(ui, &t, i::PLUS, "Más datos", false).clicked() && n < 30 {
                        self.lab.size = Some(n + 1);
                        start = true;
                    }
                }
            }
        });
        if start {
            self.start_race(ui.ctx());
        }
        ui.add_space(4.0);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if let Some(e) = &self.lab.race_fail {
                ui.label(RichText::new("No pude compararlos").family(strong()).size(20.0));
                ui.add(Label::new(RichText::new(e).size(14.5)).wrap());
                ui.add_space(14.0);
                self.pairs(ui, &t);
            } else if self.lab.race.is_none() {
                self.pairs(ui, &t);
            } else if self.lab.racers.iter().all(Option::is_some) {
                self.race(ui, &t);
                ui.add_space(14.0);
                self.curves(ui, &t);
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(soft(&t, "Preparando la carrera…"));
                });
            }
            ui.add_space(16.0);
        });
    }

    fn side_name(&self, s: Option<Side>) -> String {
        match s {
            None => "Elige un algoritmo".into(),
            Some(Side::Mine) => format!("Tu código: {}", self.file_name()),
            Some(s) => self.entry(s).map_or(String::new(), |e| e.name),
        }
    }

    /// Menú para elegir un lado. Devuelve `true` si cambió y ya se puede correr.
    fn side_menu(&mut self, ui: &mut Ui, t: &Theme, k: usize) -> bool {
        let now = self.lab.sides[k];
        let color: Color32 = if k == 0 { t.curva_1 } else { t.curva_2 }.into();
        let label = RichText::new(format!("{}  {}", self.side_name(now), i::CARET_DOWN)).family(strong()).size(15.0).color(t.texto);
        let mut pick = None;
        let (r, _) = ui.allocate_exact_size(vec2(12.0, 26.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 5.0, color);
        ui.menu_button(label, |ui| {
            ui.set_min_width(230.0);
            if !self.is_blank() && ui.selectable_label(now == Some(Side::Mine), RichText::new(format!("Tu código: {}", self.file_name())).color(t.texto)).clicked() {
                pick = Some(Side::Mine);
            }
            // El lenguaje del momento a la vista; el otro, a un paso.
            let list = |ui: &mut Ui, lang: Lang, pick: &mut Option<Side>| {
                ScrollArea::vertical().id_salt(lang.name()).max_height(430.0).show(ui, |ui| {
                    for e in ALL.iter().filter(|e| e.lang == lang && e.measurable()) {
                        let side = Side::Example(e.name, lang);
                        let label = ui.selectable_label(now == Some(side), RichText::new(e.name).color(t.texto));
                        if label.clicked() {
                            *pick = Some(side);
                        }
                    }
                });
            };
            list(ui, self.s.lang, &mut pick);
            let other = if self.s.lang == Lang::C { Lang::Python } else { Lang::C };
            ui.separator();
            ui.menu_button(format!("En {}", other.name()), |ui| list(ui, other, &mut pick));
            if pick.is_some() {
                ui.close_menu();
            }
        });
        let Some(s) = pick else { return false };
        self.lab.sides[k] = Some(s);
        self.lab.size = None;
        self.lab.sides.iter().all(Option::is_some)
    }

    fn pairs(&mut self, ui: &mut Ui, t: &Theme) {
        ui.label(RichText::new("¿Cuál trabaja menos?").family(strong()).size(24.0));
        ui.add(Label::new(soft(t, "Elige dos algoritmos que resuelvan lo mismo. Corren con los mismos datos y ves quién termina primero.").size(14.5)).wrap());
        ui.add_space(12.0);
        let mut go = None;
        for (a, b, why) in PAIRS {
            if find(a, self.s.lang).is_none() || find(b, self.s.lang).is_none() {
                continue;
            }
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(620.0), 50.0), Sense::click());
            let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), 0.12);
            ui.painter().rect_filled(r, 10.0, crate::viz::mix(Color32::TRANSPARENT, t.elevado, h));
            let x = r.min + vec2(12.0, 7.0);
            let title = format!("{a} contra {b}");
            ui.painter().text(x, egui::Align2::LEFT_TOP, &title, egui::FontId::new(15.0, strong()), t.texto.into());
            ui.painter().text(x + vec2(0.0, 20.0), egui::Align2::LEFT_TOP, why, egui::FontId::proportional(13.0), t.texto_suave.into());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &title));
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                go = Some((a, b));
            }
        }
        if let Some((a, b)) = go {
            self.compare_names(a, b);
            self.lab.size = None;
            self.start_race(ui.ctx());
        }
    }

    /// Los dos algoritmos avanzan al mismo ritmo: un paso cada uno.
    fn race(&mut self, ui: &mut Ui, t: &Theme) {
        let length = self.lab.length();
        let seconds = [26.0, 13.0, 5.0][self.lab.pace];
        let speed = (length as f32 / seconds).max(2.0);
        if self.lab.playing {
            self.lab.pos = (self.lab.pos + ui.input(|i| i.stable_dt).min(0.1) * speed).min(length as f32);
            self.lab.playing = self.lab.pos < length as f32;
            ui.ctx().request_repaint();
        }
        let k = self.lab.pos.floor() as usize;
        // A buen ritmo, cada paso se anima antes de que llegue el siguiente.
        let blend = if speed < 14.0 && self.lab.playing { (self.lab.pos.fract() * 1.4).min(1.0) } else { 1.0 };

        let height = (ui.clip_rect().height() * 0.46).clamp(236.0, 420.0);
        let colors: [Color32; 2] = [t.curva_1.into(), t.curva_2.into()];
        ui.columns(2, |cols| {
            for (side, ui) in cols.iter_mut().enumerate() {
                let Some(r) = &self.lab.racers[side] else { continue };
                let total = r.run.lines.len();
                let frame = egui::Frame::new().fill(Color32::from(t.fondo).gamma_multiply(0.55)).corner_radius(10.0).inner_margin(Margin::symmetric(14, 10));
                frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(height);
                    ui.horizontal(|ui| {
                        let (d, _) = ui.allocate_exact_size(vec2(12.0, 20.0), Sense::hover());
                        ui.painter().circle_filled(d.center(), 5.0, colors[side]);
                        ui.label(RichText::new(&self.lab.names[side]).family(strong()).size(15.0));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let done = k >= total;
                            let text = if done && r.run.cut { format!("Más de {}", steps(total as f64)) } else { steps(k.min(total) as f64) };
                            ui.label(RichText::new(text).family(strong()).size(15.0));
                            if done {
                                let mark = RichText::new(fill::CHECK_CIRCLE).family(egui::FontFamily::Name("llenos".into())).size(17.0);
                                ui.label(mark.color(t.visitado)).on_hover_text("Terminó");
                            }
                        });
                    });
                    let step = r.run.step(k);
                    let text = if k >= total { "Terminó.".into() } else { narrate(&r.run.program, &r.run.trace, step) };
                    ui.add(Label::new(soft(t, text).size(13.0)).truncate());
                    ui.add_space(4.0);
                    let view = self.data_view(&r.run, step, blend);
                    ScrollArea::vertical().id_salt(("carrera", side)).auto_shrink(false).show(ui, |ui| {
                        let none = &mut Choices::new();
                        match &r.focus {
                            Focus::Star => view.only_star(ui, none),
                            Focus::Pinned(d, name) => view.only(ui, *d, name, none),
                            Focus::Calls => {
                                crate::views::calls::show(ui, &r.run.calls, step, blend, t, self.s.scale, true);
                            }
                        }
                    });
                });
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.set_height(50.0);
            let ended = self.lab.pos >= length as f32;
            let (glyph, tip) = if self.lab.playing { (fill::PAUSE, "Pausa") } else if ended { (fill::ARROW_CLOCKWISE, "Correr otra vez") } else { (fill::PLAY, "Seguir") };
            if kit::round_button(ui, t, glyph, tip).clicked() {
                if ended {
                    self.lab.pos = 0.0;
                }
                self.lab.playing = !self.lab.playing;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                if let Some(p) = kit::segmented(ui, t, "ritmo", self.lab.pace, &["Lento", "Normal", "Rápido"]) {
                    self.lab.pace = p;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(8.0);
                    self.tracks(ui, t, &colors, length);
                });
            });
        });
    }

    /// Una pista por algoritmo, en la misma escala: el largo es su trabajo total.
    fn tracks(&mut self, ui: &mut Ui, t: &Theme, colors: &[Color32; 2], length: usize) {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 38.0), Sense::click_and_drag());
        let unit = r.width() / length.max(1) as f32;
        for (side, color) in colors.iter().enumerate() {
            let Some(x) = &self.lab.racers[side] else { continue };
            let y = r.min.y + 11.0 + side as f32 * 16.0;
            let end = x.run.lines.len() as f32;
            let bar = |a: f32, b: f32, c: Color32| {
                let q = egui::Rect::from_min_max(egui::pos2(r.min.x + a * unit, y - 4.0), egui::pos2(r.min.x + b * unit, y + 4.0));
                ui.painter().rect_filled(q, 4.0, c);
            };
            bar(0.0, end, Color32::from(t.elevado));
            bar(0.0, self.lab.pos.min(end), *color);
        }
        let x = r.min.x + self.lab.pos * unit;
        ui.painter().line_segment([egui::pos2(x, r.min.y + 2.0), egui::pos2(x, r.max.y - 2.0)], (2.0, Color32::from(t.texto)));
        if let Some(m) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
            self.lab.pos = ((m.x - r.min.x) / unit).clamp(0.0, length as f32);
            self.lab.playing = false;
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }

    fn curves(&mut self, ui: &mut Ui, t: &Theme) {
        let l = &self.lab;
        let running = l.race.as_ref().is_some_and(|j| j.active);
        ui.label(RichText::new("Con más datos").family(strong()).size(20.0));
        let text = conclusion(&l.names, &l.curves, l.number).unwrap_or(if running { "Midiendo…".into() } else { String::new() });
        ui.add(Label::new(soft(t, text).size(14.0)).wrap());
        ui.add_space(4.0);
        let lines: Vec<_> = [t.curva_1, t.curva_2]
            .iter()
            .enumerate()
            .map(|(k, c)| chart::Line { name: l.names[k].clone(), color: (*c).into(), points: &l.curves[k].points, model: l.curves[k].model.as_ref() })
            .collect();
        chart::show(ui, t, &lines, false, vec2(ui.available_width(), 270.0));
        let mut notes: Vec<String> = l.curves.iter().zip(&l.names).filter_map(|(s, n)| Some(format!("{n}: {}", s.end.as_ref()?))).collect();
        let langs = l.racers.iter().flatten().map(|r| r.run.program.lang).collect::<Vec<_>>();
        if langs.windows(2).any(|w| w[0] != w[1]) {
            notes.push("Están en lenguajes distintos: fíjate en la forma de las curvas, porque una línea de C no equivale a una de Python.".into());
        }
        for n in notes {
            ui.add(Label::new(soft(t, n).size(12.5)).wrap());
        }
    }
}

/// «Con 1.280 datos, Inserción necesita 35 veces más pasos que Quicksort».
fn conclusion(names: &[String; 2], curves: &[Series; 2], number: bool) -> Option<String> {
    if !curves.iter().all(|c| c.done) {
        return None;
    }
    let (n, a, b) = curves[0].points.iter().rev().find_map(|p| {
        let q = curves[1].points.iter().find(|q| q.0 == p.0)?;
        Some((p.0, p.1, q.1))
    })?;
    let (more, less, times) = if a >= b { (0, 1, a / b.max(1.0)) } else { (1, 0, b / a.max(1.0)) };
    let with = if number { format!("n = {}", whole(n)) } else { format!("{} datos", whole(n)) };
    let many = match times {
        t if t < 1.1 => return Some(format!("Con {with}, los dos necesitan casi los mismos pasos.")),
        t if t < 10.0 => format!("{t:.1}").trim_end_matches(".0").replace('.', ","),
        t => whole(t),
    };
    let mut s = format!("Con {with}, {} necesita {many} veces los pasos de {}.", names[more], names[less]);
    if let (Some(x), Some(y)) = (curves[more].growth(), curves[less].growth()) {
        if x == y {
            s.push_str(&format!(" Los dos crecen como {}: la diferencia se mantiene.", x.name()));
        } else if worse(x, y) {
            s.push_str(&format!(" {} crece como {} y {} como {}: la diferencia sigue aumentando.", names[more], x.name(), names[less], y.name()));
        }
    }
    Some(s)
}

/// ¿`a` crece más rápido que `b`?
fn worse(a: Growth, b: Growth) -> bool {
    a.at(1e6).total_cmp(&b.at(1e6)).then(a.at(900.0).total_cmp(&b.at(900.0))).is_gt()
}

/// Qué pasa cada vez que los datos se duplican.
fn doubling(ui: &mut Ui, t: &Theme, s: &Series) {
    let find = |n: f64| s.points.iter().find(|p| p.0 == n).map(|p| p.1);
    // En las que explotan se avanza de a un dato.
    let one = s.points.first().is_some_and(|p| p.0 < 10.0);
    let rows: Vec<(f64, f64, Option<f64>)> = if one {
        let from = s.points.len().saturating_sub(8);
        s.points[from..].iter().map(|p| (p.0, p.1, find(p.0 - 1.0).map(|q| p.1 / q.max(1.0)))).collect()
    } else {
        s.points
            .iter()
            .filter(|p| { let k = (p.0 / 10.0).log2(); (k - k.round()).abs() < 1e-9 })
            .map(|p| (p.0, p.1, find(p.0 / 2.0).map(|q| p.1 / q.max(1.0))))
            .collect()
    };
    if rows.len() < 2 {
        return;
    }
    ScrollArea::horizontal().id_salt("duplicar").show(ui, |ui| {
        egui::Grid::new("tabla-duplicar").spacing([24.0, 5.0]).show(ui, |ui| {
            let cell = |ui: &mut Ui, x: String, dim: bool| {
                let x = RichText::new(x).monospace().size(13.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(if dim { x.color(t.texto_suave) } else { x }));
            };
            ui.label(soft(t, "Datos").size(13.0));
            rows.iter().for_each(|r| cell(ui, whole(r.0), true));
            ui.end_row();
            ui.label(soft(t, "Pasos").size(13.0));
            rows.iter().for_each(|r| cell(ui, whole(r.1), false));
            ui.end_row();
            ui.label(soft(t, if one { "Con un dato más" } else { "Al duplicar" }).size(13.0));
            rows.iter().for_each(|r| cell(ui, r.2.map_or(String::new(), |x| format!("×{x:.1}").replace('.', ",")), true));
            ui.end_row();
        });
    });
}

impl Example {
    /// ¿Tiene una función que reciba datos de cualquier tamaño?
    fn measurable(&self) -> bool {
        !matches!(self.name, "Invertir lista enlazada" | "Arreglo dinámico") && Program::parse(self.lang, self.source).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_parejas_existen_y_la_conclusion_se_entiende() {
        for lang in Lang::ALL {
            for (a, b, _) in PAIRS {
                let missing = find(a, lang).is_none() || find(b, lang).is_none();
                assert!(!missing || (lang == Lang::C && b.contains("con memoria")), "{a} y {b} en {}", lang.name());
            }
        }
        let s = |k: f64| {
            let points: Vec<_> = [10.0, 20.0, 40.0, 80.0, 160.0].iter().map(|n| (*n, k * n)).collect();
            Series { model: crate::lab::fit::fit(&points), points, done: true, ..Default::default() }
        };
        let names = ["A".to_string(), "B".to_string()];
        assert_eq!(conclusion(&names, &[s(2.0), s(5.0)], false).unwrap(), "Con 160 datos, B necesita 2,5 veces los pasos de A. Los dos crecen como O(n): la diferencia se mantiene.");
        assert!(worse(Growth::Quadratic, Growth::LinearLog) && worse(Growth::Exponential(1.6), Growth::Cubic) && !worse(Growth::Log, Growth::Linear));
    }
}
