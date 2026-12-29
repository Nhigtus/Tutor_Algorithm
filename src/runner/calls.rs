//! Árbol de llamadas: quién llamó a quién, con qué argumentos y qué devolvió.

use super::trace::{Event, Trace, Value};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct Call {
    pub label: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub start: usize,
    /// Paso en que devolvió; `None` si no llegó a terminar.
    pub end: Option<usize>,
    /// Lo que devolvió, si no fue None.
    pub returned: Option<String>,
}

#[derive(Debug, Default)]
pub struct CallTree {
    pub calls: Vec<Call>,
    pub roots: Vec<usize>,
}

impl CallTree {
    /// Solo incluye funciones recursivas: las demás taparían el dibujo.
    pub fn build(t: &Trace) -> CallTree {
        struct Raw {
            name: String,
            step: usize,
            depth: usize,
            parent: Option<usize>,
            end: Option<usize>,
        }
        let mut raw: Vec<Raw> = vec![];
        let mut open: Vec<usize> = vec![];
        let mut recursive = HashSet::new();
        for (i, s) in t.steps.iter().enumerate() {
            let depth = s.frames.len() - 1;
            // Si una excepción cerró llamadas, aquí se nota por la profundidad.
            while open.last().is_some_and(|c| raw[*c].depth > depth || (s.event == Event::Call && raw[*c].depth >= depth)) {
                open.pop();
            }
            match s.event {
                Event::Call => {
                    let name = t.frame(i, depth).map_or(String::new(), |f| f.name.clone());
                    if open.iter().any(|c| raw[*c].name == name) {
                        recursive.insert(name.clone());
                    }
                    raw.push(Raw { name, step: i, depth, parent: open.last().copied(), end: None });
                    open.push(raw.len() - 1);
                }
                Event::Return => {
                    if let Some(c) = open.pop() {
                        raw[c].end = Some(i);
                    }
                }
                _ => {}
            }
        }

        // Los argumentos que nunca cambian («memo», «tablero») no se muestran.
        let mut seen: HashMap<(&str, &str), HashSet<usize>> = HashMap::new();
        for c in raw.iter().filter(|c| recursive.contains(&c.name)) {
            let f = t.frame(c.step, c.depth).unwrap();
            for (n, id) in f.vars.iter().take(f.args) {
                seen.entry((&c.name, n)).or_default().insert(*id);
            }
        }
        let label = |c: &Raw| {
            let f = t.frame(c.step, c.depth).unwrap();
            let changing = || {
                let vars = f.vars.iter().take(f.args);
                vars.filter(|(n, _)| seen[&(c.name.as_str(), n.as_str())].len() > 1).map(|(_, id)| &t.values[*id])
            };
            // Con `ordenar(lista, inicio, fin)` lo que distingue la llamada son los límites.
            let plain = changing().any(|v| matches!(v, Value::Num { .. }));
            let args: Vec<String> = changing()
                .filter(|v| match v {
                    Value::Seq { i, .. } => !plain && i.len() <= 8 && i.iter().all(Value::is_scalar),
                    Value::Map { .. } | Value::Other { .. } => false,
                    _ => true,
                })
                .map(|v| match v {
                    Value::Obj { .. } => v.object_label(),
                    v => v.quoted(26),
                })
                .collect();
            format!("{}({})", c.name, args.join(", "))
        };

        let mut tree = CallTree::default();
        let mut place: HashMap<usize, usize> = HashMap::new();
        for (r, c) in raw.iter().enumerate() {
            if !recursive.contains(&c.name) {
                continue;
            }
            let mut p = c.parent;
            while p.is_some_and(|p| !place.contains_key(&p)) {
                p = raw[p.unwrap()].parent;
            }
            let parent = p.map(|p| place[&p]);
            let n = tree.calls.len();
            let returned = c.end.and_then(|e| t.steps[e].returned).map(|id| &t.values[id]);
            tree.calls.push(Call {
                label: label(c),
                parent,
                children: vec![],
                start: c.step,
                end: c.end,
                returned: returned
                    .filter(|v| !matches!(v, Value::Atom { v } if v == "None"))
                    .map(|v| if let Value::Obj { .. } = v { v.object_label() } else { v.quoted(26) }),
            });
            place.insert(r, n);
            match parent {
                Some(p) => tree.calls[p].children.push(n),
                None => tree.roots.push(n),
            }
        }
        tree
    }

    /// Llamada recursiva más profunda que está abierta en ese paso.
    pub fn active(&self, step: usize) -> Option<usize> {
        self.calls.iter().rposition(|c| c.start <= step && c.end.is_none_or(|e| step <= e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::run_blocking;

    #[test]
    fn arbol_de_fibonacci() {
        let (t, _) = run_blocking(crate::lang::Lang::Python, "def dos(): return 2\ndef fib(n, memo):\n    if n < dos():\n        return n\n    return fib(n-1, memo) + fib(n-2, memo)\nfib(4, 7)\n", &[]);
        let c = CallTree::build(&t);
        assert_eq!((c.calls.len(), c.roots.len()), (9, 1));
        assert_eq!(c.calls[0].label, "fib(4)");
        assert_eq!(c.calls[0].returned.as_deref(), Some("3"));
        let kids: Vec<_> = c.calls[0].children.iter().map(|k| c.calls[*k].label.as_str()).collect();
        assert_eq!(kids, ["fib(3)", "fib(2)"]);
        assert_eq!(c.active(c.calls[3].start), Some(3));
    }

    #[test]
    fn soporta_errores_a_mitad() {
        let (t, _) = run_blocking(crate::lang::Lang::Python, "def f(n):\n    if n == 0:\n        raise ValueError\n    f(n - 1)\ndef g(n):\n    try:\n        f(n)\n    except ValueError:\n        pass\ng(2)\ng(1)\n", &[]);
        let c = CallTree::build(&t);
        assert_eq!((c.calls.len(), c.roots.len()), (5, 2));
        assert!(c.calls.iter().all(|c| c.end.is_none()));
    }

    #[test]
    fn sin_recursion_no_hay_arbol() {
        let (t, _) = run_blocking(crate::lang::Lang::Python, "def f(n): return n\nf(1)\nf(2)\n", &[]);
        assert!(CallTree::build(&t).calls.is_empty());
    }
}
