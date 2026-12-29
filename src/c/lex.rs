//! Lectura de C: separa el texto en piezas y aplica el preprocesador.

use super::headers;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Un problema, listo para mostrarse al usuario.
#[derive(Debug, Clone)]
pub struct Fail {
    pub class: &'static str,
    pub msg: String,
    pub line: usize,
}
pub type Res<T> = Result<T, Fail>;

pub const SYNTAX: &str = "Error de sintaxis";
pub const MISSING: &str = "No disponible";

pub fn fail<T>(class: &'static str, msg: impl Into<String>, line: usize) -> Res<T> {
    Err(Fail { class, msg: msg.into(), line })
}

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Id(Rc<str>),
    Int { v: i64, uns: bool, long: bool },
    Float { v: f64, single: bool },
    Char(i64),
    Str(Rc<[u8]>),
    P(&'static str),
    End,
}

#[derive(Clone, Debug)]
pub struct Tok {
    pub t: T,
    pub line: usize,
    /// Primera pieza de su renglón.
    bol: bool,
    /// Pegada a la pieza anterior, sin espacio.
    glued: bool,
}

impl Tok {
    /// Como se le nombra al usuario.
    pub fn show(&self) -> String {
        match &self.t {
            T::Id(s) => format!("«{s}»"),
            T::Int { v, .. } => format!("«{v}»"),
            T::Float { v, .. } => format!("«{v}»"),
            T::Char(c) => format!("«'{}'»", (*c as u8) as char),
            T::Str(s) => format!("«\"{}\"»", String::from_utf8_lossy(s)),
            T::P(p) => format!("«{p}»"),
            T::End => "el final del archivo".into(),
        }
    }
}

const PUNCT: &[&str] = &[
    "...", "<<=", ">>=", "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "+=", "-=", "*=", "/=",
    "%=", "&=", "|=", "^=", "##", "#", "+", "-", "*", "/", "%", "&", "|", "^", "~", "!", "<", ">", "=", "?", ":",
    ";", ",", ".", "(", ")", "[", "]", "{", "}",
];

fn escape(b: &[u8], i: &mut usize, line: usize) -> Res<u8> {
    // b[*i] es lo que sigue a la barra.
    let c = b.get(*i).copied().unwrap_or(0);
    *i += 1;
    Ok(match c {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'a' => 7,
        b'b' => 8,
        b'f' => 12,
        b'v' => 11,
        b'e' => 27,
        b'\\' | b'\'' | b'"' | b'?' => c,
        b'0'..=b'7' => {
            let mut v = (c - b'0') as u32;
            for _ in 0..2 {
                match b.get(*i) {
                    Some(d @ b'0'..=b'7') => {
                        v = v * 8 + (d - b'0') as u32;
                        *i += 1;
                    }
                    _ => break,
                }
            }
            v as u8
        }
        b'x' => {
            let mut v = 0u32;
            while let Some(d) = b.get(*i).and_then(|d| (*d as char).to_digit(16)) {
                v = v * 16 + d;
                *i += 1;
            }
            v as u8
        }
        _ => return fail(SYNTAX, format!("«\\{}» no es un carácter especial de C", c as char), line),
    })
}

