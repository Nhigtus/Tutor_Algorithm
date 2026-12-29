//! El aspecto de la ventana: mosaicos separados sobre un fondo.

use super::{App, Mode, Replace, NAME};
use crate::lang::Lang;
use crate::narrate::narrate;
use crate::runner::{errors, Run, Status};
use crate::theme::{self, strong};
use crate::update::{self, State as Update};
use crate::views::kit::{self, soft, GAP};
use crate::views::{blocks::BlocksView, data::DataView, editor::EditorView, library, memory::MemoryView, player};
use eframe::egui::{self, vec2, Align, CentralPanel, Color32, Frame, Key, Label, Layout, Margin, RichText, SidePanel, TopBottomPanel, Ui};
use egui_phosphor::{fill, regular as i};

/// Qué línea resaltar y si hay que desplazarse hasta ella.
#[derive(Clone, Copy)]
struct Look {
    active: Option<usize>,
    failed: Option<usize>,
    moved: bool,
    /// Avance de la animación.
    t: f32,
}

/// Bajo este ancho no caben bloques, código y datos a la vez.
const NARROW: f32 = 900.0;

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "sesion", &self.s);
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.shortcuts(ctx);
        self.advance(ctx);
        self.poll_lab();
        self.capturing(ctx, frame);
        let has_steps = self.steps() > 0;
        if has_steps && self.counts.0 != self.step {
            let r = self.run.as_ref().unwrap();
            self.counts = (self.step, r.trace.line_counts(self.step));
        }
        let moved = has_steps && self.shown_step != self.step;
        let t = self.animation(ctx, moved, self.shown_step);
        self.shown_step = if has_steps { self.step } else { usize::MAX };
        let trace = self.run.as_ref().map(|r| &r.trace);
        let active = trace.and_then(|t| t.steps.get(self.step)).map(|s| s.line).filter(|l| *l > 0);
        let failed = trace
            .filter(|t| self.step + 1 >= t.steps.len())
            .and_then(|t| t.error.as_ref())
            .map(|e| e.line);
        let look = Look { active, failed, moved, t };

        let back = Frame::new().fill(self.theme.fondo.into()).inner_margin(Margin { left: GAP, right: GAP, top: 6, bottom: GAP });
        CentralPanel::default().frame(back).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            self.window(ui, look);
        });
        self.files(ctx);
        self.confirm(ctx);

        let title = format!("{} — {NAME}", self.file_name());
        if title != self.shown_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.shown_title = title;
        }
    }
}

