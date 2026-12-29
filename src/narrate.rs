//! Cuenta en español lo que hace cada paso, con los valores de ese momento.

use crate::doc::hints::{value_of, with_values};
use crate::doc::{Category, Part, Program};
use crate::runner::trace::{Event, Trace, Value};

pub fn narrate(program: &Program, trace: &Trace, step: usize) -> String {
    let s = &trace.steps[step];
    let name = || trace.frame(step, s.frames.len() - 1).map_or("", |f| &f.name);
    match s.event {
        Event::End => "El programa terminó".into(),
        Event::Call => format!("Entra a {}", trace.call_text(step, s.frames.len() - 1)),
        Event::Return => {
            let v = s.returned.map(|i| &trace.values[i]);
            match v {
                Some(Value::Atom { v }) if v == "None" => format!("{}() termina", name()),
                Some(v) => format!("{}() devuelve {}", name(), v.quoted(60)),
                None => String::new(),
            }
        }
        Event::Line => line(program, trace, step).unwrap_or_default(),
    }
}

fn line(program: &Program, trace: &Trace, step: usize) -> Option<String> {
    let at = trace.steps[step].line;
    let now = |n: &str| trace.lookup(step, n);
    let next = trace.next_in_frame(step);
    let later = |n: &str| trace.lookup(next?, n);
    let expr = |p: &Part| match p {
        Part::Expr { text, .. } => text.clone(),
        Part::Word(w) => w.to_string(),
    };
    // Una expresión y, si cambia algo, la misma con valores.
    let both = |e: &str| {
        let v = with_values(e, &now);
        if v == e { e.to_string() } else { format!("{e}  →  {v}") }
    };

    if let Some((b, sec)) = program.section_at(at) {
        let first = sec.body.first()?.lines.start;
        let last = sec.body.last()?.lines.end;
        let enters = next.is_some_and(|n| (first..last).contains(&trace.steps[n].line));
        return match (b.category, &sec.header[..]) {
            (Category::Loop, [_, var, _, from]) => Some(if enters {
                let vars: Vec<String> = expr(var)
                    .split(',')
                    .map(|n| n.trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace()).to_string())
                    .filter_map(|n| Some(format!("{n} = {}", later(&n)?.quoted(30))))
                    .collect();
                format!("Toma {}  de {}", vars.join(", "), expr(from))
            } else {
                format!("No quedan más elementos en {}: el ciclo termina", expr(from))
            }),
            (Category::Loop, [_, cond]) => {
                Some(format!("¿{}?  {}", both(&expr(cond)), if enters { "Sí: da otra vuelta" } else { "No: el ciclo termina" }))
            }
            (Category::Decision, [Part::Word("si" | "si no, si"), cond]) => {
                Some(format!("¿{}?  {}", both(&expr(cond)), if enters { "Sí" } else { "No" }))
            }
            (Category::Function, [_, n, ..]) => Some(format!("Aprende la función {}", expr(n))),
            _ => None,
        };
    }

    let b = program.simple_at(at)?;
    match &b.parts[..] {
        [left, Part::Word(op), right] if b.category == Category::Data => {
            let (l, r) = (expr(left), expr(right));
            let sub = with_values(&r, &now);
            // El destino se busca con los índices de ahora y el contenido de después.
            let target = |n: &str| later(n).or_else(|| now(n));
            let names: Vec<&str> = l.split(',').map(str::trim).collect();
            let values: Option<Vec<Value>> = names.iter().map(|n| value_of(n, &target)).collect();
            let shown = with_values_inside(&l, &now);
            let result = values.map(|v| v.iter().map(|v| v.quoted(40)).collect::<Vec<_>>().join(", "));
            Some(match (*op, result) {
                ("=", Some(v)) if v == sub || v == r => format!("{shown} = {v}"),
                ("=", Some(v)) if sub.chars().count() < 50 => format!("{shown} = {sub}  →  {v}"),
                ("=", Some(v)) => format!("{shown} = {v}"),
                ("=", None) => format!("{shown} = {sub}"),
                (op, Some(v)) => format!("{shown} {op} {sub}  →  {v}"),
                (op, None) => format!("{shown} {op} {sub}"),
            })
        }
        [Part::Word("hacer"), call] => Some(format!("Hace {}", with_values(&expr(call), &now))),
        [Part::Word("mostrar"), args @ ..] => {
            let v: Vec<_> = args.iter().map(|a| with_values(&expr(a), &now)).collect();
            Some(format!("Muestra {}", v.join(" ")))
        }
        [Part::Word("devolver"), e] => Some(format!("Devuelve {}", both(&expr(e)))),
        [Part::Word("devolver")] => Some("Sale de la función".into()),
        [Part::Word(w)] => {
            let mut c = w.chars();
            Some(c.next()?.to_uppercase().chain(c).collect())
        }
        _ => None,
    }
}

/// `distancia[vecino]` → `distancia['B']`: solo cambia lo que va entre corchetes.
fn with_values_inside<'a>(left: &str, env: &impl Fn(&str) -> Option<&'a Value>) -> String {
    let mut out = String::new();
    let mut rest = left;
    while let Some(a) = rest.find('[') {
        let mut depth = 0;
        let end = rest[a..].find(|c| {
            depth += (c == '[') as i32 - (c == ']') as i32;
            depth == 0
        });
        let Some(b) = end.map(|b| a + b) else { break };
        out.push_str(&rest[..=a]);
        out.push_str(&with_values(&rest[a + 1..b], env));
        rest = &rest[b..];
        // El corchete que cierra se copia para no volver a encontrarlo abierto.
        out.push(']');
        rest = &rest[1..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::run_blocking;

    #[test]
    fn cuenta_dijkstra_con_valores() {
        let src = crate::examples::ALL.iter().find(|e| e.name == "Dijkstra").unwrap().source;
        let p = Program::parse(src).unwrap();
        let (t, _) = run_blocking(src, &[]);
        let all: Vec<String> = (0..t.steps.len()).map(|i| narrate(&p, &t, i)).collect();
        for want in [
            "Toma vecino = 'B', peso = 4  de grafo[actual]",
            "¿nuevo < distancia[vecino]  →  3 < 4?  Sí",
            "distancia['B'] = 3",
            "nuevo = 2 + 1  →  3",
            "¿actual in visitados  →  'B' in visitados?  Sí",
            "¿cola?  No: el ciclo termina",
            "costo, actual = heapq.heappop(cola)  →  0, 'A'",
        ] {
            assert!(all.iter().any(|x| x == want), "falta «{want}» en:\n{}", all.join("\n"));
        }
    }

    #[test]
    fn todo_paso_de_los_ejemplos_tiene_texto() {
        for e in crate::examples::ALL {
            let p = Program::parse(e.source).unwrap();
            let (t, _) = run_blocking(e.source, &[]);
            for i in 0..t.steps.len() {
                let x = narrate(&p, &t, i);
                let line = t.steps[i].line;
                let source = e.source.lines().nth(line.wrapping_sub(1)).unwrap_or("").trim();
                let plain = ["import", "from", "class", "@"].iter().any(|k| source.starts_with(k));
                assert!(plain || !x.is_empty(), "{} línea {line}: {source}", e.name);
            }
        }
    }
}
