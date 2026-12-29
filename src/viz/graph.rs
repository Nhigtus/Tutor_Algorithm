//! Grafos guardados como diccionario de vecinos, con o sin pesos.

use super::*;
use eframe::egui::{pos2, vec2, Shape, Vec2};

pub struct Graph;

struct Edge {
    from: usize,
    to: usize,
    weight: Option<String>,
}

/// Una arista de una lista como (0, 1, 4) o `struct { int a, b, peso; }`.
pub fn fields(v: &Value) -> Option<Vec<i64>> {
    match v {
        Value::Seq { t, i, .. } if t == "tuple" => i.iter().map(Value::int).collect(),
        Value::Obj { f, .. } => f.iter().map(|(_, x)| x.int()).collect(),
        _ => None,
    }
}

/// Lista de aristas: [(0, 1, 4), (0, 2, 3)…]. El grafo no tiene dirección.
fn edge_list(i: &[Value]) -> Option<(Vec<Value>, Vec<Edge>)> {
    let all: Vec<Vec<i64>> = i.iter().map(fields).collect::<Option<_>>()?;
    let k = all.first()?.len();
    if !(2..=3).contains(&k) || all.iter().any(|e| e.len() != k) {
        return None;
    }
    // El peso es lo único que puede no ser un nodo: va al final, o al principio.
    let spans = |a: usize, b: usize| {
        let mut ids: Vec<i64> = all.iter().flat_map(|e| [e[a], e[b]]).collect();
        ids.sort();
        ids.dedup();
        (0..=1).contains(&ids[0]) && ids.windows(2).all(|w| w[1] == w[0] + 1)
    };
    let (a, b, w) = if spans(0, 1) {
        (0, 1, (k == 3).then_some(2))
    } else if k == 3 && spans(1, 2) {
        (1, 2, Some(0))
    } else {
        return None;
    };
    let first = all.iter().map(|e| e[a].min(e[b])).min()?;
    let last = all.iter().map(|e| e[a].max(e[b])).max()?;
    if !(2..=40).contains(&(last - first + 1)) {
        return None;
    }
    let edge = |x: i64, y: i64, e: &[i64]| Edge { from: (x - first) as usize, to: (y - first) as usize, weight: w.map(|w| e[w].to_string()) };
    let edges = all.iter().flat_map(|e| [edge(e[a], e[b], e), edge(e[b], e[a], e)]).collect();
    Some(((first..=last).map(|k| node(k as usize)).collect(), edges))
}

const NAMES: &[&str] = &["graf", "graph", "ady", "adj", "red"];

const LISTS: &[&str] = &["arist", "edge", "arcos"];

fn named(name: &str, words: &[&str]) -> bool {
    let l = name.to_lowercase();
    words.iter().any(|w| l.contains(w))
}

fn node(k: usize) -> Value {
    Value::Num { v: k.to_string() }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Atom { v } => v == "True" || v == "true",
        v => v.num().is_some_and(|n| n != 0.0),
    }
}

/// Reconoce {nodo: [vecinos]}, {nodo: [(vecino, peso)]} y {nodo: {vecino: peso}}.
/// Si el nombre lo sugiere, también matrices y listas de adyacencia.
fn read(name: &str, v: &Value) -> Option<(Vec<Value>, Vec<Edge>)> {
    if let Value::Seq { i, .. } = v {
        if named(name, LISTS) {
            return edge_list(i);
        }
        return if named(name, NAMES) && (2..=40).contains(&i.len()) { rows(i) } else { None };
    }
    let Value::Map { i, .. } = v else { return None };
    if i.len() < 2 || i.len() > 40 {
        return None;
    }
    let nodes: Vec<Value> = i.iter().map(|(k, _)| k.clone()).collect();
    let mut edges = vec![];
    for (from, (_, n)) in i.iter().enumerate() {
        neighbours(from, n, &nodes, &mut edges)?;
    }
    (!edges.is_empty()).then_some((nodes, edges))
}

