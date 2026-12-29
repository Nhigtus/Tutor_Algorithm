//! Análisis de C: de piezas a un programa con todos los tipos comprobados.
//! Los mensajes están pensados para quien está aprendiendo.

use super::headers;
use super::lex::{fail, preprocess, Res, Tok, MISSING, SYNTAX, T};
use super::types::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

const TYPES: &str = "Tipo incompatible";
const NAMES: &str = "Nombre desconocido";

const TYPE_WORDS: &[&str] = &[
    "void", "char", "short", "int", "long", "float", "double", "signed", "unsigned", "_Bool", "struct", "union",
    "enum", "const", "volatile", "static", "extern", "register", "auto", "typedef", "inline", "restrict",
];
const RESERVED: &[&str] = &[
    "if", "else", "while", "do", "for", "switch", "case", "default", "break", "continue", "return", "goto", "sizeof",
];

#[derive(Clone)]
enum Sym {
    Type(Ty),
    Const(i64),
    Local(usize),
    Global(usize),
    Func(usize),
}

#[derive(Default)]
struct Scope {
    names: HashMap<Rc<str>, Sym>,
    tags: HashMap<Rc<str>, usize>,
}

struct Specs {
    ty: Ty,
    typedef: bool,
    fixed: bool,
    external: bool,
    /// Solo define un struct o enum.
    tag: bool,
}

enum Tree {
    One(Expr),
    List(Vec<(Vec<Mark>, Tree)>, usize),
}

enum Mark {
    Field(Rc<str>),
    At(usize),
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
    p: Program,
    scopes: Vec<Scope>,
    /// Variables y largos variables de la función que se está leyendo.
    vars: Vec<Var>,
    vlas: Vec<Expr>,
    ret: Ty,
    in_func: bool,
    param_depth: usize,
    loops: usize,
    switches: Vec<Vec<(Option<i64>, usize)>>,
    /// Quién le pasa qué variable a qué parámetro: (origen, función, parámetro).
    passes: Vec<(Source, usize, usize)>,
}

#[derive(Clone, Copy, Debug)]
enum Source {
    Local(usize, usize),
    Global(usize),
    Field(usize, usize),
}

fn int() -> Ty {
    Rc::new(INT)
}
fn double() -> Ty {
    Rc::new(Type::Float(8))
}
fn ulong() -> Ty {
    Rc::new(Type::Int { size: 8, signed: false, ch: false })
}
fn ptr(t: Ty) -> Ty {
    Rc::new(Type::Ptr(t))
}

pub fn parse(src: &str) -> Res<Program> {
    let t = preprocess(src)?;
    let mut p = Parser {
        t,
        i: 0,
        p: Program::default(),
        scopes: vec![Scope::default()],
        vars: vec![],
        vlas: vec![],
        ret: Rc::new(Type::Void),
        in_func: false,
        param_depth: 0,
        loops: 0,
        switches: vec![],
        passes: vec![],
    };
    while p.peek() != &T::End {
        p.external()?;
    }
    p.spread_lists();
    let last = p.t.last().unwrap().line;
    match p.p.funcs.iter().find(|f| &*f.name == "main") {
        Some(f) if f.body.is_some() => Ok(p.p),
        _ => fail(NAMES, "Falta la función main, donde empieza todo programa en C", last),
    }
}

impl Parser {
    // ---- Piezas ----

    fn peek(&self) -> &T {
        &self.t[self.i].t
    }
    fn peek_at(&self, n: usize) -> &T {
        &self.t[(self.i + n).min(self.t.len() - 1)].t
    }
    fn line(&self) -> usize {
        self.t[self.i].line
    }
    fn next(&mut self) -> T {
        let t = self.t[self.i].t.clone();
        if self.i + 1 < self.t.len() {
            self.i += 1;
        }
        t
    }
    fn is(&self, p: &str) -> bool {
        matches!(self.peek(), T::P(q) if *q == p)
    }
    fn word(&self, w: &str) -> bool {
        matches!(self.peek(), T::Id(s) if &**s == w)
    }
    fn eat(&mut self, p: &str) -> bool {
        let yes = self.is(p);
        if yes {
            self.next();
        }
        yes
    }
    fn eat_word(&mut self, w: &str) -> bool {
        let yes = self.word(w);
        if yes {
            self.next();
        }
        yes
    }
    fn expect(&mut self, p: &str) -> Res<()> {
        if self.eat(p) {
            return Ok(());
        }
        let before = self.i.checked_sub(1).map_or(1, |i| self.t[i].line);
        let found = self.t[self.i].show();
        // Un ; olvidado se nota en el renglón siguiente, pero falta en el anterior.
        if matches!(p, ";" | ")" | "]" | ",") && self.line() > before {
            return fail(SYNTAX, format!("Falta «{p}» al final de esta línea"), before);
        }
        fail(SYNTAX, format!("Esperaba «{p}» y encontré {found}"), self.line())
    }
    fn name(&mut self, what: &str) -> Res<Rc<str>> {
        let line = self.line();
        match self.peek().clone() {
            T::Id(s) if !RESERVED.contains(&&*s) && !TYPE_WORDS.contains(&&*s) => {
                self.next();
                Ok(s)
            }
            _ => fail(SYNTAX, format!("Esperaba {what} y encontré {}", self.t[self.i].show()), line),
        }
    }

    fn find(&self, n: &str) -> Option<&Sym> {
        self.scopes.iter().rev().find_map(|s| s.names.get(n))
    }
    fn declare(&mut self, n: Rc<str>, s: Sym) {
        self.scopes.last_mut().unwrap().names.insert(n, s);
    }
    fn is_type(&self, t: &T) -> bool {
        match t {
            T::Id(s) => TYPE_WORDS.contains(&&**s) || matches!(self.find(s), Some(Sym::Type(_))),
            _ => false,
        }
    }

    // ---- Declaraciones ----

