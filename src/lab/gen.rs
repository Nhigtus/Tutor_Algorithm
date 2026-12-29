//! Fabrica datos de cualquier tamaño para una función del usuario.
//!
//! No hay que configurar nada: se mira con qué valores la llamó el programa y se
//! deduce qué es cada parámetro. Si recibió una lista de 8 números y un 7, lo más
//! probable es que el 7 sea «n - 1».

use crate::c;
use crate::doc::{Category, Part, Program};
use crate::lang::Lang;
use crate::runner::trace::{Event, Trace, Value};

/// Cómo se arma un dato para un tamaño n.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// n más una cantidad: n, n - 1…
    Size(i64),
    /// Siempre lo mismo, escrito como en el código.
    Fixed(String),
    /// Un número que no está en la lista: obliga a buscar hasta el final.
    Missing,
    Numbers,
    /// n copias de lo mismo.
    Same(String),
    /// Un texto de n letras de este alfabeto.
    Text(Vec<char>),
    Words,
    /// n registros de varios números. Si es cierto, cada campo es mayor que el anterior.
    Records(usize, bool),
    /// Tabla de n × n, con números o con la misma casilla.
    Grid(Option<String>),
    Graph(Graph),
    /// Aristas (origen, destino, peso): cuántos campos y dónde va el peso.
    Edges(usize, Option<usize>),
    /// Cuántas aristas tiene ese grafo.
    EdgeCount,
    /// El primer nodo del grafo.
    First,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Graph {
    /// Los nodos se llaman con texto y no con números.
    pub text: bool,
    pub weighted: bool,
    /// El peso va antes que el vecino.
    pub weight_first: bool,
    pub directed: bool,
    pub shape: Shape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// {nodo: [vecinos]}
    Lists,
    /// {nodo: {vecino: peso}}
    Maps,
    Matrix,
    /// [[vecinos], …]
    Rows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Order {
    #[default]
    Random,
    Sorted,
    Reversed,
}

impl Order {
    pub const ALL: [Order; 3] = [Order::Random, Order::Sorted, Order::Reversed];
    pub fn name(self) -> &'static str {
        match self {
            Order::Random => "Al azar",
            Order::Sorted => "En orden",
            Order::Reversed => "Al revés",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub kind: Kind,
    /// Alternativas razonables, para los números sueltos.
    pub options: Vec<Kind>,
}

/// Una función que se puede medir y cómo llamarla.
#[derive(Clone, Debug)]
pub struct Target {
    pub func: String,
    pub params: Vec<Param>,
    /// En C, los `#define` numéricos que usa el programa.
    pub consts: Vec<Param>,
    /// Pasos que tomó en la ejecución normal.
    pub steps: usize,
    /// Los datos del ejemplo ya venían ordenados, como en una búsqueda binaria.
    pub sorted: bool,
}

impl Kind {
    /// Cómo se le explica al usuario.
    pub fn label(&self, lang: Lang) -> String {
        let list = if lang == Lang::C { "arreglo" } else { "lista" };
        match self {
            Kind::Size(0) => "n".into(),
            Kind::Size(k) if *k < 0 => format!("n − {}", -k),
            Kind::Size(k) => format!("n + {k}"),
            Kind::Fixed(v) => format!("siempre {}", v.chars().take(18).collect::<String>()),
            Kind::Missing => "un valor que no está".into(),
            Kind::Numbers => format!("{list} de n números"),
            Kind::Same(v) => format!("{list} de n veces {v}"),
            Kind::Text(_) => "texto de n letras".into(),
            Kind::Words => format!("{list} de n palabras"),
            Kind::Records(..) => format!("{list} de n registros"),
            Kind::Grid(_) => "tabla de n × n".into(),
            Kind::Graph(_) => "grafo de n nodos".into(),
            Kind::Edges(..) => "aristas de un grafo de n nodos".into(),
            Kind::EdgeCount => "cuántas aristas hay".into(),
            Kind::First => "el primer nodo".into(),
        }
    }

    pub fn grows(&self) -> bool {
        !matches!(self, Kind::Fixed(_) | Kind::Missing | Kind::First | Kind::EdgeCount)
    }

    /// Cuántas casillas hay que escribir para un tamaño n.
    pub fn cells(&self, n: usize) -> usize {
        match self {
            Kind::Grid(_) => n * n,
            Kind::Graph(g) if g.shape == Shape::Matrix => n * n,
            Kind::Graph(_) | Kind::Edges(..) => 4 * n,
            k if k.grows() => n,
            _ => 1,
        }
    }
}

impl Target {
    /// `quicksort(lista, 0, n − 1)`, para que se vea qué se va a medir.
    pub fn call_text(&self) -> String {
        let args: Vec<String> = self
            .params
            .iter()
            .map(|p| match &p.kind {
                Kind::Size(_) => p.kind.label(Lang::Python),
                Kind::Fixed(v) => v.clone(),
                _ => p.name.clone(),
            })
            .collect();
        format!("{}({})", self.func, args.join(", "))
    }

    pub fn grows(&self) -> bool {
        self.params.iter().chain(&self.consts).any(|p| p.kind.grows())
    }

    pub fn has_list(&self) -> bool {
        self.params.iter().any(|p| matches!(p.kind, Kind::Numbers | Kind::Records(..)))
    }

    pub fn random(&self) -> bool {
        self.params.iter().any(|p| {
            matches!(p.kind, Kind::Numbers | Kind::Records(..) | Kind::Text(_) | Kind::Words | Kind::Grid(None) | Kind::Graph(_) | Kind::Edges(..))
        })
    }

    pub fn cells(&self, n: usize) -> usize {
        self.params.iter().map(|p| p.kind.cells(n)).sum()
    }
}

// ---- Deducir ----

fn named(name: &str, words: &[&str]) -> bool {
    let l = name.to_lowercase();
    words.iter().any(|w| l.contains(w))
}

/// Un valor escrito en el lenguaje del programa.
fn literal(lang: Lang, v: &Value) -> Option<String> {
    Some(match v {
        Value::Num { v } if v == "INT_MAX" => "2147483647".into(),
        Value::Num { v } if v == "INT_MIN" => "(-2147483647 - 1)".into(),
        Value::Num { v } if lang == Lang::Python && matches!(v.as_str(), "inf" | "-inf") => format!("float(\"{v}\")"),
        Value::Num { v } | Value::Atom { v } if v != "?" && v != "…" => v.clone(),
        Value::Str { v, d } => {
            let q = if lang == Lang::C && !*d { '\'' } else { '"' };
            format!("{q}{}{q}", v.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
        }
        Value::Seq { t, i, .. } if i.is_empty() && lang == Lang::Python => match t.as_str() {
            "tuple" => "()".into(),
            "set" => "set()".into(),
            _ => "[]".into(),
        },
        Value::Map { i, .. } if i.is_empty() => "{}".into(),
        _ => return None,
    })
}

fn all_same(i: &[Value]) -> bool {
    i.windows(2).all(|w| w[0] == w[1])
}

fn fields(v: &Value) -> Option<Vec<i64>> {
    match v {
        Value::Seq { t, i, .. } if t == "tuple" => i.iter().map(Value::int).collect(),
        Value::Obj { f, .. } => f.iter().map(|(_, x)| x.int()).collect(),
        _ => None,
    }
}

/// Qué es un dato y, si es grande, cuánto mide.
fn read(lang: Lang, name: &str, v: &Value, numbers: &[i64]) -> Result<(Option<Kind>, Option<usize>), String> {
    let unknown = || format!("No sé fabricar muchos datos para «{name}»");
    Ok(match v {
        Value::Num { .. } => (None, None),
        Value::Atom { .. } => (Some(Kind::Fixed(literal(lang, v).ok_or_else(unknown)?)), None),
        Value::Str { v: s, .. } if s.chars().count() < 2 => (Some(Kind::Fixed(literal(lang, v).ok_or_else(unknown)?)), None),
        Value::Str { v: s, .. } => {
            let mut a: Vec<char> = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            a.sort();
            a.dedup();
            if a.is_empty() {
                a = vec!['a', 'b'];
            }
            (Some(Kind::Text(a)), Some(s.chars().count()))
        }
        Value::Seq { i, .. } if i.is_empty() => (Some(Kind::Fixed(literal(lang, v).ok_or_else(unknown)?)), None),
        Value::Seq { i, len, .. } => {
            let size = Some(*len);
            let rows: Option<Vec<&[Value]>> = i.iter().map(|r| if matches!(r, Value::Seq { t, .. } if t != "tuple") { r.items() } else { None }).collect();
            if named(name, &["arist", "edge"]) {
                if let Some(e) = edges(i, numbers) {
                    return Ok(e);
                }
            }
            if let Some(rows) = rows {
                let graph = named(name, &["graf", "graph", "ady", "adj"]);
                let cells: Vec<&Value> = rows.iter().flat_map(|r| r.iter()).collect();
                let square = rows.iter().all(|r| r.len() == rows.len());
                if graph && square {
                    let weighted = cells.iter().any(|c| c.num().is_some_and(|n| n != 0.0 && n != 1.0));
                    let n = rows.len();
                    let directed = (0..n).any(|a| (0..n).any(|b| rows[a][b] != rows[b][a]));
                    let g = Graph { text: false, weighted, weight_first: false, directed, shape: Shape::Matrix };
                    return Ok((Some(Kind::Graph(g)), size));
                }
                if graph {
                    let weighted = cells.iter().any(|c| c.items().is_some());
                    let g = Graph { text: false, weighted, weight_first: false, directed: true, shape: Shape::Rows };
                    return Ok((Some(Kind::Graph(g)), size));
                }
                if !cells.is_empty() && cells.windows(2).all(|w| w[0] == w[1]) {
                    let same = literal(lang, cells[0]).unwrap_or("0".into());
                    return Ok((Some(Kind::Grid(Some(same))), size));
                }
                if cells.iter().all(|c| c.num().is_some()) {
                    return Ok((Some(Kind::Grid(None)), size));
                }
                return Err(unknown());
            }
            if i.iter().all(|x| x.num().is_some()) {
                let kind = if i.len() > 1 && all_same(i) { Kind::Same(literal(lang, &i[0]).unwrap()) } else { Kind::Numbers };
                return Ok((Some(kind), size));
            }
            // En C, un arreglo sin llenar es donde la función deja su respuesta.
            if all_same(i) && matches!(i[0], Value::Atom { .. }) {
                let zero = if matches!(&i[0], Value::Atom { v } if v == "True" || v == "true") { "true" } else { "0" };
                let zero = if lang == Lang::Python { literal(lang, &i[0]).unwrap_or("0".into()) } else { zero.into() };
                return Ok((Some(Kind::Same(zero)), size));
            }
            if i.iter().all(|x| matches!(x, Value::Str { .. })) {
                let kind = if all_same(i) { Kind::Same(literal(lang, &i[0]).unwrap()) } else { Kind::Words };
                return Ok((Some(kind), size));
            }
            match i.iter().map(fields).collect::<Option<Vec<_>>>() {
                Some(r) if !r[0].is_empty() && r.iter().all(|x| x.len() == r[0].len()) => {
                    let up = r.iter().all(|x| x.windows(2).all(|w| w[0] < w[1]));
                    (Some(Kind::Records(r[0].len(), up)), size)
                }
                _ => return Err(unknown()),
            }
        }
        Value::Map { i, .. } if i.is_empty() => (Some(Kind::Fixed("{}".into())), None),
        Value::Map { i, .. } => {
            let nodes: Vec<&Value> = i.iter().map(|(k, _)| k).collect();
            let mut g = Graph {
                text: matches!(nodes[0], Value::Str { .. }),
                weighted: false,
                weight_first: false,
                directed: true,
                shape: Shape::Lists,
            };
            let mut pairs = vec![];
            for (from, x) in i {
                match x {
                    Value::Seq { i, .. } => {
                        for x in i {
                            match x.items() {
                                Some([a, b]) => {
                                    g.weighted = true;
                                    g.weight_first = !nodes.contains(&a);
                                    pairs.push((from, if g.weight_first { b } else { a }));
                                }
                                Some(_) => return Err(unknown()),
                                None => pairs.push((from, x)),
                            }
                        }
                    }
                    Value::Map { i, .. } => {
                        g.shape = Shape::Maps;
                        g.weighted = true;
                        pairs.extend(i.iter().map(|(k, _)| (from, k)));
                    }
                    _ => return Err(unknown()),
                }
            }
            if !pairs.iter().all(|(_, b)| nodes.contains(b)) {
                return Err(unknown());
            }
            g.directed = !pairs.iter().all(|(a, b)| pairs.contains(&(b, a)));
            (Some(Kind::Graph(g)), Some(i.len()))
        }
        _ => return Err(unknown()),
    })
}

/// `numbers` son los otros números que recibe la función: entre ellos suele estar n.
fn edges(i: &[Value], numbers: &[i64]) -> Option<(Option<Kind>, Option<usize>)> {
    let r: Vec<Vec<i64>> = i.iter().map(fields).collect::<Option<_>>()?;
    let k = r[0].len();
    if !(2..=3).contains(&k) || r.iter().any(|x| x.len() != k) {
        return None;
    }
    let ends = |a: usize, b: usize| -> Option<usize> {
        let mut ids: Vec<i64> = r.iter().flat_map(|x| [x[a], x[b]]).collect();
        ids.sort();
        ids.dedup();
        // Nodos seguidos desde 0 (o desde 1).
        let compact = ids[0] <= 1 && ids.windows(2).all(|w| w[1] == w[0] + 1);
        compact.then(|| *ids.last().unwrap() as usize + 1)
    };
    // El peso va al final, o al principio si se ordena por él.
    let options: Vec<(Option<usize>, usize)> = if k == 2 {
        vec![(None, ends(0, 1)?)]
    } else {
        [ends(0, 1).map(|n| (Some(2), n)), ends(1, 2).map(|n| (Some(0), n))].into_iter().flatten().collect()
    };
    let (weight, n) = *options.iter().find(|o| numbers.contains(&(o.1 as i64))).or(options.first())?;
    Some((Some(Kind::Edges(k, weight)), Some(n)))
}

fn infer(lang: Lang, args: &[(String, Value)]) -> Result<(Vec<Param>, Option<usize>, bool), String> {
    let mut out = vec![];
    let mut size = None;
    let ints: Vec<i64> = args.iter().filter_map(|(_, v)| v.int()).collect();
    let mut links = None;
    for (n, v) in args {
        let (kind, len) = read(lang, n, v, &ints)?;
        if let (Some(Kind::Edges(..)), Value::Seq { len, .. }) = (&kind, v) {
            links = Some(*len as i64);
        }
        size = size.or(len);
        out.push(kind);
    }
    let lists: Vec<&Value> = args.iter().map(|(_, v)| v).filter(|v| matches!(v, Value::Seq { .. })).collect();
    let nodes: Vec<&Value> = args
        .iter()
        .filter_map(|(_, v)| if let Value::Map { i, .. } = v { Some(i.iter().map(|(k, _)| k)) } else { None })
        .flatten()
        .collect();
    let numbers = |v: &&Value| v.items().is_some_and(|i| i.len() >= 5 && i.iter().all(|x| x.num().is_some()));
    let sorted = lists.iter().filter(|v| numbers(v)).any(|v| {
        let n: Vec<f64> = v.items().unwrap().iter().filter_map(Value::num).collect();
        n.windows(2).all(|w| w[0] <= w[1]) && n.first() != n.last()
    });
    let mut used_n = size.is_some();
    let params = args
        .iter()
        .zip(out)
        .map(|((name, v), kind)| {
            if nodes.contains(&v) {
                return Param { name: name.clone(), kind: Kind::First, options: vec![] };
            }
            if let Some(kind) = kind {
                return Param { name: name.clone(), kind, options: vec![] };
            }
            let text = literal(lang, v).unwrap_or("0".into());
            let fixed = Kind::Fixed(text);
            let x = v.int();
            let inside = lists.iter().any(|l| l.items().is_some_and(|i| i.contains(v)));
            // «x» dentro de la única lista: se está buscando.
            let one = lists.len() == 1 && (name.len() == 1 || named(name, &["valor", "elem", "num", "dato"]));
            let searched = named(name, &["objetivo", "busc", "clave", "target", "key"]);
            let kind = match (x, size) {
                (Some(x), Some(s)) if links == Some(x) && x != s as i64 => Kind::EdgeCount,
                (Some(x), Some(s)) if x == s as i64 => Kind::Size(0),
                (Some(x), Some(s)) if x == s as i64 - 1 && x > 0 => Kind::Size(-1),
                (Some(_), Some(_)) if searched && !lists.is_empty() => Kind::Missing,
                (Some(x), Some(_)) if inside && one && x != 0 && x != 1 => Kind::Missing,
                (Some(x), None) if x > 0 && !used_n => Kind::Size(0),
                _ => fixed.clone(),
            };
            used_n |= kind.grows();
            let mut options = vec![Kind::Size(0), Kind::Size(-1), fixed];
            if kind == Kind::EdgeCount {
                options.push(Kind::EdgeCount);
            }
            if x != Some(0) {
                options.push(Kind::Fixed("0".into()));
            }
            if !lists.is_empty() {
                options.push(Kind::Missing);
            }
            Param { name: name.clone(), kind, options }
        })
        .collect();
    Ok((params, size, sorted))
}

/// Funciones del programa que se pueden medir, de la más importante a la menos.
/// Si no hay ninguna, explica por qué.
pub fn targets(program: &Program, src: &str, trace: &Trace) -> Result<Vec<Target>, String> {
    let lang = program.lang;
    // Quien llama desde aquí es el programa principal.
    let main = if lang == Lang::C { 2 } else { 1 };
    let mut found: Vec<(bool, Target)> = vec![];
    let mut seen = vec![];
    let mut why = None;
    for (i, s) in trace.steps.iter().enumerate().filter(|(_, s)| s.event == Event::Call) {
        let depth = s.frames.len() - 1;
        let Some(f) = trace.frame(i, depth) else { continue };
        if seen.contains(&f.name) || (lang == Lang::C && f.name == "main") || f.name.starts_with("__") {
            continue;
        }
        seen.push(f.name.clone());
        let steps = trace.steps[i..].iter().take_while(|x| x.frames.len() > depth).filter(|x| x.event == Event::Line).count();
        let args: Vec<_> = f.vars.iter().take(f.args).map(|(n, id)| (n.clone(), trace.values[*id].clone())).collect();
        // `insertar(None, 50)`: arma una estructura de a poco; un número grande no la hace crecer.
        let empty = args.iter().any(|(_, v)| matches!(v, Value::Atom { v } if v == "None" || v == "NULL"));
        match infer(lang, &args) {
            Ok((params, ..)) if empty && params.iter().all(|p| matches!(p.kind, Kind::Size(_)) || !p.kind.grows()) => {}
            Ok((params, size, sorted)) => {
                let consts = if lang == Lang::C { constants(program, src, size) } else { vec![] };
                let t = Target { func: f.name.clone(), params, consts, steps, sorted };
                if t.grows() {
                    found.push((depth == main, t));
                }
            }
            Err(e) => {
                why.get_or_insert(e);
            }
        }
    }
    if found.is_empty() {
        return Err(match why {
            Some(w) => format!("{w}. Escribe una función que reciba los datos en una lista y haga todo el trabajo, y llámala desde el programa."),
            None if seen.is_empty() => {
                "Para medir, el algoritmo debe estar en una función que reciba sus datos, como ordenar(lista).".into()
            }
            None => "Ninguna función recibe datos que puedan crecer. Pásale la lista o el tamaño como parámetro.".into(),
        });
    }
    found.sort_by_key(|(top, t)| (!top, std::cmp::Reverse(t.steps)));
    Ok(found.into_iter().map(|f| f.1).collect())
}

/// `#define N 4` que se usa en algún lugar además de main.
fn constants(p: &Program, src: &str, size: Option<usize>) -> Vec<Param> {
    let rest = without_main(p, src, "");
    p.blocks
        .iter()
        .filter_map(|b| match &b.parts[..] {
            [Part::Word("constante"), Part::Expr { text: name, .. }, _, Part::Expr { text: v, .. }] => {
                let v: i64 = v.parse().ok()?;
                let uses = rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| w == name).count();
                if uses < 2 {
                    return None;
                }
                let fixed = Kind::Fixed(v.to_string());
                let kind = if size == Some(v as usize) || size.is_none() { Kind::Size(0) } else { fixed.clone() };
                Some(Param { name: name.clone(), kind, options: vec![Kind::Size(0), fixed] })
            }
            _ => None,
        })
        .collect()
}

fn without_main(p: &Program, src: &str, instead: &str) -> String {
    let main = p.blocks.iter().find(|b| {
        b.category == Category::Function && matches!(&b.sections[0].header[1], Part::Expr { text, .. } if text == "main")
    });
    match main {
        Some(b) => format!("{}{instead}{}", &src[..b.range.start], &src[b.range.end..]),
        None => format!("{src}\n{instead}"),
    }
}

// ---- Fabricar ----

/// Números al azar que siempre salen iguales para la misma semilla.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn numbers(d: &mut Dice, n: usize, order: Order) -> Vec<i64> {
    // Sin repetidos mientras se pueda: la mezcla de 1, 3, 5…
    let mut v: Vec<i64> = (0..n).map(|k| (k * 2 + 1 + d.below(2)) as i64).collect();
    match order {
        Order::Sorted => {}
        Order::Reversed => v.reverse(),
        Order::Random => {
            for k in (1..n).rev() {
                v.swap(k, d.below(k + 1));
            }
        }
    }
    v
}

fn links(d: &mut Dice, n: usize) -> Vec<(usize, usize, usize)> {
    let mut out: Vec<(usize, usize, usize)> = vec![];
    // Primero un camino que llega a todos; luego atajos.
    for k in 1..n {
        out.push((d.below(k), k, 1 + d.below(20)));
    }
    for _ in 0..n {
        let (a, b) = (d.below(n), d.below(n));
        if a != b && !out.iter().rev().take(200).any(|e| (e.0, e.1) == (a, b) || (e.1, e.0) == (a, b)) {
            out.push((a, b, 1 + d.below(20)));
        }
    }
    out
}

fn join<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    let mut s = String::new();
    for (i, x) in v.into_iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(&x.to_string());
    }
    s
}

