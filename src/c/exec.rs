//! Ejecuta el programa y anota cada paso para poder dibujarlo.

use super::lex::{fail, Fail};
use super::memory::{Kind, Memory, EMPTY, WRITTEN, ZERO};
use super::parse::wrap;
use super::record::{Batch, Recorder};
use super::types::*;
use crate::runner::trace::Event;
use std::collections::VecDeque;
use std::rc::Rc;

/// Las funciones también tienen dirección, para los punteros a función.
pub const FUNCS: u64 = 1 << 20;
/// Más llamadas anidadas que estas casi siempre son un caso base olvidado.
const DEPTH: usize = 900;

pub enum Stop {
    Err(Fail),
    Limit,
    Exit(i32),
    /// El usuario detuvo la ejecución o cambió el código.
    Killed,
}
impl From<Fail> for Stop {
    fn from(f: Fail) -> Self {
        Stop::Err(f)
    }
}
pub type R<T> = Result<T, Stop>;

#[derive(Clone, Debug)]
pub enum Val {
    I(i64),
    F(f64),
    P(u64),
    /// Estructura: sus bytes y cuáles tienen valor.
    S(Rc<[u8]>, Rc<[u8]>),
    None,
}

impl Val {
    pub fn int(&self) -> i64 {
        match self {
            Val::I(v) => *v,
            Val::F(v) => *v as i64,
            Val::P(v) => *v as i64,
            _ => 0,
        }
    }
    pub fn float(&self) -> f64 {
        match self {
            Val::F(v) => *v,
            v => v.int() as f64,
        }
    }
    pub fn ptr(&self) -> u64 {
        self.int() as u64
    }
    fn truth(&self) -> bool {
        match self {
            Val::F(v) => *v != 0.0,
            v => v.int() != 0,
        }
    }
}

enum Flow {
    Next,
    Break,
    Continue,
    Return(Val, usize),
}

pub struct Frame {
    pub func: usize,
    /// Dirección de cada variable; 0 si todavía no existe.
    pub vars: Vec<u64>,
    pub vlas: Vec<usize>,
}

/// Por dónde salen los pasos y entran los datos.
pub trait Io {
    /// Devuelve `false` si ya no hay quien reciba.
    fn batch(&mut self, b: Batch) -> bool;
    fn read_line(&mut self) -> Option<String>;
}

pub struct Machine<'a> {
    pub p: &'a Program,
    pub mem: Memory,
    pub frames: Vec<Frame>,
    pub globals: Vec<u64>,
    strings: Vec<u64>,
    pub rec: Recorder,
    pub io: &'a mut dyn Io,
    pub input: VecDeque<u8>,
    pub eof: bool,
    pub random: u64,
    pub token: u64,
    pub max_depth: usize,
}

/// `None` si se divide entre cero.
pub fn arith(op: Op, x: i64, y: i64, t: &Type) -> Option<i64> {
    let unsigned = matches!(t, Type::Int { size: 8, signed: false, .. });
    let bits = if matches!(t, Type::Int { size: 8, .. }) { 63 } else { 31 };
    let (ux, uy) = (x as u64, y as u64);
    Some(match op {
        Op::Add => x.wrapping_add(y),
        Op::Sub => x.wrapping_sub(y),
        Op::Mul => x.wrapping_mul(y),
        Op::Div | Op::Rem if y == 0 => return None,
        Op::Div if unsigned => (ux / uy) as i64,
        Op::Rem if unsigned => (ux % uy) as i64,
        Op::Div => x.wrapping_div(y),
        Op::Rem => x.wrapping_rem(y),
        Op::Shl => x.wrapping_shl(y as u32 & bits),
        Op::Shr if unsigned => (ux >> (uy & 63)) as i64,
        Op::Shr => x >> (y & bits as i64),
        Op::And => x & y,
        Op::Or => x | y,
        Op::Xor => x ^ y,
        Op::Lt => (if unsigned { ux < uy } else { x < y }) as i64,
        Op::Gt => (if unsigned { ux > uy } else { x > y }) as i64,
        Op::Le => (if unsigned { ux <= uy } else { x <= y }) as i64,
        Op::Ge => (if unsigned { ux >= uy } else { x >= y }) as i64,
        Op::Eq => (x == y) as i64,
        Op::Ne => (x != y) as i64,
    })
}

