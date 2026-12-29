//! De código C a bloques y pistas. Es el equivalente de `blocks.rs` y `hints.rs`
//! para Python, y produce exactamente los mismos datos.

use super::blocks::{first_error, lines, Block, Category, Part, Program, Section};
use super::hints::{Access, Index};
use crate::lang::Lang;
use crate::runner::trace::Value;
use std::ops::Range;
use tree_sitter::{Node, Parser, Tree};

pub fn tree(src: &str) -> Option<Tree> {
    let mut p = Parser::new();
    p.set_language(&tree_sitter_c::LANGUAGE.into()).expect("gramática de C incompatible");
    p.parse(src, None)
}

pub fn parse(src: &str) -> Result<Program, usize> {
    let tree = tree(src).ok_or(1usize)?;
    let root = tree.root_node();
    if root.has_error() {
        return Err(first_error(root).unwrap_or(1));
    }
    let b = Builder { src };
    let mut accesses = vec![];
    walk(root, src, "", 1, false, &mut accesses);
    Ok(Program { lang: Lang::C, blocks: b.body(root, false), accesses, raw_rows: vec![] })
}

struct Builder<'a> {
    src: &'a str,
}

/// Quita los paréntesis de una condición.
fn inner(n: Node) -> Node {
    if n.kind() == "parenthesized_expression" { n.named_child(0).unwrap_or(n) } else { n }
}

/// `*v[3]` declara `v`.
fn declared(n: Node) -> Option<Node> {
    match n.kind() {
        "identifier" | "field_identifier" | "type_identifier" => Some(n),
        _ => n.child_by_field_name("declarator").or_else(|| n.named_child(0)).and_then(declared),
    }
}

