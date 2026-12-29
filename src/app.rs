//! Ventana principal: une documento, ejecución y paneles.

use crate::doc::{Category, Program};
use crate::runner::trace::Event;
use crate::runner::{self, errors, Python, Run, Status};
use crate::theme::{self, Theme};
use crate::views::{blocks::BlocksView, data::{Choices, DataView}, editor::EditorView};
use crate::viz::{self, Visualizer};
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, RichText, Ui};
use egui_file_dialog::{FileDialog, FileDialogLabels};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const NAME: &str = "Trazo";

const WELCOME: &str = "# Escribe tu algoritmo aquí o abre uno en «Ejemplos».\n\n";

/// Lo que se recuerda al cerrar.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Session {
    text: String,
    file: Option<PathBuf>,
    dirty: bool,
    theme: String,
    scale: f32,
    speed: f32,
}

impl Default for Session {
    fn default() -> Self {
        Session {
            text: WELCOME.into(),
            file: None,
            dirty: false,
            theme: "Noche".into(),
            scale: 1.0,
            speed: 3.0,
        }
    }
}

/// Acción que reemplaza el texto y puede necesitar confirmación.
#[derive(Clone)]
enum Replace {
    New,
    OpenDialog,
    Load { text: String, file: Option<PathBuf> },
}