fn arith_float(op: Op, x: f64, y: f64) -> Val {
    let b = |b: bool| Val::I(b as i64);
    match op {
        Op::Add => Val::F(x + y),
        Op::Sub => Val::F(x - y),
        Op::Mul => Val::F(x * y),
        Op::Div => Val::F(x / y),
        Op::Lt => b(x < y),
        Op::Gt => b(x > y),
        Op::Le => b(x <= y),
        Op::Ge => b(x >= y),
        Op::Eq => b(x == y),
        _ => b(x != y),
    }
}

impl<'a> Machine<'a> {
    pub fn new(p: &'a Program, rec: Recorder, io: &'a mut dyn Io) -> Self {
        Machine {
            p,
            mem: Memory::default(),
            frames: vec![],
            globals: vec![],
            strings: vec![],
            rec,
            io,
            input: VecDeque::new(),
            eof: false,
            random: 1,
            token: 0,
            max_depth: DEPTH,
        }
    }

    pub fn run(&mut self) -> R<i32> {
        for s in &self.p.strings {
            let at = self.mem.alloc(s.len() + 1, WRITTEN, Kind::Text, 0)?;
            let b = self.mem.blocks.get_mut(&at).unwrap();
            b.data[..s.len()].copy_from_slice(s);
            self.strings.push(at);
        }
        for (v, _) in &self.p.globals {
            let at = self.mem.alloc(self.size(&v.ty), ZERO, Kind::Var(v.name.clone()), 0)?;
            self.globals.push(at);
        }
        for (i, (v, init)) in self.p.globals.iter().enumerate() {
            if let Some(init) = init {
                self.init(self.globals[i], &v.ty, init)?;
            }
        }
        let main = self.p.funcs.iter().position(|f| &*f.name == "main").unwrap();
        let mut args = vec![];
        if !self.p.funcs[main].ty.params.is_empty() {
            let name = self.mem.alloc(9, WRITTEN, Kind::Var("argv".into()), 0)?;
            self.mem.write(name, b"programa\0", None, 0)?;
            let list = self.mem.alloc(16, WRITTEN, Kind::Var("argv".into()), 0)?;
            self.mem.write(list, &name.to_le_bytes(), None, 0)?;
            args = vec![Val::I(1), Val::P(list), Val::P(0)];
            args.truncate(self.p.funcs[main].ty.params.len());
        }
        let v = self.call(main, args, self.p.funcs[main].line)?;
        Ok(v.int() as i32)
    }

    // ---- Tamaños ----

    pub fn size_in(&self, t: &Type, vlas: &[usize]) -> usize {
        match t {
            Type::Vla(e, i) => vlas[*i] * self.size_in(e, vlas),
            Type::Array(e, n) => n * self.size_in(e, vlas),
            t => self.p.layout(t).map_or(1, |l| l.0),
        }
    }
    pub fn size(&self, t: &Type) -> usize {
        self.size_in(t, self.frames.last().map_or(&[], |f| &f.vlas))
    }

    // ---- Memoria con tipos ----

    pub fn load(&self, at: u64, t: &Type, line: usize) -> R<Val> {
        let n = self.size(t);
        let (d, s) = self.mem.read(at, n, line)?;
        if let Type::Struct(_) = t {
            return Ok(Val::S(d.into(), s.into()));
        }
        if s.contains(&EMPTY) {
            let who = self.name_at(at, n).map_or("Este dato".into(), |n| format!("«{n}»"));
            fail("Variable sin valor", format!("{who} todavía no tiene un valor: en C no empieza en cero"), line)?;
        }
        Ok(decode(d, t))
    }