impl Builder<'_> {
    fn part(&self, range: Range<usize>) -> Part {
        let text = self.src[range.clone()].split_whitespace().collect::<Vec<_>>().join(" ");
        Part::Expr { text, range }
    }
    fn expr(&self, n: Node) -> Part {
        self.part(n.byte_range())
    }
    fn field(&self, n: Node, name: &str) -> Part {
        n.child_by_field_name(name).map_or(Part::Word("…"), |x| self.expr(inner(x)))
    }

    fn body(&self, n: Node, in_switch: bool) -> Vec<Block> {
        let mut out: Vec<Block> = vec![];
        let mut c = n.walk();
        for x in n.named_children(&mut c) {
            let row = x.start_position().row + 1;
            if x.kind() == "comment" && out.last().is_some_and(|b| b.lines.contains(&row)) {
                continue;
            }
            out.push(self.statement(x, in_switch));
        }
        out
    }

    fn simple(&self, n: Node, category: Category, parts: Vec<Part>) -> Block {
        // Las directivas incluyen su salto de línea: aquí no cuenta.
        let text = &self.src[n.byte_range()];
        let range = n.start_byte()..n.start_byte() + text.trim_end().len();
        let start = n.start_position().row + 1;
        let lines = start..start + self.src[range.clone()].matches('\n').count() + 1;
        Block { category, range, parts, lines, sections: vec![] }
    }

    fn compound(&self, n: Node, category: Category, sections: Vec<Section>) -> Block {
        Block { category, range: n.byte_range(), parts: vec![], lines: lines(n), sections }
    }

    fn section(&self, n: Node, header: Vec<Part>, body: Option<Node>, in_switch: bool) -> Section {
        let start = n.start_position().row + 1;
        let braces = body.filter(|b| b.kind() == "compound_statement").map(|b| b.byte_range());
        let blocks = match body {
            Some(b) if braces.is_some() => self.body(b, in_switch),
            Some(b) => vec![self.statement(b, in_switch)],
            None => vec![],
        };
        let end = body.map_or(start + 1, |b| {
            let row = b.start_position().row + 1;
            // La llave cierra el encabezado; una instrucción suelta va después.
            if braces.is_some() { row + 1 } else { row.max(start + 1) }
        });
        Section { header, lines: start..end.max(start + 1), body: blocks, free: braces.is_some(), braces }
    }

    fn branches(&self, n: Node, first: &'static str, in_switch: bool, out: &mut Vec<Section>) {
        let h = vec![Part::Word(first), self.field(n, "condition")];
        out.push(self.section(n, h, n.child_by_field_name("consequence"), in_switch));
        let Some(e) = n.child_by_field_name("alternative") else { return };
        let mut c = e.walk();
        let Some(b) = e.named_children(&mut c).find(|x| x.kind() != "comment") else { return };
        if b.kind() == "if_statement" {
            self.branches(b, "si no, si", in_switch, out);
        } else {
            out.push(self.section(e, vec![Part::Word("si no")], Some(b), in_switch));
        }
    }

    /// Partes de `int i = 0, *p`.
    fn declaration(&self, n: Node) -> Vec<Part> {
        use Part::Word;
        let mut p = vec![Word("crear"), self.field(n, "type")];
        let mut c = n.walk();
        for (i, d) in n.children_by_field_name("declarator", &mut c).enumerate() {
            if i > 0 {
                p.push(Word(","));
            }
            if d.kind() == "init_declarator" {
                p.extend([self.field(d, "declarator"), Word("="), self.field(d, "value")]);
            } else {
                p.push(self.expr(d));
            }
        }
        p
    }

    fn statement(&self, n: Node, in_switch: bool) -> Block {
        use Category::*;
        use Part::Word;
        let body = n.child_by_field_name("body");
        match n.kind() {
            "function_definition" => {
                let mut d = n.child_by_field_name("declarator");
                while let Some(x) = d.filter(|x| x.kind() == "pointer_declarator") {
                    d = x.child_by_field_name("declarator");
                }
                let (Some(d), Some(t)) = (d, n.child_by_field_name("type")) else {
                    return self.simple(n, Code, vec![self.expr(n)]);
                };
                let mut h = vec![Word("definir"), self.field(d, "declarator"), self.field(d, "parameters")];
                let ret = self.src[t.start_byte()..d.start_byte()].trim_end();
                if ret != "void" {
                    h.extend([Word("que devuelve"), self.part(t.start_byte()..t.start_byte() + ret.len())]);
                }
                self.compound(n, Function, vec![self.section(n, h, body, false)])
            }
            "if_statement" => {
                let mut s = vec![];
                self.branches(n, "si", in_switch, &mut s);
                self.compound(n, Decision, s)
            }
            "while_statement" => {
                let h = vec![Word("mientras"), self.field(n, "condition")];
                self.compound(n, Loop, vec![self.section(n, h, body, false)])
            }
            "for_statement" => {
                let mut h = vec![];
                if let Some(i) = n.child_by_field_name("initializer") {
                    let text = self.src[i.byte_range()].trim_end_matches(|c: char| c == ';' || c.is_whitespace());
                    h.extend([Word("empezar con"), self.part(i.start_byte()..i.start_byte() + text.len())]);
                }
                if let Some(c) = n.child_by_field_name("condition") {
                    h.extend([Word("mientras"), self.expr(c)]);
                } else {
                    h.push(Word("repetir siempre"));
                }
                if let Some(u) = n.child_by_field_name("update") {
                    h.extend([Word("y luego"), self.expr(u)]);
                }
                self.compound(n, Loop, vec![self.section(n, h, body, false)])
            }
            "do_statement" => {
                let mut s = vec![self.section(n, vec![Word("repetir")], body, false)];
                if let Some(c) = n.child_by_field_name("condition") {
                    s.push(self.section(c, vec![Word("mientras"), self.expr(inner(c))], None, false));
                }
                self.compound(n, Loop, s)
            }
            "switch_statement" => {
                let h = vec![Word("según"), self.field(n, "condition")];
                let mut s = vec![self.section(n, h, None, true)];
                if let Some(b) = body {
                    let mut c = b.walk();
                    for k in b.named_children(&mut c).filter(|k| k.kind() == "case_statement") {
                        let value = k.child_by_field_name("value");
                        let h = match value {
                            Some(v) => vec![Word("caso"), self.expr(v)],
                            None => vec![Word("en otro caso")],
                        };
                        let start = k.start_position().row + 1;
                        let mut c = k.walk();
                        let mut body: Vec<Block> = vec![];
                        for x in k.named_children(&mut c).filter(|x| Some(*x) != value) {
                            let row = x.start_position().row + 1;
                            if x.kind() == "comment" && (row == start || body.last().is_some_and(|b| b.lines.contains(&row))) {
                                continue;
                            }
                            body.push(self.statement(x, true));
                        }
                        s.push(Section { header: h, lines: start..start + 1, body, free: true, braces: None });
                    }
                }
                self.compound(n, Decision, s)
            }
            "compound_statement" => {
                self.compound(n, Structure, vec![self.section(n, vec![Word("bloque")], Some(n), in_switch)])
            }
            "type_definition" | "struct_specifier" | "union_specifier" => {
                let s = if n.kind() == "type_definition" { n.child_by_field_name("type").unwrap_or(n) } else { n };
                let Some(b) = s.child_by_field_name("body").filter(|b| b.kind() == "field_declaration_list") else {
                    return self.simple(n, Structure, vec![self.expr(n)]);
                };
                let name = n.child_by_field_name("declarator").or_else(|| s.child_by_field_name("name"));
                let mut h = vec![Word("estructura")];
                h.extend(name.map(|x| self.expr(x)));
                let mut c = b.walk();
                let fields = b
                    .named_children(&mut c)
                    .map(|f| {
                        if f.kind() == "comment" {
                            return self.simple(f, Comment, vec![self.expr(f)]);
                        }
                        let from = f.child_by_field_name("declarator").map_or(f.start_byte(), |d| d.start_byte());
                        let end = f.end_byte() - self.src[f.byte_range()].ends_with(';') as usize;
                        self.simple(f, Data, vec![self.field(f, "type"), self.part(from..end)])
                    })
                    .collect();
                let start = n.start_position().row + 1;
                let lines = start..(b.start_position().row + 2).max(start + 1);
                let sec = Section { header: h, lines, body: fields, free: true, braces: Some(b.byte_range()) };
                self.compound(n, Structure, vec![sec])
            }
            "declaration" => {
                let proto = n.child_by_field_name("declarator").is_some_and(|d| {
                    let mut d = Some(d);
                    while let Some(x) = d.filter(|x| x.kind() == "pointer_declarator") {
                        d = x.child_by_field_name("declarator");
                    }
                    d.is_some_and(|d| d.kind() == "function_declarator" && d.child_by_field_name("declarator").is_some_and(|x| x.kind() == "identifier"))
                });
                if proto {
                    let end = n.end_byte() - 1;
                    return self.simple(n, Structure, vec![Word("anunciar"), self.part(n.start_byte()..end)]);
                }
                self.simple(n, Data, self.declaration(n))
            }
            "return_statement" => {
                let mut p = vec![Word("devolver")];
                p.extend(n.named_child(0).filter(|x| x.kind() != "comment").map(|x| self.expr(x)));
                self.simple(n, Flow, p)
            }
            "break_statement" => {
                self.simple(n, Flow, vec![Word(if in_switch { "terminar el caso" } else { "salir del ciclo" })])
            }
            "continue_statement" => self.simple(n, Flow, vec![Word("pasar a la siguiente vuelta")]),
            "preproc_include" => self.simple(n, Structure, vec![Word("usar"), self.field(n, "path")]),
            "preproc_def" | "preproc_function_def" => {
                let name = n.child_by_field_name("name").map_or(n.byte_range(), |x| x.byte_range());
                let end = n.child_by_field_name("parameters").map_or(name.end, |p| p.end_byte());
                let mut p = vec![Word("constante"), self.part(name.start..end)];
                if let Some(v) = n.child_by_field_name("value") {
                    let len = self.src[v.byte_range()].trim_end().len();
                    p.extend([Word("="), self.part(v.start_byte()..v.start_byte() + len)]);
                }
                self.simple(n, Structure, p)
            }
            "enum_specifier" => self.simple(n, Structure, vec![self.expr(n)]),
            "comment" => self.simple(n, Comment, vec![self.expr(n)]),
            "expression_statement" => match n.named_child(0) {
                Some(e) => self.expression(n, e),
                None => self.simple(n, Flow, vec![Word("no hacer nada")]),
            },
            _ => self.simple(n, Code, vec![self.expr(n)]),
        }
    }

    fn expression(&self, n: Node, e: Node) -> Block {
        use Category::*;
        use Part::Word;
        let op = e.child_by_field_name("operator").map_or("", |o| &self.src[o.byte_range()]);
        match e.kind() {
            "assignment_expression" => {
                let word = match op {
                    "=" => "=",
                    "+=" => "aumenta en",
                    "-=" => "disminuye en",
                    "*=" => "se multiplica por",
                    "/=" => "se divide entre",
                    "%=" => "queda en el residuo entre",
                    _ => return self.simple(n, Data, vec![self.expr(e)]),
                };
                self.simple(n, Data, vec![self.field(e, "left"), Word(word), self.field(e, "right")])
            }
            "update_expression" => {
                let w = if op == "++" { "aumenta en 1" } else { "disminuye en 1" };
                self.simple(n, Data, vec![self.field(e, "argument"), Word(w)])
            }
            "call_expression" => {
                let name = e.child_by_field_name("function").map_or("", |f| &self.src[f.byte_range()]);
                let word = match name {
                    "printf" | "puts" | "putchar" => "mostrar",
                    "scanf" => "leer",
                    _ => return self.simple(n, Data, vec![Word("hacer"), self.expr(e)]),
                };
                let mut p = vec![Word(word)];
                if let Some(a) = e.child_by_field_name("arguments") {
                    let mut c = a.walk();
                    p.extend(a.named_children(&mut c).map(|a| self.expr(a)));
                }
                self.simple(n, Io, p)
            }
            _ => self.simple(n, Code, vec![self.expr(e)]),
        }
    }
}