/// El dato escrito en el lenguaje. En C, lo que va después del `=`.
fn write(lang: Lang, k: &Kind, n: usize, seed: u64, order: Order) -> String {
    let d = &mut Dice(seed.wrapping_mul(7919) + n as u64);
    let (open, close) = if lang == Lang::C { ("{", "}") } else { ("[", "]") };
    let list = |s: String| format!("{open}{s}{close}");
    match k {
        Kind::Size(o) => (n as i64 + o).max(0).to_string(),
        Kind::Fixed(v) => v.clone(),
        Kind::Missing => "-1".into(),
        Kind::Numbers => list(join(numbers(d, n, order))),
        Kind::Same(v) => list(join((0..n).map(|_| v))),
        Kind::Text(a) => format!("\"{}\"", (0..n).map(|_| a[d.below(a.len())]).collect::<String>()),
        Kind::Words => list(join((0..n).map(|_| format!("\"{}\"", (0..5).map(|_| (b'a' + d.below(26) as u8) as char).collect::<String>())))),
        Kind::Records(f, up) => {
            let first = numbers(d, n, order);
            list(join(first.iter().map(|x| {
                let mut last = *x;
                let r: Vec<i64> = (0..*f)
                    .map(|i| {
                        if i > 0 {
                            last = if *up { last + 1 + d.below(12) as i64 } else { 1 + d.below(2 * n + 2) as i64 };
                        }
                        last
                    })
                    .collect();
                if lang == Lang::C { format!("{{{}}}", join(r)) } else { format!("({}{})", join(&r), if *f == 1 { "," } else { "" }) }
            })))
        }
        Kind::Grid(same) => list(join((0..n).map(|_| {
            let row = (0..n).map(|_| same.clone().unwrap_or_else(|| (1 + d.below(99)).to_string()));
            list(join(row.collect::<Vec<_>>()))
        }))),
        Kind::Edges(f, w) => {
            let e = links(d, n);
            list(join(e.iter().map(|(a, b, p)| {
                let r = match (f, w) {
                    (2, _) => vec![a, b],
                    (_, Some(0)) => vec![p, a, b],
                    _ => vec![a, b, p],
                };
                if lang == Lang::C { format!("{{{}}}", join(r)) } else { format!("({})", join(r)) }
            })))
        }
        Kind::Graph(g) => graph(lang, g, n, d),
        Kind::EdgeCount => links(d, n).len().to_string(),
        Kind::First => "0".into(),
    }
}