fn neighbours(from: usize, v: &Value, nodes: &[Value], edges: &mut Vec<Edge>) -> Option<()> {
    let find = |x: &Value| nodes.iter().position(|n| n == x);
    match v {
        Value::Seq { i, .. } => {
            for x in i {
                let (to, weight) = match (find(x), x) {
                    (Some(to), _) => (to, None),
                    (None, Value::Seq { i, .. }) if i.len() == 2 => match (find(&i[0]), find(&i[1])) {
                        (Some(to), _) => (to, Some(i[1].text_max(8))),
                        (None, Some(to)) => (to, Some(i[0].text_max(8))),
                        _ => return None,
                    },
                    _ => return None,
                };
                edges.push(Edge { from, to, weight });
            }
        }
        Value::Map { i, .. } => {
            for (k, w) in i {
                edges.push(Edge { from, to: find(k)?, weight: Some(w.text_max(8)) });
            }
        }
        _ => return None,
    }
    Some(())
}

/// Un renglón por nodo: matriz de adyacencia, listas de vecinos o listas enlazadas.
fn rows(i: &[Value]) -> Option<(Vec<Value>, Vec<Edge>)> {
    let n = i.len();
    let nodes: Vec<Value> = (0..n).map(node).collect();
    let mut edges = vec![];
    let cell = |x: &Value| x.num().is_some() || matches!(x, Value::Atom { v } if ["True", "False", "true", "false"].contains(&v.as_str()));
    let square = i.iter().all(|r| r.items().is_some_and(|r| r.len() == n && r.iter().all(cell)));
    if square {
        let there = |x: &Value| truthy(x) && !matches!(x, Value::Num { v } if v == "INT_MAX") && x.num().is_none_or(f64::is_finite);
        let cells = || i.iter().flat_map(|r| r.items().unwrap()).filter(|x| there(x));
        let plain = cells().all(|x| x.num().is_none_or(|n| n == 1.0));
        for (from, r) in i.iter().enumerate() {
            for (to, x) in r.items().unwrap().iter().enumerate().filter(|(_, x)| there(x)) {
                edges.push(Edge { from, to, weight: (!plain).then(|| x.text_max(8)) });
            }
        }
    } else {
        for (from, r) in i.iter().enumerate() {
            match r {
                Value::Seq { .. } => neighbours(from, r, &nodes, &mut edges)?,
                r => chain(from, r, n, &mut edges)?,
            }
        }
    }
    (!edges.is_empty()).then_some((nodes, edges))
}

/// Lista enlazada de vecinos, como `struct Arista { int destino; int peso; … }`.
fn chain(from: usize, v: &Value, n: usize, edges: &mut Vec<Edge>) -> Option<()> {
    let mut v = v;
    loop {
        let f = match v {
            Value::Obj { f, .. } => f,
            Value::Atom { .. } => return Some(()),
            _ => return None,
        };
        let get = |words: &[&str]| f.iter().find(|(k, x)| named(k, words) && x.int().is_some()).map(|(_, x)| x);
        let to = get(&["dest", "vert", "vecin", "nodo", "hacia", "id"]).or_else(|| f.iter().map(|(_, x)| x).find(|x| x.int().is_some()))?;
        let to = usize::try_from(to.int()?).ok().filter(|t| *t < n)?;
        edges.push(Edge { from, to, weight: get(&["peso", "cost", "dist", "weight"]).map(|w| w.text_max(8)) });
        v = f.iter().map(|(_, x)| x).find(|x| matches!(x, Value::Obj { .. })).unwrap_or(&Value::Ref { id: 0 });
        if matches!(v, Value::Ref { .. }) {
            return Some(());
        }
    }
}

