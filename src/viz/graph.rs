//! Grafos guardados como diccionario de vecinos, con o sin pesos.

use super::*;
use eframe::egui::{pos2, vec2, Shape, Vec2};

pub struct Graph;

struct Edge {
    from: usize,
    to: usize,
    weight: Option<String>,
}

/// Reconoce {nodo: [vecinos]}, {nodo: [(vecino, peso)]} y {nodo: {vecino: peso}}.
fn read(v: &Value) -> Option<(Vec<&Value>, Vec<Edge>)> {
    let Value::Map { i, .. } = v else { return None };
    if i.len() < 2 || i.len() > 40 {
        return None;
    }
    let nodes: Vec<&Value> = i.iter().map(|(k, _)| k).collect();
    let find = |x: &Value| nodes.iter().position(|n| *n == x);
    let mut edges = vec![];
    for (from, (_, neighbours)) in i.iter().enumerate() {
        match neighbours {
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
    }
    (!edges.is_empty()).then_some((nodes, edges))
}

impl Visualizer for Graph {
    fn name(&self) -> &'static str {
        "Grafo"
    }
    fn score(&self, _: &str, v: &Value) -> u8 {
        if read(v).is_some() { 90 } else { 0 }
    }

    fn draw(&self, ui: &mut Ui, v: &VarView) {
        let Some((nodes, edges)) = read(v.value) else { return };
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
            let mut key = |on: bool, c: Color32, text: &str| {
                if on {
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0) * s, egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 5.0 * s, c);
                    ui.label(egui::RichText::new(text).size(11.5 * s).color(t.texto_suave));
                    ui.add_space(6.0);
                }
            };
            key(now.names.iter().any(|n| !n.is_empty()), t.acento.into(), "en uso");
            key(now.waiting.contains(&true), mix(t.casilla, t.lee, 0.45), "en espera");
            key(now.visited.contains(&true), t.visitado.into(), "visitado");
            if now.path.contains(&true) {
                key(true, t.visitado.into(), "línea gruesa: mejor camino hasta ahora");
            }
            if let [(name, _)] = &now.notes[..] {
                key(true, t.lee.into(), &format!("bajo cada nodo: {name}"));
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
    fn at(v: &VarView, step: usize, nodes: &[&Value], edges: &[Edge]) -> Status {
        let top = v.trace.steps[step].frames.len() - 1;
        let vars: Vec<(&str, &Value)> = v
            .trace
            .frame(step, top)
            .map(|f| f.vars.iter().map(|(n, id)| (n.as_str(), &v.trace.values[*id])).collect())
            .unwrap_or_default();
        let named = |name: &str, words: &[&str]| {
            let l = name.to_lowercase();
            words.iter().any(|w| l.contains(w))
        };
        let holds = |val: &Value, x: &Value| match val {
            Value::Seq { i, .. } => {
                i.iter().any(|q| q == x || q.items().is_some_and(|q| q.contains(x)))
            }
            Value::Map { i, .. } => {
                i.iter().any(|(k, on)| k == x && !matches!(on, Value::Atom { v } if v != "True"))
            }
            _ => false,
        };
        let any = |words: &[&str], x: &Value| vars.iter().any(|(n, val)| named(n, words) && holds(val, x));
        let is_index = |name: &str| {
            v.accesses.iter().any(|a| matches!(a.dims.first(), Some(Index::Var(m)) if m == name))
        };
        // Un entero cualquiera puede coincidir con un nodo: solo cuentan las
        // variables que la función usa como índice de este grafo, y los textos.
        let names: Vec<Vec<String>> = nodes
            .iter()
            .map(|x| {
                vars.iter()
                    .filter(|(n, val)| val == x && (matches!(val, Value::Str { .. }) || is_index(n) || is_neighbour(n)))
                    .map(|(n, _)| n.to_string())
                    .collect()
            })
            .collect();
        let hot = edges
            .iter()
            .map(|e| names[e.from].iter().any(|n| is_index(n)) && !names[e.to].is_empty())
            .collect();

        const PARENT: &[&str] = &["previo", "prev", "padre", "parent", "anterior", "pred", "viene"];
        let map_of = |val: &Value, x: &Value| match val {
            Value::Map { i, .. } => i.iter().find(|(k, _)| k == x).map(|(_, y)| y.clone()),
            _ => None,
        };
        let parents = vars.iter().find(|(n, val)| {
            named(n, PARENT) && matches!(val, Value::Map { i, .. } if i.iter().all(|(k, _)| nodes.contains(&k)))
        });
        // Diccionarios con un dato simple por nodo: distancias, colores, niveles…
        let notes: Vec<(&str, &Value)> = vars
            .iter()
            .filter(|(n, val)| {
                *n != v.name
                    && !named(n, PARENT)
                    && matches!(val, Value::Map { i, .. }
                        if !i.is_empty() && i.iter().all(|(k, x)| nodes.contains(&k) && x.is_scalar()))
            })
            .take(2)
            .copied()
            .collect();
        let path = edges
            .iter()
            .map(|e| match (parents, notes.first()) {
                (Some((_, p)), _) => map_of(p, nodes[e.to]).as_ref() == Some(nodes[e.from]),
                (None, Some((_, d))) => {
                    let get = |k: usize| map_of(d, nodes[k])?.num().filter(|x| x.is_finite());
                    let w = e.weight.as_ref().and_then(|w| w.parse::<f64>().ok());
                    matches!((get(e.from), w, get(e.to)), (Some(a), Some(w), Some(b)) if (a + w - b).abs() < 1e-9)
                }
                _ => false,
            })
            .collect();
        Status {
            visited: nodes.iter().map(|x| any(&["visit", "visto", "seen", "cerrad", "proces"], x)).collect(),
            waiting: nodes
                .iter()
                .map(|x| any(&["cola", "pila", "queue", "stack", "heap", "front", "pend", "abiert", "montic"], x))
                .collect(),
            names,
            hot,
            path,
            notes: notes
                .iter()
                .map(|(n, d)| (n.to_string(), nodes.iter().map(|x| map_of(d, x).map(|y| y.text_max(8))).collect()))
                .collect(),
        }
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
        let (t, _) = run_blocking(src, &[]);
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
    fn elige_el_dibujo_correcto() {
        assert_eq!(best("x = {'A': [('B', 4)], 'B': []}"), "Grafo");
        assert_eq!(best("x = {1: [2], 2: [1]}"), "Grafo");
        assert_eq!(best("x = {'A': {'B': 3}, 'B': {'A': 3}}"), "Grafo");
        assert_eq!(best("x = {'A': 0, 'B': float('inf')}"), "Tabla");
        assert_eq!(best("x = [[0, 1], [2, 3]]"), "Matriz");
        assert_eq!(best("x = [(0, 1), (2, 3)]"), "Casillas");
        assert_eq!(best("x = [3, 1, 2]"), "Barras");
        assert_eq!(best("x = []"), "Casillas");
    }
}
