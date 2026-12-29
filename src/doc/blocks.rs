//! De código Python a árbol de bloques.
//!
//! Cada bloque y cada expresión conservan su rango de bytes en el texto. Con eso
//! la edición visual cambia solo ese trozo, sin tocar comentarios ni formato del resto.

use super::hints::{self, Access};
use crate::lang::Lang;
use std::ops::Range;
use tree_sitter::{Node, Parser};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Function,
    Decision,
    Loop,
    Data,
    Io,
    Flow,
    Structure,
    Comment,
    /// Código válido sin bloque propio todavía.
    Code,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Word(&'static str),
    Expr { text: String, range: Range<usize> },
}

/// Encabezado con cuerpo: «si …», «si no», «mientras …».
#[derive(Clone, Debug)]
pub struct Section {
    pub header: Vec<Part>,
    /// Líneas del encabezado, contando desde 1.
    pub lines: Range<usize>,
    pub body: Vec<Block>,
    /// Se pueden sacar y meter bloques. Falso en C si el cuerpo no tiene llaves.
    pub free: bool,
    /// En C, desde «{» hasta después de «}».
    pub braces: Option<Range<usize>>,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub category: Category,
    /// Trozo de texto que ocupa; `edit.rs` cambia solo ese trozo.
    pub range: Range<usize>,
    /// Vacío en los bloques que tienen secciones.
    pub parts: Vec<Part>,
    pub lines: Range<usize>,
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub lang: Lang,
    pub blocks: Vec<Block>,
    pub accesses: Vec<Access>,
    /// Renglones (desde 0) que están dentro de un texto """…""": su sangría no se toca.
    pub raw_rows: Vec<usize>,
}

impl Program {
    /// Devuelve la línea del primer error si el código está incompleto.
    pub fn parse(lang: Lang, src: &str) -> Result<Program, usize> {
        if lang == Lang::C {
            return super::c::parse(src);
        }
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_python::LANGUAGE.into())
            .expect("gramática de Python incompatible");
        let tree = parser.parse(src, None).ok_or(1usize)?;
        let root = tree.root_node();
        if root.has_error() {
            return Err(first_error(root).unwrap_or(1));
        }
        let b = Builder { src };
        Ok(Program { lang, blocks: b.body(root), accesses: hints::collect(root, src), raw_rows: raw_rows(root) })
    }

    pub fn block_at(&self, r: &Range<usize>) -> Option<&Block> {
        fn find<'a>(blocks: &'a [Block], r: &Range<usize>) -> Option<&'a Block> {
            blocks.iter().find_map(|b| {
                if b.range == *r { Some(b) } else { b.sections.iter().find_map(|s| find(&s.body, r)) }
            })
        }
        find(&self.blocks, r)
    }

    /// Bloque simple que ocupa la línea dada.
    pub fn simple_at(&self, line: usize) -> Option<&Block> {
        fn find(blocks: &[Block], line: usize) -> Option<&Block> {
            blocks.iter().find_map(|b| {
                if b.sections.is_empty() {
                    b.lines.contains(&line).then_some(b)
                } else {
                    b.sections.iter().find_map(|s| find(&s.body, line))
                }
            })
        }
        find(&self.blocks, line)
    }

    /// Sección cuyo encabezado ocupa la línea dada.
    pub fn section_at(&self, line: usize) -> Option<(&Block, &Section)> {
        fn find(blocks: &[Block], line: usize) -> Option<(&Block, &Section)> {
            blocks.iter().find_map(|b| {
                b.sections.iter().find_map(|s| {
                    if s.lines.contains(&line) {
                        Some((b, s))
                    } else {
                        find(&s.body, line)
                    }
                })
            })
        }
        find(&self.blocks, line)
    }
}

fn raw_rows(n: Node) -> Vec<usize> {
    if n.kind() == "string" {
        return (n.start_position().row + 1..=n.end_position().row).collect();
    }
    let mut c = n.walk();
    let rows = n.children(&mut c).flat_map(raw_rows).collect();
    rows
}

pub fn first_error(n: Node) -> Option<usize> {
    if n.is_error() || n.is_missing() {
        return Some(n.start_position().row + 1);
    }
    let mut c = n.walk();
    let found = n.children(&mut c).filter(|x| x.has_error()).find_map(first_error);
    found
}

pub fn lines(n: Node) -> Range<usize> {
    n.start_position().row + 1..n.end_position().row + 2
}

struct Builder<'a> {
    src: &'a str,
}

