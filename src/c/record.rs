//! De la memoria de C a los mismos datos que produce el motor de Python.
//! Gracias a eso, todos los dibujos sirven para los dos lenguajes.

use super::exec::{decode, Frame, Io, Stop, Val, FUNCS, R};
use super::memory::{Kind, Memory, EMPTY, WRITTEN};
use super::types::*;
use crate::runner::trace::{Block, Cell, Event, FrameSnap, Step, Value, Zone};
use std::collections::HashMap;
use std::time::Instant;

const MAX_ITEMS: usize = 200;
const MAX_NODES: usize = 3000;
/// En arreglos grandes (`int pila[100]`) solo se muestra lo que ya se usó.
const TRIM: usize = 12;

/// Pasos nuevos, listos para enviar a la ventana.
#[derive(Default)]
pub struct Batch {
    pub values: Vec<Value>,
    pub frames: Vec<FrameSnap>,
    pub steps: Vec<Step>,
    pub blocks: Vec<Block>,
    pub maps: Vec<Vec<usize>>,
    pub output: String,
}

pub struct Recorder {
    values: HashMap<Value, usize>,
    frames: HashMap<FrameSnap, usize>,
    ids: HashMap<u64, u32>,
    blocks: HashMap<Block, usize>,
    maps: HashMap<Vec<usize>, usize>,
    /// Qué guarda cada trozo de malloc, según los punteros que lo han señalado.
    kinds: HashMap<u64, Ty>,
    pending: Batch,
    tail: Vec<u8>,
    out_len: usize,
    total: usize,
    max: usize,
    sent: Instant,
    /// Solo cuenta: líneas ejecutadas dentro de funciones.
    only_count: Option<usize>,
}

impl Recorder {
    pub fn new(max: usize) -> Self {
        Recorder {
            values: HashMap::new(),
            frames: HashMap::new(),
            ids: HashMap::new(),
            blocks: HashMap::new(),
            maps: HashMap::new(),
            kinds: HashMap::new(),
            pending: Batch::default(),
            tail: vec![],
            out_len: 0,
            total: 0,
            max,
            sent: Instant::now(),
            only_count: None,
        }
    }

    pub fn counter(max: usize) -> Self {
        Recorder { only_count: Some(0), ..Recorder::new(max) }
    }

    pub fn counted(&self) -> usize {
        self.only_count.unwrap_or(0)
    }

    fn value(&mut self, v: Value) -> usize {
        if let Some(i) = self.values.get(&v) {
            return *i;
        }
        let i = self.values.len();
        self.pending.values.push(v.clone());
        self.values.insert(v, i);
        i
    }

    /// Lo que imprime el programa. Una letra con tilde puede llegar por partes.
    pub fn print(&mut self, b: &[u8]) {
        if self.out_len > 1_000_000 || self.only_count.is_some() {
            return;
        }
        self.tail.extend_from_slice(b);
        let mut text = String::new();
        loop {
            match std::str::from_utf8(&self.tail) {
                Ok(s) => {
                    text.push_str(s);
                    self.tail.clear();
                    break;
                }
                Err(e) => {
                    let n = e.valid_up_to();
                    text.push_str(std::str::from_utf8(&self.tail[..n]).unwrap());
                    let Some(bad) = e.error_len() else {
                        self.tail.drain(..n);
                        break;
                    };
                    text.push('\u{fffd}');
                    self.tail.drain(..n + bad);
                }
            }
        }
        self.out_len += text.len();
        self.pending.output.push_str(&text);
    }