impl Visualizer for Graph {
    fn name(&self) -> &'static str {
        "Grafo"
    }
    fn score(&self, name: &str, v: &Value) -> u8 {
        if read(name, v).is_some() { 90 } else { 0 }
    }

    fn draw(&self, ui: &mut Ui, v: &VarView) {
        let Some((nodes, edges)) = read(v.name, v.value) else { return };
        let t = v.theme;
        let n = nodes.len();
        let s = v.scale;
        let radius = if v.stage { 20.0 } else { 15.0 } * s;
        let width = ui.available_width().min(if v.stage { 1100.0 } else { 420.0 } * s);
        let height = if v.stage {
            (ui.clip_rect().height() * 0.64).clamp(220.0, width * 0.75)
        } else {
            (width * 0.72).clamp(180.0, 320.0 * s)
        };
        let (p, o) = canvas(ui, vec2(width, height));
        // Por debajo de cada nodo va una etiqueta y arriba su nombre.
        let area = Rect::from_min_size(o, vec2(width, height))
            .shrink2(vec2(radius + 30.0 * s, radius + 20.0 * s));
        let place = |q: Pos2| area.min + q.to_vec2() * area.size();

        // El usuario puede acomodar los nodos; se recuerda mientras el grafo sea el mismo.
        let id = ui.id().with(("grafo", v.name, n, edges.iter().map(|e| e.from * 41 + e.to).collect::<Vec<_>>()));
        let mut spots: Vec<Pos2> =
            ui.data(|d| d.get_temp(id)).unwrap_or_else(|| arrange(n, &edges, area.width() / area.height().max(1.0)));
        for (k, q) in spots.iter_mut().enumerate() {
            let hit = Rect::from_center_size(place(*q), vec2(radius, radius) * 2.0);
            let r = ui.interact(hit, id.with(k), egui::Sense::drag()).on_hover_cursor(egui::CursorIcon::Grab);
            let d = r.drag_delta() / area.size();
            *q = (*q + d).clamp(pos2(0.0, 0.0), pos2(1.0, 1.0));
        }
        let at: Vec<Pos2> = spots.iter().map(|q| place(*q)).collect();
        ui.data_mut(|d| d.insert_temp(id, spots));

        let now = Status::at(v, v.step, &nodes, &edges);
        let old = if v.t < 1.0 && v.step > 0 { Status::at(v, v.step - 1, &nodes, &edges) } else { now.clone() };
        let fill = |st: &Status, k: usize| -> Color32 {
            if st.visited[k] {
                t.visitado.into()
            } else if st.waiting[k] {
                mix(t.casilla, t.lee, 0.45)
            } else {
                t.casilla.into()
            }
        };

        for (k, e) in edges.iter().enumerate() {
            let twin = edges.iter().find(|q| q.from == e.to && q.to == e.from);
            let undirected = twin.is_some_and(|q| q.weight == e.weight);
            if undirected && e.from > e.to {
                continue;
            }
            // En un grafo sin dirección, el estado puede estar en cualquiera de los dos sentidos.
            let back = edges.iter().position(|q| undirected && q.from == e.to && q.to == e.from);
            let is = |f: &dyn Fn(usize) -> bool| f(k) || back.is_some_and(f);
            let (hot, was_hot) = (is(&|k| now.hot[k]), is(&|k| old.hot[k]));
            let (path, was_path) = (is(&|k| now.path[k]), is(&|k| old.path[k]));

            if e.from == e.to {
                p.circle_stroke(at[e.from] - vec2(0.0, radius * 1.3), radius * 0.7, (1.5, Color32::from(t.texto_suave)));
                continue;
            }
            let dir = (at[e.to] - at[e.from]).normalized();
            let side = Vec2::new(-dir.y, dir.x);
            let shift = if twin.is_some() && !undirected { side * 5.0 * s } else { Vec2::ZERO };
            let (a, b) = (at[e.from] + dir * radius + shift, at[e.to] - dir * radius + shift);
            let grow = if path == was_path { path as u8 as f32 } else if path { v.t } else { 1.0 - v.t };
            let base = mix(t.texto_suave, t.visitado, grow);
            p.line_segment([a, b], (1.5 + 2.5 * grow * s, base));
            if hot {
                // La arista que se revisa se recorre desde el nodo actual.
                let reverse = !now.hot[k];
                let (a, b) = if reverse { (b, a) } else { (a, b) };
                let tip = if was_hot { b } else { a.lerp(b, v.t) };
                p.line_segment([a, tip], (4.0 * s, Color32::from(t.acento)));
                if !was_hot && v.t < 1.0 {
                    p.circle_filled(tip, 6.0 * s, Color32::from(t.acento));
                }
            }
            if !undirected {
                let k = 10.0 * s;
                let tip = vec![b, b - dir * k + side * k * 0.5, b - dir * k - side * k * 0.5];
                let done = hot && (was_hot || v.t >= 1.0);
                p.add(Shape::convex_polygon(tip, if done { t.acento.into() } else { base }, egui::Stroke::NONE));
            }
            if let Some(w) = &e.weight {
                let mid = a + (b - a) * 0.45;
                let g = p.layout_no_wrap(w.clone(), v.font(if hot { 14.0 } else { 12.5 }), t.texto.into());
                p.rect_filled(Rect::from_center_size(mid, g.size() + vec2(7.0, 1.0)), 4.0, Color32::from(t.fondo));
                p.galley(mid - g.size() / 2.0, g, t.texto.into());
            }
        }
        for (k, node) in nodes.iter().enumerate() {
            let c = at[k];
            let names = &now.names[k];
            let arrived = !names.is_empty() && old.names[k].is_empty();
            if !names.is_empty() {
                let halo = if arrived { 14.0 - 7.0 * v.t } else { 7.0 };
                p.circle_filled(c, radius + halo * s, Color32::from(t.acento).gamma_multiply(0.22));
            }
            p.circle_filled(c, radius, mix(fill(&old, k), fill(&now, k), v.t));
            let ring = if names.is_empty() { (1.5, t.texto_suave.into()) } else { (3.0, Color32::from(t.acento)) };
            p.circle_stroke(c, radius, ring);
            p.text(c, Align2::CENTER_CENTER, node.text_max(5), v.font(if v.stage { 16.0 } else { 13.0 }), t.texto.into());
            if !names.is_empty() {
                p.text(c - vec2(0.0, radius + 6.0 * s), Align2::CENTER_BOTTOM, names.join(", "), v.font(11.0), t.acento.into());
            }
            let mut y = c.y + radius + 3.0;
            for (row, (name, map)) in now.notes.iter().enumerate() {
                let Some(x) = &map[k] else { continue };
                let changed = old.notes.get(row).is_some_and(|(m, q)| m == name && q[k].as_ref() != Some(x));
                let text = if now.notes.len() > 1 { format!("{name}: {x}") } else { x.clone() };
                let size = 12.0 * if changed { 1.5 - 0.5 * v.t } else { 1.0 };
                let ink = if changed { Color32::from_rgb(28, 22, 8) } else { t.lee.into() };
                let g = p.layout_no_wrap(text, v.font(size), ink);
                let r = Rect::from_min_size(pos2(c.x - g.size().x / 2.0 - 4.0, y), g.size() + vec2(8.0, 0.0));
                let back: Color32 = if changed { t.cambia.into() } else { Color32::from(t.fondo).gamma_multiply(0.85) };
                p.rect_filled(r, 4.0, back);
                y = r.max.y + 1.0;
                p.galley(r.min + vec2(4.0, 0.0), g, ink);
            }
        }

        // Solo se explican los colores que están en uso.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let mut key = |on: bool, line: bool, c: Color32, text: &str| {
                if on {
                    let (r, _) = ui.allocate_exact_size(vec2(if line { 18.0 } else { 10.0 }, 10.0) * s, egui::Sense::hover());
                    if line {
                        ui.painter().line_segment([r.left_center(), r.right_center()], (4.0 * s, c));
                    } else {
                        ui.painter().circle_filled(r.center(), 4.5 * s, c);
                    }
                    ui.label(egui::RichText::new(text).size(11.5 * s).color(t.texto_suave));
                    ui.add_space(7.0);
                }
            };
            key(now.names.iter().any(|n| !n.is_empty()), false, t.acento.into(), "en uso");
            key(now.waiting.contains(&true), false, mix(t.casilla, t.lee, 0.45), "en espera");
            let list = named(v.name, LISTS);
            key(now.visited.contains(&true), false, t.visitado.into(), if list { "ya unido" } else { "visitado" });
            key(now.path.contains(&true), true, t.visitado.into(), if list { "arista elegida" } else { "mejor camino hasta ahora" });
            if let [(name, _)] = &now.notes[..] {
                key(true, false, t.lee.into(), &format!("{name}, bajo cada nodo"));
            }
        });
    }
}

