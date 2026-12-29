//! Ejecución: encuentra Python, lanza el motor y recibe los pasos.

pub mod calls;
pub mod errors;
pub mod trace;

use crate::lang::Lang;
use serde::Deserialize;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use trace::{ErrorInfo, FrameSnap, Step, Trace, Value};

const MOTOR: &str = include_str!("motor.py");
/// Python recibe el programa auxiliar por su entrada, dentro de un JSON.
const ARRANQUE: &str = "import sys,json;M=json.loads(sys.stdin.readline());\
exec(compile(M['motor'],'<tutor>','exec'),{'__name__':'tutor','M':M})";

pub const NO_PYTHON: &str = "No encontré Python 3.8 o superior. En Windows descárgalo de python.org y marca «Add Python to PATH». \
    En Linux instala el paquete python3. Luego ejecuta otra vez. Para C no hace falta instalar nada.";

/// Límite de pasos: detiene ciclos infinitos sin agotar la memoria.
pub const MAX_STEPS: usize = 20_000;

#[derive(Clone, Debug)]
pub struct Python {
    pub program: String,
    pub args: Vec<String>,
    pub version: String,
}

fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sin ventana de consola
    }
    c
}

impl Python {
    /// Lanza un programa auxiliar nuestro. La primera línea que espera es la orden.
    pub fn launch(&self) -> std::io::Result<Child> {
        command(&self.program)
            .args(&self.args)
            .args(["-X", "utf8", "-u", "-c", ARRANQUE])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
    }
}

/// Busca un Python 3.8 o superior. `TUTOR_PYTHON` permite indicar otro.
pub fn find_python() -> Option<Python> {
    let mut candidates: Vec<(String, Vec<String>)> = vec![];
    if let Ok(p) = std::env::var("TUTOR_PYTHON") {
        candidates.push((p, vec![]));
    }
    if cfg!(windows) {
        candidates.push(("py".into(), vec!["-3".into()]));
    }
    candidates.push(("python3".into(), vec![]));
    candidates.push(("python".into(), vec![]));
    candidates.into_iter().find_map(|(program, args)| {
        let out = command(&program)
            .args(&args)
            .args(["-c", "import sys;print(*sys.version_info[:3])"])
            .stdin(Stdio::null())
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let v: Vec<u32> = text.split(' ').filter_map(|x| x.parse().ok()).collect();
        (v.len() == 3 && v[0] == 3 && v[1] >= 8).then(|| Python {
            program,
            args,
            version: format!("{}.{}.{}", v[0], v[1], v[2]),
        })
    })
}

#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Msg {
    Batch {
        v: Vec<Value>,
        f: Vec<FrameSnap>,
        s: Vec<Step>,
        o: String,
        /// Bloques y mapas de memoria, solo de C.
        #[serde(skip)]
        m: (Vec<trace::Block>, Vec<Vec<usize>>),
    },
    Input {},
    Error { c: String, m: String, l: usize },
    End {
        r: String,
        #[serde(default)]
        n: Option<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Running,
    WaitingInput,
    Finished,
    Failed,
    LimitReached,
}

/// Quién ejecuta el programa.
enum Engine {
    /// El Python del computador, en otro proceso.
    Python { child: Child, stdin: ChildStdin },
    /// Nuestro intérprete de C, en un hilo. Al soltar el canal, se detiene.
    C { answers: Sender<String> },
}

/// Una ejecución: la traza crece mientras el programa trabaja.
pub struct Run {
    pub trace: Trace,
    pub status: Status,
    engine: Engine,
    rx: Receiver<Option<Msg>>,
}

/// Une el intérprete de C con la ventana.
struct Bridge<W: Fn()> {
    tx: Sender<Option<Msg>>,
    answers: Receiver<String>,
    wake: W,
}

impl<W: Fn()> crate::c::Io for Bridge<W> {
    fn batch(&mut self, b: crate::c::Batch) -> bool {
        let ok = self.tx.send(Some(Msg::Batch { v: b.values, f: b.frames, s: b.steps, o: b.output, m: (b.blocks, b.maps) })).is_ok();
        (self.wake)();
        ok
    }
    fn read_line(&mut self) -> Option<String> {
        self.tx.send(Some(Msg::Input {})).ok()?;
        (self.wake)();
        self.answers.recv().ok()
    }
}