    pub fn store(&mut self, at: u64, t: &Type, v: &Val, line: usize) -> R<()> {
        if let Val::S(d, s) = v {
            return Ok(self.mem.write(at, d, Some(s), line)?);
        }
        let b = v.int().to_le_bytes();
        match t {
            Type::Float(4) => self.mem.write(at, &(v.float() as f32).to_le_bytes(), None, line)?,
            Type::Float(_) => self.mem.write(at, &v.float().to_le_bytes(), None, line)?,
            Type::Bool => self.mem.write(at, &b[..1], None, line)?,
            Type::Int { size, .. } => self.mem.write(at, &b[..*size as usize], None, line)?,
            _ => self.mem.write(at, &b, None, line)?,
        }
        Ok(())
    }

    /// Nombre legible de una casilla: `x`, `v[3]`.
    pub fn name_at(&self, at: u64, size: usize) -> Option<String> {
        let b = self.mem.block(at)?;
        let Kind::Var(n) = &b.kind else { return None };
        let i = at.checked_sub(b.base)? as usize / size.max(1);
        Some(if b.data.len() > size { format!("{n}[{i}]") } else { n.to_string() })
    }

    fn init(&mut self, at: u64, t: &Type, init: &Init) -> R<()> {
        match init {
            Init::One(e) => {
                let v = self.eval(e)?;
                self.store(at, t, &v, e.line)
            }
            Init::Many(l) => {
                let b = self.mem.blocks.get_mut(&at).unwrap();
                b.data.fill(0);
                b.state.fill(ZERO);
                for (off, e) in l {
                    let v = self.eval(e)?;
                    self.store(at + *off as u64, &e.ty, &v, e.line)?;
                }
                Ok(())
            }
        }
    }

    // ---- Funciones ----

    pub fn call(&mut self, i: usize, args: Vec<Val>, line: usize) -> R<Val> {
        let p = self.p;
        let f = &p.funcs[i];
        let Some(body) = &f.body else {
            return Ok(fail("Nombre desconocido", format!("«{}» está declarada, pero nunca se escribió su código", f.name), line)?);
        };
        if self.frames.len() >= self.max_depth {
            let m = format!("{}() se llama a sí misma sin parar. Revisa el caso base", f.name);
            fail("Desbordamiento de pila", m, line)?;
        }
        self.frames.push(Frame { func: i, vars: vec![0; f.vars.len()], vlas: vec![0; f.vlas.len()] });
        for (n, v) in args.iter().enumerate().take(f.ty.params.len()) {
            let ty = &f.vars[n].ty;
            let at = self.mem.alloc(self.size(ty), EMPTY, Kind::Var(f.vars[n].name.clone()), line)?;
            self.frames.last_mut().unwrap().vars[n] = at;
            self.store(at, ty, v, line)?;
        }
        for n in 0..f.ty.params.len() {
            self.lengths(&f.vars[n].ty)?;
        }
        self.record(f.line, Event::Call, None)?;
        let (v, at) = match self.exec(body)? {
            Flow::Return(v, at) => (v, at),
            _ if &*f.name == "main" => (Val::I(0), f.end),
            _ => (Val::None, f.end),
        };
        let shown = (!matches!(*f.ty.ret, Type::Void) && !matches!(v, Val::None)).then(|| (v.clone(), f.ty.ret.clone()));
        self.record(at, Event::Return, shown)?;
        let frame = self.frames.pop().unwrap();
        for at in frame.vars {
            self.mem.kill(at);
        }
        Ok(v)
    }

    fn record(&mut self, line: usize, event: Event, ret: Option<(Val, Ty)>) -> R<()> {
        self.rec.step(self.p, &self.mem, &self.globals, &self.frames, self.io, line, event, ret)
    }

    /// Último paso, con el programa ya terminado.
    pub fn finish(&mut self) -> R<()> {
        self.frames.clear();
        self.record(0, Event::End, None)
    }

    fn step(&mut self, line: usize) -> R<()> {
        self.record(line, Event::Line, None)
    }