pub fn lex(src: &str) -> Res<Vec<Tok>> {
    let b = src.as_bytes();
    let (mut i, mut line) = (0, 1);
    let (mut bol, mut glued) = (true, false);
    let mut out = vec![];
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
            bol = true;
            glued = false;
            continue;
        }
        // Una barra al final continúa el renglón (macros largas).
        if c == b'\\' && b[i + 1..].iter().find(|x| **x != b' ' && **x != b'\r') == Some(&b'\n') {
            i += b[i..].iter().position(|x| *x == b'\n').unwrap() + 1;
            line += 1;
            glued = false;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            glued = false;
            continue;
        }
        if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            glued = false;
            continue;
        }
        if b[i..].starts_with(b"/*") {
            let Some(n) = src[i + 2..].find("*/") else {
                return fail(SYNTAX, "Este comentario /* nunca se cierra con */", line);
            };
            line += src[i..i + 2 + n].matches('\n').count();
            i += n + 4;
            glued = false;
            continue;
        }
        let start = i;
        let t = if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            T::Id(src[start..i].into())
        } else if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            while i < b.len()
                && (b[i].is_ascii_alphanumeric()
                    || b[i] == b'.'
                    || (matches!(b[i], b'+' | b'-')
                        && matches!(b[i - 1], b'e' | b'E')
                        && !src[start..i].starts_with("0x")))
            {
                i += 1;
            }
            number(&src[start..i], line)?
        } else if c == b'"' {
            i += 1;
            let mut s = vec![];
            loop {
                match b.get(i) {
                    None | Some(b'\n') => return fail(SYNTAX, "Falta la comilla \" que cierra este texto", line),
                    Some(b'"') => break,
                    Some(b'\\') => {
                        i += 1;
                        s.push(escape(b, &mut i, line)?);
                    }
                    Some(x) => {
                        s.push(*x);
                        i += 1;
                    }
                }
            }
            i += 1;
            T::Str(s.into())
        } else if c == b'\'' {
            i += 1;
            let ch = src[i..].chars().next().unwrap_or('\n');
            let v = if ch == '\\' {
                i += 1;
                escape(b, &mut i, line)?
            } else if ch.len_utf8() > 1 {
                return fail(
                    "Tipo incompatible",
                    format!("Un char guarda un solo byte y «{ch}» ocupa {}: usa un texto con comillas dobles", ch.len_utf8()),
                    line,
                );
            } else {
                i += 1;
                ch as u8
            };
            if ch == '\n' || b.get(i) != Some(&b'\'') {
                return fail(SYNTAX, "Entre comillas simples va un solo carácter. Para un texto usa comillas dobles", line);
            }
            i += 1;
            T::Char(v as i8 as i64)
        } else if let Some(p) = PUNCT.iter().find(|p| src[i..].starts_with(**p)) {
            i += p.len();
            T::P(p)
        } else {
            let ch = src[i..].chars().next().unwrap();
            let tip = if "“”‘’".contains(ch) { ". Usa comillas rectas" } else { "" };
            return fail(SYNTAX, format!("El símbolo «{ch}» no pertenece a C{tip}"), line);
        };
        out.push(Tok { t, line, bol, glued });
        bol = false;
        glued = true;
    }
    Ok(out)
}

fn number(s: &str, line: usize) -> Res<T> {
    let bad = || Fail { class: SYNTAX, msg: format!("«{s}» no es un número ni un nombre válido"), line };
    let low = s.to_ascii_lowercase();
    let hex = low.starts_with("0x");
    if !hex && (low.contains('.') || low.contains('e')) {
        let single = low.ends_with('f');
        let v = low.trim_end_matches(['f', 'l']).parse().map_err(|_| bad())?;
        return Ok(T::Float { v, single });
    }
    let digits = low.trim_end_matches(['u', 'l']);
    let suffix = &low[digits.len()..];
    let (text, radix) = if hex {
        (&digits[2..], 16)
    } else if let Some(b) = digits.strip_prefix("0b") {
        (b, 2)
    } else if digits.len() > 1 && digits.starts_with('0') {
        (&digits[1..], 8)
    } else {
        (digits, 10)
    };
    let v = u64::from_str_radix(text, radix).map_err(|_| bad())?;
    let mut uns = suffix.contains('u');
    let mut long = suffix.contains('l');
    if v > i64::MAX as u64 {
        uns = true;
        long = true;
    } else if v > u32::MAX as u64 || (v > i32::MAX as u64 && !uns) {
        if radix != 10 && v <= u32::MAX as u64 && !long {
            uns = true;
        } else {
            long = true;
        }
    }
    Ok(T::Int { v: v as i64, uns, long })
}

#[derive(Clone)]
struct Macro {
    params: Option<Vec<Rc<str>>>,
    body: Vec<Tok>,
}

#[derive(Default)]
struct Pre {
    macros: HashMap<Rc<str>, Macro>,
    included: HashSet<&'static str>,
    out: Vec<Tok>,
    pending: Vec<Tok>,
    /// Por cada #if abierto: (se compila esta rama, alguna rama anterior ya se usó).
    conds: Vec<(bool, bool)>,
}

/// Piezas ya sin directivas ni macros.
pub fn preprocess(src: &str) -> Res<Vec<Tok>> {
    let mut p = Pre::default();
    p.run(lex(src)?)?;
    if !p.conds.is_empty() {
        return fail(SYNTAX, "Falta un #endif", src.lines().count());
    }
    let line = src.lines().count().max(1);
    p.out.push(Tok { t: T::End, line, bol: true, glued: false });
    Ok(p.out)
}

impl Pre {
    fn run(&mut self, toks: Vec<Tok>) -> Res<()> {
        let mut i = 0;
        while i < toks.len() {
            if toks[i].bol && toks[i].t == T::P("#") {
                self.flush()?;
                let end = toks[i + 1..].iter().position(|t| t.bol).map_or(toks.len(), |n| i + 1 + n);
                self.directive(&toks[i + 1..end], toks[i].line)?;
                i = end;
            } else {
                if self.active() {
                    self.pending.push(toks[i].clone());
                }
                i += 1;
            }
        }
        self.flush()
    }

    fn active(&self) -> bool {
        self.conds.iter().all(|c| c.0)
    }

    fn flush(&mut self) -> Res<()> {
        let p = std::mem::take(&mut self.pending);
        let e = self.expand(&p, &mut vec![])?;
        self.out.extend(e);
        Ok(())
    }

