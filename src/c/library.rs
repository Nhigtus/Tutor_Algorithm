//! Funciones de la biblioteca estándar. Sus tipos están en `headers.rs`.

use super::exec::{Machine, Stop, Val, R};
use super::format::{self, Piece, Spec};
use super::lex::fail;
use super::memory::{Kind, EMPTY, ZERO};
use super::types::*;
use std::cmp::Ordering;

type Arg = (Val, Ty);

/// De dónde lee scanf.
enum Source {
    Keys,
    Text(Vec<u8>, usize),
}

impl Machine<'_> {
    pub fn library(&mut self, name: &str, a: Vec<Arg>, line: usize) -> R<Val> {
        let int = |i: usize| a[i].0.int();
        let ptr = |i: usize| a[i].0.ptr();
        let f = |i: usize| a[i].0.float();
        let yes = |b: bool| Ok(Val::I(b as i64));
        let real = |v: f64| Ok(Val::F(v));
        let c = || a[0].0.int() as u8;
        Ok(match name {
            // ---- Entrada y salida ----
            "printf" => {
                let t = self.format(&a, 0, line)?;
                self.print(&t);
                Val::I(t.len() as i64)
            }
            "fprintf" => {
                let t = self.format(&a, 1, line)?;
                self.print(&t);
                Val::I(t.len() as i64)
            }
            "sprintf" => {
                let mut t = self.format(&a, 1, line)?;
                t.push(0);
                self.mem.write(ptr(0), &t, None, line)?;
                Val::I(t.len() as i64 - 1)
            }
            "snprintf" => {
                let t = self.format(&a, 2, line)?;
                let n = int(1) as usize;
                if n > 0 {
                    let mut s = t[..t.len().min(n - 1)].to_vec();
                    s.push(0);
                    self.mem.write(ptr(0), &s, None, line)?;
                }
                Val::I(t.len() as i64)
            }
            "puts" => {
                let mut t = self.mem.text(ptr(0), line)?;
                t.push(b'\n');
                self.print(&t);
                Val::I(1)
            }
            "fputs" => {
                let t = self.mem.text(ptr(0), line)?;
                self.print(&t);
                Val::I(1)
            }
            "putchar" | "fputc" | "putc" => {
                self.print(&[c()]);
                Val::I(c() as i64)
            }
            "fflush" => Val::I(0),
            "perror" => {
                let mut t = self.mem.text(ptr(0), line)?;
                t.extend(b": error\n");
                self.print(&t);
                Val::None
            }
            "getchar" | "fgetc" | "getc" => match self.key()? {
                Some(c) => {
                    self.input.pop_front();
                    Val::I(c as i64)
                }
                None => Val::I(-1),
            },
            "fgets" => {
                let max = int(1);
                let mut t = vec![];
                while (t.len() as i64) < max - 1 {
                    let Some(c) = self.key()? else { break };
                    self.input.pop_front();
                    t.push(c);
                    if c == b'\n' {
                        break;
                    }
                }
                if t.is_empty() {
                    return Ok(Val::P(0));
                }
                t.push(0);
                self.mem.write(ptr(0), &t, None, line)?;
                Val::P(ptr(0))
            }
            "scanf" => self.scan(Source::Keys, &a, 0, line)?,
            "fscanf" => self.scan(Source::Keys, &a, 1, line)?,
            "sscanf" => {
                let t = self.mem.text(ptr(0), line)?;
                self.scan(Source::Text(t, 0), &a, 1, line)?
            }

            // ---- Memoria ----
            "malloc" | "calloc" => {
                let (n, state) = if name == "malloc" { (int(0), EMPTY) } else { (int(0).saturating_mul(int(1)), ZERO) };
                if !(0..=1 << 30).contains(&n) {
                    fail("Memoria agotada", format!("Pides {n} bytes. ¿La cantidad es negativa o tiene basura?"), line)?;
                }
                Val::P(self.mem.alloc(n as usize, state, Kind::Heap(line), line)?)
            }
            "realloc" => {
                let (old, n) = (ptr(0), int(1).clamp(0, 1 << 30) as usize);
                let new = self.mem.alloc(n, EMPTY, Kind::Heap(line), line)?;
                if old != 0 {
                    self.owned(old, "realloc", line)?;
                    let b = &self.mem.blocks[&old];
                    let n = n.min(b.data.len());
                    let (d, s) = (b.data[..n].to_vec(), b.state[..n].to_vec());
                    self.mem.write(new, &d, Some(&s), line)?;
                    self.mem.kill(old);
                }
                Val::P(new)
            }
            "free" => {
                if ptr(0) != 0 {
                    self.owned(ptr(0), "free", line)?;
                    self.mem.kill(ptr(0));
                }
                Val::None
            }
            "memset" => {
                self.mem.write(ptr(0), &vec![int(1) as u8; int(2).max(0) as usize], None, line)?;
                Val::P(ptr(0))
            }
            "memcpy" | "memmove" => {
                let (d, s) = self.mem.read(ptr(1), int(2).max(0) as usize, line)?;
                let (d, s) = (d.to_vec(), s.to_vec());
                self.mem.write(ptr(0), &d, Some(&s), line)?;
                Val::P(ptr(0))
            }
            "memcmp" => {
                let n = int(2).max(0) as usize;
                let o = self.mem.read(ptr(0), n, line)?.0.cmp(self.mem.read(ptr(1), n, line)?.0);
                Val::I(o as i64)
            }

            // ---- Textos ----
            "strlen" => Val::I(self.mem.text(ptr(0), line)?.len() as i64),
            "strcpy" | "strcat" | "strncat" | "strncpy" => {
                let mut s = self.mem.text(ptr(1), line)?;
                let mut at = ptr(0);
                match name {
                    "strncpy" => {
                        s.resize(int(2).max(0) as usize, 0);
                    }
                    "strcpy" => s.push(0),
                    _ => {
                        at += self.mem.text(ptr(0), line)?.len() as u64;
                        if name == "strncat" {
                            s.truncate(int(2).max(0) as usize);
                        }
                        s.push(0);
                    }
                }
                self.mem.write(at, &s, None, line)?;
                Val::P(ptr(0))
            }
            "strcmp" | "strncmp" | "strcasecmp" => {
                let (mut x, mut y) = (self.mem.text(ptr(0), line)?, self.mem.text(ptr(1), line)?);
                if name == "strncmp" {
                    x.truncate(int(2) as usize);
                    y.truncate(int(2) as usize);
                } else if name == "strcasecmp" {
                    x.make_ascii_lowercase();
                    y.make_ascii_lowercase();
                }
                Val::I(x.cmp(&y) as i64)
            }
            "strchr" | "strrchr" => {
                let mut s = self.mem.text(ptr(0), line)?;
                s.push(0);
                let c = int(1) as u8;
                let i = if name == "strchr" { s.iter().position(|x| *x == c) } else { s.iter().rposition(|x| *x == c) };
                Val::P(i.map_or(0, |i| ptr(0) + i as u64))
            }
            "strstr" => {
                let (s, t) = (self.mem.text(ptr(0), line)?, self.mem.text(ptr(1), line)?);
                let i = (0..=s.len().saturating_sub(t.len())).find(|i| s[*i..].starts_with(&t));
                Val::P(i.map_or(0, |i| ptr(0) + i as u64))
            }
            "strdup" => {
                let mut s = self.mem.text(ptr(0), line)?;
                s.push(0);
                let at = self.mem.alloc(s.len(), EMPTY, Kind::Heap(line), line)?;
                self.mem.write(at, &s, None, line)?;
                Val::P(at)
            }
            "strcspn" | "strspn" => {
                let (s, t) = (self.mem.text(ptr(0), line)?, self.mem.text(ptr(1), line)?);
                let stop = name == "strcspn";
                Val::I(s.iter().position(|c| t.contains(c) == stop).unwrap_or(s.len()) as i64)
            }
            "strtok" => {
                let mut at = if ptr(0) != 0 { ptr(0) } else { self.token };
                if at == 0 {
                    return Ok(Val::P(0));
                }
                let (s, t) = (self.mem.text(at, line)?, self.mem.text(ptr(1), line)?);
                let from = s.iter().position(|c| !t.contains(c));
                let Some(from) = from else {
                    self.token = 0;
                    return Ok(Val::P(0));
                };
                let len = s[from..].iter().position(|c| t.contains(c));
                at += from as u64;
                self.token = match len {
                    Some(n) => {
                        self.mem.write(at + n as u64, &[0], None, line)?;
                        at + n as u64 + 1
                    }
                    None => 0,
                };
                Val::P(at)
            }
            "atoi" | "atol" | "strtol" => {
                let s = self.mem.text(ptr(0), line)?;
                let base = if name == "strtol" && int(2) != 0 { int(2) as u32 } else { 10 };
                let (v, n) = read_int(&s, base);
                if name == "strtol" && ptr(1) != 0 {
                    self.mem.write(ptr(1), &(ptr(0) + n as u64).to_le_bytes(), None, line)?;
                }
                Val::I(if name == "atoi" { v as i32 as i64 } else { v })
            }
            "atof" | "strtod" => {
                let s = self.mem.text(ptr(0), line)?;
                let (v, n) = read_float(&s);
                if name == "strtod" && ptr(1) != 0 {
                    self.mem.write(ptr(1), &(ptr(0) + n as u64).to_le_bytes(), None, line)?;
                }
                Val::F(v)
            }
            "isalpha" => return yes(c().is_ascii_alphabetic()),
            "isdigit" => return yes(c().is_ascii_digit()),
            "isalnum" => return yes(c().is_ascii_alphanumeric()),
            "isspace" => return yes(matches!(c(), b' ' | 9..=13)),
            "isupper" => return yes(c().is_ascii_uppercase()),
            "islower" => return yes(c().is_ascii_lowercase()),
            "ispunct" => return yes(c().is_ascii_punctuation()),
            "isxdigit" => return yes(c().is_ascii_hexdigit()),
            "isprint" => return yes((32..127).contains(&c())),
            "toupper" => Val::I(if int(0) < 0 { int(0) } else { c().to_ascii_uppercase() as i64 }),
            "tolower" => Val::I(if int(0) < 0 { int(0) } else { c().to_ascii_lowercase() as i64 }),

            // ---- Números ----
            "abs" => Val::I((int(0) as i32).wrapping_abs() as i64),
            "labs" | "llabs" => Val::I(int(0).wrapping_abs()),
            "rand" => {
                // La misma secuencia siempre, salvo que se use srand.
                self.random = self.random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                Val::I((self.random >> 33) as i64)
            }
            "srand" => {
                self.random = int(0) as u64 ^ 0x9E3779B97F4A7C15;
                Val::None
            }
            "time" => {
                let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                if ptr(0) != 0 {
                    self.mem.write(ptr(0), &t.to_le_bytes(), None, line)?;
                }
                Val::I(t as i64)
            }
            "clock" => {
                let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros());
                Val::I((t % (1 << 40)) as i64)
            }
            "difftime" => return real((int(0) - int(1)) as f64),
            "sqrt" | "sqrtf" => return real(f(0).sqrt()),
            "cbrt" => return real(f(0).cbrt()),
            "pow" | "powf" => return real(f(0).powf(f(1))),
            "fabs" | "fabsf" => return real(f(0).abs()),
            "floor" | "floorf" => return real(f(0).floor()),
            "ceil" | "ceilf" => return real(f(0).ceil()),
            "round" => return real(f(0).round()),
            "trunc" => return real(f(0).trunc()),
            "fmod" => return real(f(0) % f(1)),
            "hypot" => return real(f(0).hypot(f(1))),
            "fmax" => return real(f(0).max(f(1))),
            "fmin" => return real(f(0).min(f(1))),
            "sin" => return real(f(0).sin()),
            "cos" => return real(f(0).cos()),
            "tan" => return real(f(0).tan()),
            "asin" => return real(f(0).asin()),
            "acos" => return real(f(0).acos()),
            "atan" => return real(f(0).atan()),
            "atan2" => return real(f(0).atan2(f(1))),
            "sinh" => return real(f(0).sinh()),
            "cosh" => return real(f(0).cosh()),
            "tanh" => return real(f(0).tanh()),
            "exp" => return real(f(0).exp()),
            "log" => return real(f(0).ln()),
            "log2" => return real(f(0).log2()),
            "log10" => return real(f(0).log10()),
            "lround" => Val::I(f(0).round() as i64),
            "isnan" => return yes(f(0).is_nan()),
            "isinf" => return yes(f(0).is_infinite()),
            "__nan" => return real(f64::NAN),

            // ---- Programa ----
            "exit" => return Err(Stop::Exit(int(0) as i32)),
            "abort" => return Err(Stop::Exit(134)),
            "__assert" => {
                let t = String::from_utf8_lossy(&self.mem.text(ptr(0), line)?).to_string();
                fail("assert", format!("No se cumplió: {t}"), line)?
            }
            "system" => fail("No disponible", "Aquí no se pueden ejecutar comandos del sistema", line)?,
            "qsort" => {
                self.sort(ptr(0), int(1).max(0) as usize, int(2).max(0) as usize, ptr(3), line)?;
                Val::None
            }
            "bsearch" => {
                let (mut lo, mut hi) = (0, int(2));
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    let at = ptr(1) + (mid * int(3)) as u64;
                    match self.compare(ptr(4), ptr(0), at, line)? {
                        Ordering::Equal => return Ok(Val::P(at)),
                        Ordering::Less => hi = mid,
                        Ordering::Greater => lo = mid + 1,
                    }
                }
                Val::P(0)
            }
            _ => fail("No disponible", format!("«{name}» todavía no se puede usar"), line)?,
        })
    }

    fn print(&mut self, b: &[u8]) {
        self.rec.print(b);
    }

    /// Solo se libera lo que entregó malloc, y desde su inicio.
    fn owned(&self, at: u64, what: &str, line: usize) -> R<()> {
        let b = self.mem.block(at);
        let m = match b {
            Some(b) if !b.live && matches!(b.kind, Kind::Heap(_)) => "Esta memoria ya se había liberado".to_string(),
            Some(b) if matches!(b.kind, Kind::Heap(_)) && b.base == at => return Ok(()),
            Some(b) if matches!(b.kind, Kind::Heap(_)) => {
                format!("{what} necesita la dirección exacta que entregó malloc, no una de más adelante")
            }
            _ => format!("Esta memoria no viene de malloc, así que {what} no la puede usar"),
        };
        Ok(fail("free inválido", m, line)?)
    }

    fn compare(&mut self, f: u64, a: u64, b: u64, line: usize) -> R<Ordering> {
        let i = f.wrapping_sub(super::exec::FUNCS) as usize / 16;
        if f < super::exec::FUNCS || i >= self.p.funcs.len() {
            fail("Puntero perdido", "La función para comparar no es válida", line)?;
        }
        Ok(self.call(i, vec![Val::P(a), Val::P(b)], line)?.int().cmp(&0))
    }

    /// Mezcla estable, como la de glibc. Compara copias para no mover datos a medias.
    fn sort(&mut self, at: u64, n: usize, size: usize, f: u64, line: usize) -> R<()> {
        if n < 2 {
            return Ok(());
        }
        let (d, s) = self.mem.read(at, n * size, line)?;
        let (d, s) = (d.to_vec(), s.to_vec());
        let mut order: Vec<usize> = (0..n).collect();
        self.merge(at, size, f, &mut order, line)?;
        let pick = |v: &[u8]| order.iter().flat_map(|i| v[i * size..(i + 1) * size].to_vec()).collect::<Vec<u8>>();
        Ok(self.mem.write(at, &pick(&d), Some(&pick(&s)), line)?)
    }

    fn merge(&mut self, at: u64, size: usize, f: u64, order: &mut [usize], line: usize) -> R<()> {
        if order.len() < 2 {
            return Ok(());
        }
        let (a, b) = order.split_at_mut(order.len() / 2);
        self.merge(at, size, f, a, line)?;
        self.merge(at, size, f, b, line)?;
        let (a, b) = (a.to_vec(), b.to_vec());
        let (mut i, mut j) = (0, 0);
        for slot in order.iter_mut() {
            let left = j >= b.len()
                || i < a.len()
                    && self.compare(f, at + (a[i] * size) as u64, at + (b[j] * size) as u64, line)? != Ordering::Greater;
            *slot = if left { a[i] } else { b[j] };
            if left {
                i += 1;
            } else {
                j += 1;
            }
        }
        Ok(())
    }

    // ---- printf ----

    fn format(&mut self, a: &[Arg], at: usize, line: usize) -> R<Vec<u8>> {
        let f = self.mem.text(a[at].0.ptr(), line)?;
        let mut rest = a[at + 1..].iter();
        let mut out = vec![];
        for p in format::pieces(&f, false) {
            let mut s: Spec = match p {
                Piece::Text(c) => {
                    out.push(c);
                    continue;
                }
                Piece::Spec(s) => s,
            };
            let missing = || fail::<()>("Argumentos", format!("A printf le falta el dato para «%{}»", s.conv as char), line);
            if s.star_width {
                let Some(v) = rest.next() else { return Ok(missing().map(|_| out)?) };
                let w = v.0.int();
                s.minus |= w < 0;
                s.width = Some(w.unsigned_abs() as usize);
            }
            if s.star_prec {
                s.prec = rest.next().and_then(|v| usize::try_from(v.0.int()).ok());
            }
            let Some((v, t)) = rest.next() else {
                fail("Argumentos", format!("A printf le falta el dato para «%{}»", s.conv as char), line)?
            };
            out.extend(match s.conv {
                b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => format::int(&s, v.int()),
                b'c' => format::text(&s, &[v.int() as u8]),
                b's' => {
                    if v.ptr() == 0 {
                        format::text(&s, b"(null)")
                    } else if let Some(p) = s.prec {
                        // Con precisión, el texto puede no tener '\0'.
                        let mut t = vec![];
                        for i in 0..p as u64 {
                            let c = self.mem.read(v.ptr() + i, 1, line)?.0[0];
                            if c == 0 {
                                break;
                            }
                            t.push(c);
                        }
                        format::text(&s, &t)
                    } else {
                        format::text(&s, &self.mem.text(v.ptr(), line)?)
                    }
                }
                b'p' => format::text(&s, if v.ptr() == 0 { "(nil)".into() } else { format!("{:#x}", v.ptr()) }.as_bytes()),
                b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                    if !matches!(**t, Type::Float(_)) {
                        fail("Tipo incompatible", format!("«%{}» espera un decimal", s.conv as char), line)?;
                    }
                    format::float(&s, v.float())
                }
                c => fail("No disponible", format!("No conozco el formato «%{}»", c as char), line)?,
            });
        }
        Ok(out)
    }

    // ---- scanf ----

    /// Próxima letra del teclado, sin consumirla. Si no hay, espera un renglón.
    fn key(&mut self) -> R<Option<u8>> {
        while self.input.is_empty() && !self.eof {
            if !self.rec.flush(self.io) {
                return Err(Stop::Killed);
            }
            match self.io.read_line() {
                Some(l) => {
                    let l = l + "\n";
                    self.rec.print(l.as_bytes());
                    self.input.extend(l.bytes());
                }
                None => self.eof = true,
            }
        }
        Ok(self.input.front().copied())
    }

    fn look(&mut self, s: &Source) -> R<Option<u8>> {
        match s {
            Source::Keys => self.key(),
            Source::Text(t, i) => Ok(t.get(*i).copied()),
        }
    }

    fn take(&mut self, s: &mut Source) {
        match s {
            Source::Keys => {
                self.input.pop_front();
            }
            Source::Text(_, i) => *i += 1,
        }
    }

    fn scan(&mut self, mut src: Source, a: &[Arg], at: usize, line: usize) -> R<Val> {
        let f = self.mem.text(a[at].0.ptr(), line)?;
        let mut rest = a[at + 1..].iter();
        let mut done = 0;
        let space = |c: u8| matches!(c, b' ' | 9..=13);
        for p in format::pieces(&f, true) {
            let s = match p {
                Piece::Text(c) if space(c) => {
                    while self.look(&src)?.is_some_and(space) {
                        self.take(&mut src);
                    }
                    continue;
                }
                Piece::Text(c) => {
                    if self.look(&src)? != Some(c) {
                        break;
                    }
                    self.take(&mut src);
                    continue;
                }
                Piece::Spec(s) => s,
            };
            if !matches!(s.conv, b'c' | b'[' | b'n') {
                while self.look(&src)?.is_some_and(space) {
                    self.take(&mut src);
                }
            }
            if self.look(&src)?.is_none() {
                return Ok(Val::I(if done == 0 { -1 } else { done }));
            }
            let max = s.width.unwrap_or(if s.conv == b'c' { 1 } else { usize::MAX });
            let mut got: Vec<u8> = vec![];
            while got.len() < max {
                let Some(c) = self.look(&src)? else { break };
                let ok = match s.conv {
                    b'd' | b'i' | b'u' => c.is_ascii_digit() || (got.is_empty() && matches!(c, b'-' | b'+')),
                    b'x' => c.is_ascii_hexdigit() || (got.is_empty() && matches!(c, b'-' | b'+')),
                    b'f' | b'g' | b'e' => {
                        let sign = matches!(c, b'-' | b'+') && (got.is_empty() || matches!(got.last(), Some(b'e' | b'E')));
                        let dot = c == b'.' && !got.contains(&b'.');
                        let e = matches!(c, b'e' | b'E') && got.iter().any(u8::is_ascii_digit) && !got.contains(&b'e');
                        c.is_ascii_digit() || sign || dot || e
                    }
                    b's' => !space(c),
                    b'[' => s.set.contains(&c) != s.not,
                    _ => true,
                };
                if !ok {
                    break;
                }
                got.push(c);
                self.take(&mut src);
                // Con %c basta una letra: no hay que esperar otra.
                if s.conv == b'c' && got.len() == max {
                    break;
                }
            }
            let number = matches!(s.conv, b'd' | b'i' | b'u' | b'x' | b'f' | b'g' | b'e');
            if got.is_empty() || (number && !got.iter().any(u8::is_ascii_hexdigit)) {
                break;
            }
            if s.skip {
                continue;
            }
            let Some((v, _)) = rest.next() else {
                fail("Argumentos", "A scanf le faltan variables donde guardar", line)?
            };
            let bytes = match s.conv {
                b'd' | b'i' | b'u' => read_int(&got, 10).0.to_le_bytes()[..s.size].to_vec(),
                b'x' => read_int(&got, 16).0.to_le_bytes()[..s.size].to_vec(),
                b'f' | b'g' | b'e' if s.size == 8 => read_float(&got).0.to_le_bytes().to_vec(),
                b'f' | b'g' | b'e' => (read_float(&got).0 as f32).to_le_bytes().to_vec(),
                b'c' => got,
                _ => {
                    got.push(0);
                    got
                }
            };
            self.mem.write(v.ptr(), &bytes, None, line)?;
            done += 1;
        }
        Ok(Val::I(done))
    }
}

/// Lee un entero al inicio y dice cuántas letras usó.
fn read_int(s: &[u8], base: u32) -> (i64, usize) {
    let mut i = s.iter().take_while(|c| c.is_ascii_whitespace()).count();
    let minus = s.get(i) == Some(&b'-');
    if matches!(s.get(i), Some(b'-' | b'+')) {
        i += 1;
    }
    let from = i;
    let mut v = 0i64;
    while let Some(d) = s.get(i).and_then(|c| (*c as char).to_digit(base)) {
        v = v.wrapping_mul(base as i64).wrapping_add(d as i64);
        i += 1;
    }
    (if minus { v.wrapping_neg() } else { v }, if i == from { 0 } else { i })
}

fn read_float(s: &[u8]) -> (f64, usize) {
    let from = s.iter().take_while(|c| c.is_ascii_whitespace()).count();
    let t = String::from_utf8_lossy(&s[from..]);
    // El trozo más largo que sea un número.
    let end = t.find(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c))).unwrap_or(t.len());
    (1..=end).rev().find_map(|n| t.get(..n)?.parse().ok().map(|v| (v, from + n))).unwrap_or((0.0, 0))
}
