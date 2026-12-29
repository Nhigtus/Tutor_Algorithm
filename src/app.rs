//! Ventana principal: une documento, ejecución y paneles.

use crate::doc::{edit, Program};
use crate::history::{first_change, History};
use crate::narrate::narrate;
use crate::runner::calls::CallTree;
use crate::runner::{self, errors, Python, Run, Status};
use crate::theme::{self, Theme};
use crate::update::{self, State as Update, Updater};
use crate::views::{blocks::{Action, BlocksView, Interaction}, data::{Choices, DataView}, editor::EditorView};
use crate::viz::{self, Visualizer};
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, RichText, Ui};
use egui_file_dialog::{FileDialog, FileDialogLabels};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const NAME: &str = "Tutor_Algorithm";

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
    palette: bool,
    auto_check: bool,
    /// Vista «Escena»: los dibujos ocupan casi toda la ventana.
    stage: bool,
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
            palette: true,
            auto_check: true,
            stage: false,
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
    history: History,
    interaction: Interaction,
    updater: Updater,
    calls: CallTree,
    /// Momento en que se llegó al paso actual, para animarlo.
    arrived: Option<f64>,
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
        s.stage |= args.stage;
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
            history: History::new(&s.text),
            interaction: Interaction::default(),
            updater: Updater::new(),
            calls: CallTree::default(),
            arrived: None,
            s,
        };
        // La letra de los textos no trae flechas ni ∅: se toman de la del código.
        let mut fonts = egui::FontDefinitions::default();
        fonts.families.entry(egui::FontFamily::Proportional).or_default().push("Hack".into());
        cc.egui_ctx.set_fonts(fonts);
        app.choose_theme(&cc.egui_ctx);
        app.reparse();
        if app.s.auto_check {
            app.check_updates(&cc.egui_ctx, true);
        }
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

    fn check_updates(&self, ctx: &egui::Context, quiet: bool) {
        let ctx = ctx.clone();
        self.updater.check(quiet, move || ctx.request_repaint());
    }

    fn apply(&mut self, action: Action) {
        let (src, p) = (&self.s.text, &self.program);
        let result = match action {
            Action::GoTo(line) => {
                self.go_to = Some(line);
                return;
            }
            Action::Replace(r, text) => edit::replace_expr(src, p, &r, &text),
            Action::Move(r, slot) => edit::move_block(src, p, &r, &slot),
            Action::Insert(t, slot) => edit::insert(src, t, &slot),
            Action::Delete(r) => edit::delete(src, p, &r),
            Action::Duplicate(r) => edit::duplicate(src, p, &r),
            Action::Branch(r, elif) => match p.block_at(&r) {
                Some(b) => edit::add_branch(src, b, elif),
                None => return,
            },
        };
        match result {
            Ok(new) if new == self.s.text => {}
            Ok(new) => {
                self.cursor_line = first_change(&self.s.text, &new);
                self.s.text = new;
                self.notice = None;
                self.text_changed(false);
            }
            Err(e) => self.notice = Some(e),
        }
    }

    fn undo(&mut self, redo: bool) {
        let step = if redo { self.history.redo() } else { self.history.undo() };
        if let Some((text, line)) = step {
            self.s.text = text;
            self.go_to = Some(line);
            self.text_changed(false);
        }
    }

    fn text_changed(&mut self, typing: bool) {
        self.history.record(&self.s.text, typing);
        self.interaction.cancel();
        self.s.dirty = true;
        self.stop();
        self.reparse();
    }

    fn stop(&mut self) {
        self.run = None;
        self.calls = CallTree::default();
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
        self.history = History::new(&self.s.text);
        self.interaction.cancel();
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
        // Mientras se escribe en un bloque, Ctrl+Z es de esa casilla.
        if !self.interaction.typing() {
            if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
                self.undo(true);
            }
            if hit(Modifiers::COMMAND, Key::Z) {
                self.undo(false);
            }
        }
        if hit(Modifiers::COMMAND, Key::S) {
            self.save();
        }
        if hit(Modifiers::COMMAND, Key::O) {
            self.request(Replace::OpenDialog);
        }
        if hit(Modifiers::COMMAND, Key::N) {
            self.request(Replace::New);
        }
        if hit(Modifiers::NONE, Key::F6) {
            self.s.stage = !self.s.stage;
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
                self.calls = CallTree::build(&r.trace);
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
            ui.toggle_value(&mut self.s.stage, "Escena").on_hover_text("Dibujos en grande, para ver o exponer el algoritmo (F6)");
            ui.menu_button("Ayuda", |ui| self.help(ui));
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

    fn help(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(format!("{NAME} {}", update::VERSION)).strong());
        let busy = matches!(self.updater.state(), Update::Checking | Update::Downloading(_));
        if ui.add_enabled(!busy, egui::Button::new("Buscar actualizaciones")).clicked() {
            ui.close_menu();
            self.check_updates(ui.ctx(), false);
        }
        ui.checkbox(&mut self.s.auto_check, "Buscarlas al abrir");
        ui.separator();
        ui.hyperlink_to("Ver todas las versiones", update::RELEASES);
    }

    /// Aviso de versión nueva; no ocupa espacio si no hay nada que decir.
    fn update_bar(&mut self, ctx: &egui::Context) {
        let state = self.updater.state();
        if matches!(state, Update::Idle) {
            return;
        }
        egui::TopBottomPanel::top("actualizar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let hide = |ui: &mut Ui| {
                    if ui.button("Cerrar").clicked() {
                        self.updater.dismiss();
                    }
                };
                match &state {
                    Update::Idle => {}
                    Update::Checking => {
                        ui.spinner();
                        ui.label("Buscando actualizaciones…");
                    }
                    Update::UpToDate => {
                        ui.label(format!("Ya tienes la versión más reciente ({}).", update::VERSION));
                        hide(ui);
                    }
                    Update::Available(r) => {
                        ui.label(RichText::new(format!("Hay una versión nueva: {}", r.version)).strong().color(self.theme.acento));
                        let b = ui.button(RichText::new("Actualizar").strong());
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
                        if ui.button(RichText::new("Reiniciar ahora").strong()).clicked() {
                            crate::RESTART.store(true, std::sync::atomic::Ordering::Relaxed);
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    Update::Failed(e) => {
                        ui.label(RichText::new(e).color(self.theme.error));
                        hide(ui);
                    }
                }
            });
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

    /// Avance de la animación del paso. Al retroceder o saltar no se anima.
    fn animation(&mut self, ctx: &egui::Context, moved: bool, last: usize) -> f32 {
        let now = ctx.input(|i| i.time);
        let length = if self.playing { (0.75 / self.s.speed as f64).min(0.5) } else { 0.45 };
        if moved {
            self.arrived = (self.step == last.wrapping_add(1) && length > 0.05).then_some(now);
        }
        let Some(start) = self.arrived else { return 1.0 };
        let t = ((now - start) / length).clamp(0.0, 1.0) as f32;
        if t < 1.0 {
            ctx.request_repaint();
        } else {
            self.arrived = None;
        }
        t * t * (3.0 - 2.0 * t)
    }

    fn caption(&self) -> String {
        self.run.as_ref().map_or(String::new(), |r| narrate(&self.program, &r.trace, self.step))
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

    fn data(&mut self, ui: &mut Ui, t: f32, moved: bool) {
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
            scale: self.s.scale * if self.s.stage { 1.25 } else { 1.0 },
            visualizers: &self.visualizers,
            calls: &self.calls,
            t,
            stage: self.s.stage,
            moved,
        };
        if let Some(step) = view.show(ui, &mut self.choices) {
            self.go(step);
        }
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
        let t = self.animation(ctx, moved, self.shown_step);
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
        self.update_bar(ctx);
        egui::TopBottomPanel::bottom("salida").resizable(true).default_height(128.0).min_height(74.0).show(ctx, |ui| {
            ui.add_space(4.0);
            self.timeline(ui);
            ui.separator();
            egui::ScrollArea::both().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| self.console(ui));
        });
        let width = ctx.screen_rect().width();
        let look = Look { active, failed, moved, t };
        if self.s.stage {
            egui::SidePanel::left("codigo_escena")
                .default_width(width * 0.3)
                .min_width(160.0)
                .show(ctx, |ui| self.code_panel(ui, look));
            egui::CentralPanel::default().show(ctx, |ui| self.data_panel(ui, look));
        } else {
            egui::SidePanel::left("bloques")
                .default_width(width * 0.33)
                .min_width(180.0)
                .show(ctx, |ui| self.blocks_panel(ui, look));
            egui::SidePanel::right("datos")
                .default_width(width * 0.34)
                .min_width(200.0)
                .show(ctx, |ui| self.data_panel(ui, look));
            egui::CentralPanel::default().show(ctx, |ui| self.code_panel(ui, look));
        }
        self.files(ctx);
        self.confirm(ctx);
    }
}

