//! Edición visual: cada cambio en los bloques es un cambio pequeño en el texto.
//!
//! Ninguna función modifica el original. Devuelven el texto nuevo, y solo si sigue
//! siendo código válido; si no, un mensaje para el usuario.

use super::blocks::{Block, Part, Program, Section};
use crate::lang::Lang;
use std::ops::Range;

/// Lugar donde puede caer un bloque.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// Renglón (desde 0) antes del cual se inserta.
    pub row: usize,
    /// Sangría que llevará el bloque.
    pub prefix: String,
    /// Renglones de un «pass» que solo ocupaba el lugar.
    pub filler: Option<Range<usize>>,
}

pub type Edit = Result<String, String>;

const INLINE: &str = "Este bloque comparte línea con otro código. Edítalo en el panel de código.";

fn row_of(src: &str, byte: usize) -> usize {
    src[..byte].matches('\n').count()
}

fn line_start(src: &str, byte: usize) -> usize {
    src[..byte].rfind('\n').map_or(0, |n| n + 1)
}

/// Un cuerpo donde se pueden poner bloques.
#[derive(Clone, Copy)]
pub struct Body<'a> {
    pub lang: Lang,
    pub blocks: &'a [Block],
    /// Nivel principal del programa.
    pub top: bool,
    pub section: Option<&'a Section>,
}

impl<'a> Body<'a> {
    pub fn main(p: &'a Program) -> Self {
        Body { lang: p.lang, blocks: &p.blocks, top: true, section: None }
    }
    pub fn of(lang: Lang, s: &'a Section) -> Self {
        Body { lang, blocks: &s.body, top: false, section: Some(s) }
    }
}

/// Sangría del bloque, si es lo único que hay en sus líneas.
fn own_prefix<'a>(lang: Lang, src: &'a str, r: &Range<usize>) -> Option<&'a str> {
    let prefix = &src[line_start(src, r.start)..r.start];
    let rest = src[r.end..].lines().next().unwrap_or("").trim_start();
    (prefix.trim().is_empty() && (rest.is_empty() || lang.is_comment(rest))).then_some(prefix)
}

fn rows(src: &str, r: &Range<usize>) -> Range<usize> {
    row_of(src, r.start)..row_of(src, r.end) + 1
}

fn is_pass(src: &str, b: &Block) -> bool {
    &src[b.range.clone()] == "pass"
}

/// Hueco número `i` de un cuerpo. `None` si ahí no se puede insertar.
pub fn slot(src: &str, body: Body, i: usize) -> Option<Slot> {
    let lang = body.lang;
    if body.section.is_some_and(|s| !s.free) {
        return None;
    }
    let Some(first) = body.blocks.first() else {
        if body.top {
            return Some(Slot { row: src.lines().count(), prefix: String::new(), filler: None });
        }
        // Llaves vacías de C: el bloque va entre las dos.
        let b = body.section?.braces.clone()?;
        let (open, close) = (row_of(src, b.start), row_of(src, b.end));
        let line = src.lines().nth(open)?;
        let pad = &line[..line.len() - line.trim_start().len()];
        let unit = if pad.contains('\t') { "\t" } else { "    " };
        return (open < close).then(|| Slot { row: close, prefix: format!("{pad}{unit}"), filler: None });
    };
    let prefix = own_prefix(lang, src, &first.range)?.to_string();
    if lang == Lang::Python && body.blocks.len() == 1 && !body.top && is_pass(src, first) {
        let r = rows(src, &first.range);
        return Some(Slot { row: r.start, prefix, filler: Some(r) });
    }
    let row = match body.blocks.get(i) {
        Some(b) => rows(src, &own_prefix(lang, src, &b.range).map(|_| b.range.clone())?).start,
        None => rows(src, &body.blocks[i.checked_sub(1)?].range).end,
    };
    Some(Slot { row, prefix, filler: None })
}