/// Lo que las variables de la función activa dicen de cada nodo en un paso.
#[derive(Clone)]
struct Status {
    visited: Vec<bool>,
    waiting: Vec<bool>,
    names: Vec<Vec<String>>,
    /// Aristas que se están revisando.
    hot: Vec<bool>,
    /// Aristas del mejor camino conocido.
    path: Vec<bool>,
    notes: Vec<(String, Vec<Option<String>>)>,
}

impl Status {
    fn at(v: &VarView, step: usize, nodes: &[Value], edges: &[Edge]) -> Status {
        let n = nodes.len();
        let vars = v.scope(step);
        // ¿Los nodos son 0, 1, 2…? Entonces un arreglo del mismo largo guarda un dato por nodo.
        let numbered = nodes.iter().enumerate().all(|(k, x)| *x == node(k));
        let per_node = |val: &Value| numbered && matches!(val, Value::Seq { i, .. } if i.len() == n);
        let of = |val: &Value, k: usize| match val {
            Value::Map { i, .. } => i.iter().find(|(q, _)| *q == nodes[k]).map(|(_, y)| y.clone()),
            Value::Seq { i, .. } if per_node(val) => i.get(k).cloned(),
            _ => None,
        };
        let flags = |val: &Value| {
            per_node(val)
                && val.items().unwrap().iter().all(|x| {
                    matches!(x, Value::Atom { v } if v != "None" && v != "NULL") || matches!(x, Value::Num { v } if v == "0" || v == "1")
                })
        };
        let holds = |val: &Value, k: usize| match val {
            Value::Seq { i, .. } if flags(val) => truthy(&i[k]),
            Value::Seq { i, .. } => {
                i.iter().any(|q| *q == nodes[k] || q.items().is_some_and(|q| q.contains(&nodes[k])))
            }
            Value::Map { i, .. } => {
                i.iter().any(|(q, on)| *q == nodes[k] && !matches!(on, Value::Atom { v } if v != "True"))
            }
            _ => false,
        };
        let list = named(v.name, LISTS);
        let any = |words: &[&str], k: usize| vars.iter().any(|(m, val)| named(m, words) && holds(val, k));
        let is_index = |name: &str, dim: usize| {
            v.accesses.iter().any(|a| matches!(a.dims.get(dim), Some(Index::Var(m)) if m == name))
        };
        // Un entero cualquiera puede coincidir con un nodo: solo cuentan las
        // variables que la función usa como índice de este grafo, y los textos.
        let names: Vec<Vec<String>> = nodes
            .iter()
            .map(|x| {
                vars.iter()
                    .filter(|(m, val)| {
                        *val == x
                            && (matches!(val, Value::Str { .. }) || is_index(m, 0) || is_index(m, 1) || is_neighbour(m))
                    })
                    .map(|(m, _)| m.to_string())
                    .collect()
            })
            .collect();
        if list {
            return Status::of_list(v, step, nodes, edges);
        }
        let hot = edges
            .iter()
            .map(|e| {
                let to = names[e.to].iter().any(|m| !is_index(m, 0) || is_index(m, 1) || names[e.from].len() > 1);
                names[e.from].iter().any(|m| is_index(m, 0)) && !names[e.to].is_empty() && (to || !numbered)
            })
            .collect();

        const PARENT: &[&str] = &["previo", "prev", "padre", "parent", "anterior", "pred", "viene"];
        const NOTES: &[&str] = &["dist", "cost", "nivel", "color", "grado", "orden", "clave", "key", "peso"];
        let keyed = |val: &Value| {
            per_node(val) || matches!(val, Value::Map { i, .. } if !i.is_empty() && i.iter().all(|(k, _)| nodes.contains(k)))
        };
        let parents = vars.iter().find(|(m, val)| named(m, PARENT) && keyed(val));
        // Un dato simple por nodo: distancias, colores, niveles…
        let notes: Vec<(&str, &Value)> = vars
            .iter()
            .filter(|(m, val)| {
                *m != v.name
                    && !named(m, PARENT)
                    && keyed(val)
                    && match val {
                        Value::Map { i, .. } => i.iter().all(|(_, x)| x.is_scalar()),
                        Value::Seq { i, .. } => named(m, NOTES) && i.iter().all(Value::is_scalar),
                        _ => false,
                    }
            })
            .take(2)
            .copied()
            .collect();
        let path = edges
            .iter()
            .map(|e| match (parents, notes.first()) {
                (Some((_, p)), _) => of(p, e.to).as_ref() == Some(&nodes[e.from]),
                (None, Some((_, d))) => {
                    let get = |k: usize| of(d, k)?.num().filter(|x| x.is_finite() && *x < i32::MAX as f64);
                    let w = e.weight.as_ref().and_then(|w| w.parse::<f64>().ok());
                    matches!((get(e.from), w, get(e.to)), (Some(a), Some(w), Some(b)) if (a + w - b).abs() < 1e-9)
                }
                _ => false,
            })
            .collect();
        let short = |x: Value| match x.text_max(8).as_str() {
            "?" => None,
            "INT_MAX" => Some("∞".to_string()),
            t => Some(t.to_string()),
        };
        Status {
            visited: (0..n).map(|k| any(&["visit", "visto", "seen", "cerrad", "proces"], k)).collect(),
            waiting: (0..n)
                .map(|k| any(&["cola", "pila", "queue", "stack", "heap", "front", "pend", "abiert", "montic"], k))
                .collect(),
            names,
            hot,
            path,
            notes: notes.iter().map(|(m, d)| (m.to_string(), (0..n).map(|k| of(d, k).and_then(short)).collect())).collect(),
        }
    }
}