fn node(g: &Graph, k: usize) -> String {
    if !g.text {
        return k.to_string();
    }
    // A, B… Z y después A1, B1…
    let letter = (b'A' + (k % 26) as u8) as char;
    if k < 26 { format!("\"{letter}\"") } else { format!("\"{letter}{}\"", k / 26) }
}

fn graph(lang: Lang, g: &Graph, n: usize, d: &mut Dice) -> String {
    let mut near: Vec<Vec<(usize, usize)>> = vec![vec![]; n];
    for (a, b, w) in links(d, n) {
        near[a].push((b, w));
        if !g.directed {
            near[b].push((a, w));
        }
    }
    if g.shape == Shape::Matrix {
        let (o, c) = if lang == Lang::C { ("{", "}") } else { ("[", "]") };
        let rows = near.iter().map(|r| {
            let mut row = vec![0; n];
            r.iter().for_each(|(b, w)| row[*b] = if g.weighted { *w } else { 1 });
            format!("{o}{}{c}", join(row))
        });
        return format!("{o}{}{c}", join(rows.collect::<Vec<_>>()));
    }
    let row = |r: &Vec<(usize, usize)>| {
        let items = r.iter().map(|(b, w)| match (g.shape, g.weighted, g.weight_first) {
            (Shape::Maps, ..) => format!("{}: {w}", node(g, *b)),
            (_, false, _) => node(g, *b),
            (_, _, true) => format!("({w}, {})", node(g, *b)),
            _ => format!("({}, {w})", node(g, *b)),
        });
        let s = join(items.collect::<Vec<_>>());
        if g.shape == Shape::Maps { format!("{{{s}}}") } else { format!("[{s}]") }
    };
    if g.shape == Shape::Rows {
        return format!("[{}]", join(near.iter().map(row).collect::<Vec<_>>()));
    }
    format!("{{{}}}", join(near.iter().enumerate().map(|(k, r)| format!("{}: {}", node(g, k), row(r))).collect::<Vec<_>>()))
}

