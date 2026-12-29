//! Árboles, listas enlazadas (objetos con enlaces) y montículos guardados en listas.

use super::*;
use eframe::egui::{pos2, vec2, Shape};
use std::collections::HashMap;

pub struct Nodes;
pub struct Heap;

const LEFT: &[&str] = &["izq", "izquierda", "izquierdo", "left", "l"];
const RIGHT: &[&str] = &["der", "derecha", "derecho", "right", "r"];
const NEXT: &[&str] = &["sig", "siguiente", "next", "prox", "proximo", "próximo"];
/// Un árbol que guarda alturas es un AVL: importa su equilibrio.
const HEIGHT: &[&str] = &["altura", "alto", "height", "h", "fe", "factor", "equilibrio", "balance"];
const MANY: &[&str] = &["hijos", "children"];

struct Node {
    /// Identifica al mismo nodo entre un paso y el siguiente.
    key: u64,
    label: String,
    kids: Vec<Option<usize>>,
    /// Número que lo acompaña y si es un problema: el equilibrio de un AVL.
    tag: Option<(String, bool)>,
    /// Se pinta distinto: representa a su grupo.
    chief: bool,
}

impl Node {
    fn new(key: u64, label: String, kids: Vec<Option<usize>>) -> Node {
        Node { key, label, kids, tag: None, chief: false }
    }
}

struct Linked {
    nodes: Vec<Node>,
    chain: bool,
    /// La lista vuelve a un nodo anterior.
    cycle: bool,
}

fn field<'a>(f: &'a [(String, Value)], names: &[&str]) -> Option<&'a Value> {
    f.iter().find(|(k, _)| names.contains(&k.trim_start_matches('_').to_lowercase().as_str())).map(|(_, v)| v)
}

fn is_node(v: &Value) -> bool {
    let Value::Obj { f, .. } = v else { return false };
    (field(f, LEFT).is_some() && field(f, RIGHT).is_some())
        || field(f, NEXT).is_some()
        || matches!(field(f, MANY), Some(Value::Seq { .. }))
}

fn read(v: &Value) -> Option<Linked> {
    let root = if is_node(v) {
        v
    } else {
        // Una clase «Arbol» o «Lista» que guarda el primer nodo.
        let Value::Obj { f, .. } = v else { return None };
        f.iter().map(|(_, x)| x).find(|x| is_node(x))?
    };
    let mut l = Linked { nodes: vec![], chain: false, cycle: false };
    add(root, &mut l);
    let Value::Obj { f, .. } = root else { return None };
    if !l.chain && field(f, HEIGHT).is_some() {
        balance(&mut l.nodes, 0, 0);
    }
    Some(l)
}

/// Altura de cada rama, y en cada nodo la diferencia entre sus dos lados.
fn balance(nodes: &mut [Node], n: usize, level: usize) -> i64 {
    let kids = nodes[n].kids.clone();
    if level > 60 || kids.len() != 2 {
        return 1;
    }
    let mut h = [0, 0];
    for (k, x) in kids.iter().enumerate() {
        h[k] = x.map_or(0, |x| balance(nodes, x, level + 1));
    }
    let d = h[0] - h[1];
    nodes[n].tag = Some((if d > 0 { format!("+{d}") } else { d.to_string().replace('-', "−") }, d.abs() > 1));
    1 + h[0].max(h[1])
}

fn add(v: &Value, l: &mut Linked) -> Option<usize> {
    let Value::Obj { id, f, .. } = v else {
        l.cycle |= matches!(v, Value::Ref { .. });
        return None;
    };
    let n = l.nodes.len();
    l.nodes.push(Node::new(*id as u64, v.object_label(), vec![]));
    let kids = if let (Some(a), Some(b)) = (field(f, LEFT), field(f, RIGHT)) {
        vec![add(a, l), add(b, l)]
    } else if let Some(x) = field(f, NEXT) {
        l.chain = true;
        vec![add(x, l)]
    } else if let Some(Value::Seq { i, .. }) = field(f, MANY) {
        i.iter().map(|x| add(x, l)).filter(Option::is_some).collect()
    } else {
        vec![]
    };
    l.nodes[n].kids = kids;
    Some(n)
}

