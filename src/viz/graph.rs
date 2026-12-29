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
        let radius = 15.0 * s;
        let width = ui.available_width().min(420.0 * s);
        let height = (width * 0.72).clamp(180.0, 320.0 * s);
        let (p, o) = canvas(ui, vec2(width, height));
        let center = o + vec2(width, height) / 2.0;
        let place = |k: usize| {
            let a = std::f32::consts::TAU * k as f32 / n as f32 - std::f32::consts::PI;
            center + vec2(a.cos() * (width / 2.0 - 48.0 * s), a.sin() * (height / 2.0 - 34.0 * s))
        };

        // Lo que dicen las demás variables de la función sobre cada nodo.
        let scope = v.trace.frame(v.step, v.trace.steps[v.step].frames.len() - 1);
        let vars: Vec<(&str, &Value)> = scope
            .map(|f| f.vars.iter().map(|(n, id)| (n.as_str(), &v.trace.values[*id])).collect())
            .unwrap_or_default();
        let visited = |x: &Value| {
            vars.iter().any(|(name, val)| {
                let l = name.to_lowercase();
                (["visit", "visto", "seen", "cerrad", "proces"].iter().any(|w| l.contains(w)))
                    && match val {
                        Value::Seq { i, .. } => i.contains(x),
                        Value::Map { i, .. } => i
                            .iter()
                            .any(|(k, on)| k == x && !matches!(on, Value::Atom { v } if v != "True")),
                        _ => false,
                    }
            })
        };
        let current = |x: &Value| -> Vec<&str> {
            // Un entero cualquiera puede coincidir con un nodo: solo cuentan las
            // variables que esta función usa como índice de un diccionario o nodo.
            vars.iter()
                .filter(|(name, val)| {
                    *val == x
                        && (matches!(val, Value::Str { .. })
                            || v.accesses.iter().any(|a| a.dims.first() == Some(&Index::Var(name.to_string()))))
                })
                .map(|(name, _)| *name)
                .collect()
        };
        // Diccionarios con un dato simple por nodo: distancias, padres, colores…
        let notes: Vec<(&str, &Vec<(Value, Value)>)> = vars
            .iter()
            .filter_map(|(name, val)| match val {
                Value::Map { i, .. }
                    if !i.is_empty()
                        && *name != v.name
                        && i.iter().all(|(k, x)| nodes.contains(&k) && x.is_scalar()) => Some((*name, i)),
                _ => None,
            })
            .take(2)
            .collect();

        for e in &edges {
            let twin = edges.iter().any(|q| q.from == e.to && q.to == e.from);
            let undirected = twin
                && edges.iter().any(|q| q.from == e.to && q.to == e.from && q.weight == e.weight);
            if undirected && e.from > e.to {
                continue;
            }
            let (a, b) = (place(e.from), place(e.to));
            if e.from == e.to {
                p.circle_stroke(a - vec2(0.0, radius * 1.3), radius * 0.7, (1.5, Color32::from(t.texto_suave)));
                continue;
            }
            let dir = (b - a).normalized();
            let side = Vec2::new(-dir.y, dir.x);
            let shift = if twin && !undirected { side * 5.0 * s } else { Vec2::ZERO };
            let (a, b) = (a + dir * radius + shift, b - dir * radius + shift);
            // Se resalta la arista que sale del nodo consultado, como en grafo[actual].
            let explores = |x: &Value| {
                current(x).iter().any(|n| {
                    v.accesses.iter().any(|a| matches!(&a.dims[0], Index::Var(m) if m == n))
                })
            };
            let (x, y) = (nodes[e.from], nodes[e.to]);
            let hot = (explores(x) && !current(y).is_empty())
                || (undirected && explores(y) && !current(x).is_empty());
            let color: Color32 = if hot { t.acento.into() } else { t.texto_suave.into() };
            p.line_segment([a, b], (if hot { 3.0 } else { 1.5 }, color));
            if !undirected {
                let k = 8.0 * s;
                let tip = vec![b, b - dir * k + side * k * 0.5, b - dir * k - side * k * 0.5];
                p.add(Shape::convex_polygon(tip, color, egui::Stroke::NONE));
            }
            if let Some(w) = &e.weight {
                let at = a + (b - a) * 0.42;
                let g = p.layout_no_wrap(w.clone(), v.font(12.0), t.texto.into());
                p.rect_filled(Rect::from_center_size(at, g.size() + vec2(6.0, 0.0)), 3.0, Color32::from(t.panel));
                p.galley(at - g.size() / 2.0, g, t.texto.into());
            }
        }
        for (k, node) in nodes.iter().enumerate() {
            let at = place(k);
            let names = current(node);
            let fill: Color32 = if visited(node) { t.visitado.into() } else { t.casilla.into() };
            p.circle_filled(at, radius, fill);
            let ring = if names.is_empty() { (1.5, t.texto_suave.into()) } else { (3.0, Color32::from(t.acento)) };
            p.circle_stroke(at, radius, ring);
            p.text(at, Align2::CENTER_CENTER, node.text_max(5), v.font(13.0), t.texto.into());
            if !names.is_empty() {
                p.text(at - vec2(0.0, radius + 1.0), Align2::CENTER_BOTTOM, names.join(", "), v.font(11.0), t.acento.into());
            }
            for (row, (name, map)) in notes.iter().enumerate() {
                if let Some((_, x)) = map.iter().find(|(q, _)| q == *node) {
                    let text = if notes.len() > 1 { format!("{name}: {}", x.text_max(8)) } else { x.text_max(8) };
                    let y = at.y + radius + 1.0 + row as f32 * 12.0 * s;
                    p.text(pos2(at.x, y), Align2::CENTER_TOP, text, v.font(11.5), t.lee.into());
                }
            }
        }
        if let [(name, _)] = notes[..] {
            p.text(o + vec2(2.0, height - 2.0), Align2::LEFT_BOTTOM, format!("Bajo cada nodo: {name}"), v.font(10.5), t.texto_suave.into());
        }
    }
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