impl Run {
    pub fn start_c(source: &str, wake: impl Fn() + Send + 'static) -> std::io::Result<Run> {
        let (tx, rx) = channel();
        let (answers, replies) = channel();
        let source = source.to_string();
        std::thread::Builder::new().stack_size(crate::c::STACK).spawn(move || {
            let mut io = Bridge { tx, answers: replies, wake };
            let end = crate::c::run(&source, MAX_STEPS, &mut io);
            use crate::c::End;
            let msgs = match end {
                End::Ok(code, leak) => {
                    let code = (code != 0).then(|| format!("main devolvió {code}, que indica un problema."));
                    let n: Vec<String> = code.into_iter().chain(leak).collect();
                    vec![Msg::End { r: "ok".into(), n: (!n.is_empty()).then(|| n.join("\n")) }]
                }
                End::Limit => vec![Msg::End { r: "limit".into(), n: None }],
                End::Killed => vec![],
                End::Error { class, msg, line } => {
                    vec![Msg::Error { c: class, m: msg, l: line }, Msg::End { r: "error".into(), n: None }]
                }
            };
            for m in msgs {
                let _ = io.tx.send(Some(m));
            }
            let _ = io.tx.send(None);
            (io.wake)();
        })?;
        Ok(Run { trace: Trace::default(), status: Status::Running, engine: Engine::C { answers }, rx })
    }

