//! Edición visual: cada cambio en los bloques es un cambio pequeño en el texto.
//!
//! Ninguna función modifica el original. Devuelven el texto nuevo, y solo si sigue
//! siendo Python válido; si no, un mensaje para el usuario.

use super::blocks::{Block, Part, Program};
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

/// Sangría del bloque, si es lo único que hay en sus líneas.
fn own_prefix<'a>(src: &'a str, r: &Range<usize>) -> Option<&'a str> {
    let prefix = &src[line_start(src, r.start)..r.start];
    let rest = src[r.end..].lines().next().unwrap_or("").trim_start();
    (prefix.trim().is_empty() && (rest.is_empty() || rest.starts_with('#'))).then_some(prefix)
}

fn rows(src: &str, r: &Range<usize>) -> Range<usize> {
    row_of(src, r.start)..row_of(src, r.end) + 1
}

fn is_pass(src: &str, b: &Block) -> bool {
    &src[b.range.clone()] == "pass"
}

/// Hueco número `i` de un cuerpo. `None` si ahí no se puede insertar.
pub fn slot(src: &str, body: &[Block], i: usize, top: bool) -> Option<Slot> {
    let Some(first) = body.first() else {
        return top.then(|| Slot { row: src.lines().count(), prefix: String::new(), filler: None });
    };
    let prefix = own_prefix(src, &first.range)?.to_string();
    if body.len() == 1 && !top && is_pass(src, first) {
        let r = rows(src, &first.range);
        return Some(Slot { row: r.start, prefix, filler: Some(r) });
    }
    let row = match body.get(i) {
        Some(b) => rows(src, &own_prefix(src, &b.range).map(|_| b.range.clone())?).start,
        None => rows(src, &body[i.checked_sub(1)?].range).end,
    };
    Some(Slot { row, prefix, filler: None })
}