/// El programa del usuario, pero llamando a la función con datos de tamaño n.
pub fn program(p: &Program, src: &str, t: &Target, n: usize, seed: u64, order: Order) -> Result<String, String> {
    let lang = p.lang;
    let mut setup = vec![];
    let mut args = vec![];
    let graph = t.params.iter().find_map(|p| if let Kind::Graph(g) = &p.kind { Some(*g) } else { None });
    if lang == Lang::Python {
        for a in &t.params {
            match &a.kind {
                Kind::Size(_) | Kind::Fixed(_) | Kind::Missing | Kind::EdgeCount => args.push(write(lang, &a.kind, n, seed, order)),
                Kind::First => args.push(graph.map_or("0".into(), |g| node(&g, 0))),
                k => {
                    setup.push(format!("{} = {}", a.name, write(lang, k, n, seed, order)));
                    args.push(a.name.clone());
                }
            }
        }
        let call = format!("{}({})", t.func, args.join(", "));
        return Ok(format!("{}\n{}\n{call}\n", definitions(p, src, t), setup.join("\n")));
    }
    let sigs = c::functions(src).map_err(|e| e.to_string())?;
    let sig = sigs.iter().find(|s| s.name == t.func).ok_or("No encontré la función")?;
    for (a, ty) in t.params.iter().zip(&sig.params) {
        let v = write(lang, &a.kind, n, seed, order);
        match &a.kind {
            Kind::Size(_) | Kind::Fixed(_) | Kind::Missing | Kind::EdgeCount | Kind::First => args.push(v),
            Kind::Text(_) => {
                setup.push(format!("char {}[] = {v};", a.name));
                args.push(a.name.clone());
            }
            k => {
                let Some(elem) = &ty.elem else {
                    return Err(format!("No sé fabricar datos para «{}», de tipo «{}»", a.name, ty.text));
                };
                let dims = if matches!(k, Kind::Grid(_)) || matches!(k, Kind::Graph(g) if g.shape == Shape::Matrix) {
                    if !ty.rows {
                        return Err(format!("«{}» debe declararse como {elem} {}[N][N] para poder medirla", a.name, a.name));
                    }
                    format!("[{n}][{n}]")
                } else {
                    format!("[{}]", n.max(1))
                };
                setup.push(format!("{elem} {}{} = {v};", a.name, if matches!(k, Kind::Edges(..)) { "[]".into() } else { dims }));
                args.push(a.name.clone());
            }
        }
    }
    let main = format!("int main(void) {{\n    {}\n    {}({});\n    return 0;\n}}", setup.join("\n    "), t.func, args.join(", "));
    let mut out = without_main(p, src, &main);
    // Los #define van antes que main: cambiar su valor no mueve nada importante.
    for a in &t.consts {
        let v = write(lang, &a.kind, n, seed, order);
        out = out
            .lines()
            .map(|l| {
                let mut w = l.split_whitespace();
                let mine = w.next() == Some("#define") && w.next() == Some(a.name.as_str());
                if mine { format!("#define {} {v}", a.name) } else { l.to_string() }
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    Ok(out)
}

/// Funciones, clases, importaciones y constantes; sin lo que ejecuta el programa.
fn definitions(p: &Program, src: &str, t: &Target) -> String {
    let names: Vec<&str> = p
        .blocks
        .iter()
        .filter_map(|b| match b.sections.first().map(|s| &s.header[..]) {
            Some([_, Part::Expr { text, .. }, ..]) if matches!(b.category, Category::Function | Category::Structure) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let calls = |text: &str| {
        let words = text.split(|c: char| !(c.is_alphanumeric() || c == '_'));
        words.into_iter().any(|w| w == "input" || w == "print" || names.contains(&w))
    };
    // Un dato global solo hace falta si alguna función lo usa.
    let used = |name: &str| {
        let bodies = p.blocks.iter().filter(|b| matches!(b.category, Category::Function | Category::Structure));
        bodies.map(|b| &src[b.range.clone()]).any(|b| b.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == name))
    };
    p.blocks
        .iter()
        .filter(|b| match b.category {
            Category::Function | Category::Structure => true,
            Category::Data => match &b.parts[..] {
                [Part::Expr { text, .. }, Part::Word("="), _] => !t.params.iter().any(|p| p.name == *text) && used(text) && !calls(&src[b.range.clone()]),
                _ => false,
            },
            _ => false,
        })
        .map(|b| match b.category {
            // Puede depender de otro dato que se quedó por fuera.
            Category::Data => format!("try:\n    {}\nexcept NameError:\n    pass", &src[b.range.clone()]),
            _ => src[b.range.clone()].to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Llamadas que trabajan por dentro y que al contar líneas valen un solo paso.
pub fn hidden_work(p: &Program, src: &str) -> Vec<&'static str> {
    const PYTHON: &[&str] = &[
        "sorted(", ".sort(", "heappush(", "heappop(", "heapify(", "min(", "max(", "sum(", ".index(", ".count(", ".insert(", ".pop(0)",
        ".reverse(", "reversed(", ".join(",
    ];
    const C: &[&str] = &["qsort(", "bsearch(", "strlen(", "strcpy(", "strcat(", "strcmp(", "memcpy(", "memset(", "calloc(", "realloc("];
    let bodies: Vec<&str> = p.blocks.iter().filter(|b| b.category == Category::Function).map(|b| &src[b.range.clone()]).collect();
    let used = |w: &&str| {
        bodies.iter().any(|b| {
            b.match_indices(w).any(|(i, _)| w.starts_with('.') || !b[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_'))
        })
    };
    // `max(a, b)` con dos números no recorre nada, pero `max(lista)` sí.
    let list = if p.lang == Lang::C { C } else { PYTHON };
    list.iter().filter(|w| used(w)).copied().collect()
}
