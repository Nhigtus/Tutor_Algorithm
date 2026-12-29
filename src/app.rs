//! Ventana principal: une documento, ejecución y paneles.
//! Aquí está la lógica; el aspecto está en `layout.rs`.

mod lab;
mod layout;

use crate::doc::{edit, Program};
use crate::examples::{Example, ALL as EXAMPLES};
use crate::history::{first_change, History};
use crate::lang::Lang;
use crate::runner::calls::CallTree;
use crate::runner::{self, Python, Run, Status};
use crate::theme::{self, Theme};
use crate::update::Updater;
use crate::views::player::Profile;
use crate::views::{blocks::{Action, Interaction}, data::Choices};
use crate::viz::{self, Visualizer};
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};
use egui_file_dialog::{FileDialog, FileDialogLabels};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const NAME: &str = "Tutor_Algorithm";

/// Las cuatro cosas que se pueden hacer con un algoritmo.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    /// Bloques, código y datos.
    #[default]
    Build,
    /// Los dibujos ocupan casi toda la ventana.
    Watch,
    /// Cómo crece el trabajo con los datos.
    Measure,
    /// Dos algoritmos lado a lado.
    Compare,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Build, Mode::Watch, Mode::Measure, Mode::Compare];
    pub fn name(self) -> &'static str {
        match self {
            Mode::Build => "Construir",
            Mode::Watch => "Ver",
            Mode::Measure => "Medir",
            Mode::Compare => "Comparar",
        }
    }
}

/// Lo que se recuerda al cerrar.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Session {
    lang: Lang,
    text: String,
    file: Option<PathBuf>,
    dirty: bool,
    theme: String,
    scale: f32,
    speed: f32,
    palette: bool,
    auto_check: bool,
    mode: Mode,
    /// En C: ver la pila y el montón en vez de los dibujos.
    memory: bool,
    blocks: bool,
    console: bool,
    recent: Vec<PathBuf>,
}

impl Default for Session {
    fn default() -> Self {
        Session {
            lang: Lang::Python,
            text: Lang::Python.starter().into(),
            file: None,
            dirty: false,
            theme: "Noche".into(),
            scale: 1.0,
            speed: 3.0,
            palette: true,
            auto_check: true,
            mode: Mode::Build,
            memory: false,
            blocks: true,
            console: true,
            recent: vec![],
        }
    }
}