/// Qué línea resaltar y si hay que desplazarse hasta ella.
#[derive(Clone, Copy)]
struct Look {
    active: Option<usize>,
    failed: Option<usize>,
    moved: bool,
    /// Avance de la animación.
    t: f32,
}

impl App {
    fn blocks_panel(&mut self, ui: &mut Ui, look: Look) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.strong("Bloques");
            ui.toggle_value(&mut self.s.palette, "➕ Crear").on_hover_text("Muestra los bloques que puedes agregar");
            if ui.add_enabled(self.history.can_undo(), egui::Button::new("⟲")).on_hover_text("Deshacer (Ctrl+Z)").clicked() {
                self.undo(false);
            }
            if ui.add_enabled(self.history.can_redo(), egui::Button::new("⟳")).on_hover_text("Rehacer (Ctrl+Y)").clicked() {
                self.undo(true);
            }
        });
        if let Some(l) = self.broken_at {
            let m = format!("Código incompleto en la línea {l}. Complétalo para editar los bloques.");
            ui.label(RichText::new(m).small().color(self.theme.acento));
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
        if self.s.palette {
            action = view.palette(ui, &self.program, &mut self.interaction);
            ui.separator();
        }
        egui::ScrollArea::both().auto_shrink(false).drag_to_scroll(false).show(ui, |ui| {
            ui.add_space(6.0);
            if let Some(a) = view.show(ui, &self.program, &mut self.interaction) {
                action = Some(a);
            }
        });
        if let Some(a) = action {
            self.apply(a);
        }
    }

    fn code_panel(&mut self, ui: &mut Ui, look: Look) {
        ui.add_space(-2.0);
        ui.strong("Código");
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            let view = EditorView {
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
        ui.add_space(4.0);
        let has_steps = self.steps() > 0;
        if has_steps {
            // Alto fijo: el dibujo no debe saltar cuando el texto cambia de largo.
            let size = if self.s.stage { 20.0 } else { 14.5 } * self.s.scale;
            let text = RichText::new(self.caption()).size(size).color(self.theme.acento);
            let area = egui::vec2(ui.available_width(), size * 2.9);
            ui.allocate_ui_with_layout(area, egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(area);
                ui.add(egui::Label::new(text).wrap());
            });
            ui.separator();
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.add_space(4.0);
            self.data(ui, look.t, look.moved);
            ui.add_space(12.0);
        });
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