/// Una lista enlazada como (identificador, dato). `None` si es un árbol u otra cosa.
pub fn read_chain(v: &Value) -> Option<Vec<(u64, String)>> {
    read(v).filter(|l| l.chain).map(|l| l.nodes.into_iter().map(|n| (n.key, n.label)).collect())
}

pub fn is_chain(v: &Value) -> bool {
    read(v).is_some_and(|l| l.chain)
}

/// Identificadores de todos los nodos que se ven al dibujar este valor.
pub fn node_ids(v: &Value) -> Vec<u32> {
    // Una tabla hash o un arreglo de listas contiene los nodos de todas.
    if let Value::Seq { i, .. } = v {
        return i.iter().filter(|x| matches!(x, Value::Obj { .. })).flat_map(node_ids).collect();
    }
    read(v).map(|l| l.nodes.iter().map(|n| n.key as u32).collect()).unwrap_or_default()
}

/// Variables de la función activa que apuntan a cada nodo: «actual», «raiz»…
pub fn pointers(v: &VarView) -> HashMap<u64, String> {
    let mut out: HashMap<u64, String> = HashMap::new();
    for (name, x) in v.scope(v.step) {
        if let Value::Obj { id, .. } = x {
            let s = out.entry(*id as u64).or_default();
            if !s.is_empty() {
                s.push_str(", ");
            }
            s.push_str(name);
        }
    }
    out
}

impl Visualizer for Nodes {
    fn name(&self) -> &'static str {
        "Nodos"
    }
    fn score(&self, _: &str, v: &Value) -> u8 {
        if read(v).is_some() { 90 } else { 0 }
    }
    fn draw(&self, ui: &mut Ui, v: &VarView) {
        let Some(now) = read(v.value) else { return };
        let before = v.before.and_then(read);
        if now.chain {
            chain(ui, v, &now, before.as_ref());
        } else {
            tree(ui, v, &now.nodes, before.map(|b| b.nodes).as_deref(), &pointers(v), &HashMap::new());
            if now.nodes[0].tag.is_some() {
                note(ui, v, "Junto a cada nodo: altura de su izquierda menos la de su derecha. Más de 1 pide una rotación.");
            }
        }
    }
}

fn note(ui: &mut Ui, v: &VarView, text: &str) {
    let text = egui::RichText::new(text).size(11.5 * v.scale).color(v.theme.texto_suave);
    ui.add(egui::Label::new(text).wrap());
}

fn positions(ui: &Ui, v: &VarView, nodes: &[Node]) -> (Vec<Pos2>, egui::Vec2, f32) {
    let font = v.font(13.0);
    let radius = nodes.iter().map(|n| text_width(ui, &n.label, &font) / 2.0 + 6.0).fold(15.0 * v.scale, f32::max).min(40.0 * v.scale);
    let kids: Vec<_> = nodes.iter().map(|n| n.kids.clone()).collect();
    let widths = vec![radius * 2.0; nodes.len()];
    let inner: Vec<usize> = kids.iter().flatten().flatten().copied().collect();
    let roots: Vec<usize> = (0..nodes.len()).filter(|n| !inner.contains(n)).collect();
    let gap = if nodes.iter().any(|n| n.tag.is_some()) { 20.0 } else { 7.0 };
    let (at, w) = tidy::layout(&roots, &kids, &widths, gap * v.scale);
    let row = radius * 2.0 + 26.0 * v.scale;
    let top = radius + 16.0 * v.scale;
    let depth = at.iter().map(|a| a.1).max().unwrap_or(0);
    let pos = at.iter().map(|(x, l)| pos2(*x + 4.0, top + *l as f32 * row)).collect();
    (pos, vec2(w + 8.0 + if gap > 7.0 { 18.0 } else { 0.0 }, top + depth as f32 * row + radius + 4.0), radius)
}