/// Cuerpo donde está un bloque.
fn find<'a>(body: Body<'a>, r: &Range<usize>) -> Option<Body<'a>> {
    if body.blocks.iter().any(|b| b.range == *r) {
        return Some(body);
    }
    body.blocks
        .iter()
        .filter(|b| b.range.start <= r.start && r.end <= b.range.end)
        .flat_map(|b| &b.sections)
        .find_map(|s| find(Body::of(body.lang, s), r))
}

/// Sangría de un bloque que se puede mover, o por qué no se puede.
fn grab<'a>(src: &'a str, p: &Program, r: &Range<usize>) -> Result<&'a str, String> {
    let body = find(Body::main(p), r).ok_or("No encontré ese bloque.")?;
    if body.section.is_some_and(|s| !s.free) {
        return Err("Este cuerpo no tiene llaves { }. Agrégalas en el código para poder mover sus bloques.".into());
    }
    own_prefix(p.lang, src, r).ok_or(INLINE.into())
}

/// Cambia la sangría de un grupo de renglones, sin tocar los textos """…""".
fn reindent(src: &str, take: Range<usize>, raw: &[usize], from: &str, to: &str) -> String {
    let mut out = String::new();
    for (n, line) in src.lines().enumerate().take(take.end).skip(take.start) {
        if raw.contains(&n) || line.trim().is_empty() {
            out.push_str(line);
        } else {
            out.push_str(to);
            out.push_str(line.strip_prefix(from).unwrap_or(line.trim_start()));
        }
        out.push('\n');
    }
    out
}

/// Rehace el texto quitando unos renglones y poniendo otros.
fn splice(src: &str, insert: Option<(&Slot, &str)>, remove: Option<(Range<usize>, &str)>) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = String::with_capacity(src.len() + 64);
    let at = insert.map(|(s, _)| s.row.min(lines.len()));
    for n in 0..=lines.len() {
        if at == Some(n) {
            out.push_str(insert.unwrap().1);
        }
        if let Some((r, replacement)) = &remove {
            if n == r.start {
                out.push_str(replacement);
            }
            if r.contains(&n) {
                continue;
            }
        }
        if insert.and_then(|(s, _)| s.filler.as_ref()).is_some_and(|f| f.contains(&n)) {
            continue;
        }
        if let Some(l) = lines.get(n) {
            out.push_str(l);
            out.push('\n');
        }
    }
    out
}

fn checked(lang: Lang, new: String) -> Edit {
    match Program::parse(lang, &new) {
        Ok(_) => Ok(new),
        Err(line) => Err(format!("Ese cambio dejaría un error en la línea {line}, así que no lo hice.")),
    }
}

/// Lo que queda en lugar de un bloque que se va: un cuerpo de Python no puede quedar vacío.
fn leftover(src: &str, program: &Program, r: &Range<usize>) -> Result<String, String> {
    let prefix = grab(src, program, r)?;
    if program.lang == Lang::C {
        return Ok(String::new());
    }
    let body = find(Body::main(program), r).ok_or("No encontré ese bloque.")?;
    let mut others = body.blocks.iter().filter(|b| b.range != *r);
    let only = !body.top && others.all(|b| src[b.range.clone()].starts_with('#'));
    Ok(if only { format!("{prefix}pass\n") } else { String::new() })
}

pub fn movable(src: &str, program: &Program, r: &Range<usize>) -> bool {
    grab(src, program, r).is_ok()
}

pub fn move_block(src: &str, program: &Program, r: &Range<usize>, slot: &Slot) -> Edit {
    let from = grab(src, program, r)?;
    let take = rows(src, r);
    let same_place = (take.start..=take.end).contains(&slot.row) && slot.prefix == from;
    let inside_itself = (take.start + 1..=take.end).contains(&slot.row) && slot.prefix.len() > from.len();
    if same_place || inside_itself {
        return Ok(src.into());
    }
    let text = reindent(src, take.clone(), &program.raw_rows, from, &slot.prefix);
    let left = leftover(src, program, r)?;
    checked(program.lang, splice(src, Some((slot, &text)), Some((take, &left))))
}