impl Status {
    /// En una lista de aristas, la que se mira es la que indica el ciclo, y las
    /// elegidas son las que el programa va guardando en otra lista.
    fn of_list(v: &VarView, step: usize, nodes: &[Value], edges: &[Edge]) -> Status {
        let n = nodes.len();
        let mut st = Status {
            visited: vec![false; n],
            waiting: vec![false; n],
            names: vec![vec![]; n],
            hot: vec![false; edges.len()],
            path: vec![false; edges.len()],
            notes: vec![],
        };
        let Some(items) = v.value.items() else { return st };
        let mine: Vec<Option<Vec<i64>>> = items.iter().map(fields).collect();
        let k = mine[0].as_ref().map_or(0, Vec::len);
        let at = |f: &[i64]| mine.iter().position(|m| m.as_deref() == Some(f));
        let vars = v.scope(step);
        // `for a, b, peso in aristas` deja la arista en tres variables seguidas.
        let ints: Vec<Option<i64>> = vars.iter().map(|(_, x)| x.int()).collect();
        let loose = ints.windows(k).find_map(|w| at(&w.iter().copied().collect::<Option<Vec<_>>>()?));
        let one = vars.iter().filter(|(m, _)| *m != v.name).find_map(|(_, x)| at(&fields(x)?));
        // `aristas[i].a` la señala con un índice.
        let env = |m: &str| vars.iter().find(|(q, _)| *q == m).map(|(_, x)| *x);
        let index = v.accesses.iter().find_map(|a| crate::doc::hints::position(&a.dims.first()?.eval(&env)?, items.len()));
        if let Some(e) = one.or(loose).or(index) {
            st.hot[2 * e] = true;
            st.hot[2 * e + 1] = true;
            for k in [edges[2 * e].from, edges[2 * e].to] {
                st.names[k] = vec![String::new()];
            }
        }
        for (m, x) in &vars {
            let Some(chosen) = x.items().filter(|_| *m != v.name) else { continue };
            for e in chosen.iter().filter_map(fields).filter_map(|f| at(&f)) {
                // Si es otra copia de la lista completa, no dice nada.
                if chosen.len() < items.len() {
                    st.path[2 * e] = true;
                    st.path[2 * e + 1] = true;
                }
            }
        }
        for (e, on) in edges.iter().zip(&st.path) {
            if *on {
                st.visited[e.from] = true;
            }
        }
        st
    }
}