fn tree(
    ui: &mut Ui,
    v: &VarView,
    nodes: &[Node],
    before: Option<&[Node]>,
    names: &HashMap<u64, String>,
    access: &HashMap<u64, bool>,
) {
    let t = v.theme;
    // En la vista «Ver» el árbol crece hasta aprovechar el espacio.
    let grown;
    let mut v = v;
    if v.stage {
        let (_, full, _) = positions(ui, v, nodes);
        let room = vec2(ui.available_width() * 0.94, ui.clip_rect().height() * 0.56);
        let k = (room.x / full.x).min(room.y / full.y).clamp(1.0, 1.7);
        grown = VarView { scale: v.scale * k, accesses: v.accesses.clone(), ..*v };
        v = &grown;
    }
    let (now, size, radius) = positions(ui, v, nodes);
    let old: HashMap<u64, (Pos2, &str)> = before
        .map(|b| {
            let p = positions(ui, v, b).0;
            b.iter().zip(p).map(|(n, p)| (n.key, (p, n.label.as_str()))).collect()
        })
        .unwrap_or_default();
    let draw = |ui: &mut Ui| {
        let extra = ((ui.available_width() - size.x) / 2.0).max(0.0);
        let (p, o) = canvas(ui, size + vec2(extra, 0.0));
        let o = o.to_vec2() + vec2(extra, 0.0);
        let at: Vec<Pos2> = nodes
            .iter()
            .zip(&now)
            .map(|(n, to)| old.get(&n.key).map_or(*to, |(from, _)| from.lerp(*to, v.t)) + o)
            .collect();
        for (a, n) in nodes.iter().enumerate() {
            for b in n.kids.iter().flatten() {
                // Un enlace nuevo se dibuja creciendo desde el padre.
                let fresh = before.is_some() && !old.contains_key(&nodes[*b].key);
                let end = if fresh { at[a].lerp(at[*b], v.t) } else { at[*b] };
                p.line_segment([at[a], end], (1.5, Color32::from(t.texto_suave)));
            }
        }
        for (n, c) in nodes.iter().zip(&at) {
            let fresh = before.is_some() && !old.contains_key(&n.key);
            let changed = old.get(&n.key).is_some_and(|(_, l)| *l != n.label);
            let r = if fresh { radius * (0.3 + 0.7 * v.t) } else { radius };
            let name = names.get(&n.key);
            let fill = if fresh || changed {
                t.cambia.into()
            } else if n.chief {
                mix(t.casilla, t.visitado, 0.55)
            } else {
                Color32::from(t.casilla)
            };
            let ring: (f32, Color32) = match (access.get(&n.key), name) {
                (Some(true), _) | (None, Some(_)) => (3.0, t.acento.into()),
                (Some(false), _) => (3.0, t.lee.into()),
                _ => (1.5, t.texto_suave.into()),
            };
            p.circle_filled(*c, r, fill);
            p.circle_stroke(*c, r, ring);
            let ink = if fresh || changed { Color32::from_rgb(28, 22, 8) } else { t.texto.into() };
            p.text(*c, Align2::CENTER_CENTER, &n.label, v.font(13.0), ink);
            if let Some((tag, bad)) = &n.tag {
                let ink = if *bad { t.error } else { t.texto_suave };
                p.text(*c + vec2(r + 3.0, -r * 0.55), Align2::LEFT_CENTER, tag, v.font(if *bad { 13.0 } else { 11.0 }), ink.into());
            }
            if let Some(s) = name {
                p.text(*c - vec2(0.0, r + 1.0), Align2::CENTER_BOTTOM, s, v.font(11.0), t.acento.into());
            }
        }
    };
    egui::ScrollArea::horizontal().id_salt(("arbol", v.name, v.depth)).show(ui, draw);
}