// ---- Pistas ----

fn walk(n: Node, src: &str, func: &str, line: usize, write: bool, out: &mut Vec<Access>) {
    let (mut func, mut line) = (func, line);
    let kind = n.kind();
    let here = n.start_position().row + 1;
    if kind == "function_definition" {
        func = n.child_by_field_name("declarator").and_then(declared).map_or("", |x| &src[x.byte_range()]);
    }
    if kind.ends_with("_statement") || kind == "declaration" {
        line = here;
    }
    // Los corchetes de `int v[n]` declaran, no leen una casilla.
    if kind == "array_declarator" {
        return;
    }
    if kind == "subscript_expression" {
        let mut dims = vec![];
        let mut cur = n;
        while cur.kind() == "subscript_expression" {
            let i = cur.child_by_field_name("index");
            dims.push(i.and_then(|i| index(i, src)));
            if let Some(i) = i {
                walk(i, src, func, line, false, out);
            }
            match cur.child_by_field_name("argument") {
                Some(v) => cur = v,
                None => return,
            }
        }
        dims.reverse();
        if cur.kind() == "identifier" {
            if let Some(dims) = dims.into_iter().collect::<Option<Vec<_>>>() {
                out.push(Access { base: src[cur.byte_range()].into(), dims, line, func: func.into(), write });
            }
        } else {
            walk(cur, src, func, line, false, out);
        }
        return;
    }
    let target = match kind {
        "assignment_expression" => n.child_by_field_name("left"),
        "update_expression" => n.child_by_field_name("argument"),
        _ => None,
    };
    let last = (kind == "do_statement").then(|| n.child_by_field_name("condition")).flatten();
    let mut c = n.walk();
    for x in n.named_children(&mut c) {
        let line = if Some(x) == last { x.start_position().row + 1 } else { line };
        walk(x, src, func, line, Some(x) == target, out);
    }
}

