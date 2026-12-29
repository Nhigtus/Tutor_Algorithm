//! El laboratorio: mide cómo crece un algoritmo y compara dos.
//!
//!   gen.rs      fabrica datos de cualquier tamaño y arma el programa que los usa
//!   contar.py   cuenta líneas en Python (en C lo hace el intérprete)
//!   fit.rs      reconoce a qué función se parece el crecimiento
//!
//! Todo corre en un hilo aparte; la ventana solo recibe resultados.

pub mod fit;
pub mod gen;

use crate::c;
use crate::doc::Program;
use crate::lang::Lang;
use crate::runner::calls::CallTree;
use crate::runner::trace::{Event, Trace};
use crate::runner::{Python, Run, Status};
use fit::{Growth, Model};
use gen::{Kind, Order, Target};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SIZES: [usize; 17] = [10, 15, 20, 30, 40, 60, 80, 120, 160, 240, 320, 480, 640, 960, 1280, 1920, 2560];
/// Más líneas que estas en un solo caso, y no se sigue.
const TOP: usize = 3_000_000;
const PATIENCE: Duration = Duration::from_millis(1200);
/// Cada tamaño se promedia con varios datos al azar.
const REPEATS: u64 = 3;

/// Un programa que entra al laboratorio.
#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub lang: Lang,
    pub src: String,
    pub file: Option<PathBuf>,
}

#[derive(Clone, Default, Debug)]
pub struct Series {
    pub order: Order,
    /// (n, líneas ejecutadas).
    pub points: Vec<(f64, f64)>,
    pub model: Option<Model>,
    /// Por qué se detuvo, si no fue por tamaño.
    pub end: Option<String>,
    pub done: bool,
}

/// Una ejecución completa con los datos de la carrera.
pub struct Runner {
    pub trace: Trace,
    pub calls: CallTree,
    pub program: Program,
    /// Pasos que cuentan: líneas dentro de las funciones.
    pub lines: Vec<usize>,
    /// Paso que muestra el resultado.
    last: usize,
    /// Llegó al límite de pasos.
    pub cut: bool,
}

impl Runner {
    /// Paso de la ejecución después de contar `k` líneas.
    pub fn step(&self, k: usize) -> usize {
        self.lines.get(k).copied().unwrap_or(self.last)
    }
}

pub enum Msg {
    /// Funciones que se pueden medir. En una comparación, la que se eligió.
    Targets(Vec<Target>),
    Runner(usize, Box<Runner>, usize),
    Point(usize, f64, f64),
    Series(usize, Series),
    Fail(String),
    End,
}

/// Trabajo en segundo plano. Al soltarlo, se detiene.
pub struct Job {
    rx: Receiver<Msg>,
    stop: Arc<AtomicBool>,
    pub active: bool,
}

