//! Árboles, listas enlazadas (objetos con enlaces) y montículos guardados en listas.

use super::*;
use eframe::egui::{pos2, vec2, Shape};
use std::collections::HashMap;

pub struct Nodes;
pub struct Heap;

const LEFT: &[&str] = &["izq", "izquierda", "izquierdo", "left", "l"];
const RIGHT: &[&str] = &["der", "derecha", "derecho", "right", "r"];
const NEXT: &[&str] = &["sig", "siguiente", "next", "prox", "proximo", "próximo"];
const MANY: &[&str] = &["hijos", "children"];

struct Node {
    /// Identifica al mismo nodo entre un paso y el siguiente.
    key: u64,
    label: String,
    kids: Vec<Option<usize>>,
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
    Some(l)
}

fn add(v: &Value, l: &mut Linked) -> Option<usize> {
    let Value::Obj { id, f, .. } = v else {
        l.cycle |= matches!(v, Value::Ref { .. });
        return None;
    };
    let n = l.nodes.len();
    l.nodes.push(Node { key: *id as u64, label: v.object_label(), kids: vec![] });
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
        }
    }
}

fn positions(ui: &Ui, v: &VarView, nodes: &[Node]) -> (Vec<Pos2>, egui::Vec2, f32) {
    let font = v.font(13.0);
    let radius = nodes.iter().map(|n| text_width(ui, &n.label, &font) / 2.0 + 6.0).fold(15.0 * v.scale, f32::max).min(40.0 * v.scale);
    let kids: Vec<_> = nodes.iter().map(|n| n.kids.clone()).collect();
    let widths = vec![radius * 2.0; nodes.len()];
    let (at, w) = tidy::layout(if nodes.is_empty() { &[] } else { &[0] }, &kids, &widths, 7.0 * v.scale);
    let row = radius * 2.0 + 26.0 * v.scale;
    let top = radius + 16.0 * v.scale;
    let depth = at.iter().map(|a| a.1).max().unwrap_or(0);
    let pos = at.iter().map(|(x, l)| pos2(*x + 4.0, top + *l as f32 * row)).collect();
    (pos, vec2(w + 8.0, top + depth as f32 * row + radius + 4.0), radius)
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
            let fill = if fresh || changed { t.cambia.into() } else { Color32::from(t.casilla) };
            let ring: (f32, Color32) = match (access.get(&n.key), name) {
                (Some(true), _) | (None, Some(_)) => (3.0, t.acento.into()),
                (Some(false), _) => (3.0, t.lee.into()),
                _ => (1.5, t.texto_suave.into()),
            };
            p.circle_filled(*c, r, fill);
            p.circle_stroke(*c, r, ring);
            let ink = if fresh || changed { Color32::from_rgb(28, 22, 8) } else { t.texto.into() };
            p.text(*c, Align2::CENTER_CENTER, &n.label, v.font(13.0), ink);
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
                .map(|i| Node { key: key(i), label: items[i].text_max(8), kids: vec![kid(2 * i + 1), kid(2 * i + 2)] })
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