    pub fn start_python(
        py: &Python,
        source: &str,
        file: Option<&Path>,
        wake: impl Fn() + Send + 'static,
    ) -> std::io::Result<Run> {
        let mut child = py.launch()?;
        let mut stdin = child.stdin.take().unwrap();
        let order = serde_json::json!({
            "motor": MOTOR, "source": source, "max_steps": MAX_STEPS,
            "file": file.map(|p| p.to_string_lossy()),
            "dir": file.and_then(|p| p.parent()).map(|p| p.to_string_lossy()),
        });
        writeln!(stdin, "{order}")?;
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                // Una línea que no sea del protocolo se ignora.
                if let Ok(msg) = serde_json::from_str(&line) {
                    if tx.send(Some(msg)).is_err() {
                        return;
                    }
                    wake();
                }
            }
            let _ = tx.send(None);
            wake();
        });
        Ok(Run { trace: Trace::default(), status: Status::Running, engine: Engine::Python { child, stdin }, rx })
    }

    pub fn start(
        lang: Lang,
        py: Option<&Python>,
        source: &str,
        file: Option<&Path>,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Run, String> {
        let run = match lang {
            Lang::C => Run::start_c(source, wake),
            Lang::Python => Run::start_python(py.ok_or(NO_PYTHON)?, source, file, wake),
        };
        run.map_err(|e| format!("No se pudo iniciar la ejecución: {e}"))
    }

    pub fn active(&self) -> bool {
        matches!(self.status, Status::Running | Status::WaitingInput)
    }

    /// Recibe lo que haya llegado. Devuelve `true` si acaba de terminar.
    pub fn poll(&mut self) -> bool {
        let was_active = self.active();
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Some(Msg::Batch { v, f, s, o, m }) => {
                    self.trace.blocks.extend(m.0);
                    self.trace.maps.extend(m.1);
                    self.trace.values.extend(v);
                    self.trace.frames.extend(f);
                    self.trace.steps.extend(s);
                    self.trace.output.push_str(&o);
                }
                Some(Msg::Input {}) => self.status = Status::WaitingInput,
                Some(Msg::Error { c, m, l }) => {
                    self.trace.error = Some(ErrorInfo { class: c, message: m, line: l })
                }
                Some(Msg::End { r, n }) => {
                    self.trace.notice = n;
                    self.status = match r.as_str() {
                        "ok" => Status::Finished,
                        "limit" => Status::LimitReached,
                        _ => Status::Failed,
                    }
                }
                None if self.active() => {
                    self.status = Status::Failed;
                    self.trace.error = Some(ErrorInfo {
                        class: "Interrumpido".into(),
                        message: "El programa se cerró antes de terminar".into(),
                        line: 0,
                    });
                }
                None => {}
            }
        }
        was_active && !self.active()
    }

    pub fn answer(&mut self, text: &str) {
        match &mut self.engine {
            Engine::Python { stdin, .. } => {
                let _ = writeln!(stdin, "{}", serde_json::json!(text));
                let _ = stdin.flush();
            }
            Engine::C { answers } => {
                let _ = answers.send(text.into());
            }
        }
        self.status = Status::Running;
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        if let Engine::Python { child, .. } = &mut self.engine {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
pub fn run_blocking(lang: Lang, source: &str, inputs: &[&str]) -> (Trace, Status) {
    let mut run = match lang {
        Lang::C => Run::start_c(source, || {}).unwrap(),
        Lang::Python => {
            let py = find_python().expect("se necesita Python para las pruebas");
            Run::start_python(&py, source, None, || {}).unwrap()
        }
    };
    let mut inputs = inputs.iter();
    let t0 = std::time::Instant::now();
    while run.active() {
        run.poll();
        if run.status == Status::WaitingInput {
            run.answer(inputs.next().expect("faltan entradas"));
        }
        assert!(t0.elapsed().as_secs() < 60, "la ejecución no terminó");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    (std::mem::take(&mut run.trace), run.status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ejemplos_terminan_bien() {
        for (lang, name, src) in crate::examples::ALL.iter().map(|e| (e.lang, e.name, e.source)) {
            let (t, s) = run_blocking(lang, src, &[]);
            assert_eq!(s, Status::Finished, "{name}: {:?}", t.error);
            assert!(!t.output.trim().is_empty(), "{name} no muestra nada");
            assert_eq!(t.notice, None, "{name}");
            println!("{} {name}: {} pasos -> {}", lang.name(), t.steps.len(), t.output.trim().replace('\n', " | "));
        }
    }

    #[test]
    fn ciclo_infinito_se_detiene() {
        let (t, s) = run_blocking(Lang::Python, "x = 0\nwhile True:\n    try:\n        x += 1\n    except:\n        pass\n", &[]);
        assert_eq!(s, Status::LimitReached);
        assert!(t.steps.len() <= MAX_STEPS);
    }

    #[test]
    fn errores_con_linea() {
        let (t, s) = run_blocking(Lang::Python, "def f(a):\n    return a[9]\nf([1])\n", &[]);
        assert_eq!(s, Status::Failed);
        let e = t.error.unwrap();
        assert_eq!((e.class.as_str(), e.line), ("IndexError", 2));
        let (t, _) = run_blocking(Lang::Python, "x = = 2\n", &[]);
        assert_eq!(t.error.unwrap().line, 1);
    }

    #[test]
    fn pide_datos() {
        let (t, s) = run_blocking(Lang::Python, "n = int(input('n? '))\nprint(n * 2, 'ñ')\n", &["21"]);
        assert_eq!(s, Status::Finished);
        assert_eq!(t.output, "n? 21\n42 ñ\n");
    }

    #[test]
    fn clases_y_ciclos_de_referencias() {
        let src = "class N:\n    def __init__(s, v):\n        s.v = v\n        s.sig = None\na = N(1)\nb = N(2)\na.sig = b\nb.sig = a\nprint(a.v)\n";
        let (t, s) = run_blocking(Lang::Python, src, &[]);
        assert_eq!(s, Status::Finished, "{:?}", t.error);
        assert_eq!(t.output, "1\n");
    }

    #[test]
    fn recursion_profunda_da_error_claro() {
        let (t, s) = run_blocking(Lang::Python, "def f(n):\n    return f(n + 1)\nf(0)\n", &[]);
        assert_eq!(s, Status::Failed);
        assert_eq!(t.error.unwrap().class, "RecursionError");
    }

    #[test]
    fn c_pide_datos_y_se_detiene() {
        let src = "#include <stdio.h>\nint main() {\n    int a, b;\n    printf(\"a b: \");\n    scanf(\"%d %d\", &a, &b);\n    printf(\"%d\\n\", a * b);\n    return 0;\n}";
        let (t, s) = run_blocking(Lang::C, src, &["6", "7"]);
        assert_eq!((s, t.output.as_str()), (Status::Finished, "a b: 6\n7\n42\n"));
        // Soltar la ejecución mientras espera un dato no deja el hilo colgado.
        let run = Run::start_c(src, || {}).unwrap();
        drop(run);
    }
}
