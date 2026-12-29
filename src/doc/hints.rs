//! Pistas para los dibujos: qué posiciones de qué estructuras usa cada línea.
//! Con `dp[i - 1][w - peso[i]]` se puede iluminar la casilla exacta que se lee.

use crate::lang::Lang;
use crate::runner::trace::Value;
use tree_sitter::Node;

#[derive(Clone, Debug, PartialEq)]
pub enum Index {
    Const(Value),
    Var(String),
    Neg(Box<Index>),
    Bin(Box<Index>, String, Box<Index>),
    Item(Box<Index>, Box<Index>),
    Len(Box<Index>),
    /// `p->sig` o `a.x`.
    Field(Box<Index>, String),
    /// `*p`.
    Deref(Box<Index>),
}

#[derive(Clone, Debug)]
pub struct Access {
    pub base: String,
    pub dims: Vec<Index>,
    /// Líneas de la instrucción completa, contando desde 1.
    pub line: usize,
    /// Función donde aparece; vacío en el programa principal.
    pub func: String,
    pub write: bool,
}

fn int(n: i64) -> Value {
    Value::Num { v: n.to_string() }
}

impl Index {
    /// Calcula el índice con los valores actuales. No ejecuta nada del usuario.
    pub fn eval<'a>(&self, env: &impl Fn(&str) -> Option<&'a Value>) -> Option<Value> {
        match self {
            Index::Const(v) => Some(v.clone()),
            Index::Var(n) => env(n).cloned(),
            Index::Neg(x) => Some(int(x.eval(env)?.int()?.checked_neg()?)),
            Index::Bin(a, op, b) => {
                let (a, b) = (a.eval(env)?.int()?, b.eval(env)?.int()?);
                Some(int(match op.as_str() {
                    "+" => a.checked_add(b)?,
                    "-" => a.checked_sub(b)?,
                    "*" => a.checked_mul(b)?,
                    "//" if b > 0 => a.div_euclid(b),
                    "%" if b > 0 => a.rem_euclid(b),
                    // En C la división entre enteros descarta los decimales.
                    "/" if a >= 0 && b > 0 => a / b,
                    _ => return None,
                }))
            }
            Index::Len(x) => match x.eval(env)? {
                Value::Seq { len, .. } | Value::Map { len, .. } => Some(int(len as i64)),
                Value::Str { v, .. } => Some(int(v.chars().count() as i64)),
                _ => None,
            },
            Index::Field(base, name) => match base.eval(env)? {
                Value::Obj { f, .. } => f.into_iter().find(|(k, _)| k == name).map(|(_, v)| v),
                _ => None,
            },
            Index::Deref(p) => match p.eval(env)? {
                Value::Seq { i, .. } => i.into_iter().next(),
                v @ Value::Obj { .. } => Some(v),
                // «→ x = 5» ya dice cuánto vale el dato apuntado.
                Value::Other { v } => v.split_once(" = ").map(|(_, x)| Value::Atom { v: x.into() }),
                _ => None,
            },
            Index::Item(base, i) => {
                let i = i.eval(env)?;
                match base.eval(env)? {
                    Value::Seq { i: items, len, .. } => items.get(position(&i, len)?).cloned(),
                    Value::Map { i: items, .. } => {
                        items.into_iter().find(|(k, _)| *k == i).map(|(_, v)| v)
                    }
                    Value::Str { v, .. } => {
                        let n = position(&i, v.chars().count())?;
                        v.chars().nth(n).map(|c| Value::Str { v: c.into(), d: false })
                    }
                    _ => None,
                }
            }
        }
    }
}

/// Posición real, aceptando negativos como Python.
pub fn position(i: &Value, len: usize) -> Option<usize> {
    let i = i.int()?;
    let p = if i < 0 { i + len as i64 } else { i };
    usize::try_from(p).ok().filter(|p| *p < len)
}

pub fn collect(root: Node, src: &str) -> Vec<Access> {
    let mut out = vec![];
    walk(root, src, "", 1, false, &mut out);
    out
}