/// Hermanos de un bloque, su posición entre ellos y si están en el nivel principal.
fn find<'a>(body: &'a [Block], r: &Range<usize>, top: bool) -> Option<(&'a [Block], usize, bool)> {
    if let Some(i) = body.iter().position(|b| b.range == *r) {
        return Some((body, i, top));
    }
    body.iter()
        .filter(|b| b.range.start <= r.start && r.end <= b.range.end)
        .flat_map(|b| &b.sections)
        .find_map(|s| find(&s.body, r, false))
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

fn checked(new: String) -> Edit {
    match Program::parse(&new) {
        Ok(_) => Ok(new),
        Err(line) => Err(format!("Ese cambio dejaría un error en la línea {line}, así que no lo hice.")),
    }
}

/// Lo que queda en lugar de un bloque que se va: un cuerpo de Python no puede quedar vacío.
fn leftover(src: &str, program: &Program, r: &Range<usize>) -> Result<String, String> {
    let prefix = own_prefix(src, r).ok_or(INLINE)?;
    let (siblings, _, top) = find(&program.blocks, r, true).ok_or("No encontré ese bloque.")?;
    let only = !top && siblings.iter().filter(|b| b.range != *r).all(|b| src[b.range.clone()].starts_with('#'));
    Ok(if only { format!("{prefix}pass\n") } else { String::new() })
}

pub fn movable(src: &str, r: &Range<usize>) -> bool {
    own_prefix(src, r).is_some()
}

pub fn move_block(src: &str, program: &Program, r: &Range<usize>, slot: &Slot) -> Edit {
    let from = own_prefix(src, r).ok_or(INLINE)?;
    let take = rows(src, r);
    let same_place = (take.start..=take.end).contains(&slot.row) && slot.prefix == from;
    let inside_itself = (take.start + 1..=take.end).contains(&slot.row) && slot.prefix.len() > from.len();
    if same_place || inside_itself {
        return Ok(src.into());
    }
    let text = reindent(src, take.clone(), &program.raw_rows, from, &slot.prefix);
    let left = leftover(src, program, r)?;
    checked(splice(src, Some((slot, &text)), Some((take, &left))))
}

pub fn insert(src: &str, template: &str, slot: &Slot) -> Edit {
    let unit = if slot.prefix.contains('\t') { "\t" } else { "    " };
    let text: String =
        template.lines().map(|l| format!("{}{}\n", slot.prefix, l.replace("    ", unit))).collect();
    checked(splice(src, Some((slot, &text)), None))
}

pub fn delete(src: &str, program: &Program, r: &Range<usize>) -> Edit {
    let left = leftover(src, program, r)?;
    checked(splice(src, None, Some((rows(src, r), &left))))
}

pub fn duplicate(src: &str, program: &Program, r: &Range<usize>) -> Edit {
    let prefix = own_prefix(src, r).ok_or(INLINE)?;
    let take = rows(src, r);
    let text = reindent(src, take.clone(), &program.raw_rows, prefix, prefix);
    let slot = Slot { row: take.end, prefix: prefix.into(), filler: None };
    checked(splice(src, Some((&slot, &text)), None))
}

pub fn is_if(b: &Block) -> bool {
    b.sections.first().is_some_and(|s| s.header.first() == Some(&Part::Word("si")))
}

pub fn has_else(b: &Block) -> bool {
    b.sections.iter().any(|s| s.header == [Part::Word("si no")])
}

/// Agrega «si no» o «si no, si» a una decisión.
pub fn add_branch(src: &str, b: &Block, elif: bool) -> Edit {
    let prefix = own_prefix(src, &b.range).ok_or(INLINE)?;
    let last = b.sections.iter().rfind(|s| s.header != [Part::Word("si no")]).and_then(|s| s.body.last());
    let row = rows(src, &last.ok_or("No encontré dónde agregarlo.")?.range).end;
    let head = if elif { "elif x > 0:" } else { "else:" };
    let slot = Slot { row, prefix: prefix.into(), filler: None };
    insert(src, &format!("{head}\n    pass"), &slot)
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
    if src[r.clone()].starts_with('#') && !text.starts_with('#') {
        text = format!("# {text}");
    }
    let new = format!("{}{text}{}", &src[..r.start], &src[r.end..]);
    let bad = || format!("«{text}» no encaja en ese bloque, así que dejé lo que había.");
    let p = Program::parse(&new).map_err(|_| bad())?;
    if shape(&p.blocks) == shape(&program.blocks) { Ok(new) } else { Err(bad()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Program {
        Program::parse(s).unwrap()
    }

    const SRC: &str = "x = 1  # uno\nif x:\n    y = 2\nelse:\n    z = 3\nprint(x)\n";

    #[test]
    fn mueve_hacia_adentro_y_afuera() {
        let p = parse(SRC);
        // print(x) al final del «si»
        let s = slot(SRC, &p.blocks[1].sections[0].body, 1, false).unwrap();
        let new = move_block(SRC, &p, &p.blocks[2].range, &s).unwrap();
        assert_eq!(new, "x = 1  # uno\nif x:\n    y = 2\n    print(x)\nelse:\n    z = 3\n");
        // y = 2 al inicio del programa: deja «pass» en su lugar
        let s = slot(SRC, &p.blocks, 0, true).unwrap();
        let y = p.blocks[1].sections[0].body[0].range.clone();
        let new = move_block(SRC, &p, &y, &s).unwrap();
        assert_eq!(new, "y = 2\nx = 1  # uno\nif x:\n    pass\nelse:\n    z = 3\nprint(x)\n");
        // y al soltar algo en ese hueco, el «pass» desaparece
        let p = parse(&new);
        let s = slot(&new, &p.blocks[2].sections[0].body, 0, false).unwrap();
        assert_eq!(insert(&new, "x += 1", &s).unwrap().matches("pass").count(), 0);
    }

    #[test]
    fn un_bloque_no_cabe_dentro_de_si_mismo() {
        let p = parse(SRC);
        let s = slot(SRC, &p.blocks[1].sections[1].body, 1, false).unwrap();
        assert_eq!(move_block(SRC, &p, &p.blocks[1].range, &s).unwrap(), SRC);
    }

    #[test]
    fn respeta_textos_de_varias_lineas_y_sin_salto_final() {
        let src = "def f():\n    t = \"\"\"a\n  b\n\"\"\"\n    return t\nf()";
        let p = parse(src);
        let t = p.blocks[0].sections[0].body[0].range.clone();
        let s = slot(src, &p.blocks, 2, true).unwrap();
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
        let one = add_branch(src, &p.blocks[0], false).unwrap();
        assert_eq!(one, "if a:\n    pass\nelse:\n    pass\n");
        let two = add_branch(&one, &parse(&one).blocks[0], true).unwrap();
        assert_eq!(two, "if a:\n    pass\nelif x > 0:\n    pass\nelse:\n    pass\n");
        let p = parse(SRC);
        assert_eq!(duplicate(SRC, &p, &p.blocks[2].range).unwrap(), format!("{SRC}print(x)\n"));
        assert_eq!(delete(SRC, &p, &p.blocks[1].range).unwrap(), "x = 1  # uno\nprint(x)\n");
        let inline = "if a: b = 1\n";
        let p = parse(inline);
        assert!(delete(inline, &p, &p.blocks[0].sections[0].body[0].range).is_err());
        assert!(slot(inline, &p.blocks[0].sections[0].body, 0, false).is_none());
    }

    #[test]
    fn plantillas_validas_en_cualquier_hueco() {
        for t in crate::doc::palette::ALL {
            assert_eq!(parse(t.source).blocks.len(), 1, "{}", t.name);
            let p = parse(SRC);
            let s = slot(SRC, &p.blocks[1].sections[0].body, 0, false).unwrap();
            insert(SRC, t.source, &s).unwrap();
        }
    }

    /// Mueve cada bloque de cada ejemplo a cada hueco: el resultado siempre es
    /// válido y no pierde ni duplica instrucciones.
    #[test]
    fn mover_nunca_pierde_codigo() {
        fn all<'a>(b: &'a [Block], out: &mut Vec<&'a [Block]>) {
            out.push(b);
            b.iter().flat_map(|b| &b.sections).for_each(|s| all(&s.body, out));
        }
        let words = |s: &str| {
            let mut w: Vec<String> =
                s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && l != "pass").collect();
            w.sort();
            w
        };
        let mut moves = 0;
        for e in crate::examples::ALL {
            let p = parse(e.source);
            let mut bodies = vec![];
            all(&p.blocks, &mut bodies);
            for body in &bodies {
                for b in *body {
                    for (n, target) in bodies.iter().enumerate() {
                        for i in 0..=target.len() {
                            let Some(s) = slot(e.source, target, i, n == 0) else { continue };
                            // Puede rechazarse (un comentario solo en un cuerpo), pero no dañar.
                            if let Ok(new) = move_block(e.source, &p, &b.range, &s) {
                                assert_eq!(words(&new), words(e.source), "{}", e.name);
                                moves += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(moves > 3000, "{moves}");
    }
}