    pub fn flush(&mut self, io: &mut dyn Io) -> bool {
        self.sent = Instant::now();
        let b = std::mem::take(&mut self.pending);
        (b.steps.is_empty() && b.output.is_empty()) || io.batch(b)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        p: &Program,
        mem: &Memory,
        globals: &[u64],
        frames: &[Frame],
        io: &mut dyn Io,
        line: usize,
        event: Event,
        ret: Option<(Val, Ty)>,
    ) -> R<()> {
        if let Some(n) = &mut self.only_count {
            if event == Event::Line {
                self.total += 1;
                *n += (frames.len() > 1) as usize;
            }
            // De vez en cuando pregunta si todavía interesa.
            let quit = self.total % 4096 == 0 && !io.batch(Batch::default());
            return if quit { Err(Stop::Killed) } else if self.total >= self.max { Err(Stop::Limit) } else { Ok(()) };
        }
        let mut snaps = Vec::with_capacity(frames.len() + 1);
        let top: Vec<_> = p.globals.iter().zip(globals).map(|((v, _), at)| (v, *at)).collect();
        snaps.push(self.frame(p, mem, "", 0, &top, &[]));
        for f in frames {
            let func = &p.funcs[f.func];
            let vars: Vec<_> = func.vars.iter().zip(&f.vars).filter(|(_, at)| **at != 0).map(|(v, at)| (v, *at)).collect();
            snaps.push(self.frame(p, mem, &func.name, func.ty.params.len(), &vars, &f.vlas));
        }
        let returned = ret.map(|(v, t)| {
            let mut e = Encoder { p, mem, ids: &mut self.ids, vlas: &[], open: vec![], nodes: 0 };
            let v = match (&v, &*t) {
                (Val::S(d, s), Type::Struct(i)) => e.structure(*i, 0, d, s),
                (v, t) => e.plain(v, t, false),
            };
            self.value(v)
        });
        let memory = Some(self.map(p, mem, globals, frames));
        self.pending.steps.push(Step { line, event, frames: snaps, out_len: self.out_len, returned, memory });
        self.total += 1;
        if (self.pending.steps.len() >= 1000 || self.sent.elapsed().as_millis() > 200) && !self.flush(io) {
            return Err(Stop::Killed);
        }
        if self.total >= self.max { Err(Stop::Limit) } else { Ok(()) }
    }

    /// Todo lo que hay en la memoria: globales, pila y montón.
    fn map(&mut self, p: &Program, mem: &Memory, globals: &[u64], frames: &[Frame]) -> usize {
        let mut out: Vec<Block> = vec![];
        let mut targets: Vec<(u64, Option<Ty>)> = vec![];
        let mut add = |out: &mut Vec<Block>, targets: &mut Vec<_>, at: u64, zone: Zone, name: &str, ty: &Ty, vlas: &[usize]| {
            let Some(b) = mem.block(at) else { return };
            let mut e = Encoder { p, mem, ids: &mut self.ids, vlas, open: vec![], nodes: 0 };
            let heap = matches!(zone, Zone::Heap(_));
            let (cells, more) = if zone == Zone::Freed { (vec![], 0) } else { e.cells(at, ty, b.data.len(), heap, targets) };
            out.push(Block { base: at, zone, name: name.into(), ty: p.show(ty), bytes: b.data.len(), cells, more });
        };
        for ((v, _), at) in p.globals.iter().zip(globals) {
            add(&mut out, &mut targets, *at, Zone::Global, &v.name, &v.ty, &[]);
        }
        for (d, f) in frames.iter().enumerate() {
            for (v, at) in p.funcs[f.func].vars.iter().zip(&f.vars).filter(|(v, at)| **at != 0 && !v.name.is_empty()) {
                add(&mut out, &mut targets, *at, Zone::Stack(d + 1), &v.name, &v.ty, &f.vlas);
            }
        }
        // Lo señalado puede señalar a su vez a otros trozos.
        let mut seen: Vec<u64> = vec![];
        while let Some((at, ty)) = targets.pop() {
            let Some(b) = mem.block(at) else { continue };
            let Kind::Heap(line) = b.kind else { continue };
            if let Some(ty) = ty {
                self.kinds.entry(b.base).or_insert(ty);
            }
            if seen.contains(&b.base) || seen.len() > 60 {
                continue;
            }
            seen.push(b.base);
            let ty = self.kinds.get(&b.base).cloned().unwrap_or(Ty::new(Type::Void));
            let zone = if b.live { Zone::Heap(line) } else { Zone::Freed };
            add(&mut out, &mut targets, b.base, zone, "", &ty, &[]);
        }
        // Lo que nadie señala sigue ocupando memoria.
        for b in mem.heap.iter().filter(|b| !seen.contains(b)).take(60).map(|b| &mem.blocks[b]) {
            let Kind::Heap(line) = b.kind else { continue };
            let ty = self.kinds.get(&b.base).cloned().unwrap_or(Ty::new(Type::Void));
            add(&mut out, &mut targets, b.base, Zone::Heap(line), "", &ty, &[]);
        }
        let ids: Vec<usize> = out
            .into_iter()
            .map(|b| {
                if let Some(i) = self.blocks.get(&b) {
                    return *i;
                }
                let i = self.blocks.len();
                self.pending.blocks.push(b.clone());
                self.blocks.insert(b, i);
                i
            })
            .collect();
        if let Some(i) = self.maps.get(&ids) {
            return *i;
        }
        let i = self.maps.len();
        self.pending.maps.push(ids.clone());
        self.maps.insert(ids, i);
        i
    }

