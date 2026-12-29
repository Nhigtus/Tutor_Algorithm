//! Formatos de printf y scanf.

#[derive(Debug, Clone, Default)]
pub struct Spec {
    pub minus: bool,
    pub plus: bool,
    pub space: bool,
    pub zero: bool,
    pub alt: bool,
    pub width: Option<usize>,
    pub prec: Option<usize>,
    pub star_width: bool,
    pub star_prec: bool,
    /// Datos extra que consume: un `*` en el ancho o la precisión.
    pub stars: usize,
    /// En scanf, `%*d` lee pero no guarda.
    pub skip: bool,
    pub len: String,
    /// Bytes del dato que anuncia el formato.
    pub size: usize,
    pub conv: u8,
    /// Letras de `%[...]` y si es una lista de excluidas.
    pub set: Vec<u8>,
    pub not: bool,
}

pub enum Piece {
    Text(u8),
    Spec(Spec),
}

pub fn specs(f: &[u8], read: bool) -> Vec<Spec> {
    pieces(f, read).into_iter().filter_map(|p| if let Piece::Spec(s) = p { Some(s) } else { None }).collect()
}

pub fn pieces(f: &[u8], read: bool) -> Vec<Piece> {
    let mut out = vec![];
    let mut i = 0;
    let digits = |i: &mut usize| {
        let mut n = None;
        while let Some(d) = f.get(*i).filter(|d| d.is_ascii_digit()) {
            n = Some(n.unwrap_or(0) * 10 + (d - b'0') as usize);
            *i += 1;
        }
        n
    };
    while i < f.len() {
        if f[i] != b'%' {
            out.push(Piece::Text(f[i]));
            i += 1;
            continue;
        }
        i += 1;
        if f.get(i) == Some(&b'%') {
            out.push(Piece::Text(b'%'));
            i += 1;
            continue;
        }
        let mut s = Spec::default();
        while let Some(c) = f.get(i) {
            match c {
                b'-' => s.minus = true,
                b'+' => s.plus = true,
                b' ' => s.space = true,
                b'0' => s.zero = true,
                b'#' => s.alt = true,
                _ => break,
            }
            i += 1;
        }
        if f.get(i) == Some(&b'*') {
            i += 1;
            if read {
                s.skip = true;
            } else {
                s.star_width = true;
                s.stars += 1;
            }
        }
        if !s.star_width {
            s.width = digits(&mut i);
        }
        if f.get(i) == Some(&b'.') {
            i += 1;
            if f.get(i) == Some(&b'*') {
                i += 1;
                s.star_prec = true;
                s.stars += 1;
            } else {
                s.prec = Some(digits(&mut i).unwrap_or(0));
            }
        }
        while let Some(c @ (b'h' | b'l' | b'L' | b'z' | b'j' | b't')) = f.get(i) {
            s.len.push(*c as char);
            i += 1;
        }
        s.conv = f.get(i).copied().unwrap_or(b' ');
        i += 1;
        s.size = match s.len.as_str() {
            "hh" => 1,
            "h" => 2,
            "" => 4,
            _ => 8,
        };
        if read && s.conv == b'[' {
            s.not = f.get(i) == Some(&b'^');
            i += s.not as usize;
            let start = i;
            while i < f.len() && (f[i] != b']' || i == start) {
                if f[i] == b'-' && i > start && f.get(i + 1).is_some_and(|c| *c != b']') {
                    s.set.extend(f[i - 1]..=f[i + 1]);
                    i += 1;
                } else {
                    s.set.push(f[i]);
                }
                i += 1;
            }
            i += 1;
        }
        out.push(Piece::Spec(s));
    }
    out
}

fn pad(s: &Spec, sign: &str, body: String, zero: bool) -> Vec<u8> {
    let len = sign.len() + body.len();
    let gap = s.width.unwrap_or(0).saturating_sub(len);
    if s.minus {
        format!("{sign}{body}{}", " ".repeat(gap)).into_bytes()
    } else if zero {
        format!("{sign}{}{body}", "0".repeat(gap)).into_bytes()
    } else {
        format!("{}{sign}{body}", " ".repeat(gap)).into_bytes()
    }
}

fn sign(s: &Spec, negative: bool) -> &'static str {
    match (negative, s.plus, s.space) {
        (true, ..) => "-",
        (_, true, _) => "+",
        (_, _, true) => " ",
        _ => "",
    }
}

pub fn int(s: &Spec, v: i64) -> Vec<u8> {
    let bits = 8 * s.size as u32;
    let cut = |v: i64| if bits == 64 { v as u64 } else { v as u64 & ((1u64 << bits) - 1) };
    let (mark, mut body) = match s.conv {
        b'd' | b'i' => {
            let v = if bits == 64 { v } else { v << (64 - bits) >> (64 - bits) };
            (sign(s, v < 0), v.unsigned_abs().to_string())
        }
        b'u' => ("", cut(v).to_string()),
        b'x' => (if s.alt && cut(v) != 0 { "0x" } else { "" }, format!("{:x}", cut(v))),
        b'X' => (if s.alt && cut(v) != 0 { "0X" } else { "" }, format!("{:X}", cut(v))),
        _ => ("", format!("{}{:o}", if s.alt { "0" } else { "" }, cut(v))),
    };
    if let Some(p) = s.prec {
        if p == 0 && v == 0 {
            body.clear();
        }
        body = "0".repeat(p.saturating_sub(body.len())) + &body;
    }
    pad(s, mark, body, s.zero && s.prec.is_none())
}

fn exp(v: f64, prec: usize) -> String {
    let t = format!("{v:.prec$e}");
    let (m, e) = t.split_once('e').unwrap();
    let e: i32 = e.parse().unwrap();
    format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}

pub fn float(s: &Spec, v: f64) -> Vec<u8> {
    let up = s.conv.is_ascii_uppercase();
    let a = v.abs();
    let mark = sign(s, v.is_sign_negative() && !v.is_nan());
    if !v.is_finite() {
        let t = if v.is_nan() { "nan" } else { "inf" };
        return pad(s, mark, if up { t.to_uppercase() } else { t.into() }, false);
    }
    let prec = s.prec.unwrap_or(6);
    let body = match s.conv.to_ascii_lowercase() {
        b'f' => format!("{a:.prec$}"),
        b'e' => exp(a, prec),
        _ => {
            let p = prec.max(1);
            let e: i32 = exp(a, p - 1).split_once('e').unwrap().1.parse().unwrap();
            let t = if e < -4 || e >= p as i32 { exp(a, p - 1) } else { format!("{a:.*}", (p as i32 - 1 - e) as usize) };
            if s.alt || !t.contains('.') {
                t
            } else {
                let (m, x) = t.split_once('e').map_or((t.as_str(), None), |(m, x)| (m, Some(x)));
                let m = m.trim_end_matches('0').trim_end_matches('.');
                x.map_or(m.to_string(), |x| format!("{m}e{x}"))
            }
        }
    };
    pad(s, mark, if up { body.to_uppercase() } else { body }, s.zero)
}

pub fn text(s: &Spec, t: &[u8]) -> Vec<u8> {
    let t = &t[..s.prec.unwrap_or(t.len()).min(t.len())];
    let gap = vec![b' '; s.width.unwrap_or(0).saturating_sub(t.len())];
    if s.minus { [t, &gap].concat() } else { [&gap, t].concat() }
}