pub struct App {
    s: Session,
    theme: Theme,
    themes: Vec<Theme>,
    program: Program,
    /// Línea con código incompleto; mientras tanto se ven los últimos bloques válidos.
    broken_at: Option<usize>,
    python: Option<Python>,
    run: Option<Run>,
    step: usize,
    shown_step: usize,
    playing: bool,
    play_debt: f32,
    counts: (usize, Vec<u32>),
    cursor_line: usize,
    go_to: Option<usize>,
    input: String,
    notice: Option<String>,
    pending: Option<Replace>,
    dialog: FileDialog,
    choices: Choices,
    visualizers: Vec<Box<dyn Visualizer>>,
    /// Con `--paso N`: abre en ese paso, en pausa.
    start_step: Option<usize>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, args: crate::Args) -> Self {
        let mut s: Session =
            cc.storage.and_then(|st| eframe::get_value(st, "sesion")).unwrap_or_default();
        let (themes, problems) = theme::load_all();
        let mut notice = (!problems.is_empty()).then(|| format!("Tema con errores. {}", problems.join("; ")));
        if let Some(f) = args.file {
            match std::fs::read_to_string(&f) {
                Ok(text) => {
                    s.text = clean(text);
                    s.file = Some(std::path::absolute(&f).unwrap_or(f));
                    s.dirty = false;
                }
                Err(e) => notice = Some(format!("No se pudo abrir {}: {e}", f.display())),
            }
        }
        if let Some(t) = args.theme {
            s.theme = t;
        }
        let mut app = App {
            theme: Theme::default(),
            themes,
            program: Program::default(),
            broken_at: None,
            python: runner::find_python(),
            run: None,
            step: 0,
            shown_step: usize::MAX,
            playing: false,
            play_debt: 0.0,
            counts: (usize::MAX, vec![]),
            cursor_line: 1,
            go_to: None,
            input: String::new(),
            notice,
            pending: None,
            dialog: dialog(),
            choices: Choices::default(),
            visualizers: viz::registry(),
            start_step: args.step,
            s,
        };
        app.choose_theme(&cc.egui_ctx);
        app.reparse();
        if args.run {
            app.start(&cc.egui_ctx);
        }
        app
    }

    fn choose_theme(&mut self, ctx: &egui::Context) {
        let t = self.themes.iter().find(|t| t.nombre == self.s.theme).unwrap_or(&self.themes[0]);
        self.theme = t.clone();
        self.theme.apply(ctx);
    }

    fn reparse(&mut self) {
        match Program::parse(&self.s.text) {
            Ok(p) => {
                self.program = p;
                self.broken_at = None;
            }
            Err(line) => self.broken_at = Some(line),
        }
    }

    fn text_changed(&mut self) {
        self.s.dirty = true;
        self.stop();
        self.reparse();
    }

    fn stop(&mut self) {
        self.run = None;
        self.playing = false;
        self.step = 0;
        self.counts = (usize::MAX, vec![]);
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.stop();
        self.notice = None;
        if self.python.is_none() {
            self.python = runner::find_python(); // quizá lo acaban de instalar
        }
        let Some(py) = &self.python else {
            self.notice = Some(
                "No encontré Python 3.8 o superior. En Windows descárgalo de python.org y marca «Add Python to PATH». \
                 En Linux instala el paquete python3. Luego pulsa Ejecutar otra vez."
                    .into(),
            );
            return;
        };
        let wake = ctx.clone();
        match Run::start(py, &self.s.text, self.s.file.as_deref(), move || wake.request_repaint()) {
            Ok(r) => self.run = Some(r),
            Err(e) => self.notice = Some(format!("No se pudo iniciar Python: {e}")),
        }
    }

    fn request(&mut self, r: Replace) {
        if self.s.dirty {
            self.pending = Some(r);
        } else {
            self.replace(r);
        }
    }

    fn replace(&mut self, r: Replace) {
        let (text, file) = match r {
            Replace::OpenDialog => return self.dialog.pick_file(),
            Replace::New => (WELCOME.into(), None),
            Replace::Load { text, file } => (clean(text), file),
        };
        self.stop();
        self.s.text = text;
        self.s.file = file;
        self.s.dirty = false;
        self.notice = None;
        self.choices.clear();
        self.program = Program::default();
        self.reparse();
        self.go_to = Some(1);
    }

    fn save(&mut self) {
        match self.s.file.clone() {
            Some(f) => self.write(&f),
            None => self.dialog.save_file(),
        }
    }

    fn write(&mut self, f: &Path) {
        match std::fs::write(f, &self.s.text) {
            Ok(()) => {
                self.s.file = Some(f.into());
                self.s.dirty = false;
                self.notice = None;
            }
            Err(e) => self.notice = Some(format!("No se pudo guardar {}: {e}", f.display())),
        }
    }

    fn files(&mut self, ctx: &egui::Context) {
        self.dialog.update(ctx);
        let saving = matches!(self.dialog.mode(), egui_file_dialog::DialogMode::SaveFile);
        let Some(mut path) = self.dialog.take_picked() else { return };
        if saving {
            if path.extension().is_none() {
                path.set_extension("py");
            }
            self.write(&path);
        } else {
            match std::fs::read_to_string(&path) {
                Ok(text) => self.replace(Replace::Load { text, file: Some(path) }),
                Err(e) => self.notice = Some(format!("No se pudo abrir {}: {e}", path.display())),
            }
        }
    }

    fn steps(&self) -> usize {
        self.run.as_ref().map_or(0, |r| r.trace.steps.len())
    }

    fn go(&mut self, step: usize) {
        self.step = step.min(self.steps().saturating_sub(1));
        self.playing = false;
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.dialog.state() == egui_file_dialog::DialogState::Open || self.pending.is_some() {
            return;
        }
        let hit = |m, k| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
        if hit(Modifiers::COMMAND, Key::S) {
            self.save();
        }
        if hit(Modifiers::COMMAND, Key::O) {
            self.request(Replace::OpenDialog);
        }
        if hit(Modifiers::COMMAND, Key::N) {
            self.request(Replace::New);
        }
        if hit(Modifiers::NONE, Key::F5) {
            self.start(ctx);
        }
        if self.steps() > 0 {
            if hit(Modifiers::NONE, Key::F9) {
                self.go(self.step.saturating_sub(1));
            }
            if hit(Modifiers::NONE, Key::F10) {
                self.go(self.step + 1);
            }
            if hit(Modifiers::NONE, Key::F11) {
                self.go(self.run.as_ref().unwrap().trace.step_over(self.step));
            }
        }
    }

    fn advance(&mut self, ctx: &egui::Context) {
        if let Some(r) = &mut self.run {
            if r.poll() {
                match self.start_step.take() {
                    Some(n) => self.go(n),
                    None => self.playing = self.steps() > 0,
                }
            }
        }
        if !self.playing {
            return;
        }
        if self.step + 1 >= self.steps() {
            self.playing = false;
            return;
        }
        self.play_debt += ctx.input(|i| i.stable_dt).min(0.2) * self.s.speed;
        let n = self.play_debt.floor();
        self.play_debt -= n;
        self.step = (self.step + n as usize).min(self.steps() - 1);
        ctx.request_repaint_after(std::time::Duration::from_secs_f32((1.0 / self.s.speed).min(1.0 / 30.0)));
    }

    // ---- Paneles ----

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(NAME).size(19.0).strong().color(self.theme.acento));
            ui.separator();
            ui.menu_button("Archivo", |ui| {
                for (label, key, action) in [("Nuevo", "Ctrl+N", 0), ("Abrir…", "Ctrl+O", 1), ("Guardar", "Ctrl+S", 2), ("Guardar como…", "", 3)] {
                    if ui.add(egui::Button::new(label).shortcut_text(key)).clicked() {
                        ui.close_menu();
                        match action {
                            0 => self.request(Replace::New),
                            1 => self.request(Replace::OpenDialog),
                            2 => self.save(),
                            _ => self.dialog.save_file(),
                        }
                    }
                }
            });
            ui.menu_button("Ejemplos", |ui| {
                let mut group = "";
                for e in crate::examples::ALL {
                    if e.group != group {
                        group = e.group;
                        ui.label(RichText::new(group).small().color(self.theme.texto_suave));
                    }
                    if ui.button(e.name).clicked() {
                        ui.close_menu();
                        self.request(Replace::Load { text: e.source.into(), file: None });
                    }
                }
            });
            ui.menu_button("Apariencia", |ui| self.appearance(ui));
            ui.separator();

            let running = self.run.as_ref().is_some_and(Run::active);
            if running {
                if ui.button(RichText::new("⏹ Detener").strong()).clicked() {
                    self.stop();
                }
                ui.spinner();
            } else {
                let b = egui::Button::new(RichText::new("▶ Ejecutar").strong().color(self.theme.texto_bloque)).fill(self.theme.ciclo);
                if ui.add(b).on_hover_text("F5").clicked() {
                    self.start(ui.ctx());
                }
            }
            let file = self.s.file.as_ref().and_then(|f| f.file_name()).map_or("sin título".into(), |f| f.to_string_lossy());
            let mark = if self.s.dirty { " •" } else { "" };
            ui.label(RichText::new(format!("{file}{mark}")).color(self.theme.texto_suave))
                .on_hover_text(if self.s.dirty { "Hay cambios sin guardar" } else { "Guardado" });
        });
    }

    fn appearance(&mut self, ui: &mut Ui) {
        let mut pick = None;
        for t in &self.themes {
            if ui.selectable_label(t.nombre == self.theme.nombre, &t.nombre).clicked() {
                pick = Some(t.nombre.clone());
            }
        }
        if let Some(n) = pick {
            self.s.theme = n;
            self.choose_theme(ui.ctx());
        }
        ui.separator();
        ui.add(egui::Slider::new(&mut self.s.scale, 0.7..=1.8).step_by(0.1).text("tamaño"));
        ui.separator();
        if ui.button("Crear mi propio tema").clicked() {
            ui.close_menu();
            self.notice = Some(match theme::create_user_theme(&self.theme) {
                Ok(p) => format!("Creé {}. Cambia sus colores y usa «Volver a leer temas».", p.display()),
                Err(e) => format!("No se pudo crear el tema: {e}"),
            });
            self.themes = theme::load_all().0;
        }
        if ui.button("Volver a leer temas").clicked() {
            ui.close_menu();
            let (themes, problems) = theme::load_all();
            self.themes = themes;
            self.notice = (!problems.is_empty()).then(|| format!("Tema con errores. {}", problems.join("; ")));
            self.choose_theme(ui.ctx());
        }
    }

    /// Frase corta sobre el paso actual.
    fn describe(&self) -> String {
        let r = self.run.as_ref().unwrap();
        let s = &r.trace.steps[self.step];
        match s.event {
            Event::End => "El programa terminó".into(),
            Event::Call => {
                let f = r.trace.frame(self.step, s.frames.len() - 1).map_or("", |f| &f.name);
                format!("Línea {} · entra a {f}()", s.line)
            }
            Event::Return => {
                let f = r.trace.frame(self.step, s.frames.len() - 1).map_or("", |f| &f.name);
                let v = s.returned.map_or(String::new(), |i| r.trace.values[i].text_max(30));
                format!("Línea {} · {f}() devuelve {v}", s.line)
            }
            Event::Line => {
                let mut text = format!("Línea {}", s.line);
                if let Some((b, sec)) = self.program.section_at(s.line) {
                    let branch = matches!(b.category, Category::Decision | Category::Loop) && sec.header.len() > 1;
                    let body = sec.body.first().zip(sec.body.last()).map(|(a, z)| a.lines.start..z.lines.end);
                    if let (true, Some(body)) = (branch, body) {
                        let enters = r.trace.next_line_same_frame(self.step).is_some_and(|l| body.contains(&l));
                        text += match (b.category, enters) {
                            (Category::Loop, true) => " · da otra vuelta",
                            (Category::Loop, false) => " · el ciclo termina",
                            (_, true) => " · se cumple",
                            (_, false) => " · no se cumple",
                        };
                    }
                }
                text
            }
        }
    }

    fn timeline(&mut self, ui: &mut Ui) {
        let total = self.steps();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(total > 0, |ui| {
                if ui.button("⏮").on_hover_text("Ir al inicio").clicked() {
                    self.go(0);
                }
                if ui.button("⏴").on_hover_text("Paso anterior (F9)").clicked() {
                    self.go(self.step.saturating_sub(1));
                }
                let label = if self.playing { "⏸ Pausa" } else { "▶ Animar" };
                if ui.button(label).clicked() {
                    if self.step + 1 >= total {
                        self.step = 0;
                    }
                    self.playing = !self.playing;
                }
                if ui.button("⏵").on_hover_text("Paso siguiente (F10)").clicked() {
                    self.go(self.step + 1);
                }
                if ui.button("⤵").on_hover_text("Siguiente sin entrar en las funciones (F11)").clicked() {
                    self.go(self.run.as_ref().unwrap().trace.step_over(self.step));
                }
                if ui.button("⏭").on_hover_text("Ir al final").clicked() {
                    self.go(total);
                }
            });
            ui.add(egui::Slider::new(&mut self.s.speed, 0.5..=200.0).logarithmic(true).max_decimals(1).text("pasos/s"));
            if total > 0 {
                ui.separator();
                let mut n = self.step + 1;
                ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(80.0);
                if ui.add(egui::Slider::new(&mut n, 1..=total).show_value(false)).changed() {
                    self.go(n - 1);
                }
                ui.label(RichText::new(format!("{} / {total}", self.step + 1)).monospace());
            }
        });
    }

    fn console(&mut self, ui: &mut Ui) {
        let mono = 13.0 * self.s.scale;
        if let Some(n) = &self.notice {
            ui.label(RichText::new(n).color(self.theme.acento));
        }
        let Some(r) = &mut self.run else {
            if self.notice.is_none() {
                let text = match &self.python {
                    Some(p) => format!("Salida del programa. Listo con Python {}.", p.version),
                    None => "Salida del programa. No encontré Python en este computador.".into(),
                };
                ui.label(RichText::new(text).color(self.theme.texto_suave));
            }
            return;
        };
        let last = self.step + 1 >= r.trace.steps.len();
        let text = if r.active() { &r.trace.output } else { r.trace.output_at(self.step) };
        ui.label(RichText::new(text.trim_end_matches('\n')).monospace().size(mono));
        if r.status == Status::WaitingInput {
            ui.horizontal(|ui| {
                ui.label(RichText::new("El programa pide un dato:").color(self.theme.acento));
                let e = ui.add(egui::TextEdit::singleline(&mut self.input).desired_width(260.0).font(egui::TextStyle::Monospace));
                let enter = e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if ui.button("Enviar").clicked() || enter {
                    r.answer(&std::mem::take(&mut self.input));
                } else if !e.has_focus() {
                    e.request_focus();
                }
            });
        }
        if last {
            if let Some(e) = &r.trace.error {
                ui.label(RichText::new(errors::explain(e)).color(self.theme.error).size(mono));
            }
        }
        if r.status == Status::LimitReached {
            let m = format!(
                "Me detuve tras {} pasos. Puede ser un ciclo infinito o un caso muy grande: prueba con menos datos.",
                r.trace.steps.len()
            );
            ui.label(RichText::new(m).color(self.theme.acento));
        }
    }

    fn data(&mut self, ui: &mut Ui) {
        let Some(r) = self.run.as_ref().filter(|r| !r.trace.steps.is_empty()) else {
            ui.add_space(20.0);
            ui.label(
                RichText::new("Pulsa Ejecutar para ver aquí las variables, listas, matrices y grafos mientras cambian.")
                    .color(self.theme.texto_suave),
            );
            return;
        };
        let view = DataView {
            trace: &r.trace,
            step: self.step,
            program: &self.program,
            theme: &self.theme,
            scale: self.s.scale,
            visualizers: &self.visualizers,
        };
        view.show(ui, &mut self.choices);
    }

    fn confirm(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending.clone() else { return };
        egui::Modal::new("confirmar".into()).show(ctx, |ui| {
            ui.set_width(320.0);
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

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "sesion", &self.s);
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.shortcuts(ctx);
        self.advance(ctx);
        let has_steps = self.steps() > 0;
        if has_steps && self.counts.0 != self.step {
            let r = self.run.as_ref().unwrap();
            self.counts = (self.step, r.trace.line_counts(self.step));
        }
        let moved = has_steps && self.shown_step != self.step;
        self.shown_step = if has_steps { self.step } else { usize::MAX };
        let trace = self.run.as_ref().map(|r| &r.trace);
        let active = trace.and_then(|t| t.steps.get(self.step)).map(|s| s.line).filter(|l| *l > 0);
        let failed = trace
            .filter(|t| self.step + 1 >= t.steps.len())
            .and_then(|t| t.error.as_ref())
            .map(|e| e.line);

        egui::TopBottomPanel::top("barra").show(ctx, |ui| {
            ui.add_space(3.0);
            self.top_bar(ui);
            ui.add_space(3.0);
        });
        egui::TopBottomPanel::bottom("salida").resizable(true).default_height(128.0).min_height(74.0).show(ctx, |ui| {
            ui.add_space(4.0);
            self.timeline(ui);
            ui.separator();
            egui::ScrollArea::both().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| self.console(ui));
        });
        let width = ctx.screen_rect().width();
        egui::SidePanel::left("bloques").default_width(width * 0.33).min_width(180.0).show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.strong("Bloques");
                if let Some(l) = self.broken_at {
                    ui.label(RichText::new(format!("código incompleto en la línea {l}")).small().color(self.theme.acento));
                }
            });
            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                ui.add_space(6.0);
                let view = BlocksView {
                    theme: &self.theme,
                    scale: self.s.scale,
                    active,
                    error: failed,
                    cursor_line: self.cursor_line,
                    counts: if has_steps { &self.counts.1 } else { &[] },
                    scroll_to_active: moved,
                };
                if let Some(line) = view.show(ui, &self.program.blocks) {
                    self.go_to = Some(line);
                }
            });
        });
        egui::SidePanel::right("datos").default_width(width * 0.34).min_width(200.0).show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.strong("Datos");
                if has_steps {
                    ui.label(RichText::new(self.describe()).color(self.theme.acento));
                }
            });
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_space(6.0);
                self.data(ui);
                ui.add_space(12.0);
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(-2.0);
            ui.strong("Código");
            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                let view = EditorView {
                    theme: &self.theme,
                    scale: self.s.scale,
                    active,
                    error: failed.or(self.broken_at.filter(|l| *l != self.cursor_line)),
                    go_to: self.go_to.take(),
                    scroll_to_active: moved,
                };
                let out = view.show(ui, &mut self.s.text);
                self.cursor_line = out.cursor_line.unwrap_or(self.cursor_line);
                if out.changed {
                    self.text_changed();
                }
            });
        });
        self.files(ctx);
        self.confirm(ctx);
    }
}