impl App {
    fn window(&mut self, ui: &mut Ui, look: Look) {
        let wide = ui.available_width() >= NARROW;
        TopBottomPanel::top("barra").frame(Frame::new().inner_margin(Margin { left: 6, right: 2, top: 0, bottom: 6 })).show_separator_line(false).show_inside(ui, |ui| {
            self.top_bar(ui, wide);
        });
        self.strips(ui);
        let tile = kit::tile(&self.theme);
        if self.library {
            CentralPanel::default().frame(tile).show_inside(ui, |ui| self.library_view(ui));
            return;
        }
        let gap = |m: Margin| tile.outer_margin(m);
        let width = ui.available_width();
        let mode = self.s.mode;
        if mode == Mode::Compare {
            CentralPanel::default().frame(tile).show_inside(ui, |ui| self.compare_view(ui));
            return;
        }
        let code = |frame: Frame| {
            SidePanel::left("codigo_al_lado")
                .default_width(width * 0.31)
                .width_range(180.0..=width * 0.6)
                .frame(frame)
                .show_separator_line(false)
        };
        if mode == Mode::Measure {
            let look = Look { active: None, failed: None, ..look };
            code(gap(Margin { right: GAP, ..Margin::ZERO })).show_inside(ui, |ui| self.code_panel(ui, look));
            CentralPanel::default().frame(tile).show_inside(ui, |ui| self.measure_view(ui));
            return;
        }
        let f = gap(Margin { top: GAP, ..Margin::ZERO });
        let slim = f.inner_margin(Margin { left: 10, right: 12, top: 5, bottom: 5 });
        let asks = self.run.as_ref().is_some_and(|r| r.status == Status::WaitingInput);
        let console = |id: &'static str, height: f32| TopBottomPanel::bottom(id).resizable(true).default_height(height).height_range(76.0..=420.0).frame(f).show_separator_line(false);
        let show_console = (self.s.console && self.run.is_some()) || asks;
        if mode == Mode::Watch {
            TopBottomPanel::bottom("reproductor").frame(slim).show_separator_line(false).show_inside(ui, |ui| self.player(ui, wide));
            // La salida va bajo el código: el dibujo se queda con todo el alto.
            code(Frame::new().outer_margin(Margin { right: GAP, ..Margin::ZERO })).show_inside(ui, |ui| {
                if show_console {
                    console("salida_ver", 120.0).show_inside(ui, |ui| self.console(ui));
                }
                CentralPanel::default().frame(tile).show_inside(ui, |ui| self.code_panel(ui, look));
            });
            CentralPanel::default().frame(tile).show_inside(ui, |ui| self.data_panel(ui, look));
            return;
        }
        if show_console {
            console("salida", 104.0).show_inside(ui, |ui| self.console(ui));
        }
        TopBottomPanel::bottom("reproductor").frame(slim).show_separator_line(false).show_inside(ui, |ui| self.player(ui, wide));
        if wide && self.s.blocks {
            SidePanel::left("bloques")
                .default_width(width * 0.32)
                .width_range(200.0..=width * 0.5)
                .frame(gap(Margin { right: GAP, ..Margin::ZERO }))
                .show_separator_line(false)
                .show_inside(ui, |ui| self.blocks_panel(ui, look));
        }
        SidePanel::right("datos")
            .default_width(width * if wide { 0.36 } else { 0.5 })
            .width_range(200.0..=width * 0.62)
            .frame(gap(Margin { left: GAP, ..Margin::ZERO }))
            .show_separator_line(false)
            .show_inside(ui, |ui| self.data_panel(ui, look));
        CentralPanel::default().frame(tile).show_inside(ui, |ui| self.code_panel(ui, look));
    }

    pub(super) fn file_name(&self) -> String {
        if let Some(f) = self.s.file.as_ref().and_then(|f| f.file_name()) {
            return f.to_string_lossy().into();
        }
        self.example().map_or("Sin título".into(), |e| e.name.into())
    }

    // ---- Barra superior ----