/// Acción que reemplaza el texto y puede necesitar confirmación.
#[derive(Clone)]
enum Replace {
    New(Lang),
    OpenDialog,
    Load { lang: Lang, text: String, file: Option<PathBuf> },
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
    profile: Profile,
    /// Se está eligiendo un algoritmo.
    library: bool,
    /// Lenguaje que se mira en la biblioteca, sin cambiar el del archivo.
    library_lang: Option<Lang>,
    search: String,
    shown_title: String,
    lab: lab::Lab,
    capture: Option<Capture>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, args: crate::Args) -> Self {
        let mut s: Session =
            cc.storage.and_then(|st| eframe::get_value(st, "sesion")).unwrap_or_default();
        let (themes, problems) = theme::load_all();
        // Una sesión anterior a la 0.4 siempre era de Python.
        let opened = args.file.is_some();
        let mut notice = (!problems.is_empty()).then(|| format!("Tema con errores. {}", problems.join("; ")));
        if let Some(f) = args.file {
            match std::fs::read_to_string(&f) {
                Ok(text) => {
                    s.text = clean(text);
                    s.lang = Lang::from_path(&f).unwrap_or(s.lang);
                    s.file = Some(std::path::absolute(&f).unwrap_or(f));
                    s.dirty = false;
                }
                Err(e) => notice = Some(format!("No se pudo abrir {}: {e}", f.display())),
            }
        }
        s.memory |= args.memory;
        if let Some(m) = args.mode {
            s.mode = m;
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
            history: History::new(&s.text),
            interaction: Interaction::default(),
            updater: Updater::new(),
            calls: CallTree::default(),
            arrived: None,
            profile: Profile::default(),
            library: false,
            library_lang: None,
            search: String::new(),
            shown_title: String::new(),
            lab: lab::Lab::default(),
            capture: args.capture.map(Capture::new),
            s,
        };
        cc.egui_ctx.set_fonts(theme::fonts());
        app.choose_theme(&cc.egui_ctx);
        app.reparse();
        app.library = !opened && app.is_blank();
        if app.s.auto_check {
            app.check_updates(&cc.egui_ctx, true);
        }
        if args.run {
            app.start(&cc.egui_ctx);
        }
        app.enter_compare();
        if let Some((a, b)) = args.compare {
            app.library = false;
            app.compare_names(&a, &b);
            app.start_race(&cc.egui_ctx);
        } else if args.run && app.s.mode == Mode::Measure {
            app.start_measure(&cc.egui_ctx, None);
        }
        app
    }

    fn choose_theme(&mut self, ctx: &egui::Context) {
        let t = self.themes.iter().find(|t| t.nombre == self.s.theme).unwrap_or(&self.themes[0]);
        self.theme = t.clone();
        self.theme.apply(ctx);
    }

    /// No hay nada que perder: el archivo está como recién creado.
    fn is_blank(&self) -> bool {
        // Hasta la 0.4 el archivo nuevo decía «en la biblioteca».
        let text = self.s.text.replace("o abre uno en la biblioteca.", "o elige uno en «Algoritmos».");
        text.trim().is_empty() || Lang::ALL.iter().any(|l| l.starter() == text)
    }

    /// Ejemplo de la biblioteca que está abierto, si no se ha cambiado.
    fn example(&self) -> Option<&'static Example> {
        EXAMPLES.iter().find(|e| e.lang == self.s.lang && e.source == self.s.text)
    }

    /// Pasa al otro lenguaje: el mismo algoritmo si existe, o un archivo nuevo.
    fn switch_lang(&mut self, lang: Lang) {
        let twin = self.example().and_then(|e| EXAMPLES.iter().find(|x| x.lang == lang && x.name == e.name));
        match twin {
            Some(e) => self.replace(Replace::Load { lang, text: e.source.into(), file: None }),
            None if self.is_blank() => self.replace(Replace::New(lang)),
            None => self.request(Replace::New(lang)),
        }
    }

    fn reparse(&mut self) {
        match Program::parse(self.s.lang, &self.s.text) {
            Ok(p) => {
                self.program = p;
                self.broken_at = None;
            }
            Err(line) => {
                self.program.lang = self.s.lang;
                self.broken_at = Some(line);
            }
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
            Action::Insert(t, slot) => edit::insert(p.lang, src, t, &slot),
            Action::Delete(r) => edit::delete(src, p, &r),
            Action::Duplicate(r) => edit::duplicate(src, p, &r),
            Action::Branch(r, elif) => match p.block_at(&r) {
                Some(b) => edit::add_branch(p.lang, src, b, elif),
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
        self.lab.forget();
        self.reparse();
    }

    fn stop(&mut self) {
        self.run = None;
        self.calls = CallTree::default();
        self.profile = Profile::default();
        self.playing = false;
        self.step = 0;
        self.counts = (usize::MAX, vec![]);
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.stop();
        self.s.palette = false; // deja ver los bloques mientras se ejecuta
        self.notice = None;
        if self.python.is_none() && self.s.lang == Lang::Python {
            self.python = runner::find_python(); // quizá lo acaban de instalar
        }
        let wake = ctx.clone();
        let run = Run::start(self.s.lang, self.python.as_ref(), &self.s.text, self.s.file.as_deref(), move || wake.request_repaint());
        match run {
            Ok(r) => self.run = Some(r),
            Err(e) => self.notice = Some(e),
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
        let (lang, text, file) = match r {
            Replace::OpenDialog => return self.dialog.pick_file(),
            Replace::New(l) => (l, l.starter().to_string(), None),
            Replace::Load { lang, text, file } => (lang, clean(text), file),
        };
        self.library = false;
        self.library_lang = None;
        self.s.lang = lang;
        // En blanco se empieza arrastrando bloques; con código, estorban.
        self.s.palette = text == lang.starter();
        if let Some(f) = &file {
            self.remember(f.clone());
        }
        self.stop();
        self.s.text = text;
        self.s.file = file;
        self.s.dirty = false;
        self.notice = None;
        self.choices.clear();
        self.lab = lab::Lab::default();
        self.enter_compare();
        self.history = History::new(&self.s.text);
        self.interaction.cancel();
        self.program = Program::default();
        self.reparse();
        self.go_to = Some(1);
    }

    fn remember(&mut self, f: PathBuf) {
        self.s.recent.retain(|x| *x != f);
        self.s.recent.insert(0, f);
        self.s.recent.truncate(8);
    }

    /// Abre un archivo que ya se sabe dónde está. `ask`: preguntar por lo no guardado.
    fn open(&mut self, path: PathBuf, ask: bool) {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let lang = Lang::from_path(&path).unwrap_or(self.s.lang);
                let load = Replace::Load { lang, text, file: Some(path) };
                if ask { self.request(load) } else { self.replace(load) }
            }
            Err(e) => self.notice = Some(format!("No se pudo abrir {}: {e}", path.display())),
        }
    }

    fn save(&mut self) {
        match self.s.file.clone() {
            Some(f) => self.write(&f),
            None => self.save_as(),
        }
    }

    fn save_as(&mut self) {
        self.dialog.config_mut().default_file_name = format!("algoritmo.{}", self.s.lang.extension());
        self.dialog.save_file();
    }

    fn write(&mut self, f: &Path) {
        match std::fs::write(f, &self.s.text) {
            Ok(()) => {
                self.s.file = Some(f.into());
                self.remember(f.into());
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
                path.set_extension(self.s.lang.extension());
            }
            self.write(&path);
        } else {
            // Antes de elegir el archivo ya se preguntó por los cambios sin guardar.
            self.open(path, false);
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
            self.request(Replace::New(self.s.lang));
        }
        if hit(Modifiers::COMMAND, Key::L) {
            self.library = !self.library;
        }
        if hit(Modifiers::NONE, Key::F6) {
            self.go_mode(if self.s.mode == Mode::Watch { Mode::Build } else { Mode::Watch });
        }
        if hit(Modifiers::NONE, Key::F5) {
            self.library = false;
            match self.s.mode {
                Mode::Measure => self.start_measure(ctx, None),
                Mode::Compare => self.start_race(ctx),
                _ => self.start(ctx),
            }
        }
        if self.steps() > 0 && matches!(self.s.mode, Mode::Build | Mode::Watch) {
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

    fn go_mode(&mut self, m: Mode) {
        self.s.mode = m;
        self.library = false;
        if m == Mode::Compare {
            self.enter_compare();
        }
        if matches!(m, Mode::Measure | Mode::Compare) {
            self.playing = false;
        }
    }

    fn advance(&mut self, ctx: &egui::Context) {
        if let Some(r) = &mut self.run {
            let ended = r.poll();
            // Si pide un dato, se señala dónde quedó esperando.
            if r.status == Status::WaitingInput {
                self.step = r.trace.steps.len().saturating_sub(1);
            }
            if ended {
                self.step = 0;
                self.calls = CallTree::build(&r.trace);
                self.profile = Profile::build(&self.program, &r.trace);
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

}

/// Con `--captura archivo.png`: dibuja la ventana, la guarda como imagen y se cierra.
/// Sirve para la documentación y para comprobar que la app abre en cada sistema.
struct Capture {
    path: PathBuf,
    frames: u32,
    renderer: String,
}

impl Capture {
    fn new(path: PathBuf) -> Capture {
        Capture { path, frames: 0, renderer: String::new() }
    }
}

impl App {
    fn capturing(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let busy = self.run.as_ref().is_some_and(Run::active) || self.arrived.is_some() || self.lab_busy();
        let Some(c) = &mut self.capture else { return };
        ctx.request_repaint();
        if c.renderer.is_empty() {
            use eframe::glow::HasContext;
            c.renderer = frame.gl().map_or("?".into(), |gl| unsafe { gl.get_parameter_string(eframe::glow::RENDERER) });
        }
        c.frames = if busy { 0 } else { c.frames + 1 };
        if c.frames == 40 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let shot = ctx.input(|i| i.raw.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
        let Some(img) = shot else { return };
        let colors: std::collections::HashSet<_> = img.pixels.iter().collect();
        let (w, h) = (img.size[0] as u32, img.size[1] as u32);
        let saved = image::save_buffer(&c.path, img.as_raw(), w, h, image::ColorType::Rgba8);
        println!("Ventana de {w} x {h}, {} colores, dibujada con {}. {}", colors.len(), c.renderer, match saved {
            Ok(()) => format!("Guardada en {}", c.path.display()),
            Err(e) => format!("No se pudo guardar: {e}"),
        });
        self.capture = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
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
        .add_file_filter("Python y C", Arc::new(|p: &Path| Lang::from_path(p).is_some()))
        .default_file_filter("Python y C")
}