    fn external(&mut self) -> Res<()> {
        if self.eat(";") {
            return Ok(());
        }
        let line = self.line();
        if !self.is_type(self.peek()) {
            if let T::Id(s) = self.peek().clone() {
                if let Some(h) = headers::declares(&s) {
                    return fail(NAMES, format!("Para usar «{s}» falta #include <{h}>"), line);
                }
                // `foo(...)` o `x = 1` fuera de una función.
                let next = self.peek_at(1);
                if matches!(next, T::Id(_)) || matches!(next, T::P("*")) {
                    return fail(NAMES, format!("No conozco el tipo «{s}»"), line);
                }
            }
            if self.is("}") {
                return fail(SYNTAX, "Sobra una llave «}»: aquí ya no hay nada abierto", line);
            }
            let m = format!("Fuera de las funciones solo van declaraciones, y encontré {}", self.t[self.i].show());
            return fail(SYNTAX, m, line);
        }
        let specs = self.specs()?;
        if self.eat(";") {
            return Ok(());
        }
        loop {
            self.vars.clear();
            self.vlas.clear();
            let line = self.line();
            let (name, ty) = self.declarator(specs.ty.clone())?;
            let Some(name) = name else { return fail(SYNTAX, "Falta el nombre de lo que se declara", line) };
            if specs.typedef {
                self.name_struct(&ty, &name);
                self.declare(name, Sym::Type(ty));
            } else if let Type::Func(f) = &*ty {
                let idx = self.function(&name, f.clone(), line)?;
                if self.is("{") {
                    return self.definition(idx, f.clone());
                }
            } else {
                self.global(name, ty, specs.external, line)?;
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect(";")
    }

    /// `typedef struct {…} Nodo;`: la estructura anónima toma ese nombre.
    fn name_struct(&mut self, ty: &Ty, name: &str) {
        if let Type::Struct(i) = &**ty {
            let s = &mut self.p.structs[*i];
            if s.name.is_empty() || !s.name.starts_with(char::is_alphabetic) {
                s.name = name.into();
            }
        }
    }

    fn function(&mut self, name: &Rc<str>, ty: Rc<FuncTy>, line: usize) -> Res<usize> {
        if let Some(Sym::Func(i)) = self.scopes[0].names.get(name) {
            let i = *i;
            let old = &self.p.funcs[i];
            let same = old.ty.open
                || ty.open
                || (old.ty.params.len() == ty.params.len()
                    && self.same(&old.ty.ret, &ty.ret)
                    && old.ty.params.iter().zip(&ty.params).all(|(a, b)| self.same(&a.0, &b.0)));
            if !same {
                let m = format!("«{name}» ya se declaró en la línea {} con otros tipos", old.line);
                return fail(TYPES, m, line);
            }
            if old.ty.open {
                self.p.funcs[i].ty = ty;
            }
            return Ok(i);
        }
        let lib = headers::ALL.iter().any(|(_, t)| t.contains(&format!("{name}(")))
            && headers::declares(name).is_some()
            && !self.has_body_ahead();
        let i = self.p.funcs.len();
        self.p.funcs.push(Func { name: name.clone(), ty, vars: vec![], vlas: vec![], body: None, line, end: line, lib });
        self.scopes[0].names.insert(name.clone(), Sym::Func(i));
        Ok(i)
    }

    fn has_body_ahead(&self) -> bool {
        self.is("{")
    }

    fn definition(&mut self, idx: usize, ty: Rc<FuncTy>) -> Res<()> {
        let line = self.line();
        if self.p.funcs[idx].body.is_some() {
            let m = format!("«{}» ya tiene cuerpo en la línea {}", self.p.funcs[idx].name, self.p.funcs[idx].line);
            return fail(NAMES, m, line);
        }
        // Los parámetros ya quedaron en `vars` al leer el declarador.
        self.p.funcs[idx].line = self.t[self.i.saturating_sub(1)].line;
        self.p.funcs[idx].lib = false;
        self.scopes.push(Scope::default());
        for (i, (_, n)) in ty.params.iter().enumerate() {
            match n {
                Some(n) => self.declare(n.clone(), Sym::Local(i)),
                None => return fail(SYNTAX, format!("Al parámetro {} le falta el nombre", i + 1), line),
            }
        }
        self.ret = ty.ret.clone();
        self.in_func = true;
        self.passes_from(idx);
        let body = self.block()?;
        self.in_func = false;
        self.scopes.pop();
        let f = &mut self.p.funcs[idx];
        f.end = self.t[self.i.saturating_sub(1)].line;
        f.body = Some(body);
        f.vars = std::mem::take(&mut self.vars);
        f.vlas = std::mem::take(&mut self.vlas);
        Ok(())
    }

    /// Los usos anotados en adelante son de esta función.
    fn passes_from(&mut self, idx: usize) {
        self.p.funcs[idx].end = usize::MAX; // marca la función en curso
    }
    fn current(&self) -> usize {
        self.p.funcs.iter().position(|f| f.end == usize::MAX).unwrap_or(0)
    }

    fn global(&mut self, name: Rc<str>, ty: Ty, external: bool, line: usize) -> Res<()> {
        if let Some(Sym::Global(i)) = self.scopes[0].names.get(&name).cloned() {
            if self.eat("=") {
                let (ty, init) = self.initializer(&ty, line)?;
                self.p.globals[i].0.ty = ty;
                self.p.globals[i].1 = Some(init);
            }
            return Ok(());
        }
        let i = self.p.globals.len();
        self.p.globals.push((Var { name: name.clone(), ty: ty.clone(), list: Cell::new(false) }, None));
        self.scopes[0].names.insert(name.clone(), Sym::Global(i));
        let (ty, init) = if self.eat("=") {
            let (t, i) = self.initializer(&ty, line)?;
            (t, Some(i))
        } else {
            (ty, None)
        };
        if !external {
            self.sized(&ty, &name, line)?;
        }
        self.p.globals[i] = (Var { name, ty, list: Cell::new(false) }, init);
        Ok(())
    }

    fn sized(&self, ty: &Ty, name: &str, line: usize) -> Res<()> {
        if matches!(**ty, Type::Void) {
            return fail(TYPES, format!("«{name}» no puede ser de tipo void"), line);
        }
        if let Type::Array(_, usize::MAX) = &**ty {
            return fail(TYPES, format!("Falta decir cuántos elementos tiene «{name}»"), line);
        }
        let mut t = ty;
        while let Type::Array(e, _) | Type::Vla(e, _) = &**t {
            t = e;
        }
        match self.p.layout(t) {
            Some(_) => Ok(()),
            None => fail(TYPES, format!("El tipo «{}» todavía no está completo", self.p.show(t)), line),
        }
    }

    fn specs(&mut self) -> Res<Specs> {
        let line = self.line();
        let mut s = Specs { ty: int(), typedef: false, fixed: false, external: false, tag: false };
        let (mut base, mut long, mut short, mut signed) = (None::<Ty>, 0, false, None);
        let mut any = false;
        loop {
            let T::Id(w) = self.peek().clone() else { break };
            match &*w {
                "const" | "volatile" | "register" | "auto" | "inline" | "restrict" => {}
                "static" => s.fixed = true,
                "extern" => s.external = true,
                "typedef" => s.typedef = true,
                "void" => base = Some(Rc::new(Type::Void)),
                "char" => base = Some(Rc::new(CHAR)),
                "int" => any = true,
                "short" => short = true,
                "long" => long += 1,
                "float" => base = Some(Rc::new(Type::Float(4))),
                "double" => base = Some(double()),
                "_Bool" => base = Some(Rc::new(Type::Bool)),
                "signed" => signed = Some(true),
                "unsigned" => signed = Some(false),
                "struct" | "union" => {
                    self.next();
                    base = Some(self.structure(&w == &"union".into())?);
                    s.tag = true;
                    continue;
                }
                "enum" => {
                    self.next();
                    self.enumeration()?;
                    base = Some(int());
                    s.tag = true;
                    continue;
                }
                n => match self.find(n) {
                    Some(Sym::Type(t)) if base.is_none() && !any && long == 0 && !short && signed.is_none() => {
                        base = Some(t.clone())
                    }
                    _ => break,
                },
            }
            self.next();
        }
        s.ty = match base {
            Some(t) if matches!(*t, Type::Int { ch: true, .. }) && signed.is_some() => {
                Rc::new(Type::Int { size: 1, signed: signed.unwrap(), ch: false })
            }
            Some(t) if long > 0 && matches!(*t, Type::Float(8)) => t, // long double
            Some(t) if long == 0 && !short && signed.is_none() => t,
            None if any || long > 0 || short || signed.is_some() => {
                let size = if short { 2 } else if long > 0 { 8 } else { 4 };
                Rc::new(Type::Int { size, signed: signed.unwrap_or(true), ch: false })
            }
            None => {
                return fail(SYNTAX, format!("Falta el tipo antes de {}", self.t[self.i].show()), line);
            }
            _ => return fail(SYNTAX, "Esa combinación de tipos no existe", line),
        };
        Ok(s)
    }

    fn structure(&mut self, union: bool) -> Res<Ty> {
        let line = self.line();
        let tag = if matches!(self.peek(), T::Id(_)) { Some(self.name("el nombre de la estructura")?) } else { None };
        let known = tag.as_ref().and_then(|t| {
            if self.is("{") || self.is(";") {
                self.scopes.last().unwrap().tags.get(t).copied()
            } else {
                self.scopes.iter().rev().find_map(|s| s.tags.get(t).copied())
            }
        });
        let idx = known.unwrap_or_else(|| {
            self.p.structs.push(Struct {
                name: tag.as_ref().map_or(String::new(), |t| t.to_string()),
                union,
                align: 1,
                ..Default::default()
            });
            let i = self.p.structs.len() - 1;
            if let Some(t) = &tag {
                self.scopes.last_mut().unwrap().tags.insert(t.clone(), i);
            }
            i
        });
        let ty = Rc::new(Type::Struct(idx));
        if !self.eat("{") {
            if tag.is_none() {
                return fail(SYNTAX, "Después de struct va un nombre o una llave «{»", line);
            }
            return Ok(ty);
        }
        if self.p.structs[idx].complete {
            return fail(NAMES, format!("«{}» ya se definió antes", self.p.structs[idx].name), line);
        }
        let (mut fields, mut off, mut align) = (vec![], 0usize, 1usize);
        while !self.eat("}") {
            let line = self.line();
            if self.peek() == &T::End {
                return fail(SYNTAX, "Falta la llave «}» que cierra esta estructura", line);
            }
            if !self.is_type(self.peek()) {
                return fail(NAMES, format!("No conozco el tipo {}", self.t[self.i].show()), line);
            }
            let s = self.specs()?;
            // Estructura o unión anónima: sus campos se usan como propios.
            if self.is(";") {
                if let Type::Struct(inner) = &*s.ty {
                    let (size, a) = self.p.layout(&s.ty).unwrap_or((0, 1));
                    let at = if union { 0 } else { off.next_multiple_of(a) };
                    let copied: Vec<Field> = self.p.structs[*inner]
                        .fields
                        .iter()
                        .map(|f| Field { name: f.name.clone(), ty: f.ty.clone(), off: at + f.off, list: Cell::new(false) })
                        .collect();
                    fields.extend(copied);
                    align = align.max(a);
                    off = if union { off.max(size) } else { at + size };
                }
                self.next();
                continue;
            }
            loop {
                let line = self.line();
                let (n, mut t) = self.declarator(s.ty.clone())?;
                let Some(n) = n else { return fail(SYNTAX, "A este campo le falta el nombre", line) };
                if self.is(":") {
                    return fail(MISSING, "Los campos de bits todavía no se pueden usar", line);
                }
                if let Type::Array(e, usize::MAX) = &*t {
                    t = Rc::new(Type::Array(e.clone(), 0)); // miembro flexible, al final
                }
                let Some((size, a)) = self.p.layout(&t) else {
                    let show = self.p.show(&t);
                    let m = format!("«{n}» es de tipo «{show}», que aún no está completo. ¿Le falta un «*»?");
                    return fail(TYPES, m, line);
                };
                if fields.iter().any(|f: &Field| f.name == n) {
                    return fail(NAMES, format!("El campo «{n}» está repetido"), line);
                }
                let at = if union { 0 } else { off.next_multiple_of(a) };
                align = align.max(a);
                off = if union { off.max(size) } else { at + size };
                fields.push(Field { name: n, ty: t, off: at, list: Cell::new(false) });
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(";")?;
        }
        let s = &mut self.p.structs[idx];
        (s.fields, s.size, s.align, s.complete) = (fields, off.next_multiple_of(align), align, true);
        Ok(ty)
    }

    fn enumeration(&mut self) -> Res<()> {
        if matches!(self.peek(), T::Id(_)) {
            self.next();
        }
        if !self.eat("{") {
            return Ok(());
        }
        let mut v = 0;
        while !self.eat("}") {
            let n = self.name("un nombre para el enum")?;
            if self.eat("=") {
                v = self.constant()?;
            }
            self.declare(n, Sym::Const(v));
            v += 1;
            if !self.eat(",") {
                self.expect("}")?;
                break;
            }
        }
        Ok(())
    }

    fn constant(&mut self) -> Res<i64> {
        let line = self.line();
        let e = self.ternary()?;
        match fold(&e) {
            Some(v) => Ok(v),
            None => fail(TYPES, "Aquí va un número constante, que se conozca antes de ejecutar", line),
        }
    }

    /// Lee `*nombre[10]`, `(*f)(int)`… y devuelve el nombre y el tipo completo.
    fn declarator(&mut self, mut base: Ty) -> Res<(Option<Rc<str>>, Ty)> {
        while self.eat("*") {
            base = ptr(base);
            while self.word("const") || self.word("restrict") || self.word("volatile") {
                self.next();
            }
        }
        let nested = self.is("(")
            && (matches!(self.peek_at(1), T::P("*" | "("))
                || matches!(self.peek_at(1), T::Id(_)) && !self.is_type(self.peek_at(1)));
        if nested {
            let open = self.i;
            self.skip_parens()?;
            let full = self.suffix(base, false)?;
            let after = self.i;
            self.i = open + 1;
            let r = self.declarator(full)?;
            self.expect(")")?;
            self.i = after;
            return Ok(r);
        }
        let name = match self.peek().clone() {
            T::Id(s) if !RESERVED.contains(&&*s) && !TYPE_WORDS.contains(&&*s) => {
                self.next();
                Some(s)
            }
            _ => None,
        };
        let ty = self.suffix(base, name.is_some())?;
        Ok((name, ty))
    }

    fn skip_parens(&mut self) -> Res<()> {
        let line = self.line();
        let mut depth = 0;
        loop {
            match self.next() {
                T::P("(") => depth += 1,
                T::P(")") => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                T::End => return fail(SYNTAX, "Falta un «)»", line),
                _ => {}
            }
        }
    }

    fn suffix(&mut self, base: Ty, named: bool) -> Res<Ty> {
        let line = self.line();
        if self.eat("[") {
            while self.word("const") || self.word("static") || self.word("restrict") {
                self.next();
            }
            if self.eat("]") {
                let e = self.suffix(base, false)?;
                return Ok(Rc::new(Type::Array(e, usize::MAX)));
            }
            let n = self.assign()?;
            self.expect("]")?;
            let e = self.suffix(base, false)?;
            if !n.ty.is_int() {
                return fail(TYPES, "La cantidad de elementos debe ser un entero", line);
            }
            return match fold(&n) {
                Some(v) if v < 0 => fail(TYPES, "Un arreglo no puede tener una cantidad negativa de elementos", line),
                Some(v) => Ok(Rc::new(Type::Array(e, v as usize))),
                None if self.in_func || self.param_depth > 0 => {
                    self.vlas.push(n);
                    Ok(Rc::new(Type::Vla(e, self.vlas.len() - 1)))
                }
                None => fail(TYPES, "Fuera de las funciones, el largo de un arreglo debe ser constante", line),
            };
        }
        if self.is("(") {
            self.next();
            // Solo los parámetros de la función que se define quedan como variables.
            let outer = named && !self.in_func && self.param_depth == 0;
            self.param_depth += 1;
            self.scopes.push(Scope::default());
            let mut f = FuncTy { ret: base.clone(), params: vec![], variadic: false, open: false };
            if self.eat(")") {
                f.open = true;
            } else if self.word("void") && matches!(self.peek_at(1), T::P(")")) {
                self.next();
                self.next();
            } else {
                loop {
                    if self.eat("...") {
                        f.variadic = true;
                        break;
                    }
                    let line = self.line();
                    if !self.is_type(self.peek()) {
                        let s = self.t[self.i].show();
                        return fail(SYNTAX, format!("Cada parámetro necesita su tipo, y encontré {s}"), line);
                    }
                    let s = self.specs()?;
                    let (n, t) = self.declarator(s.ty)?;
                    let list = t.is_array();
                    let t = match &*t {
                        Type::Array(e, _) | Type::Vla(e, _) => ptr(e.clone()),
                        Type::Func(_) => ptr(t.clone()),
                        _ => t,
                    };
                    if outer {
                        let name = n.clone().unwrap_or_else(|| "".into());
                        self.vars.push(Var { name: name.clone(), ty: t.clone(), list: Cell::new(list) });
                        self.declare(name, Sym::Local(self.vars.len() - 1));
                    } else if let Some(n) = &n {
                        self.declare(n.clone(), Sym::Local(f.params.len()));
                    }
                    f.params.push((t, n));
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect(")")?;
            }
            self.scopes.pop();
            self.param_depth -= 1;
            if base.is_array() || matches!(*base, Type::Func(_)) {
                return fail(TYPES, "Una función no puede devolver un arreglo: devuelve un puntero", line);
            }
            return Ok(Rc::new(Type::Func(Rc::new(f))));
        }
        Ok(base)
    }

    fn type_name(&mut self) -> Res<Ty> {
        let s = self.specs()?;
        Ok(self.declarator(s.ty)?.1)
    }

    // ---- Valores iniciales ----

    fn initializer(&mut self, ty: &Ty, line: usize) -> Res<(Ty, Init)> {
        let tree = self.tree()?;
        if !ty.is_array() && !matches!(**ty, Type::Struct(_)) {
            let e = match tree {
                Tree::One(e) => e,
                Tree::List(mut l, _) if l.len() == 1 => match l.pop().unwrap().1 {
                    Tree::One(e) => e,
                    _ => return fail(SYNTAX, "Sobran llaves en este valor", line),
                },
                _ => return fail(TYPES, format!("Un «{}» recibe un solo valor", self.p.show(ty)), line),
            };
            return Ok((ty.clone(), Init::One(self.assignable(e, ty, "guardar")?)));
        }
        if let (Tree::One(e), Type::Struct(_)) = (&tree, &**ty) {
            let e = self.assignable(e.clone(), ty, "guardar")?;
            return Ok((ty.clone(), Init::One(e)));
        }
        if matches!(**ty, Type::Vla(..)) {
            return fail(TYPES, "Un arreglo de largo variable no puede llevar valores iniciales", line);
        }
        let mut out = vec![];
        let used = match tree {
            Tree::One(e) => {
                let mut l = vec![(vec![], Tree::One(e))].into_iter().peekable();
                self.fill(ty, 0, &mut l, &mut out, line, true)?
            }
            Tree::List(l, _) => {
                let mut l = l.into_iter().peekable();
                let n = self.fill(ty, 0, &mut l, &mut out, line, true)?;
                if l.peek().is_some() {
                    return fail(TYPES, format!("Hay más valores de los que caben en «{}»", self.p.show(ty)), line);
                }
                n
            }
        };
        let ty = match &**ty {
            Type::Array(e, usize::MAX) => Rc::new(Type::Array(e.clone(), used)),
            _ => ty.clone(),
        };
        Ok((ty, Init::Many(out)))
    }

    fn tree(&mut self) -> Res<Tree> {
        let line = self.line();
        if !self.eat("{") {
            return Ok(Tree::One(self.assign()?));
        }
        let mut l = vec![];
        while !self.eat("}") {
            let mut marks = vec![];
            loop {
                if self.eat(".") {
                    marks.push(Mark::Field(self.name("el nombre de un campo")?));
                } else if self.is("[") {
                    self.next();
                    let n = self.constant()?;
                    self.expect("]")?;
                    marks.push(Mark::At(n.max(0) as usize));
                } else {
                    break;
                }
            }
            if !marks.is_empty() {
                self.expect("=")?;
            }
            l.push((marks, self.tree()?));
            if !self.eat(",") {
                self.expect("}")?;
                break;
            }
        }
        Ok(Tree::List(l, line))
    }

    /// Reparte una lista de valores en un arreglo o estructura. Devuelve cuántos
    /// elementos usó, para `int v[] = {…}`.
    fn fill(
        &mut self,
        ty: &Ty,
        off: usize,
        l: &mut std::iter::Peekable<std::vec::IntoIter<(Vec<Mark>, Tree)>>,
        out: &mut Vec<(usize, Expr)>,
        line: usize,
        top: bool,
    ) -> Res<usize> {
        // Un texto llena un arreglo de char.
        if let Type::Array(e, n) = &**ty {
            if e.is_char() {
                if let Some((m, Tree::One(Expr { k: K::Str(s), .. }))) = l.peek() {
                    if m.is_empty() || !top {
                        let s = self.p.strings[*s].clone();
                        l.next();
                        let len = if *n == usize::MAX { s.len() + 1 } else { *n };
                        if s.len() > len {
                            return fail(TYPES, format!("El texto tiene {} letras y solo caben {len}", s.len()), line);
                        }
                        for (i, b) in s.iter().chain([&0]).take(len).enumerate() {
                            out.push((off + i, Expr { k: K::Int(*b as i8 as i64), ty: e.clone(), line }));
                        }
                        return Ok(len);
                    }
                }
            }
        }
        let count = match &**ty {
            Type::Array(_, n) => *n,
            Type::Struct(s) if self.p.structs[*s].union => 1,
            Type::Struct(s) => self.p.structs[*s].fields.len(),
            _ => unreachable!("fill solo recibe arreglos y estructuras"),
        };
        let (mut i, mut most) = (0, 0);
        while let Some((marks, _)) = l.peek() {
            if !marks.is_empty() && !top {
                break; // la marca es del nivel de afuera
            }
            let mut deeper = false;
            match marks.first() {
                Some(Mark::At(n)) if ty.is_array() => i = *n,
                Some(Mark::Field(f)) => {
                    let Type::Struct(s) = &**ty else { return fail(TYPES, format!("«.{f}» es para estructuras"), line) };
                    match self.p.structs[*s].fields.iter().position(|x| x.name == *f) {
                        Some(n) => i = n,
                        None => return fail(NAMES, format!("«{}» no tiene un campo «{f}»", self.p.show(ty)), line),
                    }
                }
                Some(_) => return fail(TYPES, "Las posiciones [n] son para arreglos", line),
                None => {}
            }
            if marks.len() > 1 {
                deeper = true;
            }
            if i >= count && !(top && matches!(&**ty, Type::Struct(_)) && i < count) {
                if marks.is_empty() {
                    break;
                }
                return fail(TYPES, format!("La posición {i} no existe en «{}»", self.p.show(ty)), line);
            }
            let (et, at) = match &**ty {
                Type::Array(e, _) => (e.clone(), off + i * self.p.layout(e).map_or(0, |l| l.0)),
                Type::Struct(s) => {
                    let f = &self.p.structs[*s].fields[i];
                    (f.ty.clone(), off + f.off)
                }
                _ => unreachable!(),
            };
            if deeper {
                return fail(MISSING, "Las marcas dobles, como .a.b = 1, todavía no se pueden usar", line);
            }
            let whole = et.is_array() || matches!(*et, Type::Struct(_));
            let list = matches!(l.peek(), Some((_, Tree::List(..))));
            let same = matches!(l.peek(), Some((_, Tree::One(e))) if matches!(*e.ty, Type::Struct(_)) && self.same(&e.ty, &et));
            if whole && list {
                let Some((_, Tree::List(inner, at_line))) = l.next() else { unreachable!() };
                let mut inner = inner.into_iter().peekable();
                self.fill(&et, at, &mut inner, out, at_line, true)?;
                if inner.peek().is_some() {
                    return fail(TYPES, format!("Hay más valores de los que caben en «{}»", self.p.show(&et)), at_line);
                }
            } else if whole && !same {
                self.fill(&et, at, l, out, line, false)?;
            } else {
                let e = match l.next().unwrap().1 {
                    Tree::One(e) => e,
                    Tree::List(mut x, at_line) => match x.pop() {
                        Some((_, Tree::One(e))) if x.is_empty() => e,
                        _ => return fail(TYPES, "Aquí va un solo valor", at_line),
                    },
                };
                out.push((at, self.assignable(e, &et, "guardar")?));
            }
            i += 1;
            most = most.max(i);
            if i >= count && !top {
                break;
            }
        }
        Ok(most)
    }

    // ---- Instrucciones ----

    fn block(&mut self) -> Res<Stmt> {
        let line = self.line();
        self.expect("{")?;
        self.scopes.push(Scope::default());
        let from = self.vars.len();
        let mut body = vec![];
        while !self.is("}") {
            if self.peek() == &T::End {
                return fail(SYNTAX, "Esta llave «{» nunca se cierra con «}»", line);
            }
            body.push(self.statement()?);
        }
        self.next();
        self.scopes.pop();
        Ok(Stmt { s: S::Block(body, from..self.vars.len()), line })
    }

    fn condition(&mut self) -> Res<Expr> {
        self.expect("(")?;
        let e = self.expr()?;
        self.expect(")")?;
        self.truth(e)
    }

    fn truth(&self, e: Expr) -> Res<Expr> {
        let e = decay(e);
        if e.ty.is_num() || e.ty.is_ptr() {
            Ok(e)
        } else {
            fail(TYPES, format!("Una condición no puede ser de tipo «{}»", self.p.show(&e.ty)), e.line)
        }
    }

    fn body(&mut self) -> Res<Box<Stmt>> {
        self.loops += 1;
        let b = self.statement();
        self.loops -= 1;
        Ok(Box::new(b?))
    }

    fn statement(&mut self) -> Res<Stmt> {
        let line = self.line();
        let done = |s| Ok(Stmt { s, line });
        if self.is("{") {
            return self.block();
        }
        if self.eat(";") {
            return done(S::Empty);
        }
        if self.is("}") {
            return fail(SYNTAX, "Falta la instrucción antes de «}»", line);
        }
        let word = if let T::Id(w) = self.peek() { w.clone() } else { "".into() };
        match &*word {
            "if" => {
                self.next();
                let c = self.condition()?;
                let a = self.statement()?;
                let b = if self.eat_word("else") { Some(Box::new(self.statement()?)) } else { None };
                return done(S::If(c, Box::new(a), b));
            }
            "else" => {
                let m = "Este «else» no tiene un «if» antes. ¿Sobra un «;» o faltan llaves en el «if»?";
                return fail(SYNTAX, m, line);
            }
            "while" => {
                self.next();
                let c = self.condition()?;
                let b = self.body()?;
                return done(S::While(c, b));
            }
            "do" => {
                self.next();
                let b = self.body()?;
                if !self.eat_word("while") {
                    return fail(SYNTAX, "Después de «do { … }» va «while (condición);»", self.line());
                }
                let c = self.condition()?;
                self.expect(";")?;
                return done(S::Do(b, c));
            }
            "for" => {
                self.next();
                self.expect("(")?;
                self.scopes.push(Scope::default());
                let from = self.vars.len();
                let init = if self.eat(";") {
                    None
                } else if self.is_type(self.peek()) {
                    Some(Box::new(self.local()?))
                } else {
                    let e = self.expr()?;
                    self.expect(";")?;
                    Some(Box::new(Stmt { line: e.line, s: S::Expr(e) }))
                };
                let cond = if self.is(";") {
                    None
                } else {
                    let e = self.expr()?;
                    Some(self.truth(e)?)
                };
                self.expect(";")?;
                let step = if self.is(")") { None } else { Some(self.expr()?) };
                self.expect(")")?;
                let b = self.body()?;
                self.scopes.pop();
                return done(S::For(init, cond, step, b, from..self.vars.len()));
            }
            "switch" => {
                self.next();
                self.expect("(")?;
                let e = self.expr()?;
                self.expect(")")?;
                if !e.ty.is_int() {
                    return fail(TYPES, "«switch» solo compara enteros o caracteres", line);
                }
                self.expect("{")?;
                self.scopes.push(Scope::default());
                let from = self.vars.len();
                self.switches.push(vec![]);
                let mut body = vec![];
                while !self.eat("}") {
                    let line = self.line();
                    if self.peek() == &T::End {
                        return fail(SYNTAX, "Falta la llave «}» que cierra el switch", line);
                    }
                    let label = if self.eat_word("default") {
                        Some(None)
                    } else if self.eat_word("case") {
                        Some(Some(self.constant()?))
                    } else {
                        None
                    };
                    if let Some(v) = label {
                        self.expect(":")?;
                        let cases = self.switches.last_mut().unwrap();
                        if cases.iter().any(|c| c.0 == v) {
                            return fail(SYNTAX, "Este caso está repetido", line);
                        }
                        cases.push((v, body.len()));
                    } else {
                        body.push(self.statement()?);
                    }
                }
                let cases = self.switches.pop().unwrap();
                self.scopes.pop();
                return done(S::Switch(e, cases, body, from..self.vars.len()));
            }
            "case" | "default" => return fail(SYNTAX, format!("«{word}» va directamente dentro de un switch"), line),
            "break" | "continue" => {
                self.next();
                if self.loops == 0 && (&*word == "continue" || self.switches.is_empty()) {
                    return fail(SYNTAX, format!("«{word}» solo se usa dentro de un ciclo"), line);
                }
                self.expect(";")?;
                return done(if &*word == "break" { S::Break } else { S::Continue });
            }
            "goto" => return fail(MISSING, "«goto» no se puede usar aquí: prueba con un ciclo o una función", line),
            "return" => {
                self.next();
                let e = if self.is(";") { None } else { Some(self.expr()?) };
                let void = matches!(*self.ret, Type::Void);
                let e = match e {
                    Some(_) if void => return fail(TYPES, "Esta función es void: no devuelve ningún valor", line),
                    None if !void => {
                        return fail(TYPES, format!("Aquí hay que devolver un «{}»", self.p.show(&self.ret)), line)
                    }
                    Some(e) => Some(self.assignable(e, &self.ret.clone(), "devolver")?),
                    None => None,
                };
                self.expect(";")?;
                return done(S::Return(e));
            }
            _ => {}
        }
        if self.is_type(self.peek()) && !matches!(self.peek_at(1), T::P("=" | "." | "->" | "++" | "--")) {
            return self.local();
        }
        // `Nodo *p` con un tipo que no existe se entiende mejor como tipo desconocido.
        if let (T::Id(w), T::Id(n)) = (self.peek(), self.peek_at(1)) {
            if self.find(w).is_none() && !RESERVED.contains(&&**w) {
                if let Some(h) = headers::declares(w) {
                    return fail(NAMES, format!("Para usar «{w}» falta #include <{h}>"), line);
                }
                return fail(NAMES, format!("No conozco el tipo «{w}» de «{n}»"), line);
            }
        }
        let e = self.expr()?;
        self.expect(";")?;
        done(S::Expr(e))
    }

    fn local(&mut self) -> Res<Stmt> {
        let line = self.line();
        let specs = self.specs()?;
        let mut out = vec![];
        if self.eat(";") {
            return Ok(Stmt { s: S::Empty, line });
        }
        loop {
            let line = self.line();
            let (name, ty) = self.declarator(specs.ty.clone())?;
            let Some(name) = name else {
                return fail(SYNTAX, format!("Esperaba un nombre y encontré {}", self.t[self.i].show()), line);
            };
            if specs.typedef {
                self.name_struct(&ty, &name);
                self.declare(name, Sym::Type(ty));
            } else if let Type::Func(f) = &*ty {
                self.function(&name, f.clone(), line)?;
                if self.is("{") {
                    return fail(SYNTAX, format!("«{name}» está dentro de otra función. ¿Falta un «}}» antes?"), line);
                }
            } else {
                if self.scopes.last().unwrap().names.contains_key(&name) {
                    return fail(NAMES, format!("«{name}» ya está declarada en este bloque"), line);
                }
                if specs.fixed {
                    let i = self.p.globals.len();
                    let shown: Rc<str> = format!("{name} (static)").into();
                    self.p.globals.push((Var { name: shown.clone(), ty: ty.clone(), list: Cell::new(false) }, None));
                    self.declare(name.clone(), Sym::Global(i));
                    if self.eat("=") {
                        let (t, init) = self.initializer(&ty, line)?;
                        self.p.globals[i] = (Var { name: shown, ty: t, list: Cell::new(false) }, Some(init));
                    }
                    self.sized(&self.p.globals[i].0.ty, &name, line)?;
                } else {
                    let slot = self.vars.len();
                    self.vars.push(Var { name: name.clone(), ty: ty.clone(), list: Cell::new(false) });
                    self.declare(name.clone(), Sym::Local(slot));
                    let mut init = None;
                    if self.eat("=") {
                        let (t, i) = self.initializer(&ty, line)?;
                        self.vars[slot].ty = t;
                        init = Some(i);
                    }
                    self.sized(&self.vars[slot].ty, &name, line)?;
                    out.push((slot, init));
                }
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect(";")?;
        Ok(Stmt { s: if out.is_empty() { S::Empty } else { S::Decl(out) }, line })
    }

    // ---- Expresiones ----

    fn expr(&mut self) -> Res<Expr> {
        let mut e = self.assign()?;
        while self.is(",") {
            let line = self.line();
            self.next();
            let b = self.assign()?;
            let ty = b.ty.clone();
            e = Expr { k: K::Comma(Box::new(e), Box::new(b)), ty, line };
        }
        Ok(e)
    }

    fn assign(&mut self) -> Res<Expr> {
        let l = self.ternary()?;
        let line = self.line();
        let T::P(p) = *self.peek() else { return Ok(l) };
        let op = match p {
            "=" => None,
            "+=" => Some(Op::Add),
            "-=" => Some(Op::Sub),
            "*=" => Some(Op::Mul),
            "/=" => Some(Op::Div),
            "%=" => Some(Op::Rem),
            "<<=" => Some(Op::Shl),
            ">>=" => Some(Op::Shr),
            "&=" => Some(Op::And),
            "|=" => Some(Op::Or),
            "^=" => Some(Op::Xor),
            _ => return Ok(l),
        };
        self.next();
        let r = self.assign()?;
        if l.ty.is_array() {
            let m = if l.ty.inner().is_some_and(|t| t.is_char()) {
                "Un texto no se copia con «=»: usa strcpy (de <string.h>)"
            } else {
                "Un arreglo no se copia con «=»: copia elemento por elemento"
            };
            return fail(TYPES, m, line);
        }
        self.lvalue(&l, line)?;
        let ty = l.ty.clone();
        let Some(op) = op else {
            let r = self.assignable(r, &ty, "guardar")?;
            return Ok(Expr { k: K::Assign(Box::new(l), Box::new(r)), ty, line });
        };
        if ty.is_ptr() && matches!(op, Op::Add | Op::Sub) && r.ty.is_int() {
            self.mark(&l);
            return Ok(Expr { k: K::AssignOp(op, Box::new(l), Box::new(r), ty.clone()), ty, line });
        }
        if !ty.is_num() || !r.ty.is_num() {
            let m = format!("No se puede usar «{p}» entre «{}» y «{}»", self.p.show(&ty), self.p.show(&r.ty));
            return fail(TYPES, m, line);
        }
        let shift = matches!(op, Op::Shl | Op::Shr);
        let common = if shift { promote(&ty) } else { usual(&ty, &r.ty) };
        self.whole(op, &common, line)?;
        let r = if shift { r } else { cast(r, &common) };
        Ok(Expr { k: K::AssignOp(op, Box::new(l), Box::new(r), common), ty, line })
    }

    fn lvalue(&self, e: &Expr, line: usize) -> Res<()> {
        match &e.k {
            K::Local(_) | K::Global(_) | K::Deref(_) | K::Index(..) | K::Compound(..) => Ok(()),
            K::Member(b, ..) if !matches!(b.k, K::Call(..)) => Ok(()),
            K::Bin(op, ..) if op.is_cmp() => {
                fail(TYPES, "A la izquierda de «=» va una variable. ¿Querías comparar con «==»?", line)
            }
            _ => fail(TYPES, "Esto no se puede modificar: a la izquierda va una variable o una casilla", line),
        }
    }

    /// `%` y los operadores de bits solo trabajan con enteros.
    fn whole(&self, op: Op, t: &Ty, line: usize) -> Res<()> {
        let only = matches!(op, Op::Rem | Op::Shl | Op::Shr | Op::And | Op::Or | Op::Xor);
        if only && !t.is_int() {
            let tip = if op == Op::Rem { "Para decimales usa fmod (de <math.h>)" } else { "Convierte a entero primero" };
            return fail(TYPES, format!("Esta operación solo funciona con enteros. {tip}"), line);
        }
        Ok(())
    }

    fn ternary(&mut self) -> Res<Expr> {
        let c = self.binary(0)?;
        let line = self.line();
        if !self.eat("?") {
            return Ok(c);
        }
        let c = self.truth(c)?;
        let a = decay(self.expr()?);
        self.expect(":")?;
        let b = decay(self.ternary()?);
        let ty = if a.ty.is_num() && b.ty.is_num() {
            usual(&a.ty, &b.ty)
        } else if is_null(&b) && a.ty.is_ptr() || self.same(&a.ty, &b.ty) {
            a.ty.clone()
        } else if is_null(&a) && b.ty.is_ptr() {
            b.ty.clone()
        } else if a.ty.is_ptr() && b.ty.is_ptr() {
            if matches!(a.ty.inner(), Some(t) if **t == Type::Void) { b.ty.clone() } else { a.ty.clone() }
        } else {
            let m = format!("Las dos opciones de «?:» tienen tipos distintos: «{}» y «{}»", self.p.show(&a.ty), self.p.show(&b.ty));
            return fail(TYPES, m, line);
        };
        let (a, b) = (cast(a, &ty), cast(b, &ty));
        Ok(Expr { k: K::Cond(Box::new(c), Box::new(a), Box::new(b)), ty, line })
    }

    fn binary(&mut self, min: u8) -> Res<Expr> {
        let mut l = self.unary()?;
        loop {
            let line = self.line();
            let T::P(p) = *self.peek() else { return Ok(l) };
            let (level, op) = match p {
                "||" => (1, None),
                "&&" => (2, None),
                "|" => (3, Some(Op::Or)),
                "^" => (4, Some(Op::Xor)),
                "&" => (5, Some(Op::And)),
                "==" => (6, Some(Op::Eq)),
                "!=" => (6, Some(Op::Ne)),
                "<" => (7, Some(Op::Lt)),
                ">" => (7, Some(Op::Gt)),
                "<=" => (7, Some(Op::Le)),
                ">=" => (7, Some(Op::Ge)),
                "<<" => (8, Some(Op::Shl)),
                ">>" => (8, Some(Op::Shr)),
                "+" => (9, Some(Op::Add)),
                "-" => (9, Some(Op::Sub)),
                "*" => (10, Some(Op::Mul)),
                "/" => (10, Some(Op::Div)),
                "%" => (10, Some(Op::Rem)),
                _ => return Ok(l),
            };
            if level <= min {
                return Ok(l);
            }
            self.next();
            let r = self.binary(level)?;
            l = match op {
                None => {
                    let (a, b) = (Box::new(self.truth(l)?), Box::new(self.truth(r)?));
                    Expr { k: if p == "||" { K::Or(a, b) } else { K::And(a, b) }, ty: int(), line }
                }
                Some(op) => self.operate(op, p, l, r, line)?,
            };
        }
    }

    fn operate(&mut self, op: Op, p: &str, l: Expr, r: Expr, line: usize) -> Res<Expr> {
        if matches!(op, Op::Add | Op::Sub) {
            // Una variable a la que se le suma una posición es un arreglo.
            if l.ty.inner().is_some() && r.ty.is_int() {
                self.mark(&l);
            } else if r.ty.inner().is_some() && l.ty.is_int() {
                self.mark(&r);
            }
        }
        let (l, r) = (decay(l), decay(r));
        let (lp, rp) = (l.ty.is_ptr(), r.ty.is_ptr());
        let b = Box::new;
        if l.ty.is_num() && r.ty.is_num() {
            let shift = matches!(op, Op::Shl | Op::Shr);
            let t = if shift { promote(&l.ty) } else { usual(&l.ty, &r.ty) };
            self.whole(op, &t, line)?;
            let r = if shift { r } else { cast(r, &t) };
            let ty = if op.is_cmp() { int() } else { t.clone() };
            return Ok(Expr { k: K::Bin(op, b(cast(l, &t)), b(r)), ty, line });
        }
        match op {
            Op::Add if lp && r.ty.is_int() => {
                let ty = l.ty.clone();
                return Ok(Expr { k: K::PtrAdd(b(l), b(r), false), ty, line });
            }
            Op::Add if rp && l.ty.is_int() => {
                let ty = r.ty.clone();
                return Ok(Expr { k: K::PtrAdd(b(r), b(l), false), ty, line });
            }
            Op::Sub if lp && r.ty.is_int() => {
                let ty = l.ty.clone();
                return Ok(Expr { k: K::PtrAdd(b(l), b(r), true), ty, line });
            }
            Op::Sub if lp && rp && self.same(&l.ty, &r.ty) => {
                let ty = Rc::new(Type::Int { size: 8, signed: true, ch: false });
                return Ok(Expr { k: K::PtrDiff(b(l), b(r)), ty, line });
            }
            _ if op.is_cmp() && ((lp && rp) || (lp && is_null(&r)) || (rp && is_null(&l))) => {
                let text = |t: &Ty| t.inner().is_some_and(|t| matches!(**t, Type::Int { ch: true, .. }));
                if matches!(op, Op::Eq | Op::Ne) && text(&l.ty) && text(&r.ty) && (is_text(&l) || is_text(&r)) {
                    let m = format!("«{p}» compara direcciones, no letras: para textos usa strcmp (de <string.h>)");
                    return fail(TYPES, m, line);
                }
                return Ok(Expr { k: K::Bin(op, b(l), b(r)), ty: int(), line });
            }
            _ => {}
        }
        let m = format!("No se puede usar «{p}» entre «{}» y «{}»", self.p.show(&l.ty), self.p.show(&r.ty));
        fail(TYPES, m, line)
    }

    fn unary(&mut self) -> Res<Expr> {
        let line = self.line();
        let b = Box::new;
        if let T::P(p) = *self.peek() {
            match p {
                "++" | "--" => {
                    self.next();
                    let e = self.unary()?;
                    return self.step(e, p == "++", true, line);
                }
                "-" | "+" | "~" | "!" => {
                    self.next();
                    let e = decay(self.unary()?);
                    if p == "!" {
                        let e = self.truth(e)?;
                        return Ok(Expr { k: K::Not(b(e)), ty: int(), line });
                    }
                    if !e.ty.is_num() || (p == "~" && !e.ty.is_int()) {
                        return fail(TYPES, format!("«{p}» no se puede aplicar a «{}»", self.p.show(&e.ty)), line);
                    }
                    let t = promote(&e.ty);
                    let e = cast(e, &t);
                    return Ok(match p {
                        "+" => e,
                        "~" => Expr { k: K::BitNot(b(e)), ty: t, line },
                        _ => match e.k {
                            K::Int(v) if t.is_int() => Expr { k: K::Int(wrap(v.wrapping_neg(), &t)), ty: t, line },
                            K::Float(v) => Expr { k: K::Float(-v), ty: t, line },
                            _ => Expr { k: K::Neg(b(e)), ty: t, line },
                        },
                    });
                }
                "*" => {
                    self.next();
                    let e = decay(self.unary()?);
                    let Type::Ptr(t) = &*e.ty.clone() else {
                        return fail(TYPES, format!("«*» necesita un puntero y esto es «{}»", self.p.show(&e.ty)), line);
                    };
                    if **t == Type::Void {
                        return fail(TYPES, "Un void* no dice qué hay detrás: conviértelo primero, como *(int*)p", line);
                    }
                    if matches!(**t, Type::Func(_)) {
                        return Ok(e); // *f y f llaman a la misma función
                    }
                    return Ok(Expr { k: K::Deref(b(e)), ty: t.clone(), line });
                }
                "&" => {
                    self.next();
                    let e = self.unary()?;
                    if let K::Func(_) = e.k {
                        return Ok(decay(e));
                    }
                    if self.lvalue(&e, line).is_err() && !matches!(e.k, K::Str(_)) {
                        return fail(TYPES, "«&» solo da la dirección de una variable o una casilla", line);
                    }
                    let ty = ptr(e.ty.clone());
                    return Ok(Expr { k: K::Addr(b(e)), ty, line });
                }
                "(" if self.is_type(self.peek_at(1)) => {
                    self.next();
                    let ty = self.type_name()?;
                    self.expect(")")?;
                    if self.is("{") {
                        let (ty, init) = self.initializer(&ty, line)?;
                        let slot = self.vars.len();
                        self.vars.push(Var { name: "".into(), ty: ty.clone(), list: Cell::new(false) });
                        return self.postfix(Expr { k: K::Compound(slot, Rc::new(init)), ty, line });
                    }
                    let e = decay(self.unary()?);
                    let ok = *ty == Type::Void
                        || (ty.is_num() && e.ty.is_num())
                        || (ty.is_ptr() && (e.ty.is_ptr() || e.ty.is_int()))
                        || (ty.is_int() && e.ty.is_ptr());
                    if !ok {
                        let m = format!("No se puede convertir «{}» en «{}»", self.p.show(&e.ty), self.p.show(&ty));
                        return fail(TYPES, m, line);
                    }
                    return Ok(Expr { line, ..force(e, &ty) });
                }
                _ => {}
            }
        }
        if self.eat_word("sizeof") {
            let ty = if self.is("(") && self.is_type(self.peek_at(1)) {
                self.next();
                let t = self.type_name()?;
                self.expect(")")?;
                t
            } else {
                self.unary()?.ty
            };
            return Ok(match self.p.layout(&ty) {
                Some((s, _)) => Expr { k: K::Int(s as i64), ty: ulong(), line },
                None if has_vla(&ty) => Expr { k: K::SizeOf(ty), ty: ulong(), line },
                None => return fail(TYPES, format!("Todavía no se sabe cuánto ocupa «{}»", self.p.show(&ty)), line),
            });
        }
        let e = self.primary()?;
        self.postfix(e)
    }

    fn step(&mut self, e: Expr, up: bool, new: bool, line: usize) -> Res<Expr> {
        self.lvalue(&e, line)?;
        if e.ty.is_ptr() {
            self.mark(&e);
        } else if !e.ty.is_num() {
            return fail(TYPES, format!("«++» y «--» no funcionan con «{}»", self.p.show(&e.ty)), line);
        }
        let ty = e.ty.clone();
        Ok(Expr { k: K::Step(Box::new(e), up, new), ty, line })
    }

    fn postfix(&mut self, mut e: Expr) -> Res<Expr> {
        loop {
            let line = self.line();
            let T::P(p) = *self.peek() else { return Ok(e) };
            match p {
                "[" => {
                    self.next();
                    let mut i = self.expr()?;
                    self.expect("]")?;
                    if e.ty.is_int() && i.ty.inner().is_some() {
                        std::mem::swap(&mut e, &mut i); // 2[v] es lo mismo que v[2]
                    }
                    let Some(t) = e.ty.inner().cloned() else {
                        let m = format!("Los corchetes son para arreglos y esto es «{}»", self.p.show(&e.ty));
                        return fail(TYPES, m, line);
                    };
                    if !i.ty.is_int() {
                        let m = format!("La posición debe ser un entero y es «{}»", self.p.show(&i.ty));
                        return fail(TYPES, m, line);
                    }
                    if *t == Type::Void || matches!(*t, Type::Func(_)) {
                        return fail(TYPES, "Un void* no se puede recorrer: conviértelo primero", line);
                    }
                    self.mark(&e);
                    e = Expr { k: K::Index(Box::new(e), Box::new(i)), ty: t, line };
                }
                "." | "->" => {
                    self.next();
                    let f = self.name("el nombre de un campo")?;
                    if p == "->" {
                        let d = decay(e);
                        let Some(t) = d.ty.inner().cloned().filter(|_| d.ty.is_ptr()) else {
                            let m = format!("«->» necesita un puntero y esto es «{}». Usa «.»", self.p.show(&d.ty));
                            return fail(TYPES, m, line);
                        };
                        e = Expr { k: K::Deref(Box::new(d)), ty: t, line };
                    }
                    let Type::Struct(s) = *e.ty else {
                        let tip = if matches!(e.ty.inner(), Some(t) if matches!(**t, Type::Struct(_))) { ". Es un puntero: usa «->»" } else { "" };
                        return fail(TYPES, format!("«{}» no tiene campos{tip}", self.p.show(&e.ty)), line);
                    };
                    let st = &self.p.structs[s];
                    if !st.complete {
                        return fail(TYPES, format!("«{}» se nombró pero nunca se definió", st.name), line);
                    }
                    let Some(n) = st.fields.iter().position(|x| x.name == f) else {
                        let have: Vec<&str> = st.fields.iter().map(|f| &*f.name).collect();
                        return fail(NAMES, format!("«{}» no tiene un campo «{f}». Tiene: {}", st.name, have.join(", ")), line);
                    };
                    let ty = st.fields[n].ty.clone();
                    e = Expr { k: K::Member(Box::new(e), s, n), ty, line };
                }
                "(" => {
                    self.next();
                    let f = decay(e);
                    let sig = match f.ty.inner().map(|t| &**t) {
                        Some(Type::Func(s)) => s.clone(),
                        _ => return fail(TYPES, "Esto no es una función, así que no se puede llamar", line),
                    };
                    let mut args = vec![];
                    if !self.eat(")") {
                        loop {
                            args.push(self.assign()?);
                            if !self.eat(",") {
                                break;
                            }
                        }
                        self.expect(")")?;
                    }
                    e = self.call(f, sig, args, line)?;
                }
                "++" | "--" => {
                    self.next();
                    e = self.step(e, p == "++", false, line)?;
                }
                _ => return Ok(e),
            }
        }
    }

    fn call(&mut self, f: Expr, sig: Rc<FuncTy>, args: Vec<Expr>, line: usize) -> Res<Expr> {
        let direct = if let K::Addr(g) = &f.k { if let K::Func(i) = g.k { Some(i) } else { None } } else { None };
        let name = direct.map_or("la función".to_string(), |i| format!("{}()", self.p.funcs[i].name));
        let (want, got) = (sig.params.len(), args.len());
        if !sig.open && (got < want || (got > want && !sig.variadic)) {
            return fail("Argumentos", format!("{name} recibe {want} y le diste {got}"), line);
        }
        let mut out = vec![];
        for (n, a) in args.into_iter().enumerate() {
            if let (Some(i), Some(src)) = (direct, self.source(&a)) {
                self.passes.push((src, i, n));
            }
            out.push(match sig.params.get(n) {
                Some((t, _)) => {
                    let t = t.clone();
                    self.assignable(a, &t, &format!("pasar a {name}"))?
                }
                None => {
                    let a = decay(a);
                    match &*a.ty {
                        Type::Float(4) => cast(a, &double()),
                        t if t.is_int() => {
                            let t = promote(&a.ty);
                            cast(a, &t)
                        }
                        _ => a,
                    }
                }
            });
        }
        if let Some(i) = direct.filter(|i| self.p.funcs[*i].lib) {
            self.check_format(&self.p.funcs[i].name.clone(), &out, line)?;
        }
        Ok(Expr { k: K::Call(Box::new(f), out), ty: sig.ret.clone(), line })
    }

    /// Compara el formato de printf y scanf con lo que se les pasa.
    fn check_format(&self, name: &str, args: &[Expr], line: usize) -> Res<()> {
        let at = match name {
            "printf" | "scanf" => 0,
            "fprintf" | "fscanf" | "sprintf" | "sscanf" => 1,
            "snprintf" => 2,
            _ => return Ok(()),
        };
        let Some(K::Str(s)) = args.get(at).map(|a| match &a.k {
            K::Addr(e) => &e.k,
            k => k,
        }) else {
            return Ok(());
        };
        let read = name.contains("scanf");
        let specs = super::format::specs(&self.p.strings[*s], read);
        let rest = &args[at + 1..];
        let mut n = 0;
        for sp in &specs {
            n += sp.stars;
            if sp.skip {
                continue;
            }
            let c = sp.conv as char;
            let Some(a) = rest.get(n) else {
                return fail("Argumentos", format!("A {name} le falta el dato para «%{c}»"), line);
            };
            n += 1;
            let show = self.p.show(&a.ty);
            if read {
                let Some(t) = a.ty.inner().filter(|_| a.ty.is_ptr()) else {
                    return fail(TYPES, format!("scanf necesita saber dónde guardar: te falta un «&» antes de la variable del «%{c}»"), line);
                };
                let ok = match c {
                    'd' | 'i' | 'u' | 'x' | 'o' => match &**t {
                        Type::Int { size, .. } => *size as usize == sp.size,
                        _ => false,
                    },
                    'f' | 'g' | 'e' => **t == Type::Float(if sp.size == 8 { 8 } else { 4 }),
                    's' | '[' | 'c' => t.is_char(),
                    _ => true,
                };
                if !ok {
                    let use_ = match &**t {
                        Type::Float(8) => "%lf",
                        Type::Float(_) => "%f",
                        Type::Int { size: 8, .. } => "%ld",
                        Type::Int { size: 2, .. } => "%hd",
                        Type::Int { size: 1, .. } => "%c",
                        Type::Array(..) => "%s, sin el &",
                        _ => "%d",
                    };
                    return fail(TYPES, format!("«%{}{c}» no sirve para guardar en «{}»: usa {use_}", sp.len, self.p.show(t)), line);
                }
            } else {
                let ok = match c {
                    'd' | 'i' | 'u' | 'x' | 'X' | 'o' | 'c' => a.ty.is_int(),
                    'f' | 'F' | 'e' | 'E' | 'g' | 'G' => matches!(*a.ty, Type::Float(_)),
                    's' => a.ty.inner().is_some_and(|t| t.is_char()),
                    'p' => a.ty.is_ptr(),
                    '%' => true,
                    _ => return fail(MISSING, format!("No conozco el formato «%{c}»"), line),
                };
                if !ok {
                    let use_ = match &*a.ty {
                        Type::Float(_) => "%f",
                        Type::Ptr(t) if t.is_char() => "%s",
                        Type::Ptr(_) => "%p",
                        Type::Int { size: 8, .. } => "%ld",
                        _ => "%d",
                    };
                    return fail(TYPES, format!("«%{c}» no sirve para un «{show}»: usa {use_}"), line);
                }
            }
        }
        if rest.len() > n {
            let m = format!("Le diste {} datos a {name} y el formato solo usa {n}", rest.len());
            return fail("Argumentos", m, line);
        }
        Ok(())
    }

    fn primary(&mut self) -> Res<Expr> {
        let line = self.line();
        let tok = self.t[self.i].clone();
        let make = |k, ty| Ok(Expr { k, ty, line });
        match self.next() {
            T::Int { v, uns, long } => {
                make(K::Int(v), Rc::new(Type::Int { size: if long { 8 } else { 4 }, signed: !uns, ch: false }))
            }
            T::Float { v, single } => {
                make(K::Float(if single { v as f32 as f64 } else { v }), Rc::new(Type::Float(if single { 4 } else { 8 })))
            }
            T::Char(v) => make(K::Int(v), int()),
            T::Str(s) => {
                let mut s = s.to_vec();
                while let T::Str(more) = self.peek().clone() {
                    s.extend_from_slice(&more);
                    self.next();
                }
                let ty = Rc::new(Type::Array(Rc::new(CHAR), s.len() + 1));
                self.p.strings.push(s.into());
                make(K::Str(self.p.strings.len() - 1), ty)
            }
            T::P("(") => {
                let e = self.expr()?;
                self.expect(")")?;
                Ok(e)
            }
            T::Id(n) => match self.find(&n).cloned() {
                Some(Sym::Const(v)) => make(K::Int(v), int()),
                Some(Sym::Local(i)) => {
                    let ty = self.vars.get(i).map_or_else(int, |v| v.ty.clone());
                    make(K::Local(i), ty)
                }
                Some(Sym::Global(i)) => make(K::Global(i), self.p.globals[i].0.ty.clone()),
                Some(Sym::Func(i)) => make(K::Func(i), Rc::new(Type::Func(self.p.funcs[i].ty.clone()))),
                Some(Sym::Type(_)) => fail(SYNTAX, format!("«{n}» es un tipo; aquí va un valor"), line),
                None if RESERVED.contains(&&*n) || TYPE_WORDS.contains(&&*n) => {
                    fail(SYNTAX, format!("Aquí va un valor y encontré «{n}»"), line)
                }
                None => match headers::declares(&n) {
                    Some(h) => fail(NAMES, format!("Para usar «{n}» falta #include <{h}>"), line),
                    None if self.is("(") => {
                        fail(NAMES, format!("No conozco la función «{n}». Declárala antes de usarla"), line)
                    }
                    None => fail(NAMES, format!("«{n}» no está declarada"), line),
                },
            },
            _ => {
                let before = self.i.checked_sub(2).map_or(line, |i| self.t[i].line);
                if before < line {
                    return fail(SYNTAX, "Esta línea quedó incompleta", before);
                }
                fail(SYNTAX, format!("Aquí va un valor y encontré {}", tok.show()), line)
            }
        }
    }

    // ---- Tipos ----

    fn same(&self, a: &Ty, b: &Ty) -> bool {
        match (&**a, &**b) {
            (Type::Ptr(a), Type::Ptr(b)) => self.same(a, b),
            (Type::Array(a, n), Type::Array(b, m)) => (n == m || *n == usize::MAX || *m == usize::MAX) && self.same(a, b),
            (Type::Array(a, _) | Type::Vla(a, _), Type::Array(b, _) | Type::Vla(b, _)) => self.same(a, b),
            // `char` y `signed char` se pueden mezclar sin daño.
            (Type::Int { size: 1, .. }, Type::Int { size: 1, .. }) => true,
            (Type::Func(a), Type::Func(b)) => {
                self.same(&a.ret, &b.ret)
                    && (a.open
                        || b.open
                        || a.params.len() == b.params.len()
                            && a.params.iter().zip(&b.params).all(|(x, y)| self.same(&x.0, &y.0)))
            }
            (a, b) => a == b,
        }
    }

    /// Convierte un valor para guardarlo, pasarlo o devolverlo, si tiene sentido.
    fn assignable(&self, e: Expr, to: &Ty, action: &str) -> Res<Expr> {
        let e = decay(e);
        let line = e.line;
        let from = e.ty.clone();
        let void = |t: &Ty| t.inner().is_some_and(|t| **t == Type::Void);
        let ok = (to.is_num() && from.is_num())
            || (to.is_ptr() && is_null(&e))
            || (to.is_ptr() && from.is_ptr() && (void(to) || void(&from) || self.same(to, &from)))
            || (**to == Type::Bool && from.is_ptr())
            || (matches!(**to, Type::Struct(_)) && to == &from);
        if ok {
            return Ok(cast(e, to));
        }
        let (a, b) = (self.p.show(&from), self.p.show(to));
        if *from == Type::Void {
            return fail(TYPES, "Esa función es void: no devuelve nada que se pueda usar", line);
        }
        let tip = if to.inner() == Some(&from) && to.is_ptr() {
            ". ¿Falta un «&»?"
        } else if from.inner().is_some_and(|t| self.same(t, to)) {
            ". ¿Falta un «*»?"
        } else if to.is_char() && from.inner().is_some_and(|t| t.is_char()) {
            ". Para una sola letra usa comillas simples"
        } else {
            ""
        };
        fail(TYPES, format!("No se puede {action} un «{a}» donde va un «{b}»{tip}"), line)
    }

    // ---- ¿Puntero a un dato o a varios? ----

    fn source(&self, e: &Expr) -> Option<Source> {
        match &e.k {
            K::Local(i) => Some(Source::Local(self.current(), *i)),
            K::Global(i) => Some(Source::Global(*i)),
            K::Member(_, s, f) => Some(Source::Field(*s, *f)),
            K::PtrAdd(b, ..) | K::Cast(b) => self.source(b),
            K::Addr(b) => match &b.k {
                K::Index(b, _) if b.ty.is_array() => self.source(b),
                _ => None,
            },
            _ => None,
        }
    }

    /// Se usa con corchetes o aritmética: hay que dibujarlo como arreglo.
    fn mark(&mut self, e: &Expr) {
        match self.source(e) {
            Some(Source::Local(_, i)) => {
                if let Some(v) = self.vars.get(i) {
                    v.list.set(true);
                }
            }
            Some(Source::Global(i)) => self.p.globals[i].0.list.set(true),
            Some(Source::Field(s, f)) => self.p.structs[s].fields[f].list.set(true),
            None => {}
        }
    }

    /// Si una función recorre su parámetro, quien se lo pasa también tiene un arreglo.
    fn spread_lists(&mut self) {
        loop {
            let mut changed = false;
            for (src, f, n) in &self.passes {
                let Some(v) = self.p.funcs[*f].vars.get(*n) else { continue };
                if !v.list.get() {
                    continue;
                }
                let cell = match src {
                    Source::Local(g, i) => match self.p.funcs[*g].vars.get(*i) {
                        Some(v) => &v.list,
                        None => continue,
                    },
                    Source::Global(i) => &self.p.globals[*i].0.list,
                    Source::Field(s, i) => &self.p.structs[*s].fields[*i].list,
                };
                changed |= !cell.replace(true);
            }
            if !changed {
                return;
            }
        }
    }
}

fn has_vla(t: &Type) -> bool {
    matches!(t, Type::Vla(..)) || matches!(t, Type::Array(e, _) if has_vla(e))
}

/// Un texto escrito entre comillas.
fn is_text(e: &Expr) -> bool {
    matches!(&e.k, K::Addr(b) if matches!(b.k, K::Str(_)))
}

pub fn is_null(e: &Expr) -> bool {
    match &e.k {
        K::Int(0) => true,
        K::Cast(b) => is_null(b),
        _ => false,
    }
}

/// Un arreglo usado como valor es la dirección de su primer elemento.
fn decay(e: Expr) -> Expr {
    let (line, inner) = (e.line, e.ty.inner().cloned());
    match &*e.ty {
        Type::Array(..) | Type::Vla(..) => Expr { k: K::Addr(Box::new(e)), ty: ptr(inner.unwrap()), line },
        Type::Func(_) => {
            let ty = ptr(e.ty.clone());
            Expr { k: K::Addr(Box::new(e)), ty, line }
        }
        _ => e,
    }
}

fn promote(t: &Ty) -> Ty {
    match &**t {
        Type::Bool => int(),
        Type::Int { size, .. } if *size < 4 => int(),
        _ => t.clone(),
    }
}

/// Tipo en el que se calcula una operación entre dos números.
fn usual(a: &Ty, b: &Ty) -> Ty {
    match (&**a, &**b) {
        (Type::Float(x), Type::Float(y)) => Rc::new(Type::Float(*x.max(y))),
        (Type::Float(_), _) => a.clone(),
        (_, Type::Float(_)) => b.clone(),
        _ => {
            let (a, b) = (promote(a), promote(b));
            match (&*a, &*b) {
                (Type::Int { size: x, signed: s, .. }, Type::Int { size: y, signed: r, .. }) => {
                    if x > y || (x == y && !s) {
                        a
                    } else if y > x || !r {
                        b
                    } else {
                        a
                    }
                }
                _ => a,
            }
        }
    }
}

/// Ajusta un entero al rango de su tipo, como hace la máquina.
pub fn wrap(v: i64, t: &Type) -> i64 {
    match t {
        Type::Bool => (v != 0) as i64,
        Type::Int { size: 1, signed: true, .. } => v as i8 as i64,
        Type::Int { size: 1, .. } => v as u8 as i64,
        Type::Int { size: 2, signed: true, .. } => v as i16 as i64,
        Type::Int { size: 2, .. } => v as u16 as i64,
        Type::Int { size: 4, signed: true, .. } => v as i32 as i64,
        Type::Int { size: 4, .. } => v as u32 as i64,
        _ => v,
    }
}

fn cast(e: Expr, to: &Ty) -> Expr {
    if e.ty == *to {
        return e;
    }
    force(e, to)
}

fn force(e: Expr, to: &Ty) -> Expr {
    let line = e.line;
    let k = match (&e.k, &**to) {
        (K::Int(v), t) if t.is_int() && e.ty.is_int() => K::Int(wrap(*v, t)),
        (K::Int(v), Type::Float(8)) if matches!(*e.ty, Type::Int { signed: true, .. }) => K::Float(*v as f64),
        _ => K::Cast(Box::new(e)),
    };
    Expr { k, ty: to.clone(), line }
}

/// Valor de una expresión constante.
fn fold(e: &Expr) -> Option<i64> {
    Some(match &e.k {
        K::Int(v) => *v,
        K::Cast(b) if e.ty.is_int() => match &b.k {
            K::Float(f) => wrap(*f as i64, &e.ty),
            _ => wrap(fold(b)?, &e.ty),
        },
        K::Neg(b) => wrap(fold(b)?.wrapping_neg(), &e.ty),
        K::BitNot(b) => wrap(!fold(b)?, &e.ty),
        K::Not(b) => (fold(b)? == 0) as i64,
        K::And(a, b) => (fold(a)? != 0 && fold(b)? != 0) as i64,
        K::Or(a, b) => (fold(a)? != 0 || fold(b)? != 0) as i64,
        K::Cond(c, a, b) => fold(if fold(c)? != 0 { a } else { b })?,
        K::Bin(op, a, b) if a.ty.is_int() => {
            let (x, y) = (fold(a)?, fold(b)?);
            wrap(super::exec::arith(*op, x, y, &a.ty)?, &e.ty)
        }
        _ => return None,
    })
}