fn chain(ui: &mut Ui, v: &VarView, l: &Linked, before: Option<&Linked>) {
    let t = v.theme;
    let font = v.font(13.0);
    let names = pointers(v);
    let small = v.font(11.0);
    let w = l
        .nodes
        .iter()
        .map(|n| {
            let name = names.get(&n.key).map_or(0.0, |s| text_width(ui, s, &small));
            (text_width(ui, &n.label, &font) + 16.0).max(name)
        })
        .fold(34.0 * v.scale, f32::max);
    let link = 26.0 * v.scale;
    let (h, top, row) = (28.0 * v.scale, 15.0 * v.scale, 50.0 * v.scale);
    let per_row = (((ui.available_width() - 24.0) / (w + link)) as usize).max(1);
    let spot = |n: usize| pos2((n % per_row) as f32 * (w + link), top + (n / per_row) as f32 * row);
    let old: HashMap<u64, usize> =
        before.map(|b| b.nodes.iter().enumerate().map(|(i, n)| (n.key, i)).collect()).unwrap_or_default();
    let rows = (l.nodes.len() + 1).div_ceil(per_row);
    let (p, o) = canvas(ui, vec2(ui.available_width(), rows as f32 * row));
    for (i, n) in l.nodes.iter().enumerate() {
        let to = spot(i);
        let at = old.get(&n.key).map_or(to, |j| spot(*j).lerp(to, v.t)) + o.to_vec2();
        let fresh = before.is_some() && !old.contains_key(&n.key);
        let r = Rect::from_min_size(at, vec2(w, h));
        let mut style = CellStyle::new(t, fresh, None);
        let name = names.get(&n.key);
        style.outline = name.map(|_| t.acento.into());
        paint_cell(&p, r, &n.label, font.clone(), &style);
        if let Some(s) = name {
            p.text(r.center_top() - vec2(0.0, 1.0), Align2::CENTER_BOTTOM, s, v.font(11.0), t.acento.into());
        }
        let (a, b) = (r.right_center() + vec2(2.0, 0.0), r.right_center() + vec2(link - 3.0, 0.0));
        let c = Color32::from(t.texto_suave);
        if i + 1 == l.nodes.len() {
            let end = if l.cycle { "↺" } else { "∅" };
            p.text(a + vec2(4.0, 0.0), Align2::LEFT_CENTER, end, v.font(14.0), c);
        } else {
            p.line_segment([a, b - vec2(4.0, 0.0)], (1.5, c));
            p.add(Shape::convex_polygon(vec![b, b - vec2(7.0, 4.0), b - vec2(7.0, -4.0)], c, egui::Stroke::NONE));
        }
    }
}

/// Conjuntos disjuntos: una lista en la que cada quien dice quién es su padre.
pub struct Sets;

const PARENT: &[&str] = &["padre", "parent", "repres", "conjunto", "dsu", "lider", "líder", "jefe"];

fn is_parent(name: &str) -> bool {
    let l = name.to_lowercase();
    PARENT.iter().any(|w| l.contains(w))
}

/// (nombre de cada elemento, su padre). Sin padre, o si es él mismo, representa al grupo.
fn sets(v: &Value) -> Option<Vec<(String, Option<usize>)>> {
    let out: Vec<(String, Option<usize>)> = match v {
        Value::Seq { t, i, .. } if t == "list" => i
            .iter()
            .enumerate()
            .map(|(k, x)| {
                let up = match x {
                    Value::Atom { v } if v == "?" || v == "None" => None,
                    x => usize::try_from(x.int()?).ok(),
                };
                Some((k.to_string(), up.filter(|u| *u != k)))
            })
            .collect::<Option<_>>()?,
        Value::Map { i, .. } => i
            .iter()
            .map(|(k, x)| {
                let up = i.iter().position(|(q, _)| q == x);
                (up.is_some() || matches!(x, Value::Atom { v } if v == "None")).then(|| (k.text_max(8), up.filter(|_| k != x)))
            })
            .collect::<Option<_>>()?,
        _ => return None,
    };
    let n = out.len();
    if !(2..=40).contains(&n) || out.iter().any(|(_, u)| u.is_some_and(|u| u >= n)) {
        return None;
    }
    // Todos deben llegar a un representante.
    for k in 0..n {
        let (mut x, mut left) = (k, n);
        while let Some(u) = out[x].1 {
            x = u;
            left = left.checked_sub(1)?;
        }
    }
    Some(out)
}