    /// Calcula los largos variables que aparecen en un tipo.
    fn lengths(&mut self, t: &Type) -> R<()> {
        match t {
            Type::Vla(e, i) => {
                self.lengths(e)?;
                let p = self.p;
                let x = &p.funcs[self.frames.last().unwrap().func].vlas[*i];
                let n = self.eval(x)?.int();
                if n <= 0 || n > 1 << 24 {
                    fail("Arreglo imposible", format!("Este arreglo tendría {n} elementos"), x.line)?;
                }
                self.frames.last_mut().unwrap().vlas[*i] = n as usize;
                Ok(())
            }
            Type::Ptr(e) | Type::Array(e, _) => self.lengths(e),
            _ => Ok(()),
        }
    }

    fn new_var(&mut self, slot: usize, line: usize) -> R<u64> {
        let p = self.p;
        let v = &p.funcs[self.frames.last().unwrap().func].vars[slot];
        self.lengths(&v.ty)?;
        let at = self.mem.alloc(self.size(&v.ty), EMPTY, Kind::Var(v.name.clone()), line)?;
        let old = std::mem::replace(&mut self.frames.last_mut().unwrap().vars[slot], at);
        self.mem.kill(old);
        Ok(at)
    }

    /// Cierra un bloque. Si es por un `return`, las variables siguen a la vista hasta
    /// que la función termine de verdad.
    fn leave(&mut self, slots: &std::ops::Range<usize>, flow: &Flow) {
        if matches!(flow, Flow::Return(..)) {
            return;
        }
        for s in slots.clone() {
            let at = std::mem::take(&mut self.frames.last_mut().unwrap().vars[s]);
            self.mem.kill(at);
        }
    }

    // ---- Instrucciones ----

    fn exec(&mut self, s: &Stmt) -> R<Flow> {
        match &s.s {
            S::Empty => {}
            S::Expr(e) => {
                self.step(s.line)?;
                self.discard(e)?;
            }
            S::Decl(l) => {
                if l.iter().any(|d| d.1.is_some()) {
                    self.step(s.line)?;
                }
                for (slot, init) in l {
                    let at = self.new_var(*slot, s.line)?;
                    if let Some(init) = init {
                        let p = self.p;
                        let ty = &p.funcs[self.frames.last().unwrap().func].vars[*slot].ty;
                        self.init(at, ty, init)?;
                    }
                }
            }
            S::Block(l, slots) => {
                let mut flow = Flow::Next;
                for s in l {
                    flow = self.exec(s)?;
                    if !matches!(flow, Flow::Next) {
                        break;
                    }
                }
                self.leave(slots, &flow);
                return Ok(flow);
            }
            S::If(c, a, b) => {
                self.step(s.line)?;
                if self.eval(c)?.truth() {
                    return self.exec(a);
                } else if let Some(b) = b {
                    return self.exec(b);
                }
            }
            S::While(c, b) => loop {
                self.step(s.line)?;
                if !self.eval(c)?.truth() {
                    break;
                }
                match self.exec(b)? {
                    Flow::Break => break,
                    f @ Flow::Return(..) => return Ok(f),
                    _ => {}
                }
            },
            S::Do(b, c) => loop {
                match self.exec(b)? {
                    Flow::Break => break,
                    f @ Flow::Return(..) => return Ok(f),
                    _ => {}
                }
                self.step(c.line)?;
                if !self.eval(c)?.truth() {
                    break;
                }
            },
            S::For(init, cond, next, b, slots) => {
                // El inicio se hace al llegar: el paso muestra ya la primera pregunta.
                match init.as_deref() {
                    Some(Stmt { s: S::Decl(l), line }) => {
                        for (slot, init) in l {
                            let at = self.new_var(*slot, *line)?;
                            if let Some(init) = init {
                                let p = self.p;
                                let ty = &p.funcs[self.frames.last().unwrap().func].vars[*slot].ty;
                                self.init(at, ty, init)?;
                            }
                        }
                    }
                    Some(Stmt { s: S::Expr(e), .. }) => self.discard(e)?,
                    _ => {}
                }
                let mut out = Flow::Next;
                loop {
                    self.step(s.line)?;
                    if let Some(c) = cond {
                        if !self.eval(c)?.truth() {
                            break;
                        }
                    }
                    match self.exec(b)? {
                        Flow::Break => break,
                        f @ Flow::Return(..) => {
                            out = f;
                            break;
                        }
                        _ => {}
                    }
                    if let Some(n) = next {
                        self.discard(n)?;
                    }
                }
                self.leave(slots, &out);
                return Ok(out);
            }
            S::Switch(e, cases, body, slots) => {
                self.step(s.line)?;
                let v = self.eval(e)?.int();
                let from = cases.iter().find(|c| c.0 == Some(v)).or_else(|| cases.iter().find(|c| c.0.is_none()));
                let mut out = Flow::Next;
                if let Some((_, at)) = from {
                    for s in &body[*at..] {
                        match self.exec(s)? {
                            Flow::Next => {}
                            Flow::Break => break,
                            f => {
                                out = f;
                                break;
                            }
                        }
                    }
                }
                self.leave(slots, &out);
                return Ok(out);
            }
            S::Break => {
                self.step(s.line)?;
                return Ok(Flow::Break);
            }
            S::Continue => {
                self.step(s.line)?;
                return Ok(Flow::Continue);
            }
            S::Return(e) => {
                self.step(s.line)?;
                let v = match e {
                    Some(e) => self.eval(e)?,
                    None => Val::None,
                };
                return Ok(Flow::Return(v, s.line));
            }
        }
        Ok(Flow::Next)
    }