    fn top_bar(&mut self, ui: &mut Ui, wide: bool) {
        ui.horizontal(|ui| {
            ui.set_height(34.0);
            if kit::mark(ui, &self.theme, 24.0).on_hover_text(format!("{NAME} {}", update::VERSION)).clicked() {
                self.library = true;
            }
            if wide {
                ui.label(RichText::new(NAME).family(strong()).size(15.5));
                ui.add_space(8.0);
            }
            ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            let mut b = egui::Button::new(RichText::new(format!("{}  Algoritmos", i::BOOKS)).color(self.theme.texto));
            if self.library {
                b = b.fill(self.theme.elevado);
            }
            if ui.add(b).on_hover_text("Algoritmos listos para explorar (Ctrl+L)").clicked() {
                self.library = !self.library;
            }
            let dirty = if self.s.dirty { "  •" } else { "" };
            let mut name = self.file_name();
            if name.chars().count() > 28 {
                name = name.chars().take(27).collect::<String>() + "…";
            }
            let label = RichText::new(format!("{}  {name}{dirty}", i::FILE_CODE)).color(self.theme.texto);
            ui.menu_button(label, |ui| self.file_menu(ui)).response.on_hover_text(if self.s.dirty { "Hay cambios sin guardar" } else { "Archivo" });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = RichText::new(i::GEAR_SIX).size(18.0).color(self.theme.texto_suave);
                ui.menu_button(label, |ui| self.settings(ui)).response.on_hover_text("Ajustes");
                let dark = self.theme.oscuro;
                if kit::icon(ui, &self.theme, if dark { i::SUN } else { i::MOON }, if dark { "Tema claro" } else { "Tema oscuro" }, false).clicked() {
                    self.s.theme = if dark { "Día" } else { "Noche" }.into();
                    self.choose_theme(ui.ctx());
                }
                ui.add_space(4.0);
                if wide {
                    let at = self.s.lang as usize;
                    if let Some(n) = kit::segmented(ui, &self.theme, "lenguaje", at, &Lang::ALL.map(Lang::name)) {
                        self.switch_lang(Lang::ALL[n]);
                    }
                    ui.add_space(4.0);
                }
                let at = if self.library { usize::MAX } else { self.s.mode as usize };
                if let Some(n) = kit::segmented(ui, &self.theme, "vista", at, &Mode::ALL.map(Mode::name)) {
                    self.go_mode(Mode::ALL[n]);
                }
            });
        });
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(210.0);
        for (icon, label, key, action) in [
            (i::FILE_PLUS, "Nuevo en Python", "", 0),
            (i::FILE_PLUS, "Nuevo en C", "", 1),
            (i::FOLDER_OPEN, "Abrir…", "Ctrl+O", 2),
            (i::FLOPPY_DISK, "Guardar", "Ctrl+S", 3),
            (i::COPY, "Guardar como…", "", 4),
        ] {
            if ui.add(egui::Button::new(format!("{icon}  {label}")).shortcut_text(key)).clicked() {
                ui.close_menu();
                match action {
                    0 => self.request(Replace::New(Lang::Python)),
                    1 => self.request(Replace::New(Lang::C)),
                    2 => self.request(Replace::OpenDialog),
                    3 => self.save(),
                    _ => self.save_as(),
                }
            }
        }
    }

    fn settings(&mut self, ui: &mut Ui) {
        ui.set_min_width(250.0);
        ui.visuals_mut().widgets.inactive.weak_bg_fill = self.theme.elevado.into();
        ui.label(RichText::new("Apariencia").family(strong()));
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for t in &self.themes {
                if ui.selectable_label(t.nombre == self.theme.nombre, &t.nombre).clicked() {
                    pick = Some(t.nombre.clone());
                }
            }
        });
        if let Some(n) = pick {
            self.s.theme = n;
            self.choose_theme(ui.ctx());
        }
        ui.horizontal(|ui| {
            ui.label("Tamaño");
            ui.add(egui::Slider::new(&mut self.s.scale, 0.7..=1.8).step_by(0.1).show_value(false));
            ui.label(soft(&self.theme, format!("{:.0} %", self.s.scale * 100.0)));
        });
        egui::CollapsingHeader::new("Colores propios").show(ui, |ui| {
            if ui.button("Crear mi tema").on_hover_text("Crea un archivo con todos los colores para que los cambies").clicked() {
                ui.close_menu();
                self.notice = Some(match theme::create_user_theme(&self.theme) {
                    Ok(p) => format!("Creé {}. Cambia sus colores y luego usa «Releer temas».", p.display()),
                    Err(e) => format!("No se pudo crear el tema: {e}"),
                });
                self.themes = theme::load_all().0;
            }
            if ui.button("Releer temas").clicked() {
                ui.close_menu();
                let (themes, problems) = theme::load_all();
                self.themes = themes;
                self.notice = (!problems.is_empty()).then(|| format!("Tema con errores. {}", problems.join("; ")));
                self.choose_theme(ui.ctx());
            }
        });
        ui.separator();
        ui.label(RichText::new(format!("Versión {}", update::VERSION)).family(strong()));
        let busy = matches!(self.updater.state(), Update::Checking | Update::Downloading(_));
        if ui.add_enabled(!busy, egui::Button::new("Buscar actualizaciones")).clicked() {
            ui.close_menu();
            self.check_updates(ui.ctx(), false);
        }
        ui.checkbox(&mut self.s.auto_check, "Buscarlas al abrir");
        ui.hyperlink_to("Ver todas las versiones", update::RELEASES);
        ui.separator();
        egui::CollapsingHeader::new("Atajos de teclado").show(ui, |ui| egui::Grid::new("teclas").spacing([18.0, 4.0]).show(ui, |ui| {
            for (k, d) in [
                ("F5", "Ejecutar"),
                ("F6", "Cambiar entre Construir y Ver"),
                ("F9 / F10", "Paso anterior / siguiente"),
                ("F11", "Siguiente sin entrar en funciones"),
                ("Ctrl+L", "Algoritmos"),
                ("Ctrl+Z / Ctrl+Y", "Deshacer / rehacer"),
            ] {
                ui.label(RichText::new(k).monospace().size(12.5));
                ui.label(soft(&self.theme, d));
                ui.end_row();
            }
        }));
    }

    /// Avisos: versión nueva y mensajes de la app. No ocupan espacio si no hay nada.
    fn strips(&mut self, ui: &mut Ui) {
        let strip = Frame::new()
            .fill(self.theme.elevado.into())
            .corner_radius(10.0)
            .inner_margin(Margin::symmetric(12, 7))
            .outer_margin(Margin { bottom: GAP, ..Margin::ZERO });
        let state = self.updater.state();
        if state != Update::Idle {
            TopBottomPanel::top("actualizar").frame(strip).show_separator_line(false).show_inside(ui, |ui| {
                ui.horizontal_wrapped(|ui| self.update_strip(ui, &state));
            });
        }
        if let Some(n) = self.notice.clone() {
            TopBottomPanel::top("aviso").frame(strip).show_separator_line(false).show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(i::INFO).size(18.0).color(self.theme.acento));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if kit::icon(ui, &self.theme, i::X, "Cerrar aviso", false).clicked() {
                            self.notice = None;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(n).wrap()));
                    });
                });
            });
        }
    }

    fn update_strip(&mut self, ui: &mut Ui, state: &Update) {
        let hide = |ui: &mut Ui| {
            if kit::icon(ui, &self.theme, i::X, "Cerrar", false).clicked() {
                self.updater.dismiss();
            }
        };
        match state {
            Update::Idle => {}
            Update::Checking => {
                ui.spinner();
                ui.label("Buscando actualizaciones…");
            }
            Update::UpToDate => {
                ui.label(format!("Ya tienes la versión más reciente ({}).", update::VERSION));
                hide(ui);
            }
            Update::Unpublished => {
                ui.label(format!("Tienes la versión {}. En GitHub todavía no hay ninguna publicada para descargar.", update::VERSION));
                hide(ui);
            }
            Update::Available(r) => {
                ui.label(RichText::new(format!("Hay una versión nueva: {}", r.version)).family(strong()).color(self.theme.acento));
                let b = ui.button("Actualizar");
                let b = if r.notes.is_empty() { b } else { b.on_hover_text(&r.notes) };
                if b.clicked() {
                    let ctx = ui.ctx().clone();
                    self.updater.install(move || ctx.request_repaint());
                }
                hide(ui);
            }
            Update::Downloading(p) => {
                ui.add(egui::ProgressBar::new(*p as f32 / 100.0).desired_width(260.0).text(format!("Descargando {p}%")));
            }
            Update::Ready(v) => {
                ui.label(format!("La versión {v} ya está instalada. Tu código se conserva al reiniciar."));
                if ui.button("Reiniciar ahora").clicked() {
                    crate::RESTART.store(true, std::sync::atomic::Ordering::Relaxed);
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Update::Failed(e) => {
                ui.label(RichText::new(e).color(self.theme.error));
                hide(ui);
            }
        }
    }

    fn library_view(&mut self, ui: &mut Ui) {
        let mut lang = self.s.lang;
        if let Some(l) = self.library_lang {
            lang = l;
        }
        let pick = library::show(ui, &self.theme, &mut lang, &mut self.search, &self.s.recent);
        self.library_lang = Some(lang);
        match pick {
            Some(library::Pick::Example(e)) => {
                self.request(Replace::Load { lang: e.lang, text: e.source.into(), file: None })
            }
            Some(library::Pick::New(l)) => self.request(Replace::New(l)),
            Some(library::Pick::Open) => self.request(Replace::OpenDialog),
            Some(library::Pick::Recent(p)) => self.open(p, true),
            None => {}
        }
    }

    // ---- Reproductor ----

    fn player(&mut self, ui: &mut Ui, wide: bool) {
        let total = self.steps();
        let running = self.run.as_ref().is_some_and(Run::active);
        ui.horizontal(|ui| {
            ui.set_height(52.0);
            ui.spacing_mut().item_spacing.x = 3.0;
            let t = self.theme.clone();
            // Antes de ejecutar solo hay una cosa que hacer.
            if total == 0 && !running {
                if kit::main_button(ui, &t, fill::PLAY, "Ejecutar", "Ejecutar y ver cada paso (F5)").clicked() {
                    self.start(ui.ctx());
                }
                ui.add_space(8.0);
                ui.label(soft(&t, "Verás cada paso de tu algoritmo dibujado."));
                return;
            }
            ui.add_enabled_ui(total > 0 && !running, |ui| {
                if wide && kit::icon(ui, &t, i::SKIP_BACK, "Ir al inicio", false).clicked() {
                    self.go(0);
                }
                if kit::icon(ui, &t, i::CARET_LEFT, "Paso anterior (F9)", false).clicked() {
                    self.go(self.step.saturating_sub(1));
                }
            });
            let (glyph, tip) = match (running, self.playing) {
                (true, _) => (fill::STOP, "Detener"),
                (_, true) => (fill::PAUSE, "Pausa"),
                _ => (fill::PLAY, "Animar"),
            };
            if kit::round_button(ui, &t, glyph, tip).clicked() {
                if running {
                    self.stop();
                } else {
                    if self.step + 1 >= total {
                        self.step = 0;
                    }
                    self.playing = !self.playing;
                }
            }
            ui.add_enabled_ui(total > 0 && !running, |ui| {
                if kit::icon(ui, &t, i::CARET_RIGHT, "Paso siguiente (F10)", false).clicked() {
                    self.go(self.step + 1);
                }
                let calls = self.profile.has_calls();
                if calls && kit::icon(ui, &t, i::ARROW_BEND_DOUBLE_UP_RIGHT, "Siguiente sin entrar en las funciones (F11)", false).clicked() {
                    self.go(self.run.as_ref().unwrap().trace.step_over(self.step));
                }
                if wide && kit::icon(ui, &t, i::SKIP_FORWARD, "Ir al final", false).clicked() {
                    self.go(total);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if kit::icon(ui, &t, i::TERMINAL_WINDOW, "Mostrar u ocultar la salida", self.s.console).clicked() {
                    self.s.console = !self.s.console;
                }
                ui.add_enabled_ui(total > 0 && !running, |ui| {
                    if kit::icon(ui, &t, i::ARROW_CLOCKWISE, "Ejecutar otra vez (F5)", false).clicked() {
                        self.start(ui.ctx());
                    }
                });
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                let speed = RichText::new(format!("{}  {:.0}/s", i::GAUGE, self.s.speed.max(1.0))).size(13.5);
                ui.menu_button(speed, |ui| {
                    ui.label("Pasos por segundo");
                    ui.add(egui::Slider::new(&mut self.s.speed, 0.5..=200.0).logarithmic(true).max_decimals(1));
                })
                .response
                .on_hover_text("Velocidad de la animación");
                if running {
                    ui.spinner();
                } else if total > 0 {
                    let n = RichText::new(format!("{} / {total}", self.step + 1)).monospace().size(13.0);
                    ui.label(n);
                }
                ui.add_space(6.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(8.0);
                    let (program, run, step) = (&self.program, &self.run, self.step);
                    let tip = |s: usize| run.as_ref().map_or(String::new(), |r| narrate(program, &r.trace, s));
                    if let Some(s) = player::show(ui, &t, &self.profile, step, tip) {
                        self.go(s);
                    }
                });
            });
        });
    }

    // ---- Salida ----

    fn console(&mut self, ui: &mut Ui) {
        let mono = 13.0 * self.s.scale;
        let t = self.theme.clone();
        kit::header(ui, "Salida", |ui| {
            if kit::icon(ui, &t, i::X, "Ocultar", false).clicked() {
                self.s.console = false;
            }
        });
        egui::ScrollArea::both().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            let Some(r) = &mut self.run else {
                let text = match (self.s.lang, &self.python) {
                    (Lang::C, _) => "Aquí verás lo que imprima tu programa.".to_string(),
                    (_, Some(p)) => format!("Aquí verás lo que imprima tu programa. Usaré Python {}.", p.version),
                    _ => "No encontré Python en este computador. Instálalo desde python.org, o escribe en C.".into(),
                };
                ui.label(soft(&t, text));
                return;
            };
            let last = self.step + 1 >= r.trace.steps.len();
            let text = if r.active() { &r.trace.output } else { r.trace.output_at(self.step) };
            let text = text.trim_end_matches('\n');
            if text.is_empty() && !last && !r.active() {
                ui.label(soft(&t, "Todavía no ha impreso nada."));
            }
            if !text.is_empty() {
                ui.add(Label::new(RichText::new(text).monospace().size(mono)).selectable(true).extend());
            }
            if r.status == Status::WaitingInput {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Tu programa pide un dato").color(t.acento));
                    let e = ui.add(egui::TextEdit::singleline(&mut self.input).desired_width(260.0).font(egui::TextStyle::Monospace));
                    let enter = e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if ui.button("Enviar").clicked() || enter {
                        r.answer(&std::mem::take(&mut self.input));
                    } else if !e.has_focus() {
                        e.request_focus();
                    }
                });
            }
            if last && !r.active() {
                if let Some(e) = &r.trace.error {
                    ui.label(RichText::new(errors::explain(e)).color(t.error).size(mono));
                }
                if let Some(n) = &r.trace.notice {
                    ui.label(RichText::new(n).color(t.acento).size(mono));
                }
                if r.status == Status::LimitReached {
                    let m = format!(
                        "Me detuve tras {} pasos. Puede ser un ciclo infinito o un caso muy grande: prueba con menos datos.",
                        r.trace.steps.len()
                    );
                    ui.label(RichText::new(m).color(t.acento));
                }
            }
        });
    }

    // ---- Mosaicos de trabajo ----

    fn blocks_panel(&mut self, ui: &mut Ui, look: Look) {
        let t = self.theme.clone();
        kit::header(ui, "Bloques", |ui| {
            if kit::icon(ui, &t, i::SIDEBAR_SIMPLE, "Ocultar los bloques", false).clicked() {
                self.s.blocks = false;
            }
            let label = RichText::new(format!("{}  Agregar", if self.s.palette { i::CARET_UP } else { i::PLUS })).size(13.0);
            if !self.s.palette {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            }
            if ui.button(label).on_hover_text("Bloques que puedes arrastrar a tu programa").clicked() {
                self.s.palette = !self.s.palette;
            }
        });
        if let Some(l) = self.broken_at {
            let m = format!("El código de la línea {l} está incompleto. Complétalo para editar los bloques.");
            ui.label(RichText::new(m).small().color(t.acento));
        }
        let view = BlocksView {
            src: &self.s.text,
            editable: self.broken_at.is_none(),
            theme: &self.theme,
            scale: self.s.scale,
            active: look.active,
            error: look.failed,
            cursor_line: self.cursor_line,
            counts: if self.steps() > 0 { &self.counts.1 } else { &[] },
            scroll_to_active: look.moved,
        };
        let mut action = None;
        // Al arrastrar, la paleta aparece aunque esté cerrada: ahí se borra.
        if self.s.palette || self.interaction.carrying() {
            action = view.palette(ui, &self.program, &mut self.interaction);
            ui.add_space(8.0);
        }
        egui::ScrollArea::both().auto_shrink(false).drag_to_scroll(false).show(ui, |ui| {
            if let Some(a) = view.show(ui, &self.program, &mut self.interaction) {
                action = Some(a);
            }
        });
        if let Some(a) = action {
            self.apply(a);
        }
    }

    fn code_panel(&mut self, ui: &mut Ui, look: Look) {
        let t = self.theme.clone();
        kit::header(ui, "Código", |ui| {
            let (undo, redo) = (self.history.can_undo(), self.history.can_redo());
            ui.add_enabled_ui(redo, |ui| {
                if kit::icon(ui, &t, i::ARROW_U_UP_RIGHT, "Rehacer (Ctrl+Y)", false).clicked() {
                    self.undo(true);
                }
            });
            ui.add_enabled_ui(undo, |ui| {
                if kit::icon(ui, &t, i::ARROW_U_UP_LEFT, "Deshacer (Ctrl+Z)", false).clicked() {
                    self.undo(false);
                }
            });
            if !self.s.blocks && self.s.mode == Mode::Build && kit::icon(ui, &t, i::PUZZLE_PIECE, "Mostrar los bloques", false).clicked() {
                self.s.blocks = true;
            }
        });
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            let view = EditorView {
                lang: self.s.lang,
                theme: &self.theme,
                scale: self.s.scale,
                active: look.active,
                error: look.failed.or(self.broken_at.filter(|l| *l != self.cursor_line)),
                go_to: self.go_to.take(),
                scroll_to_active: look.moved,
            };
            let out = view.show(ui, &mut self.s.text);
            self.cursor_line = out.cursor_line.unwrap_or(self.cursor_line);
            if out.changed {
                self.text_changed(true);
            }
        });
    }

    fn data_panel(&mut self, ui: &mut Ui, look: Look) {
        let t = self.theme.clone();
        let stage = self.s.mode == Mode::Watch;
        let Some(r) = self.run.as_ref().filter(|r| !r.trace.steps.is_empty() || r.trace.error.is_some()) else {
            self.empty(ui);
            return;
        };
        if stage {
            dots(ui, &t);
        }
        // La explicación tiene alto fijo: el dibujo no debe saltar cuando cambia de largo.
        let size = if stage { 21.0 } else { 15.0 } * self.s.scale;
        let failed = r.trace.error.as_ref().filter(|_| self.step + 1 >= r.trace.steps.len());
        let (text, color) = match failed {
            Some(e) => (errors::explain(e), t.error),
            None => (narrate(&self.program, &r.trace, self.step), t.texto),
        };
        let area = vec2(ui.available_width(), size * 2.75);
        let is_c = self.s.lang == Lang::C;
        let mut memory = self.s.memory && is_c;
        ui.allocate_ui_with_layout(area, Layout::right_to_left(Align::Min), |ui| {
            ui.set_min_size(area);
            if is_c {
                if let Some(n) = kit::segmented(ui, &t, "memoria", memory as usize, &["Datos", "Memoria"]) {
                    memory = n == 1;
                }
                ui.add_space(8.0);
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.add_space(2.0);
                ui.add(Label::new(RichText::new(text).family(strong()).size(size).color(color)).wrap());
            });
        });
        self.s.memory = memory || (self.s.memory && !is_c);
        if r.trace.steps.is_empty() {
            return;
        }
        let view = DataView {
            trace: &r.trace,
            step: self.step,
            program: &self.program,
            theme: &self.theme,
            scale: self.s.scale * if stage { 1.22 } else { 1.0 },
            visualizers: &self.visualizers,
            calls: &self.calls,
            t: look.t,
            stage,
            moved: look.moved,
        };
        if memory {
            let view = MemoryView { trace: &r.trace, step: self.step, theme: &self.theme, scale: view.scale, t: look.t };
            egui::ScrollArea::vertical().id_salt("mapa").auto_shrink(false).show(ui, |ui| view.show(ui));
            return;
        }
        let choices = &mut self.choices;
        let go = egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_space(2.0);
                let go = view.show(ui, choices);
                ui.add_space(12.0);
                go
            })
            .inner;
        if let Some(step) = go {
            self.go(step);
        }
    }

    /// Antes de ejecutar: qué se verá aquí y cómo empezar.
    fn empty(&self, ui: &mut Ui) {
        let t = self.theme.clone();
        let size = ui.available_size();
        let ridge = vec2(size.x, (size.y * 0.34).min(190.0));
        ui.allocate_ui_with_layout(vec2(size.x, size.y - ridge.y - 8.0), Layout::top_down(Align::Min), |ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("Aquí verás tu algoritmo por dentro").family(strong()).size(18.0));
            ui.add(Label::new(soft(&t, "Al ejecutarlo aparecen sus variables, listas, matrices, árboles y grafos mientras cambian, con la explicación de cada paso.")).wrap());
        });
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| player::ghost(ui, &t, ridge));
    }

    fn confirm(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending.clone() else { return };
        egui::Modal::new("confirmar".into()).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.heading("Hay cambios sin guardar");
            ui.label("Si continúas, se pierde el código que tienes en el editor.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Volver").clicked() {
                    self.pending = None;
                }
                if ui.button("Guardar").clicked() {
                    self.pending = None;
                    self.save();
                }
                if ui.button(RichText::new("Descartar cambios").color(self.theme.error)).clicked() {
                    self.pending = None;
                    self.replace(action);
                }
            });
        });
    }
}

/// Cuadrícula de puntos: la mesa donde se arma la escena.
fn dots(ui: &Ui, t: &crate::theme::Theme) {
    let r = ui.max_rect();
    let step = 26.0;
    let c = Color32::from(t.borde).gamma_multiply(0.7);
    let mut y = r.min.y + step;
    while y < r.max.y {
        let mut x = r.min.x + step / 2.0;
        while x < r.max.x {
            ui.painter().circle_filled(egui::pos2(x, y), 1.0, c);
            x += step;
        }
        y += step;
    }
}