fn walk(n: Node, src: &str, func: &str, line: usize, write: bool, out: &mut Vec<Access>) {
    let (mut func, mut line) = (func, line);
    let kind = n.kind();
    if kind == "function_definition" {
        func = n.child_by_field_name("name").map_or("", |x| &src[x.byte_range()]);
    }
    // «if», «while» y las instrucciones simples empiezan una línea ejecutable.
    if kind.ends_with("_statement") || kind.ends_with("_clause") {
        line = n.start_position().row + 1;
    }
    if kind == "subscript" {
        let mut dims = vec![];
        let mut cur = n;
        while cur.kind() == "subscript" {
            let mut c = cur.walk();
            let idx: Vec<_> = cur.children_by_field_name("subscript", &mut c).collect();
            // `a[i, j]` y las rebanadas no señalan una sola casilla.
            dims.push(if idx.len() == 1 { index(idx[0], src) } else { None });
            for i in idx {
                walk(i, src, func, line, false, out);
            }
            match cur.child_by_field_name("value") {
                Some(v) => cur = v,
                None => return,
            }
        }
        dims.reverse();
        if cur.kind() == "identifier" {
            if let Some(dims) = dims.into_iter().collect::<Option<Vec<_>>>() {
                let base = src[cur.byte_range()].to_string();
                out.push(Access { base, dims, line, func: func.into(), write });
            }
        } else {
            walk(cur, src, func, line, false, out);
        }
        return;
    }
    let left = matches!(kind, "assignment" | "augmented_assignment")
        .then(|| n.child_by_field_name("left"))
        .flatten();
    let mut c = n.walk();
    for x in n.named_children(&mut c) {
        let w = Some(x) == left || (write && matches!(kind, "pattern_list" | "tuple_pattern"));
        walk(x, src, func, line, w, out);
    }
}

fn index(n: Node, src: &str) -> Option<Index> {
    let text = || src[n.byte_range()].to_string();
    let field = |f: &str| n.child_by_field_name(f).and_then(|x| index(x, src)).map(Box::new);
    Some(match n.kind() {
        "integer" => Index::Const(int(text().replace('_', "").parse().ok()?)),
        "string" => Index::Const(Value::Str { v: text().trim_matches(['"', '\'']).into(), d: false }),
        "identifier" => Index::Var(text()),
        "parenthesized_expression" => index(n.named_child(0)?, src)?,
        "unary_operator" if text().starts_with('-') => Index::Neg(field("argument")?),
        "binary_operator" => {
            let op = n.child_by_field_name("operator")?;
            Index::Bin(field("left")?, src[op.byte_range()].into(), field("right")?)
        }
        "subscript" => Index::Item(field("value")?, field("subscript")?),
        "call" => {
            let f = n.child_by_field_name("function")?;
            let args = n.child_by_field_name("arguments")?;
            if &src[f.byte_range()] != "len" || args.named_child_count() != 1 {
                return None;
            }
            Index::Len(Box::new(index(args.named_child(0)?, src)?))
        }
        _ => return None,
    })
}

/// Escribe una expresión con los valores del momento: `nuevo < distancia[v]` → `3 < 4`.
/// Las listas y lo que no se puede calcular se dejan como están.
pub fn with_values<'a>(lang: Lang, expr: &str, env: &impl Fn(&str) -> Option<&'a Value>) -> String {
    if lang == Lang::C {
        let r = super::c::with_expr(expr, |n, src| {
            let mut out = String::new();
            let mut at = n.start_byte();
            super::c::replace_values(n, src, env, &mut out, &mut at);
            out + &src[at..n.end_byte()]
        });
        return r.unwrap_or(expr.into());
    }
    let mut parser = tree_sitter::Parser::new();
    if parser.set_language(&tree_sitter_python::LANGUAGE.into()).is_err() {
        return expr.into();
    }
    let Some(tree) = parser.parse(expr, None) else { return expr.into() };
    let mut out = String::new();
    let mut at = 0;
    replace_values(tree.root_node(), expr, env, &mut out, &mut at);
    out.push_str(&expr[at..]);
    out
}