pub fn insert(lang: Lang, src: &str, template: &str, slot: &Slot) -> Edit {
    let unit = if slot.prefix.contains('\t') { "\t" } else { "    " };
    let text: String =
        template.lines().map(|l| format!("{}{}\n", slot.prefix, l.replace("    ", unit))).collect();
    checked(lang, splice(src, Some((slot, &text)), None))
}

pub fn delete(src: &str, program: &Program, r: &Range<usize>) -> Edit {
    let left = leftover(src, program, r)?;
    checked(program.lang, splice(src, None, Some((rows(src, r), &left))))
}

pub fn duplicate(src: &str, program: &Program, r: &Range<usize>) -> Edit {
    let prefix = grab(src, program, r)?;
    let take = rows(src, r);
    let text = reindent(src, take.clone(), &program.raw_rows, prefix, prefix);
    let slot = Slot { row: take.end, prefix: prefix.into(), filler: None };
    checked(program.lang, splice(src, Some((&slot, &text)), None))
}

pub fn is_if(b: &Block) -> bool {
    b.sections.first().is_some_and(|s| s.header.first() == Some(&Part::Word("si")))
}

pub fn has_else(b: &Block) -> bool {
    b.sections.iter().any(|s| s.header == [Part::Word("si no")])
}

/// Agrega «si no» o «si no, si» a una decisión.
pub fn add_branch(lang: Lang, src: &str, b: &Block, elif: bool) -> Edit {
    let last = b.sections.iter().rfind(|s| s.header != [Part::Word("si no")]).ok_or("No encontré dónde agregarlo.")?;
    if lang == Lang::C {
        let at = last.braces.as_ref().ok_or("Este «si» no tiene llaves { }. Agrégalas en el código primero.")?.end;
        let line = &src[line_start(src, b.range.start)..b.range.start];
        let pad = &line[..line.len() - line.trim_start().len()];
        let head = if elif { "else if (x > 0)" } else { "else" };
        return checked(lang, format!("{} {head} {{\n{pad}}}{}", &src[..at], &src[at..]));
    }
    let prefix = own_prefix(lang, src, &b.range).ok_or(INLINE)?;
    let row = rows(src, &last.body.last().ok_or("No encontré dónde agregarlo.")?.range).end;
    let head = if elif { "elif x > 0:" } else { "else:" };
    let slot = Slot { row, prefix: prefix.into(), filler: None };
    insert(lang, src, &format!("{head}\n    pass"), &slot)
}

fn shape(b: &[Block]) -> Vec<usize> {
    b.iter()
        .flat_map(|b| {
            let inner = b.sections.iter().flat_map(|s| shape(&s.body));
            std::iter::once(b.sections.len()).chain(inner).collect::<Vec<_>>()
        })
        .collect()
}