impl Series {
    pub fn growth(&self) -> Option<Growth> {
        self.model.as_ref().map(|m| m.growth)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

impl Job {
    fn spawn(wake: impl Fn() + Send + Sync + 'static, work: impl FnOnce(&Desk) -> Result<(), String> + Send + 'static) -> Job {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let desk = Desk { tx, stop: stop.clone(), wake: Box::new(wake) };
        // El intérprete de C usa la pila de este hilo.
        let made = std::thread::Builder::new().stack_size(c::STACK).spawn(move || {
            if let Err(e) = work(&desk) {
                desk.send(Msg::Fail(e));
            }
            desk.send(Msg::End);
        });
        Job { rx, stop, active: made.is_ok() }
    }

    pub fn poll(&mut self) -> Vec<Msg> {
        let all: Vec<Msg> = self.rx.try_iter().collect();
        self.active &= !all.iter().any(|m| matches!(m, Msg::End));
        all
    }

    /// Mide un programa. `target` elige la función y sus datos; sin él, se deducen.
    pub fn measure(py: Option<Python>, e: Entry, target: Option<Target>, wake: impl Fn() + Send + Sync + 'static) -> Job {
        Job::spawn(wake, move |desk| {
            let p = parse(&e)?;
            let t = match target {
                Some(t) => t,
                None => {
                    let all = observe(desk, py.as_ref(), &e, &p)?;
                    let first = all[0].clone();
                    desk.send(Msg::Targets(all));
                    first
                }
            };
            let mut counter = Counter::new(py, &e);
            for (i, order) in orders(&[&t]).into_iter().enumerate() {
                series(desk, &mut counter, &p, &e.src, &t, order, i)?;
            }
            Ok(())
        })
    }

    /// Compara dos programas con los mismos datos: primero la carrera, luego las curvas.
    pub fn compare(
        py: Option<Python>,
        both: [Entry; 2],
        size: Option<usize>,
        order: Order,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Job {
        Job::spawn(wake, move |desk| {
            let programs = [parse(&both[0])?, parse(&both[1])?];
            let mut all = vec![];
            for i in 0..2 {
                all.push(observe(desk, py.as_ref(), &both[i], &programs[i]).map_err(|m| format!("{}: {m}", both[i].name))?);
            }
            let targets = pair(&all[0], &all[1]).ok_or_else(|| {
                format!(
                    "{} recibe {} y {} recibe {}. Para compararlos deben resolver el mismo problema.",
                    both[0].name,
                    all[0][0].main_data(both[0].lang),
                    both[1].name,
                    all[1][0].main_data(both[1].lang)
                )
            })?;
            let allowed = orders(&[&targets[0], &targets[1]]);
            let order = if allowed.contains(&order) { order } else { allowed[0] };
            let n = size.unwrap_or_else(|| targets[0].race_size().min(targets[1].race_size()));
            for i in 0..2 {
                let src = gen::program(&programs[i], &both[i].src, &targets[i], n, 1, order)?;
                let r = race(desk, py.as_ref(), &both[i], src)?;
                desk.send(Msg::Targets(vec![targets[i].clone()]));
                desk.send(Msg::Runner(i, Box::new(r), n));
            }
            for i in 0..2 {
                let mut counter = Counter::new(py.clone(), &both[i]);
                series(desk, &mut counter, &programs[i], &both[i].src, &targets[i], order, i)?;
            }
            Ok(())
        })
    }
}

/// Lo que usa el hilo para hablar con la ventana.
struct Desk {
    tx: Sender<Msg>,
    stop: Arc<AtomicBool>,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Desk {
    fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        (self.wake)();
    }
    fn stopped(&self) -> bool {
        self.stop.load(Relaxed)
    }
}

fn parse(e: &Entry) -> Result<Program, String> {
    Program::parse(e.lang, &e.src).map_err(|l| format!("La línea {l} está incompleta. Corrígela y vuelve a medir."))
}

/// Ejecuta el programa hasta el final, sin ventana.
fn play(desk: &Desk, py: Option<&Python>, e: &Entry, src: &str) -> Result<(Trace, Status), String> {
    let mut run = Run::start(e.lang, py, src, e.file.as_deref(), || {})?;
    while run.active() && !desk.stopped() {
        run.poll();
        if run.status == Status::WaitingInput {
            return Err("El programa pide datos por teclado. Para medirlo, escribe los datos en el código.".into());
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    Ok((std::mem::take(&mut run.trace), run.status))
}

/// Mira una ejecución normal para saber qué funciones hay y qué datos reciben.
fn observe(desk: &Desk, py: Option<&Python>, e: &Entry, p: &Program) -> Result<Vec<Target>, String> {
    let (trace, _) = play(desk, py, e, &e.src)?;
    if let Some(x) = &trace.error {
        return Err(crate::runner::errors::explain(x));
    }
    gen::targets(p, &e.src, &trace)
}

fn race(desk: &Desk, py: Option<&Python>, e: &Entry, src: String) -> Result<Runner, String> {
    let (trace, status) = play(desk, py, e, &src)?;
    if let Some(x) = &trace.error {
        return Err(format!("{}: {}", e.name, crate::runner::errors::explain(x)));
    }
    let main = if e.lang == Lang::C { 2 } else { 1 };
    let inside = |s: &crate::runner::trace::Step| s.event == Event::Line && s.frames.len() > main;
    let last = trace.steps.iter().rposition(|s| s.frames.len() >= main).unwrap_or(0);
    let lines = trace.steps.iter().enumerate().filter(|(_, s)| inside(s)).map(|(i, _)| i).collect();
    let program = Program::parse(e.lang, &src).map_err(|_| "No pude preparar la carrera")?;
    Ok(Runner { calls: CallTree::build(&trace), trace, program, lines, last, cut: status == Status::LimitReached })
}

/// Dos funciones que reciben la misma clase de datos.
fn pair(a: &[Target], b: &[Target]) -> Option<[Target; 2]> {
    a.iter().find_map(|x| {
        let y = b.iter().find(|y| x.shape() == y.shape())?;
        Some([x.clone(), y.clone()])
    })
}

impl Target {
    /// El dato que crece: decide si dos algoritmos se pueden comparar.
    fn main_kind(&self) -> &Kind {
        let all = || self.params.iter().chain(&self.consts).map(|p| &p.kind);
        all().find(|k| k.grows() && !matches!(k, Kind::Size(_))).or_else(|| all().find(|k| k.grows())).unwrap()
    }

    /// Recibe un número y no una colección: se dice «n = 20» y no «20 datos».
    pub fn is_number(&self) -> bool {
        matches!(self.main_kind(), Kind::Size(_))
    }

    fn shape(&self) -> &'static str {
        match self.main_kind() {
            Kind::Numbers => "números",
            Kind::Graph(_) => "grafo",
            Kind::Edges(..) => "aristas",
            Kind::Grid(_) => "tabla",
            Kind::Text(_) => "texto",
            Kind::Words => "palabras",
            Kind::Records(..) => "registros",
            Kind::Same(_) => "iguales",
            _ => "n",
        }
    }

    fn main_data(&self, lang: Lang) -> String {
        match self.main_kind() {
            Kind::Size(_) => "un número".into(),
            Kind::Grid(_) => "una tabla".into(),
            Kind::Graph(_) => "un grafo".into(),
            Kind::Edges(..) => "las aristas de un grafo".into(),
            Kind::Text(_) => "un texto".into(),
            _ if lang == Lang::C => "un arreglo".into(),
            _ => "una lista".into(),
        }
    }

    /// Un tamaño que se alcance a ver bien.
    fn race_size(&self) -> usize {
        match self.main_kind() {
            Kind::Grid(_) => 5,
            Kind::Graph(_) | Kind::Edges(..) => 7,
            Kind::Size(_) => 6,
            _ => 12,
        }
    }
}

/// Con listas, el orden de llegada cambia el resultado: se miden los tres.
fn orders(t: &[&Target]) -> Vec<Order> {
    if t.iter().any(|t| t.sorted) {
        vec![Order::Sorted]
    } else if t.iter().any(|t| t.has_list()) {
        Order::ALL.to_vec()
    } else {
        vec![Order::Random]
    }
}

// ---- Contar ----

enum Count {
    Lines(usize),
    TooMany,
    Error(String),
}

struct Counter {
    py: Option<Python>,
    lang: Lang,
    dir: Option<String>,
    helper: Option<(Child, ChildStdin, BufReader<ChildStdout>)>,
}

impl Drop for Counter {
    fn drop(&mut self) {
        if let Some((c, ..)) = &mut self.helper {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

struct Watch<'a>(&'a Desk);
impl c::Io for Watch<'_> {
    fn batch(&mut self, _: c::Batch) -> bool {
        !self.0.stopped()
    }
    fn read_line(&mut self) -> Option<String> {
        None
    }
}

impl Counter {
    fn new(py: Option<Python>, e: &Entry) -> Counter {
        let dir = e.file.as_ref().and_then(|f| f.parent()).map(|p| p.to_string_lossy().to_string());
        Counter { py, lang: e.lang, dir, helper: None }
    }

    fn count(&mut self, desk: &Desk, src: &str) -> Result<Count, String> {
        if self.lang == Lang::C {
            return Ok(match c::count(src, TOP, &mut Watch(desk)) {
                Ok(Some(n)) => Count::Lines(n),
                Ok(None) => Count::TooMany,
                Err(e) => Count::Error(e),
            });
        }
        let broken = |e: std::io::Error| format!("Se interrumpió la medición: {e}");
        if self.helper.is_none() {
            let mut child = self.py.as_ref().ok_or(crate::runner::NO_PYTHON)?.launch().map_err(broken)?;
            let mut stdin = child.stdin.take().unwrap();
            let out = BufReader::new(child.stdout.take().unwrap());
            let order = serde_json::json!({ "motor": include_str!("contar.py"), "dir": self.dir });
            writeln!(stdin, "{order}").map_err(broken)?;
            self.helper = Some((child, stdin, out));
        }
        let (_, stdin, out) = self.helper.as_mut().unwrap();
        writeln!(stdin, "{}", serde_json::json!({ "fuente": src, "tope": TOP })).map_err(broken)?;
        let mut line = String::new();
        out.read_line(&mut line).map_err(broken)?;
        let v: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        if let Some(n) = v["n"].as_u64() {
            return Ok(Count::Lines(n as usize));
        }
        if v["tope"] == true {
            self.helper = None; // ese proceso ya se cerró
            return Ok(Count::TooMany);
        }
        Ok(Count::Error(v["error"].as_str().unwrap_or("Python se cerró: quizá la recursión fue demasiado profunda").into()))
    }
}

/// Promedio de líneas para un tamaño.
fn average(desk: &Desk, c: &mut Counter, p: &Program, src: &str, t: &Target, n: usize, order: Order) -> Result<Count, String> {
    let seeds = if t.random() && order == Order::Random { REPEATS } else { 1 };
    let mut sum = 0;
    for seed in 1..=seeds {
        match c.count(desk, &gen::program(p, src, t, n, seed, order)?)? {
            Count::Lines(k) => sum += k,
            other => return Ok(other),
        }
    }
    Ok(Count::Lines(sum / seeds as usize))
}

fn series(desk: &Desk, c: &mut Counter, p: &Program, src: &str, t: &Target, order: Order, i: usize) -> Result<(), String> {
    let mut s = Series { order, ..Default::default() };
    desk.send(Msg::Series(i, s.clone()));
    // Tres casos chicos dicen si crece despacio o si explota.
    let mut small = vec![];
    for n in [6, 9, 12] {
        match average(desk, c, p, src, t, n, order)? {
            Count::Lines(k) => small.push(k as f64),
            Count::TooMany => break,
            Count::Error(e) => return Err(format!("Con n = {n} el programa falla: {e}")),
        }
    }
    let explodes = small.len() < 3 || small[2] / small[1].max(1.0) > 4.2;
    let sizes: Vec<usize> = if explodes { (1..=40).collect() } else { SIZES.to_vec() };
    let t0 = Instant::now();
    let mut last = 0;
    for n in sizes {
        if desk.stopped() {
            return Ok(());
        }
        // El caso siguiente ya sería muy largo, o la tabla muy grande.
        let slow = t0.elapsed() > PATIENCE * 3 || last > if explodes { 150_000 } else { 700_000 };
        if (slow && s.points.len() >= 6) || t.cells(n) > 60_000 {
            break;
        }
        let start = Instant::now();
        match average(desk, c, p, src, t, n, order)? {
            Count::Lines(k) => {
                last = k;
                s.points.push((n as f64, k as f64));
                desk.send(Msg::Point(i, n as f64, k as f64));
            }
            Count::TooMany => break,
            Count::Error(e) if s.points.len() < 4 => return Err(format!("Con n = {n} el programa falla: {e}")),
            Count::Error(e) => {
                s.end = Some(if e.contains("recurs") || e.contains("pila") {
                    format!("Con n = {n} se llenó la pila de llamadas.")
                } else {
                    format!("Con n = {n} el programa falló: {e}")
                });
                break;
            }
        }
        if start.elapsed() > PATIENCE {
            break;
        }
    }
    s.model = fit::fit(&s.points);
    s.done = true;
    desk.send(Msg::Series(i, s));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::examples::ALL;

    fn wait(mut j: Job) -> (Vec<Series>, Vec<Target>, Vec<Runner>, Option<String>) {
        let (mut s, mut t, mut r, mut e) = (vec![], vec![], vec![], None);
        let t0 = Instant::now();
        while j.active {
            for m in j.poll() {
                match m {
                    Msg::Series(_, x) if x.done => s.push(x),
                    Msg::Targets(x) => t.extend(x),
                    Msg::Runner(_, x, _) => r.push(*x),
                    Msg::Fail(x) => e = Some(x),
                    _ => {}
                }
            }
            assert!(t0.elapsed().as_secs() < 90, "no terminó");
            std::thread::sleep(Duration::from_millis(5));
        }
        (s, t, r, e)
    }

    fn entry(lang: Lang, name: &str, src: &str) -> Entry {
        Entry { name: name.into(), lang, src: src.into(), file: None }
    }

    /// Al azar, en orden y al revés; o una sola cuando el orden no importa.
    #[test]
    fn mide_los_ejemplos() {
        let py = crate::runner::find_python();
        let expected = |lang: Lang, name: &str| -> &[&str] {
            match (name, lang) {
                ("Inserción", _) => &["O(n²)", "O(n)", "O(n²)"],
                ("Búsqueda lineal", _) => &["O(n)"],
                ("Búsqueda binaria", _) => &["O(log n)"],
                ("Quicksort" | "Árbol de búsqueda", _) => &["O(n log n)", "O(n²)", "O(n²)"],
                ("Merge sort" | "Heapsort" | "Árbol AVL", _) => &["O(n log n)"; 3],
                ("Selección de actividades", Lang::C) => &["O(n log n)"; 3],
                ("Torres de Hanoi", _) => &["O(2^n)"],
                ("Fibonacci sin memoria", _) => &["O(1.6^n)"],
                ("Fibonacci con memoria", _) => &["O(n)"],
                ("Subsecuencia común (LCS)", _) => &["O(n²)"],
                ("Dijkstra" | "Recorrido en anchura (BFS)", Lang::C) => &["O(n²)"],
                ("Dijkstra" | "Recorrido en anchura (BFS)", _) => &["O(n)"],
                // La primera solución aparece antes o después según n, sin una curva clara.
                ("N reinas", _) => &["?"],
                ("Invertir lista enlazada" | "Arreglo dinámico", _) => &[],
                ("Kruskal", _) => &["O(n log n)"],
                _ => &["O(n)"; 3],
            }
        };
        for e in ALL {
            let (s, t, _, err) = wait(Job::measure(py.clone(), entry(e.lang, e.name, e.source), None, || {}));
            let found: Vec<String> = s.iter().map(|s| s.growth().map_or("?".into(), |g| g.name())).collect();
            let call = t.first().map(|t| t.call_text()).unwrap_or_default();
            println!("{} {}: {call} → {} {}", e.lang.name(), e.name, found.join(" | "), err.clone().unwrap_or_default());
            assert_eq!(found, expected(e.lang, e.name), "{} {}: {err:?}", e.lang.name(), e.name);
        }
    }

    #[test]
    fn compara_con_los_mismos_datos() {
        let py = crate::runner::find_python();
        let pick = |lang, name: &str| {
            let e = ALL.iter().find(|e| e.lang == lang && e.name == name).unwrap();
            entry(lang, name, e.source)
        };
        let run = |a, b| wait(Job::compare(py.clone(), [a, b], None, Order::Random, || {}));
        for lang in Lang::ALL {
            let (s, _, r, e) = run(pick(lang, "Inserción"), pick(lang, "Quicksort"));
            assert_eq!(e, None);
            assert_eq!([s[0].growth(), s[1].growth()], [Some(Growth::Quadratic), Some(Growth::LinearLog)]);
            // Las dos carreras empiezan con la misma lista y la terminan ordenada.
            let list = |r: &Runner, i: usize| {
                let d = if lang == Lang::C { 1 } else { 0 };
                let f = r.trace.frame(i, d).unwrap();
                f.vars.iter().map(|v| &r.trace.values[v.1]).find_map(|v| v.items().map(|i| i.to_vec())).unwrap()
            };
            let ends: Vec<_> = r.iter().map(|r| (list(r, r.lines[0]), list(r, r.step(usize::MAX)))).collect();
            assert_eq!(ends[0], ends[1]);
            assert!(ends[0].1.windows(2).all(|w| w[0].num() <= w[1].num()));
        }
        let (.., e) = run(pick(Lang::Python, "Dijkstra"), pick(Lang::C, "Quicksort"));
        assert_eq!(e.unwrap(), "Dijkstra recibe un grafo y Quicksort recibe un arreglo. Para compararlos deben resolver el mismo problema.");
        let (s, .., e) = run(pick(Lang::Python, "Búsqueda lineal"), pick(Lang::C, "Búsqueda binaria"));
        assert_eq!((e, s[1].growth()), (None, Some(Growth::Log)));
    }

    #[test]
    fn explica_lo_que_no_puede_medir() {
        let py = crate::runner::find_python();
        let fail = |lang, src: &str| wait(Job::measure(py.clone(), entry(lang, "x", src), None, || {})).3.unwrap();
        assert!(fail(Lang::Python, "x = [3, 1]\nx.sort()\nprint(x)\n").contains("debe estar en una función"));
        assert!(fail(Lang::Python, "def f(n):\n    return n\nf(int(input()))\n").contains("por teclado"));
        assert!(fail(Lang::C, "int f(int n) { return n / 0; }\nint main() { return f(3); }").contains("cero"));
        assert!(fail(Lang::Python, "def f(a):\n    if len(a) > 5:\n        return a[99]\nf([1, 2])\n").contains("Con n = 6"));
        // Un ciclo infinito con datos grandes no la deja colgada.
        let (s, ..) = wait(Job::measure(py.clone(), entry(Lang::Python, "x", "def f(a):\n    while len(a) > 30:\n        pass\nf([1, 2])\n"), None, || {}));
        assert_eq!(s[0].points.len(), 4);
    }
}