    /// Una expresión cuyo resultado no se usa.
    fn discard(&mut self, e: &Expr) -> R<()> {
        match &e.k {
            K::Call(f, a) => self.call_expr(f, a, e.line).map(|_| ()),
            K::Comma(a, b) => {
                self.discard(a)?;
                self.discard(b)
            }
            K::Cast(b) if *e.ty == Type::Void => self.discard(b),
            _ => self.eval(e).map(|_| ()),
        }
    }

    // ---- Expresiones ----

    fn call_expr(&mut self, f: &Expr, args: &[Expr], line: usize) -> R<Val> {
        let at = self.eval(f)?.ptr();
        let i = at.wrapping_sub(FUNCS) as usize / 16;
        if at < FUNCS || i >= self.p.funcs.len() {
            fail("Puntero perdido", "Este puntero no apunta a una función", line)?;
        }
        let mut v = vec![];
        for a in args {
            v.push((self.eval(a)?, a.ty.clone()));
        }
        if self.p.funcs[i].lib {
            let name = self.p.funcs[i].name.clone();
            return self.library(&name, v, line);
        }
        self.call(i, v.into_iter().map(|v| v.0).collect(), line)
    }

    fn offset(&self, base: u64, i: i64, t: &Type) -> u64 {
        base.wrapping_add((i.wrapping_mul(self.size(t) as i64)) as u64)
    }