    fn directive(&mut self, d: &[Tok], line: usize) -> Res<()> {
        let Some(T::Id(name)) = d.first().map(|t| &t.t) else { return Ok(()) };
        let rest = &d[1..];
        let id = |n: usize| match rest.get(n).map(|t| &t.t) {
            Some(T::Id(s)) => Some(s.clone()),
            _ => None,
        };
        match &**name {
            "if" | "ifdef" | "ifndef" => {
                let on = self.active()
                    && match &**name {
                        "if" => self.condition(rest, line)?,
                        "ifdef" => id(0).is_some_and(|n| self.macros.contains_key(&n)),
                        _ => id(0).is_some_and(|n| !self.macros.contains_key(&n)),
                    };
                self.conds.push((on, on));
                return Ok(());
            }
            "elif" | "else" => {
                let Some((_, used)) = self.conds.pop() else {
                    return fail(SYNTAX, format!("#{name} sin un #if antes"), line);
                };
                let on = !used && self.active() && (&**name == "else" || self.condition(rest, line)?);
                self.conds.push((on, used || on));
                return Ok(());
            }
            "endif" => {
                if self.conds.pop().is_none() {
                    return fail(SYNTAX, "#endif sin un #if antes", line);
                }
                return Ok(());
            }
            _ if !self.active() => return Ok(()),
            "include" => {
                let file: String = match rest.first().map(|t| &t.t) {
                    Some(T::Str(s)) => String::from_utf8_lossy(s).into(),
                    Some(T::P("<")) => rest[1..]
                        .iter()
                        .take_while(|t| t.t != T::P(">"))
                        .map(|t| match &t.t {
                            T::Id(s) => s.to_string(),
                            T::P(p) => p.to_string(),
                            _ => String::new(),
                        })
                        .collect(),
                    _ => return fail(SYNTAX, "Después de #include va el nombre: #include <stdio.h>", line),
                };
                let Some((name, text)) = headers::ALL.iter().find(|(n, _)| *n == file) else {
                    return fail(MISSING, format!("Todavía no puedo usar «{file}». Tengo: {}", headers::names()), line);
                };
                if self.included.insert(name) {
                    let mut t = lex(text).expect("cabecera interna con errores");
                    // Cada renglón de la cabecera sigue siendo un renglón, pero se le
                    // atribuye al #include.
                    t.iter_mut().for_each(|t| t.line = line);
                    let keep = std::mem::take(&mut self.pending);
                    self.run(t)?;
                    self.pending = keep;
                }
            }
            "define" => {
                let Some(n) = id(0) else { return fail(SYNTAX, "A #define le falta el nombre", line) };
                let mut body = &rest[1..];
                let mut params = None;
                if body.first().is_some_and(|t| t.glued && t.t == T::P("(")) {
                    let Some(end) = body.iter().position(|t| t.t == T::P(")")) else {
                        return fail(SYNTAX, format!("En la macro {n} falta un )"), line);
                    };
                    params = Some(
                        body[1..end]
                            .iter()
                            .filter_map(|t| if let T::Id(s) = &t.t { Some(s.clone()) } else { None })
                            .collect(),
                    );
                    body = &body[end + 1..];
                }
                self.macros.insert(n, Macro { params, body: body.to_vec() });
            }
            "undef" => {
                if let Some(n) = id(0) {
                    self.macros.remove(&n);
                }
            }
            "pragma" => {}
            "error" => return fail("#error", rest.iter().map(Tok::show).collect::<Vec<_>>().join(" "), line),
            other => return fail(SYNTAX, format!("No conozco la directiva #{other}"), line),
        }
        Ok(())
    }

