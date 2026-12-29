//! Cuenta en español lo que hace cada paso, con los valores de ese momento.

use crate::doc::hints::{value_of, with_values};
use crate::doc::{Category, Part, Program};
use crate::lang::Lang;
use crate::runner::trace::{Event, Trace, Value};

pub fn narrate(program: &Program, trace: &Trace, step: usize) -> String {
    let s = &trace.steps[step];
    let name = || trace.frame(step, s.frames.len() - 1).map_or("", |f| &f.name);
    match s.event {
        Event::End => "El programa terminó".into(),
        Event::Call => format!("Entra a {}", trace.call_text(step, s.frames.len() - 1)),
        Event::Return => match s.returned.map(|i| &trace.values[i]) {
            Some(Value::Atom { v }) if v == "None" => format!("{}() termina", name()),
            Some(v) => format!("{}() devuelve {}", name(), v.brief(60)),
            None => format!("{}() termina", name()),
        },
        Event::Line => line(program, trace, step).unwrap_or_default(),
    }
}

fn text(p: &Part) -> String {
    match p {
        Part::Expr { text, .. } => text.clone(),
        Part::Word(w) => w.to_string(),
    }
}

fn line(program: &Program, trace: &Trace, step: usize) -> Option<String> {
    let lang = program.lang;
    let at = trace.steps[step].line;
    let now = |n: &str| trace.lookup(step, n);
    let next = trace.next_in_frame(step);
    let later = |n: &str| trace.lookup(next?, n);
    // Una expresión y, si cambia algo, la misma con valores.
    let both = |e: &str| {
        let v = with_values(lang, e, &now);
        if v == e { e.to_string() } else { format!("{e}  →  {v}") }
    };
    // Lo que se escribe en la pantalla en este paso.
    let printed = || {
        let (a, b) = (trace.steps[step].out_len, trace.steps[next?].out_len);
        let t = trace.output.get(a..b)?;
        let short: String = t.trim_end_matches('\n').chars().take(70).collect();
        Some(match short.replace('\n', " ⏎ ") {
            s if s.is_empty() && t.contains('\n') => "Salta de línea".into(),
            s if s.is_empty() => return None,
            s => format!("Muestra: {s}"),
        })
    };

    if let Some((b, sec)) = program.section_at(at) {
        let goes = next.map(|n| trace.steps[n].line);
        let enters = match (sec.body.first(), sec.body.last()) {
            (Some(a), Some(z)) => goes.is_some_and(|l| (a.lines.start..z.lines.end).contains(&l)),
            // La condición de «repetir … mientras» va al final: si se cumple, vuelve arriba.
            _ => goes.is_some_and(|l| l < at && b.lines.contains(&l)),
        };
        let after = |w: &str| {
            let i = sec.header.iter().position(|p| *p == Part::Word(match w { "mientras" => "mientras", _ => "en" }))?;
            sec.header.get(i + 1).map(text)
        };
        if let (Category::Loop, Some(from)) = (b.category, after("en").filter(|_| sec.header.len() == 4)) {
            return Some(if enters {
                let vars: Vec<String> = text(&sec.header[1])
                    .split(',')
                    .map(|n| n.trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace()).to_string())
                    .filter_map(|n| Some(format!("{n} = {}", later(&n)?.brief(30))))
                    .collect();
                format!("Toma {}  de {from}", vars.join(", "))
            } else {
                format!("No quedan más elementos en {from}: el ciclo termina")
            });
        }
        return match (b.category, &sec.header[..]) {
            (Category::Loop, _) => match after("mientras") {
                Some(c) => Some(format!("¿{}?  {}", both(&c), if enters { "Sí: da otra vuelta" } else { "No: el ciclo termina" })),
                None => Some("Da otra vuelta".into()),
            },
            (Category::Decision, [Part::Word("si" | "si no, si"), cond]) => {
                // En una sola línea, el siguiente paso no dice si entró: se mira el largo.
                Some(format!("¿{}?  {}", both(&text(cond)), if enters { "Sí" } else { "No" }))
            }
            (Category::Decision, [Part::Word("según"), e]) => Some(format!("Según {}", both(&text(e)))),
            (Category::Function, [_, n, ..]) => Some(format!("Aprende la función {}", text(n))),
            _ => None,
        };
    }

    let b = program.simple_at(at)?;
    let assign = |l: &str, op: &str, r: &str| {
        let sub = with_values(lang, r, &now);
        // El destino se busca con los índices de ahora y el contenido de después.
        let target = |n: &str| later(n).or_else(|| now(n));
        let names: Vec<&str> = if lang == Lang::C { vec![l] } else { l.split(',').map(str::trim).collect() };
        // `v[k++] = x` cambia el índice: se fija con el valor de antes.
        let fixed = with_values_inside(lang, l, &now);
        let values: Option<Vec<Value>> = if names.len() == 1 && fixed != l {
            value_of(lang, &fixed, &target).map(|v| vec![v])
        } else {
            names.iter().map(|n| value_of(lang, n, &target)).collect()
        };
        let result = values.map(|v| v.iter().map(|v| v.brief(40)).collect::<Vec<_>>().join(", "));
        match (op, result) {
            ("=", Some(v)) if v == sub || v == r || r.starts_with('{') => format!("{fixed} = {v}"),
            ("=", Some(v)) if sub.chars().count() < 50 => format!("{fixed} = {sub}  →  {v}"),
            ("=", Some(v)) => format!("{fixed} = {v}"),
            ("=", None) => format!("{fixed} = {sub}"),
            (op, Some(v)) => format!("{fixed} {op} {sub}  →  {v}"),
            (op, None) => format!("{fixed} {op} {sub}"),
        }
    };
    match &b.parts[..] {
        [Part::Word("crear"), _, rest @ ..] => {
            let made: Vec<String> = rest
                .split(|p| *p == Part::Word(","))
                .filter_map(|d| match d {
                    [l, Part::Word("="), r] => {
                        let l = text(l);
                        let name = l.trim_start_matches('*').split('[').next().unwrap_or("").trim().to_string();
                        Some(assign(&name, "=", &text(r)))
                    }
                    _ => None,
                })
                .collect();
            Some(if made.is_empty() { "Crea la variable".into() } else { made.join(",  ") })
        }
        [left, Part::Word(op), right] if b.category == Category::Data => Some(assign(&text(left), op, &text(right))),
        [left, Part::Word(w @ ("aumenta en 1" | "disminuye en 1"))] => {
            let l = text(left);
            let v = value_of(lang, &l, &later);
            Some(match v {
                Some(v) => format!("{l} {w}  →  {}", v.brief(30)),
                None => format!("{l} {w}"),
            })
        }
        [Part::Word("hacer"), call] => Some(format!("Hace {}", with_values(lang, &text(call), &now))),
        [Part::Word("mostrar"), args @ ..] => printed().or_else(|| {
            let v: Vec<_> = args.iter().map(|a| with_values(lang, &text(a), &now)).collect();
            Some(format!("Muestra {}", v.join(" ")))
        }),
        [Part::Word("leer"), _, args @ ..] => {
            let got: Vec<String> = args
                .iter()
                .filter_map(|a| {
                    let n = text(a);
                    let n = n.trim_start_matches('&');
                    Some(format!("{n} = {}", value_of(lang, n, &later)?.brief(30)))
                })
                .collect();
            Some(if got.is_empty() { "Lee un dato".into() } else { format!("Lee {}", got.join(", ")) })
        }
        [Part::Word("devolver")] => Some("Sale de la función".into()),
        [Part::Word("devolver"), e] => Some(format!("Devuelve {}", both(&text(e)))),
        [Part::Word(w)] => {
            let mut c = w.chars();
            Some(c.next()?.to_uppercase().chain(c).collect())
        }
        _ => None,
    }
}