/// Cambia una expresión dentro de un bloque. No permite que se cuele otra instrucción.
pub fn replace_expr(src: &str, program: &Program, r: &Range<usize>, text: &str) -> Edit {
    let mut text = text.trim().replace('\n', " ");
    let old = &src[r.clone()];
    for (open, close) in [("#", ""), ("//", ""), ("/*", " */")] {
        let comment = old.starts_with(open) && (open != "#" || program.lang == Lang::Python);
        if comment && !text.starts_with(open) {
            text = format!("{open} {text}{close}");
        }
    }
    let new = format!("{}{text}{}", &src[..r.start], &src[r.end..]);
    let bad = || format!("«{text}» no encaja en ese bloque, así que dejé lo que había.");
    let p = Program::parse(program.lang, &new).map_err(|_| bad())?;
    if shape(&p.blocks) == shape(&program.blocks) { Ok(new) } else { Err(bad()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::palette;

    fn parse(s: &str) -> Program {
        Program::parse(Lang::Python, s).unwrap()
    }

    const SRC: &str = "x = 1  # uno\nif x:\n    y = 2\nelse:\n    z = 3\nprint(x)\n";

    #[test]
    fn mueve_hacia_adentro_y_afuera() {
        let p = parse(SRC);
        // print(x) al final del «si»
        let s = slot(SRC, Body::of(Lang::Python, &p.blocks[1].sections[0]), 1).unwrap();
        let new = move_block(SRC, &p, &p.blocks[2].range, &s).unwrap();
        assert_eq!(new, "x = 1  # uno\nif x:\n    y = 2\n    print(x)\nelse:\n    z = 3\n");
        // y = 2 al inicio del programa: deja «pass» en su lugar
        let s = slot(SRC, Body::main(&p), 0).unwrap();
        let y = p.blocks[1].sections[0].body[0].range.clone();
        let new = move_block(SRC, &p, &y, &s).unwrap();
        assert_eq!(new, "y = 2\nx = 1  # uno\nif x:\n    pass\nelse:\n    z = 3\nprint(x)\n");
        // y al soltar algo en ese hueco, el «pass» desaparece
        let p = parse(&new);
        let s = slot(&new, Body::of(Lang::Python, &p.blocks[2].sections[0]), 0).unwrap();
        assert_eq!(insert(Lang::Python, &new, "x += 1", &s).unwrap().matches("pass").count(), 0);
    }

    #[test]
    fn un_bloque_no_cabe_dentro_de_si_mismo() {
        let p = parse(SRC);
        let s = slot(SRC, Body::of(Lang::Python, &p.blocks[1].sections[1]), 1).unwrap();
        assert_eq!(move_block(SRC, &p, &p.blocks[1].range, &s).unwrap(), SRC);
    }

    #[test]
    fn respeta_textos_de_varias_lineas_y_sin_salto_final() {
        let src = "def f():\n    t = \"\"\"a\n  b\n\"\"\"\n    return t\nf()";
        let p = parse(src);
        let t = p.blocks[0].sections[0].body[0].range.clone();
        let s = slot(src, Body::main(&p), 2).unwrap();
        let new = move_block(src, &p, &t, &s).unwrap();
        assert_eq!(new, "def f():\n    return t\nf()\nt = \"\"\"a\n  b\n\"\"\"\n");
    }

    #[test]
    fn edita_expresiones_sin_romper() {
        let p = parse(SRC);
        let Part::Expr { range, .. } = &p.blocks[1].sections[0].header[1] else { panic!() };
        assert!(replace_expr(SRC, &p, range, "x > 0 and x < 9").unwrap().contains("if x > 0 and x < 9:\n"));
        for bad in ["x >", "", "x: y = 1\nif x", "x)"] {
            assert!(replace_expr(SRC, &p, range, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ramas_duplicar_y_borrar() {
        let src = "if a:\n    pass\n";
        let p = parse(src);
        let one = add_branch(Lang::Python, src, &p.blocks[0], false).unwrap();
        assert_eq!(one, "if a:\n    pass\nelse:\n    pass\n");
        let two = add_branch(Lang::Python, &one, &parse(&one).blocks[0], true).unwrap();
        assert_eq!(two, "if a:\n    pass\nelif x > 0:\n    pass\nelse:\n    pass\n");
        let p = parse(SRC);
        assert_eq!(duplicate(SRC, &p, &p.blocks[2].range).unwrap(), format!("{SRC}print(x)\n"));
        assert_eq!(delete(SRC, &p, &p.blocks[1].range).unwrap(), "x = 1  # uno\nprint(x)\n");
        let inline = "if a: b = 1\n";
        let p = parse(inline);
        assert!(delete(inline, &p, &p.blocks[0].sections[0].body[0].range).is_err());
        assert!(slot(inline, Body::of(Lang::Python, &p.blocks[0].sections[0]), 0).is_none());
    }

    const C: &str = "int main() {\n    int x = 1; // uno\n    if (x) {\n    }\n    while (x) x--;\n    return x;\n}\n";

    #[test]
    fn edita_c() {
        let p = Program::parse(Lang::C, C).unwrap();
        let main = &p.blocks[0].sections[0];
        // El return pasa a las llaves vacías del «si».
        let s = slot(C, Body::of(Lang::C, &main.body[1].sections[0]), 0).unwrap();
        let new = move_block(C, &p, &main.body[3].range, &s).unwrap();
        assert!(new.contains("    if (x) {\n        return x;\n    }\n    while (x) x--;\n}\n"), "{new}");
        // Sin llaves no hay hueco ni se puede sacar nada.
        let w = &main.body[2].sections[0];
        assert!(slot(C, Body::of(Lang::C, w), 0).is_none() && !movable(C, &p, &w.body[0].range));
        let one = add_branch(Lang::C, C, &main.body[1], true).unwrap();
        assert!(one.contains("    if (x) {\n    } else if (x > 0) {\n    }\n"), "{one}");
        let q = Program::parse(Lang::C, &one).unwrap();
        let two = add_branch(Lang::C, &one, &q.blocks[0].sections[0].body[1], false).unwrap();
        assert!(two.contains("    } else if (x > 0) {\n    } else {\n    }\n"), "{two}");
        assert_eq!(delete(C, &p, &main.body[0].range).unwrap().lines().count(), C.lines().count() - 1);
        let Part::Expr { range, .. } = &main.body[1].sections[0].header[1] else { panic!() };
        assert!(replace_expr(C, &p, range, "x > 3").unwrap().contains("if (x > 3) {"));
        assert!(replace_expr(C, &p, range, "x) y = 1; if (x").is_err());
    }

    #[test]
    fn plantillas_validas_en_cualquier_hueco() {
        for (lang, src) in [(Lang::Python, SRC), (Lang::C, C)] {
            let p = Program::parse(lang, src).unwrap();
            let body = Body::of(lang, &p.blocks[if lang == Lang::C { 0 } else { 1 }].sections[0]);
            for (t, _) in palette::blocks(lang) {
                let s = if t.top { slot(src, Body::main(&p), 0) } else { slot(src, body, 0) };
                insert(lang, src, t.source, &s.unwrap()).unwrap_or_else(|e| panic!("{}: {e}", t.name));
            }
        }
    }

    /// Mueve cada bloque de cada ejemplo a cada hueco: el resultado siempre es
    /// válido y no pierde ni duplica instrucciones.
    #[test]
    fn mover_nunca_pierde_codigo() {
        fn all<'a>(b: Body<'a>, out: &mut Vec<Body<'a>>) {
            out.push(b);
            b.blocks.iter().flat_map(|x| &x.sections).for_each(|s| all(Body::of(b.lang, s), out));
        }
        let words = |s: &str| {
            let mut w: Vec<String> =
                s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && l != "pass").collect();
            w.sort();
            w
        };
        let mut moves = [0, 0];
        for e in crate::examples::ALL {
            let p = Program::parse(e.lang, e.source).unwrap();
            let mut bodies = vec![];
            all(Body::main(&p), &mut bodies);
            for body in &bodies {
                for b in body.blocks {
                    for target in &bodies {
                        for i in 0..=target.blocks.len() {
                            let Some(s) = slot(e.source, *target, i) else { continue };
                            // Puede rechazarse (un comentario solo en un cuerpo), pero no dañar.
                            if let Ok(new) = move_block(e.source, &p, &b.range, &s) {
                                assert_eq!(words(&new), words(e.source), "{}", e.name);
                                moves[e.lang as usize] += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(moves[0] > 3000 && moves[1] > 3000, "{moves:?}");
    }
}