    fn expand(&self, toks: &[Tok], banned: &mut Vec<Rc<str>>) -> Res<Vec<Tok>> {
        let mut out = Vec::with_capacity(toks.len());
        let mut i = 0;
        while i < toks.len() {
            let tok = &toks[i];
            i += 1;
            let T::Id(name) = &tok.t else {
                out.push(tok.clone());
                continue;
            };
            if &**name == "__LINE__" {
                out.push(Tok { t: T::Int { v: tok.line as i64, uns: false, long: false }, ..tok.clone() });
                continue;
            }
            let Some(m) = self.macros.get(name).filter(|_| !banned.contains(name)) else {
                out.push(tok.clone());
                continue;
            };
            let mut body: Vec<Tok> = vec![];
            if let Some(params) = &m.params {
                if toks.get(i).map(|t| &t.t) != Some(&T::P("(")) {
                    out.push(tok.clone());
                    continue;
                }
                let mut args: Vec<Vec<Tok>> = vec![vec![]];
                let mut depth = 0;
                loop {
                    let Some(t) = toks.get(i) else {
                        return fail(SYNTAX, format!("A la macro {name} le falta un )"), tok.line);
                    };
                    i += 1;
                    match t.t {
                        T::P("(") if depth == 0 && args.len() == 1 && args[0].is_empty() => {
                            depth = 1;
                            continue;
                        }
                        T::P("(") => depth += 1,
                        T::P(")") => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        T::P(",") if depth == 1 => {
                            args.push(vec![]);
                            continue;
                        }
                        _ => {}
                    }
                    args.last_mut().unwrap().push(t.clone());
                }
                if args.len() != params.len() && !(params.is_empty() && args[0].is_empty()) {
                    let m = format!("La macro {name} recibe {} argumentos y le diste {}", params.len(), args.len());
                    return fail("Argumentos", m, tok.line);
                }
                let ready = args.iter().map(|a| self.expand(a, banned)).collect::<Res<Vec<_>>>()?;
                let mut text = false;
                for t in &m.body {
                    if t.t == T::P("##") {
                        return fail(MISSING, "Las macros con ## todavía no se pueden usar", tok.line);
                    }
                    if t.t == T::P("#") {
                        text = true;
                        continue;
                    }
                    let arg = if let T::Id(s) = &t.t { params.iter().position(|p| p == s) } else { None };
                    match arg {
                        Some(n) if text => {
                            let s = args[n].iter().map(|t| t.show().trim_matches(['«', '»']).to_string());
                            let s = s.collect::<Vec<_>>().join(" ").into_bytes();
                            body.push(Tok { t: T::Str(s.into()), ..t.clone() });
                        }
                        Some(n) => body.extend(ready[n].iter().cloned()),
                        None => body.push(t.clone()),
                    }
                    text = false;
                }
            } else {
                body = m.body.clone();
            }
            body.iter_mut().for_each(|t| t.line = tok.line);
            banned.push(name.clone());
            let e = self.expand(&body, banned)?;
            banned.pop();
            out.extend(e);
        }
        Ok(out)
    }

    fn condition(&self, d: &[Tok], line: usize) -> Res<bool> {
        let int = |v: bool| T::Int { v: v as i64, uns: false, long: false };
        let mut plain = vec![];
        let mut i = 0;
        while i < d.len() {
            if d[i].t == T::Id("defined".into()) {
                let paren = d.get(i + 1).is_some_and(|t| t.t == T::P("("));
                let n = d.get(i + 1 + paren as usize);
                let known = matches!(n.map(|t| &t.t), Some(T::Id(s)) if self.macros.contains_key(s));
                plain.push(Tok { t: int(known), ..d[i].clone() });
                i += if paren { 4 } else { 2 };
            } else {
                plain.push(d[i].clone());
                i += 1;
            }
        }
        let e = self.expand(&plain, &mut vec![])?;
        let mut pos = 0;
        cond_expr(&e, &mut pos, 0).map(|v| v != 0).ok_or(Fail {
            class: SYNTAX,
            msg: "No entiendo la condición de este #if".into(),
            line,
        })
    }
}

fn cond_expr(t: &[Tok], i: &mut usize, min: u8) -> Option<i64> {
    let mut a = match t.get(*i).map(|t| &t.t)? {
        T::Int { v, .. } | T::Char(v) => *v,
        T::Id(_) => 0,
        T::P("!") => {
            *i += 1;
            let v = cond_expr(t, i, 11)?;
            *i -= 1;
            (v == 0) as i64
        }
        T::P("-") => {
            *i += 1;
            let v = cond_expr(t, i, 11)?;
            *i -= 1;
            -v
        }
        T::P("(") => {
            *i += 1;
            cond_expr(t, i, 0)?
        }
        _ => return None,
    };
    *i += 1;
    while let Some(T::P(op)) = t.get(*i).map(|t| &t.t) {
        let level = match *op {
            "||" => 1,
            "&&" => 2,
            "==" | "!=" => 6,
            "<" | ">" | "<=" | ">=" => 7,
            "+" | "-" => 9,
            "*" | "/" | "%" => 10,
            _ => break,
        };
        if level <= min {
            break;
        }
        *i += 1;
        let b = cond_expr(t, i, level)?;
        a = match *op {
            "||" => (a != 0 || b != 0) as i64,
            "&&" => (a != 0 && b != 0) as i64,
            "==" => (a == b) as i64,
            "!=" => (a != b) as i64,
            "<" => (a < b) as i64,
            ">" => (a > b) as i64,
            "<=" => (a <= b) as i64,
            ">=" => (a >= b) as i64,
            "+" => a.wrapping_add(b),
            "-" => a.wrapping_sub(b),
            "*" => a.wrapping_mul(b),
            "/" => a.checked_div(b)?,
            _ => a.checked_rem(b)?,
        };
    }
    Some(a)
}
