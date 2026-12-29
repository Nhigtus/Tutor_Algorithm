//! Pistas para los dibujos: qué posiciones de qué estructuras usa cada línea.
//! Con `dp[i - 1][w - peso[i]]` se puede iluminar la casilla exacta que se lee.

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
                    _ => return None,
                }))
            }
            Index::Len(x) => match x.eval(env)? {
                Value::Seq { len, .. } | Value::Map { len, .. } => Some(int(len as i64)),
                Value::Str { v } => Some(int(v.chars().count() as i64)),
                _ => None,
            },
            Index::Item(base, i) => {
                let i = i.eval(env)?;
                match base.eval(env)? {
                    Value::Seq { i: items, len, .. } => items.get(position(&i, len)?).cloned(),
                    Value::Map { i: items, .. } => {
                        items.into_iter().find(|(k, _)| *k == i).map(|(_, v)| v)
                    }
                    Value::Str { v } => {
                        let n = position(&i, v.chars().count())?;
                        v.chars().nth(n).map(|c| Value::Str { v: c.into() })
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
        "string" => Index::Const(Value::Str { v: text().trim_matches(['"', '\'']).into() }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Program;

    #[test]
    fn calcula_casillas() {
        let src = "dp[i][w] = max(dp[i - 1][w], dp[i-1][w - peso[i-1]])\n";
        let p = Program::parse(src).unwrap();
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