    pub fn address(&mut self, e: &Expr) -> R<u64> {
        Ok(match &e.k {
            K::Local(i) => {
                let at = self.frames.last().unwrap().vars[*i];
                if at == 0 {
                    fail("Variable sin valor", "Esta variable todavía no existe en este punto", e.line)?;
                }
                at
            }
            K::Global(i) => self.globals[*i],
            K::Str(i) => self.strings[*i],
            K::Func(i) => FUNCS + *i as u64 * 16,
            K::Deref(p) => self.eval(p)?.ptr(),
            K::Index(b, i) => {
                let len = match &*b.ty {
                    Type::Array(_, n) => Some(*n),
                    Type::Vla(_, i) => Some(self.frames.last().unwrap().vlas[*i]),
                    _ => None,
                };
                let base = if len.is_some() { self.address(b)? } else { self.eval(b)?.ptr() };
                let i = self.eval(i)?.int();
                // Un arreglo de largo 0 al final de una estructura crece con malloc.
                if let Some(n) = len.filter(|n| *n > 0 && (i < 0 || i >= *n as i64)) {
                    let who = match &b.k {
                        K::Local(s) => self.p.funcs[self.frames.last().unwrap().func].vars[*s].name.to_string(),
                        K::Global(g) => self.p.globals[*g].0.name.to_string(),
                        K::Member(_, s, f) => self.p.structs[*s].fields[*f].name.to_string(),
                        _ => "esta fila".into(),
                    };
                    let m = format!("La posición {i} no existe en «{who}»: van de 0 a {}", n - 1);
                    fail("Fuera del arreglo", m, e.line)?;
                }
                self.offset(base, i, &e.ty)
            }
            K::Member(b, s, f) => self.address(b)?.wrapping_add(self.p.structs[*s].fields[*f].off as u64),
            K::Compound(slot, init) => {
                let at = self.new_var(*slot, e.line)?;
                self.init(at, &e.ty, init)?;
                at
            }
            // Una estructura que devuelve una función: se guarda un momento.
            _ => {
                let v = self.eval(e)?;
                let at = self.mem.alloc(self.size(&e.ty), EMPTY, Kind::Var("resultado".into()), e.line)?;
                self.store(at, &e.ty, &v, e.line)?;
                at
            }
        })
    }

    pub fn eval(&mut self, e: &Expr) -> R<Val> {
        let line = e.line;
        Ok(match &e.k {
            K::Int(v) => {
                if e.ty.is_ptr() {
                    Val::P(*v as u64)
                } else {
                    Val::I(*v)
                }
            }
            K::Float(v) => Val::F(*v),
            K::SizeOf(t) => Val::I(self.size(t) as i64),
            K::Local(_) | K::Global(_) | K::Deref(_) | K::Index(..) | K::Member(..) | K::Compound(..) | K::Str(_) | K::Func(_) => {
                let at = self.address(e)?;
                self.load(at, &e.ty, line)?
            }
            K::Addr(b) => {
                // `&v[n]`, justo después del último, es válido mientras no se lea.
                if let K::Index(a, i) = &b.k {
                    let base = if a.ty.is_array() { self.address(a)? } else { self.eval(a)?.ptr() };
                    let i = self.eval(i)?.int();
                    return Ok(Val::P(self.offset(base, i, &b.ty)));
                }
                Val::P(self.address(b)?)
            }
            K::Neg(b) => match self.eval(b)? {
                Val::F(v) => Val::F(-v),
                v => Val::I(wrap(v.int().wrapping_neg(), &e.ty)),
            },
            K::BitNot(b) => Val::I(wrap(!self.eval(b)?.int(), &e.ty)),
            K::Not(b) => Val::I(!self.eval(b)?.truth() as i64),
            K::Bin(op, a, b) => {
                let (x, y) = (self.eval(a)?, self.eval(b)?);
                self.operate(*op, &x, &y, &a.ty, line)?
            }
            K::PtrAdd(p, i, minus) => {
                let (p, i) = (self.eval(p)?.ptr(), self.eval(i)?.int());
                if p == 0 && i != 0 {
                    fail("Puntero nulo", "Este puntero vale NULL: no se puede avanzar", line)?;
                }
                let t = e.ty.inner().unwrap();
                Val::P(self.offset(p, if *minus { -i } else { i }, t))
            }
            K::PtrDiff(a, b) => {
                let (x, y) = (self.eval(a)?.int(), self.eval(b)?.int());
                Val::I(x.wrapping_sub(y) / self.size(a.ty.inner().unwrap()).max(1) as i64)
            }
            K::And(a, b) => Val::I((self.eval(a)?.truth() && self.eval(b)?.truth()) as i64),
            K::Or(a, b) => Val::I((self.eval(a)?.truth() || self.eval(b)?.truth()) as i64),
            K::Cond(c, a, b) => {
                let x = if self.eval(c)?.truth() { a } else { b };
                if *e.ty == Type::Void {
                    self.discard(x)?;
                    return Ok(Val::None);
                }
                self.eval(x)?
            }
            K::Comma(a, b) => {
                self.discard(a)?;
                self.eval(b)?
            }
            K::Assign(l, r) => {
                let v = self.eval(r)?;
                let at = self.address(l)?;
                self.store(at, &l.ty, &v, line)?;
                v
            }
            K::AssignOp(op, l, r, t) => {
                let at = self.address(l)?;
                let old = self.load(at, &l.ty, line)?;
                let r = self.eval(r)?;
                let v = if l.ty.is_ptr() {
                    let n = if *op == Op::Sub { -r.int() } else { r.int() };
                    Val::P(self.offset(old.ptr(), n, l.ty.inner().unwrap()))
                } else {
                    let x = convert(&old, &l.ty, t);
                    let v = self.operate(*op, &x, &r, t, line)?;
                    convert(&v, t, &l.ty)
                };
                self.store(at, &l.ty, &v, line)?;
                v
            }
            K::Step(l, up, new) => {
                let at = self.address(l)?;
                let old = self.load(at, &l.ty, line)?;
                let d = if *up { 1 } else { -1 };
                let v = match &old {
                    Val::P(p) => Val::P(self.offset(*p, d, l.ty.inner().unwrap())),
                    Val::F(f) => Val::F(f + d as f64),
                    o => Val::I(wrap(o.int().wrapping_add(d), &l.ty)),
                };
                self.store(at, &l.ty, &v, line)?;
                if *new { v } else { old }
            }
            K::Cast(b) => {
                if *e.ty == Type::Void {
                    self.discard(b)?;
                    return Ok(Val::None);
                }
                let v = self.eval(b)?;
                convert(&v, &b.ty, &e.ty)
            }
            K::Call(f, a) => {
                let v = self.call_expr(f, a, line)?;
                if matches!(v, Val::None) && *e.ty != Type::Void {
                    fail("Falta return", "Esta función terminó sin devolver un valor, y aquí se necesita", line)?;
                }
                v
            }
        })
    }