/// `distancia[vecino]` → `distancia['B']`: solo cambia lo que va entre corchetes.
fn with_values_inside<'a>(lang: Lang, left: &str, env: &impl Fn(&str) -> Option<&'a Value>) -> String {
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
        let i = &rest[a + 1..b];
        // `k++` se muestra con su valor de antes.
        let i = i.trim_end_matches("++").trim_end_matches("--");
        out.push_str(&with_values(lang, i, env));
        out.push(']');
        rest = &rest[b + 1..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::run_blocking;

    fn all(lang: Lang, name: &str) -> Vec<String> {
        let e = crate::examples::ALL.iter().find(|e| e.name == name && e.lang == lang).unwrap();
        let p = Program::parse(lang, e.source).unwrap();
        let (t, _) = run_blocking(lang, e.source, &[]);
        (0..t.steps.len()).map(|i| narrate(&p, &t, i)).collect()
    }

    fn has(all: &[String], want: &[&str]) {
        for w in want {
            assert!(all.iter().any(|x| x == w), "falta «{w}» en:\n{}", all.join("\n"));
        }
    }

    #[test]
    fn cuenta_dijkstra_con_valores() {
        has(
            &all(Lang::Python, "Dijkstra"),
            &[
                "Toma vecino = 'B', peso = 4  de grafo[actual]",
                "¿nuevo < distancia[vecino]  →  3 < 4?  Sí",
                "distancia['B'] = 3",
                "nuevo = 2 + 1  →  3",
                "¿actual in visitados  →  'B' in visitados?  Sí",
                "¿cola?  No: el ciclo termina",
                "costo, actual = heapq.heappop(cola)  →  0, 'A'",
                "Muestra: De A a F: A -> C -> B -> D -> E -> F = 13",
            ],
        );
    }

    #[test]
    fn cuenta_en_c() {
        has(
            &all(Lang::C, "Dijkstra"),
            &[
                "¿vecino < V  →  0 < V?  Sí: da otra vuelta",
                "nuevo = 0 + 4  →  4",
                "¿nuevo < distancia[vecino]  →  4 < INT_MAX?  Sí",
                "distancia[1] = 3",
                "visitado[0] = true",
                "Muestra: De 0 a 5: 13",
            ],
        );
        has(&all(Lang::C, "Merge sort"), &["temporal[0] = 27", "¿lista[i] <= lista[j]  →  38 <= 27?  No", "lista = [38, 27, 43, 3, 9, 82, 10, 19]", "Hace merge_sort(lista, 0, 3)"]);
        has(&all(Lang::C, "Quicksort"), &["t = 7", "i aumenta en 1  →  1"]);
        has(&all(Lang::C, "Invertir lista enlazada"), &["actual->siguiente = NULL", "previo = actual  →  Nodo 1", "¿actual != NULL  →  NULL != NULL?  No: el ciclo termina"]);
    }

    #[test]
    fn todo_paso_de_los_ejemplos_tiene_texto() {
        for e in crate::examples::ALL {
            let p = Program::parse(e.lang, e.source).unwrap();
            let (t, _) = run_blocking(e.lang, e.source, &[]);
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