    fn frame(&mut self, p: &Program, mem: &Memory, name: &str, args: usize, vars: &[(&Var, u64)], vlas: &[usize]) -> usize {
        let mut out: Vec<(String, usize)> = vec![];
        for (n, (v, at)) in vars.iter().enumerate() {
            // Una variable de un bloque interno tapa a la de afuera con el mismo nombre.
            if v.name.is_empty() || vars[n + 1..].iter().any(|(w, _)| w.name == v.name) {
                continue;
            }
            let mut e = Encoder { p, mem, ids: &mut self.ids, vlas, open: vec![], nodes: 0 };
            let x = e.at(*at, &v.ty, v.list.get());
            out.push((v.name.to_string(), self.value(x)));
        }
        let f = FrameSnap { name: name.into(), args, vars: out };
        if let Some(i) = self.frames.get(&f) {
            return *i;
        }
        let i = self.frames.len();
        self.pending.frames.push(f.clone());
        self.frames.insert(f, i);
        i
    }
}

struct Encoder<'a> {
    p: &'a Program,
    mem: &'a Memory,
    ids: &'a mut HashMap<u64, u32>,
    vlas: &'a [usize],
    /// Estructuras abiertas, para notar los ciclos.
    open: Vec<u64>,
    nodes: usize,
}

fn atom(s: &str) -> Value {
    Value::Atom { v: s.into() }
}
fn other(s: String) -> Value {
    Value::Other { v: s }
}