pub fn index(n: Node, src: &str) -> Option<Index> {
    let text = || src[n.byte_range()].to_string();
    let field = |f: &str| n.child_by_field_name(f).and_then(|x| index(x, src)).map(Box::new);
    let int = |v: i64| Index::Const(Value::Num { v: v.to_string() });
    let op = n.child_by_field_name("operator").map_or("", |o| &src[o.byte_range()]);
    Some(match n.kind() {
        "number_literal" => int(text().trim_end_matches(['u', 'U', 'l', 'L']).parse().ok()?),
        "char_literal" => Index::Const(Value::Str { v: text().trim_matches('\'').into(), d: false }),
        "identifier" => Index::Var(text()),
        "null" => Index::Const(Value::Atom { v: "NULL".into() }),
        "parenthesized_expression" => index(n.named_child(0)?, src)?,
        "unary_expression" if op == "-" => Index::Neg(field("argument")?),
        "binary_expression" => Index::Bin(field("left")?, op.into(), field("right")?),
        "subscript_expression" => Index::Item(field("argument")?, field("index")?),
        "field_expression" => {
            let f = n.child_by_field_name("field")?;
            Index::Field(field("argument")?, src[f.byte_range()].into())
        }
        "pointer_expression" if op == "*" => Index::Deref(field("argument")?),
        // `v[i++]` usa el valor de antes; `v[++i]`, el de después.
        "update_expression" => {
            let v = field("argument")?;
            if n.child(0)?.kind() == "++" {
                Index::Bin(v, "+".into(), Box::new(int(1)))
            } else if n.child(0)?.kind() == "--" {
                Index::Bin(v, "-".into(), Box::new(int(1)))
            } else {
                *v
            }
        }
        "call_expression" => {
            let f = n.child_by_field_name("function")?;
            let args = n.child_by_field_name("arguments")?;
            if &src[f.byte_range()] != "strlen" || args.named_child_count() != 1 {
                return None;
            }
            Index::Len(Box::new(index(args.named_child(0)?, src)?))
        }
        _ => return None,
    })
}