    fn operate(&self, op: Op, x: &Val, y: &Val, t: &Type, line: usize) -> R<Val> {
        if let Type::Float(n) = t {
            let v = arith_float(op, x.float(), y.float());
            return Ok(match v {
                Val::F(v) if *n == 4 => Val::F(v as f32 as f64),
                v => v,
            });
        }
        match arith(op, x.int(), y.int(), t) {
            Some(v) if op.is_cmp() => Ok(Val::I(v)),
            Some(v) => Ok(Val::I(wrap(v, t))),
            None => Ok(fail("División entre cero", "No se puede dividir entre cero", line)?),
        }
    }
}

pub fn decode(d: &[u8], t: &Type) -> Val {
    let mut b = [0; 8];
    b[..d.len().min(8)].copy_from_slice(&d[..d.len().min(8)]);
    let v = i64::from_le_bytes(b);
    match t {
        Type::Float(4) => Val::F(f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64),
        Type::Float(_) => Val::F(f64::from_le_bytes(b)),
        Type::Ptr(_) => Val::P(v as u64),
        t => Val::I(wrap(v, t)),
    }
}

pub fn convert(v: &Val, from: &Type, to: &Type) -> Val {
    match to {
        Type::Bool => Val::I(v.truth() as i64),
        Type::Int { size: 8, signed: false, .. } if matches!(v, Val::F(x) if *x >= 0.0) => Val::I(v.float() as u64 as i64),
        Type::Int { .. } => Val::I(wrap(v.int(), to)),
        Type::Float(n) => {
            let x = match (v, from) {
                (Val::I(x), Type::Int { size: 8, signed: false, .. }) => *x as u64 as f64,
                (v, _) => v.float(),
            };
            Val::F(if *n == 4 { x as f32 as f64 } else { x })
        }
        Type::Ptr(_) => Val::P(v.ptr()),
        _ => v.clone(),
    }
}