/// La lista, sola o dentro de un objeto como `Conjuntos(padre=[…], rango=[…])`.
fn parents(v: &Value) -> Option<&Value> {
    match v {
        Value::Obj { f, .. } => f.iter().find(|(k, x)| is_parent(k) && sets(x).is_some()).map(|(_, x)| x),
        v => Some(v),
    }
}

impl Visualizer for Sets {
    fn name(&self) -> &'static str {
        "Conjuntos"
    }
    fn score(&self, name: &str, v: &Value) -> u8 {
        let object = matches!(v, Value::Obj { .. });
        match parents(v).and_then(sets) {
            Some(_) if object || is_parent(name) => 84,
            Some(s) if s.iter().any(|x| x.1.is_some()) => 4,
            _ => 0,
        }
    }
    fn draw(&self, ui: &mut Ui, v: &VarView) {
        let nodes = |v: &Value| -> Option<Vec<Node>> {
            let s = parents(v).and_then(sets)?;
            let kids = |k: usize| (0..s.len()).filter(|x| s[*x].1 == Some(k)).map(Some).collect();
            Some(s.iter().enumerate().map(|(k, x)| Node { chief: x.1.is_none(), ..Node::new(k as u64, x.0.clone(), kids(k)) }).collect())
        };
        let Some(now) = nodes(v.value) else { return };
        let before = v.before.and_then(nodes);
        let find = |x: &Value| now.iter().find(|n| n.label == x.text_max(8)).map(|n| n.key);
        let (mut names, mut access): (HashMap<u64, String>, _) = (HashMap::new(), HashMap::new());
        for (n, i) in v.pointers(0) {
            if let Some(k) = find(&Value::Num { v: i.to_string() }) {
                let s = names.entry(k).or_default();
                if !s.is_empty() {
                    s.push_str(", ");
                }
                s.push_str(&n);
            }
        }
        for (idx, write) in v.current() {
            if let Some(k) = find(&idx[0]) {
                *access.entry(k).or_insert(write) |= write;
            }
        }
        tree(ui, v, &now, before.as_deref(), &names, &access);
        let groups = now.iter().filter(|n| n.chief).count();
        let text = if groups == 1 { "1 conjunto".to_string() } else { format!("{groups} conjuntos") };
        note(ui, v, &format!("{text}. En verde, quien representa a cada uno."));
    }
}

