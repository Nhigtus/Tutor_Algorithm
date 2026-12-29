//! Memoria del programa en C, byte por byte, como en la máquina.
//! La diferencia es que cada bloque sabe si sigue vivo y qué bytes tienen valor:
//! por eso puede explicar los errores que un compilador normal deja pasar.

use super::lex::Fail;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Sin valor, en cero sin que nadie lo escribiera, o escrito por el programa.
pub const EMPTY: u8 = 0;
pub const ZERO: u8 = 1;
pub const WRITTEN: u8 = 2;

/// Separación entre bloques: salirse de uno nunca cae dentro de otro.
const GAP: u64 = 1 << 16;
const LIMIT: usize = 64 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Var(Rc<str>),
    /// Pedida con malloc en esa línea.
    Heap(usize),
    Text,
}

#[derive(Debug)]
pub struct Block {
    pub base: u64,
    pub data: Vec<u8>,
    pub state: Vec<u8>,
    pub kind: Kind,
    pub live: bool,
}

#[derive(Default)]
pub struct Memory {
    pub blocks: BTreeMap<u64, Block>,
    /// Trozos de malloc que siguen vivos.
    pub heap: BTreeSet<u64>,
    next: u64,
    used: usize,
    /// No conservar lo liberado: ahorra memoria en programas largos.
    pub forget: bool,
}

fn err<T>(class: &'static str, msg: String, line: usize) -> Result<T, Fail> {
    Err(Fail { class, msg, line })
}

impl Memory {
    pub fn alloc(&mut self, size: usize, state: u8, kind: Kind, line: usize) -> Result<u64, Fail> {
        self.used += size;
        if self.used > LIMIT {
            return err("Memoria agotada", "El programa pidió más de 64 MB".into(), line);
        }
        let base = self.next.max(1 << 32);
        self.next = (base + size as u64 + GAP).next_multiple_of(16);
        if let Kind::Heap(_) = kind {
            self.heap.insert(base);
        }
        self.blocks.insert(base, Block { base, data: vec![0; size], state: vec![state; size], kind, live: true });
        Ok(base)
    }

    pub fn kill(&mut self, base: u64) {
        if let Some(b) = self.blocks.get_mut(&base).filter(|b| b.live) {
            b.live = false;
            self.used -= b.data.len();
            self.heap.remove(&base);
            if self.forget {
                self.blocks.remove(&base);
            }
        }
    }

    /// Bloque al que pertenece una dirección, aunque se haya salido un poco.
    pub fn block(&self, at: u64) -> Option<&Block> {
        let b = self.blocks.range(..=at).next_back().map(|(_, b)| b);
        match b {
            Some(b) if at < b.base + b.data.len() as u64 + GAP / 2 => Some(b),
            _ => self.blocks.range(at..).next().map(|(_, b)| b).filter(|b| b.base - at <= GAP / 2),
        }
    }

    /// Comprueba que se puedan usar `size` bytes. Devuelve el bloque y la posición.
    fn check(&self, at: u64, size: usize, line: usize) -> Result<(u64, usize), Fail> {
        if at < 4096 {
            return err("Puntero nulo", "Este puntero vale NULL: no apunta a ningún dato".into(), line);
        }
        let Some(b) = self.block(at) else {
            return err("Puntero perdido", "Este puntero no apunta a memoria de tu programa".into(), line);
        };
        let off = at as i64 - b.base as i64;
        if !b.live {
            let m = match &b.kind {
                Kind::Var(n) => format!("Este puntero apunta a «{n}», que ya no existe: su función o bloque terminó"),
                _ => "Esta memoria ya se liberó con free".into(),
            };
            return err("Memoria liberada", m, line);
        }
        if off < 0 || off as usize + size > b.data.len() {
            let unit = size.max(1) as i64;
            let (n, i) = (b.data.len() as i64 / unit, off.div_euclid(unit));
            let who = match &b.kind {
                Kind::Var(n) => format!("«{n}»"),
                Kind::Heap(l) => format!("la memoria pedida en la línea {l}"),
                Kind::Text => "este texto".into(),
            };
            let m = if n <= 1 {
                format!("Te sales de {who}")
            } else {
                format!("La posición {i} no existe en {who}: van de 0 a {}", n - 1)
            };
            return err("Fuera del arreglo", m, line);
        }
        Ok((b.base, off as usize))
    }

    pub fn read(&self, at: u64, size: usize, line: usize) -> Result<(&[u8], &[u8]), Fail> {
        let (b, o) = self.check(at, size, line)?;
        let b = &self.blocks[&b];
        Ok((&b.data[o..o + size], &b.state[o..o + size]))
    }

    pub fn write(&mut self, at: u64, bytes: &[u8], state: Option<&[u8]>, line: usize) -> Result<(), Fail> {
        let (b, o) = self.check(at, bytes.len(), line)?;
        let b = self.blocks.get_mut(&b).unwrap();
        if b.kind == Kind::Text {
            let m = "Los textos entre comillas no se pueden modificar. Declara un arreglo: char s[] = \"…\"";
            return err("Texto constante", m.into(), line);
        }
        b.data[o..o + bytes.len()].copy_from_slice(bytes);
        match state {
            Some(s) => b.state[o..o + bytes.len()].copy_from_slice(s),
            None => b.state[o..o + bytes.len()].fill(WRITTEN),
        }
        Ok(())
    }

    /// Texto de C, sin el '\0' final.
    pub fn text(&self, at: u64, line: usize) -> Result<Vec<u8>, Fail> {
        let (base, o) = self.check(at, 1, line)?;
        let b = &self.blocks[&base];
        for i in o..b.data.len() {
            if b.state[i] == EMPTY {
                return err("Variable sin valor", "Este texto todavía no tiene contenido".into(), line);
            }
            if b.data[i] == 0 {
                return Ok(b.data[o..i].to_vec());
            }
        }
        err("Fuera del arreglo", "Este texto no termina en '\\0', así que no se sabe dónde acaba".into(), line)
    }

    /// Memoria pedida y nunca liberada: (bloques, bytes).
    pub fn leaks(&self) -> (usize, usize) {
        let l = self.heap.iter().map(|b| &self.blocks[b]);
        l.fold((0, 0), |(n, s), b| (n + 1, s + b.data.len()))
    }
}