/// Saltos de línea de Windows y tabuladores no deben confundir al editor.
fn clean(text: String) -> String {
    text.trim_start_matches('\u{feff}').replace("\r\n", "\n")
}

fn dialog() -> FileDialog {
    let labels = FileDialogLabels {
        title_select_file: "Abrir".into(),
        title_save_file: "Guardar como".into(),
        cancel: "Cancelar".into(),
        overwrite: "Reemplazar".into(),
        reload: "Actualizar".into(),
        show_hidden: "Mostrar ocultos".into(),
        heading_pinned: "Fijados".into(),
        heading_places: "Lugares".into(),
        heading_devices: "Discos".into(),
        heading_removable_devices: "Extraíbles".into(),
        home_dir: "Inicio".into(),
        desktop_dir: "Escritorio".into(),
        documents_dir: "Documentos".into(),
        downloads_dir: "Descargas".into(),
        audio_dir: "Música".into(),
        pictures_dir: "Imágenes".into(),
        videos_dir: "Videos".into(),
        selected_file: "Archivo:".into(),
        file_name: "Nombre:".into(),
        file_filter_all_files: "Todos los archivos".into(),
        open_button: "Abrir".into(),
        save_button: "Guardar".into(),
        cancel_button: "Cancelar".into(),
        overwrite_file_modal_text: "ya existe. ¿Quieres reemplazarlo?".into(),
        err_empty_file_name: "Escribe un nombre".into(),
        err_file_exists: "Ya existe un archivo con ese nombre".into(),
        ..Default::default()
    };
    FileDialog::new()
        .labels(labels)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_size([620.0, 380.0])
        .default_file_name("algoritmo.py")
        .add_file_filter("Python", Arc::new(|p: &Path| p.extension().is_some_and(|e| e == "py")))
        .default_file_filter("Python")
}