impl Encoder<'_> {
    fn size(&self, t: &Type) -> usize {
        match t {
            Type::Vla(e, i) => self.vlas.get(*i).copied().unwrap_or(0) * self.size(e),
            Type::Array(e, n) => n * self.size(e),
            t => self.p.layout(t).map_or(1, |l| l.0),
        }
    }

    fn len(&self, t: &Type) -> usize {
        match t {
            Type::Array(_, n) => *n,
            Type::Vla(_, i) => self.vlas.get(*i).copied().unwrap_or(0),
            _ => 0,
        }
    }

    /// Valor guardado en una dirección.
    fn at(&mut self, at: u64, t: &Type, list: bool) -> Value {
        self.nodes += 1;
        if self.nodes > MAX_NODES || self.open.len() > 40 {
            return atom("…");
        }
        let Some(b) = self.mem.block(at).filter(|b| b.live && at >= b.base) else { return atom("?") };
        let off = (at - b.base) as usize;
        let n = self.size(t);
        if off + n > b.data.len() {
            return atom("?");
        }
        let (d, s) = (&b.data[off..off + n], &b.state[off..off + n]);
        match t {
            Type::Struct(i) => self.structure(*i, at, d, s),
            Type::Array(e, _) | Type::Vla(e, _) => {
                let n = self.len(t);
                if e.is_char() {
                    if let Some(v) = self.text(d, s) {
                        return v;
                    }
                }
                self.items(at, e, n)
            }
            _ if s.contains(&EMPTY) => atom("?"),
            t => self.plain(&decode(d, t), t, list),
        }
    }

    /// Las casillas de un bloque y cuántas no caben. Anota a dónde apuntan.
    fn cells(&mut self, base: u64, t: &Ty, bytes: usize, heap: bool, targets: &mut Vec<(u64, Option<Ty>)>) -> (Vec<Cell>, usize) {
        const SHOW: usize = 10;
        let one = |text: String| (vec![Cell { label: String::new(), text, to: None, empty: false }], 0);
        // Un trozo de malloc puede tener varios datos; una variable, solo el suyo.
        let (elem, n) = match &**t {
            Type::Void => return (vec![], 0),
            Type::Array(e, _) | Type::Vla(e, _) => (e.clone(), self.len(t)),
            _ if heap => (t.clone(), bytes / self.size(t).max(1)),
            _ => (t.clone(), 1),
        };
        if elem.is_char() && (n > 1 || t.is_array()) {
            let b = self.mem.block(base).unwrap();
            if let Some(v) = self.text(&b.data, &b.state) {
                return one(v.quoted(24));
            }
        }
        if let (Type::Struct(i), 1) = (&*elem, n) {
            let p = self.p;
            let all: Vec<Cell> = p.structs[*i].fields.iter().map(|f| self.cell(base + f.off as u64, &f.ty, f.name.to_string(), targets)).collect();
            let more = all.len().saturating_sub(SHOW);
            return (all.into_iter().take(SHOW).collect(), more);
        }
        let size = self.size(&elem) as u64;
        let label = |k: usize| if n > 1 { k.to_string() } else { String::new() };
        let cells = (0..n.min(SHOW)).map(|k| self.cell(base + k as u64 * size, &elem, label(k), targets)).collect();
        (cells, n.saturating_sub(SHOW))
    }

    fn cell(&mut self, at: u64, t: &Ty, label: String, targets: &mut Vec<(u64, Option<Ty>)>) -> Cell {
        let n = self.size(t);
        let known = self.mem.block(at).and_then(|b| {
            let off = (at - b.base) as usize;
            Some((b.data.get(off..off + n)?, b.state.get(off..off + n)?))
        });
        let Some((d, s)) = known.filter(|(_, s)| t.is_array() || matches!(**t, Type::Struct(_)) || !s.contains(&EMPTY)) else {
            return Cell { label, text: "?".into(), to: None, empty: true };
        };
        let whole = s.iter().all(|s| *s == EMPTY);
        if let Type::Ptr(x) = &**t {
            let to = decode(d, t).ptr();
            let place = self.mem.block(to).filter(|b| to != 0 && b.kind != Kind::Text && !matches!(**x, Type::Func(_)));
            if let Some(b) = place {
                let kind = (**x != Type::Void).then(|| x.clone());
                // Un puntero al centro del trozo no dice de qué es el trozo completo.
                targets.push((to, kind));
                let size = match &**x {
                    Type::Array(..) | Type::Vla(..) | Type::Void => 1,
                    x => self.size(x).max(1),
                };
                let k = (to.saturating_sub(b.base) as usize) / size;
                return Cell { label, text: "•".into(), to: Some((b.base, k)), empty: false };
            }
        }
        let v = self.at(at, t, false);
        let text = match &v {
            // Un registro dentro de un arreglo: solo sus datos.
            Value::Obj { f, .. } => format!("{{{}}}", f.iter().map(|(_, x)| x.quoted(8)).collect::<Vec<_>>().join(", ")),
            v => v.quoted(20),
        };
        Cell { label, text: if whole { "?".into() } else { text }, to: None, empty: whole }
    }

    /// Un arreglo de char con su '\0' es un texto; sin él, son letras sueltas.
    fn text(&self, d: &[u8], s: &[u8]) -> Option<Value> {
        let end = d.iter().zip(s).position(|(d, s)| *d == 0 || *s == EMPTY);
        match end {
            Some(0) if s[0] == EMPTY => (!s.contains(&WRITTEN)).then(|| atom("?")),
            Some(n) if s[n] != EMPTY => Some(Value::Str { v: String::from_utf8_lossy(&d[..n]).into(), d: true }),
            _ => None,
        }
    }

    fn structure(&mut self, i: usize, at: u64, d: &[u8], s: &[u8]) -> Value {
        let next = self.ids.len() as u32 + 1;
        let id = if at == 0 { 0 } else { *self.ids.entry(at).or_insert(next) };
        let p = self.p;
        let st = &p.structs[i];
        self.open.push(at);
        let f = st
            .fields
            .iter()
            .map(|f| {
                let n = self.size(&f.ty);
                let v = if at != 0 {
                    self.at(at + f.off as u64, &f.ty, f.list.get())
                } else if s[f.off..f.off + n].contains(&EMPTY) {
                    atom("?")
                } else if f.ty.is_array() || matches!(*f.ty, Type::Struct(_)) {
                    other("…".into())
                } else {
                    self.plain(&decode(&d[f.off..f.off + n], &f.ty), &f.ty, f.list.get())
                };
                (f.name.to_string(), v)
            })
            .collect();
        self.open.pop();
        Value::Obj { c: st.name.clone(), id, f }
    }

    /// Hasta qué posición se ha escrito, por cada dimensión.
    fn used(&self, at: u64, t: &Type, n: usize, out: &mut Vec<usize>, level: usize) {
        if out.len() <= level {
            out.push(0);
        }
        let Some(b) = self.mem.block(at) else { return };
        let (size, off) = (self.size(t).max(1), (at - b.base) as usize);
        for i in 0..n {
            let Some(s) = b.state.get(off + i * size..off + (i + 1) * size) else { break };
            if s.contains(&WRITTEN) {
                out[level] = out[level].max(i + 1);
                if let Type::Array(e, _) | Type::Vla(e, _) = t {
                    self.used(at + (i * size) as u64, e, self.len(t), out, level + 1);
                }
            }
        }
    }

    fn items(&mut self, at: u64, t: &Type, n: usize) -> Value {
        let mut used = vec![];
        self.used(at, t, n, &mut used, 0);
        self.nested(at, t, n, &used)
    }

    fn nested(&mut self, at: u64, t: &Type, n: usize, used: &[usize]) -> Value {
        let show = if n > TRIM { used.first().copied().unwrap_or(0).max(8) } else { n }.min(MAX_ITEMS);
        let size = self.size(t) as u64;
        let mut i = vec![];
        for k in 0..show {
            let here = at + k as u64 * size;
            i.push(match t {
                Type::Array(e, _) | Type::Vla(e, _) if !e.is_char() => {
                    self.nodes += 1;
                    self.nested(here, e, self.len(t), used.get(1..).unwrap_or(&[]))
                }
                t => self.at(here, t, true),
            });
        }
        Value::Seq { t: "list".into(), len: n, i }
    }

    /// Números, letras y punteros.
    fn plain(&mut self, v: &Val, t: &Type, list: bool) -> Value {
        let num = |v: String| Value::Num { v };
        match (t, v) {
            (Type::Bool, v) => atom(if v.int() != 0 { "true" } else { "false" }),
            (Type::Int { ch: true, .. }, v) => match v.int() as u8 {
                0 => Value::Str { v: "\\0".into(), d: false },
                b'\n' => Value::Str { v: "\\n".into(), d: false },
                b'\t' => Value::Str { v: "\\t".into(), d: false },
                c @ 32..=126 => Value::Str { v: (c as char).to_string(), d: false },
                _ => num(v.int().to_string()),
            },
            (Type::Int { size: 4, signed: true, .. }, v) => num(match v.int() as i32 {
                i32::MAX => "INT_MAX".into(),
                i32::MIN => "INT_MIN".into(),
                v => v.to_string(),
            }),
            (Type::Int { size: 8, signed: false, .. }, v) => num((v.int() as u64).to_string()),
            (Type::Int { .. }, v) => num(v.int().to_string()),
            (Type::Float(4), v) => num(format!("{:?}", v.float() as f32)),
            (Type::Float(_), v) => num(format!("{:?}", v.float())),
            (Type::Ptr(t), v) => self.pointer(v.ptr(), t, list),
            _ => atom("?"),
        }
    }

    fn pointer(&mut self, at: u64, t: &Type, list: bool) -> Value {
        if at == 0 {
            return atom("NULL");
        }
        if let Type::Func(_) = t {
            let i = at.wrapping_sub(FUNCS) as usize / 16;
            return other(self.p.funcs.get(i).map_or("?".into(), |f| format!("{}()", f.name)));
        }
        let Some(b) = self.mem.block(at) else { return other("→ ?".into()) };
        if !b.live {
            return other("→ liberado".into());
        }
        let heap = matches!(b.kind, Kind::Heap(_));
        let (off, size) = (at as i64 - b.base as i64, self.size(t).max(1));
        if off < 0 || off as usize >= b.data.len() {
            let n = if let Kind::Var(n) = &b.kind { n.to_string() } else { "la memoria".into() };
            return other(format!("→ {} de {n}", if off < 0 { "antes" } else { "fin" }));
        }
        let left = (b.data.len() - off as usize) / size;
        if t.is_char() {
            let (d, s) = (&b.data[off as usize..], &b.state[off as usize..]);
            return self.text(d, s).unwrap_or_else(|| self.items(at, t, left));
        }
        if *t == Type::Void || left == 0 {
            return other("→ memoria".into());
        }
        if (list && (left > 1 || !matches!(t, Type::Struct(_)))) || (heap && off == 0 && left > 1) {
            return self.items(at, t, left);
        }
        if let Type::Struct(_) = t {
            if self.open.contains(&at) {
                return Value::Ref { id: self.ids.get(&at).copied().unwrap_or(0) };
            }
            return self.at(at, t, false);
        }
        // Apunta a un solo dato: se dice a cuál y cuánto vale.
        let name = match &b.kind {
            Kind::Var(n) if b.data.len() > size => format!("{n}[{}]", off as usize / size),
            Kind::Var(n) => n.to_string(),
            _ => "memoria".into(),
        };
        let x = self.at(at, t, false).quoted(20);
        other(format!("→ {name} = {x}"))
    }
}