fn replace_values<'a>(
    n: Node,
    src: &str,
    env: &impl Fn(&str) -> Option<&'a Value>,
    out: &mut String,
    at: &mut usize,
) {
    let kind = n.kind();
    // Dentro de estas hay variables propias que no existen afuera.
    if kind.ends_with("_comprehension") || matches!(kind, "generator_expression" | "lambda" | "string") {
        return;
    }
    if kind == "attribute" {
        // En `torres[destino].pop` solo cambia lo que va entre corchetes.
        if let Some(o) = n.child_by_field_name("object").filter(|o| o.kind() != "identifier") {
            replace_values(o, src, env, out, at);
        }
        return;
    }
    if matches!(kind, "identifier" | "subscript" | "call") {
        let value = index(n, src).and_then(|i| i.eval(env)).filter(Value::is_scalar);
        if let Some(v) = value.filter(|v| !matches!(v, Value::Other { .. } | Value::Ref { .. })) {
            out.push_str(&src[*at..n.start_byte()]);
            out.push_str(&v.quoted(24));
            *at = n.end_byte();
            return;
        }
    }
    let skip = match kind {
        "call" => n.child_by_field_name("function").filter(|f| f.kind() == "identifier"),
        "keyword_argument" => n.child_by_field_name("name"),
        _ => None,
    };
    let mut c = n.walk();
    for x in n.named_children(&mut c) {
        if Some(x) != skip {
            replace_values(x, src, env, out, at);
        }
    }
}

/// Valor de una expresión sencilla: variable, casilla o clave.
pub fn value_of<'a>(lang: Lang, expr: &str, env: &impl Fn(&str) -> Option<&'a Value>) -> Option<Value> {
    if lang == Lang::C {
        return super::c::with_expr(expr, |n, src| super::c::index(n, src)?.eval(env))?;
    }
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&tree_sitter_python::LANGUAGE.into()).ok()?;
    let tree = parser.parse(expr, None)?;
    let mut n = tree.root_node();
    while matches!(n.kind(), "module" | "expression_statement") {
        n = n.named_child(0)?;
    }
    index(n, expr)?.eval(env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Program;

    #[test]
    fn sustituye_valores() {
        let d = Value::Map { len: 1, i: vec![(Value::Str { v: "B".into(), d: false }, int(4))] };
        let (n, v) = (int(3), Value::Str { v: "B".into(), d: false });
        let l = Value::Seq { t: "list".into(), len: 2, i: vec![int(3), int(4)] };
        let env = |x: &str| match x {
            "nuevo" => Some(&n),
            "v" => Some(&v),
            "dist" => Some(&d),
            "l" => Some(&l),
            _ => None,
        };
        let f = |e: &str| with_values(Lang::Python, e, &env);
        assert_eq!(f("nuevo < dist[v]"), "3 < 4");
        assert_eq!(f("(nuevo + 1) * len(l)"), "(3 + 1) * 2");
        assert_eq!(f("v in l and not raro"), "'B' in l and not raro");
        assert_eq!(f("min(l, key=nuevo)"), "min(l, key=3)");
        assert_eq!(f("[nuevo for nuevo in l]"), "[nuevo for nuevo in l]");
        assert_eq!(f("nodo.nuevo"), "nodo.nuevo");
        assert_eq!(value_of(Lang::Python, "dist['B']", &env).unwrap().int(), Some(4));
    }

    #[test]
    fn calcula_casillas() {
        let src = "dp[i][w] = max(dp[i - 1][w], dp[i-1][w - peso[i-1]])\n";
        let p = Program::parse(Lang::Python, src).unwrap();
        let peso = Value::Seq { t: "list".into(), len: 2, i: vec![int(3), int(4)] };
        let (i, w) = (int(2), int(9));
        let env = |n: &str| match n {
            "i" => Some(&i),
            "w" => Some(&w),
            "peso" => Some(&peso),
            _ => None,
        };
        let cells: Vec<_> = p
            .accesses
            .iter()
            .filter(|a| a.base == "dp")
            .map(|a| (a.write, a.dims.iter().map(|d| d.eval(&env).unwrap().int().unwrap()).collect::<Vec<_>>()))
            .collect();
        assert_eq!(cells, [(true, vec![2, 9]), (false, vec![1, 9]), (false, vec![1, 5])]);
    }
}
