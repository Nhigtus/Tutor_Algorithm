//! Datos de una ejecución. Los pasos citan marcos y valores por número,
//! así una matriz que no cambia se guarda una sola vez.

use serde::Deserialize;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "k")]
pub enum Value {
    #[serde(rename = "n")]
    Num { v: String },
    #[serde(rename = "s")]
    Str { v: String },
    /// None, True, False y recortes.
    #[serde(rename = "a")]
    Atom { v: String },
    #[serde(rename = "q")]
    Seq { t: String, len: usize, i: Vec<Value> },
    #[serde(rename = "m")]
    Map { len: usize, i: Vec<(Value, Value)> },
    /// Objeto de una clase del usuario; `id` permite dibujar enlaces.
    #[serde(rename = "o")]
    Obj { c: String, id: u32, f: Vec<(String, Value)> },
    /// Referencia a un objeto que ya está abierto más arriba.
    #[serde(rename = "r")]
    Ref { id: u32 },
    #[serde(rename = "x")]
    Other { v: String },
}

impl Value {
    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Num { v } => v.parse().ok(),
            _ => None,
        }
    }

    pub fn int(&self) -> Option<i64> {
        match self {
            Value::Num { v } => v.parse().ok(),
            _ => None,
        }
    }

    pub fn is_scalar(&self) -> bool {
        !matches!(self, Value::Seq { .. } | Value::Map { .. } | Value::Obj { .. })
    }

    pub fn items(&self) -> Option<&[Value]> {
        match self {
            Value::Seq { i, .. } => Some(i),
            _ => None,
        }
    }

    /// Texto corto para casillas y etiquetas.
    pub fn text_max(&self, max: usize) -> String {
        let mut s = String::new();
        self.write(&mut s, max, 0);
        if s.chars().count() > max {
            s = s.chars().take(max.saturating_sub(1)).collect::<String>() + "…";
        }
        s
    }

    /// Dato principal de un objeto, el que va dentro del círculo de un nodo.
    pub fn object_label(&self) -> String {
        const NAMES: &[&str] = &["valor", "dato", "clave", "value", "val", "key", "data", "info", "nombre", "v"];
        let Value::Obj { c, f, .. } = self else { return self.text_max(12) };
        let scalar = |v: &Value| v.is_scalar() && !matches!(v, Value::Ref { .. } | Value::Other { .. });
        NAMES
            .iter()
            .find_map(|n| f.iter().find(|(k, v)| k.trim_start_matches('_') == *n && scalar(v)))
            .or_else(|| f.iter().find(|(_, v)| matches!(v, Value::Num { .. } | Value::Str { .. })))
            .map_or_else(|| c.clone(), |(_, v)| v.text_max(12))
    }

    /// Como se escribe en Python: los textos llevan comillas.
    pub fn quoted(&self, max: usize) -> String {
        match self {
            Value::Str { .. } => format!("'{}'", self.text_max(max)),
            _ => self.text_max(max),
        }
    }

    fn write(&self, s: &mut String, max: usize, depth: usize) {
        if s.len() > max * 4 {
            return;
        }
        let list = |s: &mut String, items: &[Value], a: &str, b: &str| {
            s.push_str(a);
            for (n, x) in items.iter().enumerate() {
                if n > 0 {
                    s.push_str(", ");
                }
                x.write(s, max, depth + 1);
            }
            s.push_str(b);
        };
        match self {
            Value::Num { v } => s.push_str(match v.as_str() {
                "inf" => "∞",
                "-inf" => "-∞",
                v => v,
            }),
            Value::Atom { v } | Value::Other { v } => s.push_str(v),
            Value::Str { v } if depth == 0 => s.push_str(&v.replace('\n', "\\n")),
            Value::Str { v } => s.push_str(&format!("'{}'", v.replace('\n', "\\n"))),
            Value::Seq { t, i, .. } => match t.as_str() {
                "tuple" => list(s, i, "(", ")"),
                "set" => list(s, i, "{", "}"),
                _ => list(s, i, "[", "]"),
            },
            Value::Map { i, .. } => {
                s.push('{');
                for (n, (k, v)) in i.iter().enumerate() {
                    if n > 0 {
                        s.push_str(", ");
                    }
                    k.write(s, max, depth + 1);
                    s.push_str(": ");
                    v.write(s, max, depth + 1);
                }
                s.push('}');
            }
            Value::Obj { c, f, .. } => {
                s.push_str(c);
                s.push('(');
                for (n, (k, v)) in f.iter().enumerate() {
                    if n > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(k);
                    s.push('=');
                    v.write(s, max, depth + 1);
                }
                s.push(')');
            }
            Value::Ref { id } => s.push_str(&format!("↺ objeto {id}")),
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct FrameSnap {
    /// Nombre de la función; vacío para el programa principal.
    #[serde(rename = "n")]
    pub name: String,
    /// Cuántas de las primeras variables son argumentos.
    #[serde(rename = "a")]
    pub args: usize,
    #[serde(rename = "v")]
    pub vars: Vec<(String, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// La línea está a punto de ejecutarse.
    Line,
    Call,
    Return,
    End,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(from = "(usize, u8, Vec<usize>, usize, i64)")]
pub struct Step {
    pub line: usize,
    pub event: Event,
    pub frames: Vec<usize>,
    pub out_len: usize,
    pub returned: Option<usize>,
}

impl From<(usize, u8, Vec<usize>, usize, i64)> for Step {
    fn from((line, e, frames, out_len, r): (usize, u8, Vec<usize>, usize, i64)) -> Self {
        let event = [Event::Line, Event::Call, Event::Return, Event::End][e.min(3) as usize];
        Step { line, event, frames, out_len, returned: usize::try_from(r).ok() }
    }
}

#[derive(Clone, Debug)]
pub struct ErrorInfo {
    pub class: String,
    pub message: String,
    pub line: usize,
}

#[derive(Default, Debug)]
pub struct Trace {
    pub values: Vec<Value>,
    pub frames: Vec<FrameSnap>,
    pub steps: Vec<Step>,
    pub output: String,
    pub error: Option<ErrorInfo>,
}

impl Trace {
    pub fn frame(&self, step: usize, depth: usize) -> Option<&FrameSnap> {
        self.frames.get(*self.steps.get(step)?.frames.get(depth)?)
    }

    pub fn var(&self, step: usize, depth: usize, name: &str) -> Option<&Value> {
        let (_, id) = self.frame(step, depth)?.vars.iter().find(|(n, _)| n == name)?;
        self.values.get(*id)
    }

    /// Busca como Python: primero la función activa, luego lo global.
    pub fn lookup(&self, step: usize, name: &str) -> Option<&Value> {
        let top = self.steps.get(step)?.frames.len().checked_sub(1)?;
        self.var(step, top, name).or_else(|| self.var(step, 0, name))
    }

    /// Una llamada con sus argumentos: `fib(n=3)`.
    pub fn call_text(&self, step: usize, depth: usize) -> String {
        let Some(f) = self.frame(step, depth) else { return String::new() };
        let args: Vec<_> = f.vars[..f.args.min(f.vars.len())]
            .iter()
            .map(|(n, id)| format!("{n}={}", self.values[*id].quoted(16)))
            .collect();
        format!("{}({})", f.name, args.join(", "))
    }

    pub fn output_at(&self, step: usize) -> &str {
        let n = self.steps.get(step).map_or(0, |s| s.out_len).min(self.output.len());
        self.output.get(..n).unwrap_or(&self.output)
    }

    /// Siguiente paso de la misma función (o de quien la llamó).
    pub fn step_over(&self, from: usize) -> usize {
        let depth = self.steps[from].frames.len();
        (from + 1..self.steps.len())
            .find(|&i| self.steps[i].frames.len() <= depth && self.steps[i].event != Event::Call)
            .unwrap_or(self.steps.len() - 1)
    }

    /// Veces que cada línea se ha ejecutado hasta `step`, por número de línea.
    pub fn line_counts(&self, step: usize) -> Vec<u32> {
        let mut c = vec![];
        for s in self.steps.iter().take(step + 1).filter(|s| s.event == Event::Line) {
            if c.len() <= s.line {
                c.resize(s.line + 1, 0);
            }
            c[s.line] += 1;
        }
        c
    }

    /// Paso en que esta misma llamada sigue después de `step`: ahí ya se ve su efecto.
    pub fn next_in_frame(&self, step: usize) -> Option<usize> {
        let depth = self.steps[step].frames.len();
        for (n, s) in self.steps.iter().enumerate().skip(step + 1) {
            if s.frames.len() < depth {
                return None;
            }
            if s.frames.len() == depth && s.event != Event::Call {
                return Some(n);
            }
        }
        None
    }
}