fn is_neighbour(name: &str) -> bool {
    let l = name.to_lowercase();
    ["vecin", "neigh", "adyac", "destino", "siguiente"].iter().any(|w| l.contains(w))
}

/// Acomoda los nodos con resortes: los conectados se acercan y los demás se alejan.
/// Siempre da el mismo resultado para el mismo grafo.
fn arrange(n: usize, edges: &[Edge], aspect: f32) -> Vec<Pos2> {
    let mut p: Vec<Vec2> = (0..n)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / n as f32 - std::f32::consts::PI;
            vec2(a.cos() * aspect, a.sin())
        })
        .collect();
    let ideal = 1.9 * (aspect / n as f32).sqrt();
    for round in 0..400 {
        let mut force = vec![Vec2::ZERO; n];
        for a in 0..n {
            for b in 0..a {
                let d = p[a] - p[b];
                let push = d.normalized() * (ideal * ideal / d.length().max(0.02));
                force[a] += push;
                force[b] -= push;
            }
        }
        for e in edges.iter().filter(|e| e.from != e.to) {
            let d = p[e.to] - p[e.from];
            let pull = d * d.length() / ideal * 0.6;
            force[e.from] += pull;
            force[e.to] -= pull;
        }
        let heat = 0.12 * (1.0 - round as f32 / 400.0);
        for (q, f) in p.iter_mut().zip(&force) {
            *q += f.normalized() * f.length().min(heat);
            q.x = q.x.clamp(-aspect, aspect);
            q.y = q.y.clamp(-1.0, 1.0);
        }
    }
    let min = p.iter().fold(p[0], |a, b| a.min(*b));
    let max = p.iter().fold(p[0], |a, b| a.max(*b));
    let size = max - min;
    let unit = |x: f32, lo: f32, len: f32| if len > 1e-3 { (x - lo) / len } else { 0.5 };
    p.iter().map(|q| pos2(unit(q.x, min.x, size.x), unit(q.y, min.y, size.y))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::run_blocking;

    fn best(src: &str) -> &'static str {
        let (t, _) = run_blocking(crate::lang::Lang::Python, src, &[]);
        let v = t.lookup(t.steps.len() - 1, "x").unwrap();
        let r = registry();
        r.iter().max_by_key(|d| d.score("x", v)).unwrap().name()
    }

    #[test]
    fn nodos_separados() {
        for n in 2..=12 {
            let edges: Vec<Edge> = (1..n).map(|k| Edge { from: k / 2, to: k, weight: None }).collect();
            let p = arrange(n, &edges, 1.6);
            for a in 0..n {
                assert!(p[a].x.is_finite() && p[a].y.is_finite());
                for b in 0..a {
                    assert!(((p[a] - p[b]) * vec2(1.6, 1.0)).length() > 0.12, "{n}: {a} y {b}");
                }
            }
        }
    }

    #[test]
    fn grafos_en_c() {
        let src = "#include <stdlib.h>\nstruct A { int destino, peso; struct A *sig; };\nstruct A *ady[3];\nint main() {\n    struct A *a = malloc(sizeof *a);\n    a->destino = 2; a->peso = 7; a->sig = NULL;\n    ady[0] = a;\n    free(a);\n    ady[0] = NULL;\n    return 0;\n}";
        let (t, _) = run_blocking(crate::lang::Lang::C, src, &[]);
        let step = t.steps.iter().position(|s| s.line == 8).unwrap();
        let (n, e) = read("ady", t.lookup(step, "ady").unwrap()).unwrap();
        assert_eq!((n.len(), e.len(), e[0].to, e[0].weight.as_deref()), (3, 1, 2, Some("7")));
    }

    #[test]
    fn elige_el_dibujo_correcto() {
        assert_eq!(best("x = {'A': [('B', 4)], 'B': []}"), "Grafo");
        assert_eq!(best("x = {1: [2], 2: [1]}"), "Grafo");
        assert_eq!(best("x = {'A': {'B': 3}, 'B': {'A': 3}}"), "Grafo");
        assert_eq!(best("x = {'A': 0, 'B': float('inf')}"), "Tabla");
        assert_eq!(best("x = [[0, 1], [2, 3]]"), "Matriz");
        assert_eq!(best("x = [(0, 1), (2, 3)]"), "Casillas");
        assert_eq!(best("x = [3, 1, 2]"), "Barras");
        assert_eq!(best("x = []"), "Casillas");
        let (t, _) = run_blocking(crate::lang::Lang::Python, "g = [[0, 4], [0, 0]]\nl = [[1, 2], [2], []]", &[]);
        let v = |n: &str| t.lookup(t.steps.len() - 1, n).unwrap();
        assert_eq!((Graph.score("grafo", v("g")), Graph.score("tabla", v("g"))), (90, 0));
        assert_eq!(read("adyacencia", v("l")).unwrap().1.len(), 3);
    }
}