impl Builder<'_> {
    fn text(&self, n: Node) -> String {
        let s = &self.src[n.byte_range()];
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn expr(&self, n: Node) -> Part {
        Part::Expr { text: self.text(n), range: n.byte_range() }
    }

    fn field(&self, n: Node, name: &str) -> Part {
        match n.child_by_field_name(name) {
            Some(x) => self.expr(x),
            None => Part::Word("…"),
        }
    }

    fn body(&self, n: Node) -> Vec<Block> {
        let mut out: Vec<Block> = vec![];
        let mut c = n.walk();
        for child in n.named_children(&mut c) {
            // Comentario al final de una línea de código: pertenece a esa línea.
            let row = child.start_position().row + 1;
            if child.kind() == "comment" && out.last().is_some_and(|b| b.lines.contains(&row)) {
                continue;
            }
            out.push(self.statement(child));
        }
        out
    }

    fn simple(&self, n: Node, category: Category, parts: Vec<Part>) -> Block {
        Block { category, range: n.byte_range(), parts, lines: lines(n), sections: vec![] }
    }

    fn compound(&self, n: Node, category: Category, sections: Vec<Section>) -> Block {
        Block { category, range: n.byte_range(), parts: vec![], lines: lines(n), sections }
    }

    fn section(&self, n: Node, header: Vec<Part>, body: Option<Node>) -> Section {
        let start = n.start_position().row + 1;
        let end = body.map_or(start + 1, |b| (b.start_position().row + 1).max(start + 1));
        let body = body.map(|b| self.body(b)).unwrap_or_default();
        Section { header, lines: start..end, body, free: true, braces: None }
    }

    /// Ramas «elif», «else», «except» y «finally».
    fn branches(&self, n: Node, else_word: &'static str) -> Vec<Section> {
        let mut out = vec![];
        let mut c = n.walk();
        for x in n.named_children(&mut c) {
            let last_block = || {
                let mut c = x.walk();
                let b = x.named_children(&mut c).filter(|k| k.kind() == "block").last();
                b
            };
            let sec = match x.kind() {
                "elif_clause" => self.section(
                    x,
                    vec![Part::Word("si no, si"), self.field(x, "condition")],
                    x.child_by_field_name("consequence"),
                ),
                "else_clause" => {
                    self.section(x, vec![Part::Word(else_word)], x.child_by_field_name("body"))
                }
                "except_clause" | "except_group_clause" => {
                    let mut h = vec![Part::Word("si hay error")];
                    let mut c = x.walk();
                    h.extend(
                        x.named_children(&mut c)
                            .filter(|k| !matches!(k.kind(), "block" | "comment"))
                            .map(|k| self.expr(k)),
                    );
                    self.section(x, h, last_block())
                }
                "finally_clause" => self.section(x, vec![Part::Word("al final, siempre")], last_block()),
                _ => continue,
            };
            out.push(sec);
        }
        out
    }

    fn statement(&self, n: Node) -> Block {
        use Category::*;
        use Part::Word;
        let body = n.child_by_field_name("body");
        match n.kind() {
            "function_definition" => {
                let h = vec![Word("definir"), self.field(n, "name"), self.field(n, "parameters")];
                self.compound(n, Function, vec![self.section(n, h, body)])
            }
            "class_definition" => {
                let mut h = vec![Word("clase"), self.field(n, "name")];
                if let Some(s) = n.child_by_field_name("superclasses") {
                    h.push(self.expr(s));
                }
                self.compound(n, Structure, vec![self.section(n, h, body)])
            }
            "decorated_definition" => match n.child_by_field_name("definition") {
                Some(d) => Block { range: n.byte_range(), ..self.statement(d) },
                None => self.simple(n, Code, vec![self.expr(n)]),
            },
            "if_statement" => {
                let h = vec![Word("si"), self.field(n, "condition")];
                let mut s = vec![self.section(n, h, n.child_by_field_name("consequence"))];
                s.extend(self.branches(n, "si no"));
                self.compound(n, Decision, s)
            }
            "while_statement" => {
                let h = vec![Word("mientras"), self.field(n, "condition")];
                let mut s = vec![self.section(n, h, body)];
                s.extend(self.branches(n, "si terminó sin romper"));
                self.compound(n, Loop, s)
            }
            "for_statement" => {
                let h = vec![Word("para cada"), self.field(n, "left"), Word("en"), self.field(n, "right")];
                let mut s = vec![self.section(n, h, body)];
                s.extend(self.branches(n, "si terminó sin romper"));
                self.compound(n, Loop, s)
            }
            "try_statement" => {
                let mut s = vec![self.section(n, vec![Word("intentar")], body)];
                s.extend(self.branches(n, "si no hubo error"));
                self.compound(n, Decision, s)
            }
            "with_statement" => {
                let mut c = n.walk();
                let clause = n.named_children(&mut c).find(|k| k.kind() == "with_clause");
                let mut h = vec![Word("usando")];
                h.extend(clause.map(|k| self.expr(k)));
                self.compound(n, Structure, vec![self.section(n, h, body)])
            }
            "match_statement" => {
                let h = vec![Word("según"), self.field(n, "subject")];
                let mut s = vec![self.section(n, h, None)];
                if let Some(b) = body {
                    let mut c = b.walk();
                    for k in b.named_children(&mut c).filter(|k| k.kind() == "case_clause") {
                        let mut h = vec![Word("caso")];
                        let mut c = k.walk();
                        h.extend(
                            k.named_children(&mut c)
                                .filter(|p| !matches!(p.kind(), "block" | "comment"))
                                .map(|p| self.expr(p)),
                        );
                        s.push(self.section(k, h, k.child_by_field_name("consequence")));
                    }
                }
                self.compound(n, Decision, s)
            }
            "return_statement" => {
                let mut p = vec![Word("devolver")];
                p.extend(n.named_child(0).map(|x| self.expr(x)));
                self.simple(n, Flow, p)
            }
            "break_statement" => self.simple(n, Flow, vec![Word("salir del ciclo")]),
            "continue_statement" => self.simple(n, Flow, vec![Word("pasar a la siguiente vuelta")]),
            "pass_statement" => self.simple(n, Flow, vec![Word("no hacer nada")]),
            "raise_statement" => {
                let mut p = vec![Word("lanzar error")];
                p.extend(n.named_child(0).map(|x| self.expr(x)));
                self.simple(n, Flow, p)
            }
            "import_statement" | "import_from_statement" | "future_import_statement" => {
                self.simple(n, Structure, vec![self.expr(n)])
            }
            "comment" => self.simple(n, Comment, vec![self.expr(n)]),
            "expression_statement" if n.named_child_count() == 1 => {
                self.expression(n, n.named_child(0).unwrap())
            }
            _ => self.simple(n, Code, vec![self.expr(n)]),
        }
    }

    fn expression(&self, n: Node, e: Node) -> Block {
        use Category::*;
        use Part::Word;
        match e.kind() {
            "assignment" if e.child_by_field_name("right").is_some() => self.simple(
                n,
                Data,
                vec![self.field(e, "left"), Word("="), self.field(e, "right")],
            ),
            "augmented_assignment" => {
                let op = e.child_by_field_name("operator").map(|o| self.text(o));
                let word = match op.as_deref() {
                    Some("+=") => "aumenta en",
                    Some("-=") => "disminuye en",
                    Some("*=") => "se multiplica por",
                    Some("/=") => "se divide entre",
                    Some("//=") => "se divide (entera) entre",
                    Some("%=") => "queda en el residuo entre",
                    _ => return self.simple(n, Data, vec![self.expr(e)]),
                };
                self.simple(n, Data, vec![self.field(e, "left"), Word(word), self.field(e, "right")])
            }
            "call" => {
                let is_print =
                    e.child_by_field_name("function").is_some_and(|f| self.text(f) == "print");
                if !is_print {
                    return self.simple(n, Data, vec![Word("hacer"), self.expr(e)]);
                }
                let mut p = vec![Word("mostrar")];
                if let Some(args) = e.child_by_field_name("arguments") {
                    let mut c = args.walk();
                    p.extend(args.named_children(&mut c).map(|a| self.expr(a)));
                }
                self.simple(n, Io, p)
            }
            "string" => self.simple(n, Comment, vec![self.expr(e)]),
            _ => self.simple(n, Code, vec![self.expr(n)]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estructura_y_rangos() {
        let src = "# hola\ndef f(a, b=2):\n    if a > b:  # nota\n        return a\n    elif a == b:\n        pass\n    else:\n        print(a, 'ñ')\n";
        let p = Program::parse(Lang::Python, src).unwrap();
        assert_eq!(p.blocks.len(), 2);
        let f = &p.blocks[1].sections[0];
        assert_eq!(f.lines, 2..3);
        let cond = &f.body[0];
        assert_eq!(cond.sections.len(), 3);
        assert_eq!(cond.sections[1].lines, 5..6);
        let Part::Expr { text, range } = &cond.sections[0].header[1] else { panic!() };
        assert_eq!((&src[range.clone()], text.as_str()), ("a > b", "a > b"));
        assert_eq!(cond.sections[2].body[0].category, Category::Io);
        assert_eq!(p.section_at(5).unwrap().1.lines, 5..6);
    }

    #[test]
    fn incompleto_da_linea() {
        assert_eq!(Program::parse(Lang::Python, "x = 1\ny = (2\n").unwrap_err(), 2);
        assert!(Program::parse(Lang::Python, "").is_ok());
    }

    #[test]
    fn ejemplos_sin_bloques_genericos() {
        fn walk(b: &[Block], name: &str) {
            for x in b {
                assert_ne!(x.category, Category::Code, "{name}: {:?}", x.parts);
                x.sections.iter().for_each(|s| walk(&s.body, name));
            }
        }
        for e in crate::examples::ALL {
            walk(&Program::parse(e.lang, e.source).unwrap().blocks, e.name);
        }
    }
}