pub fn replace_values<'a>(
    n: Node,
    src: &str,
    env: &impl Fn(&str) -> Option<&'a Value>,
    out: &mut String,
    at: &mut usize,
) {
    let kind = n.kind();
    let op = n.child_by_field_name("operator").map_or("", |o| &src[o.byte_range()]);
    if matches!(kind, "string_literal" | "sizeof_expression" | "update_expression" | "type_descriptor")
        || (kind == "pointer_expression" && op == "&")
    {
        return;
    }
    if matches!(kind, "identifier" | "subscript_expression" | "field_expression" | "pointer_expression" | "call_expression") {
        let value = index(n, src).and_then(|i| i.eval(env)).filter(Value::is_scalar);
        if let Some(v) = value.filter(|v| !matches!(v, Value::Other { .. } | Value::Ref { .. })) {
            out.push_str(&src[*at..n.start_byte()]);
            out.push_str(&v.quoted(24));
            *at = n.end_byte();
            return;
        }
    }
    let skip = if kind == "call_expression" { n.child_by_field_name("function") } else { None };
    let mut c = n.walk();
    for x in n.named_children(&mut c) {
        if Some(x) != skip {
            replace_values(x, src, env, out, at);
        }
    }
}

/// Analiza una expresión suelta: `(árbol, texto analizado, inicio, nodo)`.
pub fn with_expr<T>(expr: &str, f: impl Fn(Node, &str) -> T) -> Option<T> {
    let src = format!("int _ = {expr};");
    let t = tree(&src)?;
    let v = t.root_node().named_child(0)?.child_by_field_name("declarator")?.child_by_field_name("value")?;
    Some(f(v, &src))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::hints::{value_of, with_values};
    use crate::runner::run_blocking;

    #[test]
    fn bloques_de_c() {
        let src = "#include <stdio.h>\nint *f(int n) {\n    for (int i = 0; i < n; i++) {\n        if (i > 2) {\n            break;\n        } else if (i) i++;\n    }\n    return 0;\n}\n";
        let p = parse(src).unwrap();
        assert_eq!(p.blocks[0].lines, 1..2);
        let f = &p.blocks[1].sections[0];
        assert_eq!(f.lines, 2..3);
        assert_eq!(f.header.last(), Some(&Part::Expr { text: "int *".into(), range: 19..24 }));
        let c = &f.body[0].sections[0];
        assert_eq!((c.lines.clone(), c.free, c.header.len()), (3..4, true, 6));
        let d = &c.body[0];
        assert_eq!(d.sections.len(), 2);
        assert!(d.sections[0].free && !d.sections[1].free);
    }

    #[test]
    fn valores_en_expresiones() {
        let src = "struct N { int d; struct N *s; };\nint main() {\n    int v[3] = {4, 5, 6}, i = 1, *p = &i;\n    struct N b = {7, 0}, a = {3, &b}, *q = &a;\n    char c = 'x';\n    i = 1;\n    return 0;\n}";
        let (t, _) = run_blocking(Lang::C, src, &[]);
        let step = t.steps.iter().position(|s| s.line == 7).unwrap();
        let env = |n: &str| t.lookup(step, n);
        let f = |e: &str| with_values(Lang::C, e, &env);
        assert_eq!(f("v[i] < v[i + 1] && c == 'x'"), "5 < 6 && 'x' == 'x'");
        assert_eq!(f("q->s->d + a.d"), "7 + 3");
        assert_eq!(f("*p + 1"), "1 + 1");
        assert_eq!(f("foo(&i, v[i])"), "foo(&i, 5)");
        assert_eq!(f("q->s->s == NULL"), "NULL == NULL");
        assert_eq!(value_of(Lang::C, "v[2]", &env).unwrap().int(), Some(6));
    }

    #[test]
    fn casillas_que_usa_cada_linea() {
        let p = parse("void f(int *a) {\n    int k = 0, n[3];\n    a[k++] = n[k] + n[1];\n}").unwrap();
        let l: Vec<_> = p.accesses.iter().map(|a| (a.base.as_str(), a.line, a.write, a.func.as_str())).collect();
        assert_eq!(l, [("a", 3, true, "f"), ("n", 3, false, "f"), ("n", 3, false, "f")]);
    }
}