impl Visualizer for Heap {
    fn name(&self) -> &'static str {
        "Montículo"
    }
    fn score(&self, name: &str, v: &Value) -> u8 {
        let Some(i) = v.items() else { return 0 };
        if i.is_empty() || i.len() > 63 || !matches!(v, Value::Seq { t, .. } if t == "list") {
            return 0;
        }
        let n = name.to_lowercase();
        if ["heap", "montic", "montíc"].iter().any(|k| n.contains(k)) { 85 } else { 10 }
    }
    fn draw(&self, ui: &mut Ui, v: &VarView) {
        let Some(items) = v.value.items() else { return };
        let old = v.before.and_then(Value::items);
        // Cada valor conserva su identidad al intercambiarse, y así se ve moverse.
        let nodes = |items: &[Value], key: &dyn Fn(usize) -> u64| -> Vec<Node> {
            let kid = |k: usize| (k < items.len()).then_some(k);
            (0..items.len())
                .map(|i| Node::new(key(i), items[i].text_max(8), vec![kid(2 * i + 1), kid(2 * i + 2)]))
                .collect()
        };
        let from = moves(old, items);
        let key = |i: usize| from[i].unwrap_or(i) as u64;
        let now = nodes(items, &key);
        let before = old.map(|b| nodes(b, &|i| i as u64));
        let (mut names, mut access) = (HashMap::new(), HashMap::new());
        for (n, i) in v.pointers(0) {
            if let Some(i) = usize::try_from(i).ok().filter(|i| *i < items.len()) {
                let s: &mut String = names.entry(key(i)).or_default();
                if !s.is_empty() {
                    s.push(' ');
                }
                s.push_str(&n);
            }
        }
        for (idx, write) in v.current() {
            if let Some(i) = crate::doc::hints::position(&idx[0], items.len()) {
                *access.entry(key(i)).or_insert(write) |= write;
            }
        }
        tree(ui, v, &now, before.as_deref(), &names, &access);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::run_blocking;

    fn last(src: &str, name: &str) -> Value {
        let (t, _) = run_blocking(crate::lang::Lang::Python, src, &[]);
        t.lookup(t.steps.len() - 1, name).unwrap().clone()
    }

    #[test]
    fn conjuntos_disjuntos() {
        let list = |s: &str| last(&format!("padre = {s}\n"), "padre");
        let up = |v: &Value| sets(v).map(|s| s.iter().map(|x| x.1).collect::<Vec<_>>());
        assert_eq!(up(&list("[0, 0, 1, 3]")), Some(vec![None, Some(0), Some(1), None]));
        assert_eq!(up(&list("[1, 0]")), None, "nadie representa al grupo");
        assert_eq!(up(&list("[0, 9]")), None);
        assert_eq!(up(&list("{'A': 'A', 'B': 'A'}")), Some(vec![None, Some(0)]));
        assert_eq!(Sets.score("padre", &list("[0, 1, 2]")), 84);
        assert_eq!(Sets.score("lista", &list("[7, 2, 9]")), 0);
        let class = "class C:\n    def __init__(s): s.padre = [0, 0]; s.rango = [1, 0]\nc = C()\n";
        assert_eq!(Sets.score("c", &last(class, "c")), 84);
    }

    #[test]
    fn equilibrio_de_un_avl() {
        let src = "class N:\n    def __init__(s, v, a=None, b=None):\n        s.valor, s.altura, s.izq, s.der = v, 0, a, b\nx = N(1, None, N(2, None, N(3)))\n";
        let l = read(&last(src, "x")).unwrap();
        let tags: Vec<_> = l.nodes.iter().map(|n| n.tag.clone().unwrap()).collect();
        assert_eq!(tags, [("−2".to_string(), true), ("−1".into(), false), ("0".into(), false)]);
    }

    #[test]
    fn reconoce_estructuras() {
        let tree = "class N:\n    def __init__(s, v, a=None, b=None):\n        s.valor, s.izq, s.der = v, a, b\nclass A:\n    def __init__(s): s.raiz = N(5, None, N(8))\nx = A()\ny = N(1)\n";
        let l = read(&last(tree, "x")).unwrap();
        assert_eq!(l.nodes.iter().map(|n| n.label.as_str()).collect::<Vec<_>>(), ["5", "8"]);
        assert_eq!(l.nodes[0].kids, [None, Some(1)]);
        assert!(!l.chain && Nodes.score("y", &last(tree, "y")) == 90);
        let ring = "class N: pass\na = N(); b = N()\na.dato, a.sig = 1, b\nb.dato, b.sig = 2, a\n";
        let l = read(&last(ring, "a")).unwrap();
        assert!(l.chain && l.cycle && l.nodes.len() == 2);
        assert!(read(&last("class P:\n    def __init__(s): s.x = 1\np = P()", "p")).is_none());
    }
}
