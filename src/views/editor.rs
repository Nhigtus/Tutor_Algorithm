//! Editor de código: números de línea, colores y sangría automática.

use crate::lang::Lang;
use crate::theme::Theme;
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use eframe::egui::{self, pos2, vec2, Color32, FontId, Key, Modifiers, Rect, Shape, TextEdit, Ui};

const ID: &str = "editor";

pub struct EditorView<'a> {
    pub lang: Lang,
    pub theme: &'a Theme,
    pub scale: f32,
    pub active: Option<usize>,
    pub error: Option<usize>,
    /// Lleva el cursor a esta línea.
    pub go_to: Option<usize>,
    pub scroll_to_active: bool,
}

pub struct EditorOut {
    pub changed: bool,
    pub cursor_line: Option<usize>,
}

impl EditorView<'_> {
    pub fn show(&self, ui: &mut Ui, text: &mut String) -> EditorOut {
        let id = egui::Id::new(ID);
        if let Some(line) = self.go_to {
            let at = text.split('\n').take(line - 1).map(|l| l.chars().count() + 1).sum();
            set_cursor(ui, id, at, at);
            ui.memory_mut(|m| m.request_focus(id));
        }
        let mut changed = ui.memory(|m| m.has_focus(id)) && keys(ui, self.lang, id, text);

        let font = FontId::monospace(14.0 * self.scale);
        let digits = text.split('\n').count().to_string().len().max(2);
        let char_w = ui.fonts(|f| f.glyph_width(&font, '0'));
        let gutter = char_w * digits as f32 + 18.0;
        let (theme, lang) = (self.theme, self.lang);
        let mut layouter = |ui: &Ui, s: &str, _wrap: f32| {
            let job = highlight(lang, s, &font, theme);
            ui.fonts(|f| f.layout_job(job))
        };
        let rows = (ui.available_height() / ui.fonts(|f| f.row_height(&font))) as usize;
        let under = ui.painter().add(Shape::Noop);
        let out = ui
            .horizontal_top(|ui| {
                ui.add_space(gutter);
                TextEdit::multiline(text)
                    .id(id)
                    .font(font.clone())
                    .frame(false)
                    .lock_focus(true)
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows.saturating_sub(1))
                    .layouter(&mut layouter)
                    .show(ui)
            })
            .inner;
        changed |= out.response.changed();

        let left = out.galley_pos.x - gutter;
        let mut marks = vec![];
        let mut line = 1;
        let mut first = true;
        for row in &out.galley.rows {
            if first {
                let r = Rect::from_min_max(
                    pos2(left, out.galley_pos.y + row.rect.min.y),
                    pos2(out.response.rect.max.x.max(ui.clip_rect().max.x), out.galley_pos.y + row.rect.max.y),
                );
                let mark = if self.error == Some(line) {
                    Some(theme.error)
                } else if self.active == Some(line) {
                    Some(theme.acento)
                } else {
                    None
                };
                if let Some(c) = mark {
                    marks.push(Shape::rect_filled(r, 0.0, Color32::from(c).gamma_multiply(0.22)));
                    marks.push(Shape::rect_filled(Rect::from_min_size(r.min, vec2(4.0, r.height())), 0.0, c));
                    if self.scroll_to_active && self.active == Some(line) {
                        let near = Rect::from_min_size(r.min, vec2(10.0, r.height())).expand2(vec2(0.0, 50.0));
                        ui.scroll_to_rect(near, None);
                    }
                }
                ui.painter().text(
                    pos2(left + gutter - 12.0, r.center().y),
                    egui::Align2::RIGHT_CENTER,
                    line,
                    FontId::monospace(12.0 * self.scale),
                    if mark.is_some() { theme.texto.into() } else { theme.texto_suave.into() },
                );
            }
            first = row.ends_with_newline;
            line += row.ends_with_newline as usize;
        }
        ui.painter().set(under, Shape::Vec(marks));
        let cursor_line = out
            .cursor_range
            .map(|c| text.chars().take(c.primary.ccursor.index).filter(|c| *c == '\n').count() + 1);
        EditorOut { changed, cursor_line }
    }
}

fn set_cursor(ui: &Ui, id: egui::Id, a: usize, b: usize) {
    let mut st = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
    st.store(ui.ctx(), id);
}

/// Tab, Mayús+Tab, Enter y Retroceso que respetan la sangría.
fn keys(ui: &mut Ui, lang: Lang, id: egui::Id, text: &mut String) -> bool {
    let Some(range) = TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range()) else {
        return false;
    };
    let [a, b] = range.sorted().map(|c| c.index);
    let take = |m: Modifiers, k: Key| ui.input_mut(|i| i.consume_key(m, k));
    let edit = if take(Modifiers::SHIFT, Key::Tab) {
        Some(edit::indent(text, a, b, false))
    } else if take(Modifiers::NONE, Key::Tab) {
        Some(edit::indent(text, a, b, true))
    } else if take(Modifiers::NONE, Key::Enter) {
        Some(edit::newline(lang, text, a, b))
    } else if a == b && edit::spaces_before(text, a) >= 4 && take(Modifiers::NONE, Key::Backspace) {
        Some(edit::replace(text, a - 4, a, ""))
    } else if lang == Lang::C && a == b && edit::spaces_before(text, a) >= 4 && typed(ui, "}") {
        // La llave que cierra vuelve a la altura de la que abre.
        Some(edit::replace(text, a - 4, a, "}"))
    } else {
        None
    };
    let Some((a, b)) = edit else { return false };
    set_cursor(ui, id, a, b);
    true
}

/// ¿Se acaba de escribir justo eso? Si es así, se retira para manejarlo aparte.
fn typed(ui: &Ui, what: &str) -> bool {
    ui.input_mut(|i| {
        let n = i.events.len();
        i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == what));
        i.events.len() < n
    })
}

/// Cambios de texto puros, con posiciones en caracteres. Devuelven la selección final.
mod edit {
    use crate::lang::Lang;

    fn byte(t: &str, c: usize) -> usize {
        t.char_indices().nth(c).map_or(t.len(), |(b, _)| b)
    }

    pub fn replace(t: &mut String, a: usize, b: usize, with: &str) -> (usize, usize) {
        t.replace_range(byte(t, a)..byte(t, b), with);
        let end = a + with.chars().count();
        (end, end)
    }

    fn line_start(t: &str, at: usize) -> usize {
        let b = byte(t, at);
        t[..b].rfind('\n').map_or(0, |n| t[..n + 1].chars().count())
    }

    /// Espacios seguidos antes del cursor, si solo hay espacios desde el inicio de línea.
    pub fn spaces_before(t: &str, at: usize) -> usize {
        let line = &t[byte(t, line_start(t, at))..byte(t, at)];
        if line.chars().all(|c| c == ' ') { line.len() } else { 0 }
    }

    pub fn newline(lang: Lang, t: &mut String, a: usize, b: usize) -> (usize, usize) {
        let line = &t[byte(t, line_start(t, a))..byte(t, a)];
        let mut pad: String = line.chars().take_while(|c| *c == ' ').collect();
        let mark = if lang == Lang::C { " //" } else { " #" };
        let code = line.split(mark).next().unwrap_or("").trim();
        if lang == Lang::C {
            // Entre dos llaves recién abiertas, cada una queda en su renglón.
            if code.ends_with('{') && t[byte(t, b)..].starts_with('}') {
                let (at, _) = replace(t, a, b, &format!("\n{pad}    "));
                replace(t, at, at, &format!("\n{pad}"));
                return (at, at);
            }
            if code.ends_with('{') || code.ends_with(':') {
                pad.push_str("    ");
            }
        } else if code.ends_with(':') {
            pad.push_str("    ");
        } else if ["return", "break", "continue", "pass", "raise"]
            .iter()
            .any(|k| code == *k || code.starts_with(&format!("{k} ")))
        {
            pad.truncate(pad.len().saturating_sub(4));
        }
        replace(t, a, b, &format!("\n{pad}"))
    }

    pub fn indent(t: &mut String, a: usize, b: usize, more: bool) -> (usize, usize) {
        let start = line_start(t, a);
        if more && a == b {
            return replace(t, a, b, &" ".repeat(4 - (a - start) % 4));
        }
        let block: String = t[byte(t, start)..byte(t, b)].into();
        let tail: String = t[byte(t, b)..].split('\n').next().unwrap().into();
        let end = b + tail.chars().count();
        let new: Vec<String> = (block + &tail)
            .split('\n')
            .map(|l| {
                if more {
                    format!("    {l}")
                } else {
                    let n = l.chars().take_while(|c| *c == ' ').count().min(4);
                    l[n..].to_string()
                }
            })
            .collect();
        let new = new.join("\n");
        let (_, e) = replace(t, start, end, &new);
        if a == b { (e.min(a.saturating_sub(4).max(start)), e.min(a.saturating_sub(4).max(start))) } else { (start, e) }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn sangria() {
            let mut t = "if ñ:".to_string();
            assert_eq!(newline(Lang::Python, &mut t, 5, 5), (10, 10));
            assert_eq!(t, "if ñ:\n    ");
            assert_eq!(spaces_before(&t, 10), 4);
            t.push_str("return 1");
            assert_eq!(newline(Lang::Python, &mut t, 18, 18), (19, 19));
            let mut t = "a\nb\n\nc".to_string();
            indent(&mut t, 0, 3, true);
            assert_eq!(t, "    a\n    b\n\nc");
            indent(&mut t, 0, 9, false);
            assert_eq!(t, "a\nb\n\nc");
            let mut t = "if (x) {}".to_string();
            assert_eq!(newline(Lang::C, &mut t, 8, 8), (13, 13));
            assert_eq!(t, "if (x) {\n    \n}");
        }
    }
}

const KEYWORDS: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda",
    "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "None",
    "True", "False",
];

const C_KEYWORDS: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else", "enum", "extern",
    "float", "for", "goto", "if", "inline", "int", "long", "register", "return", "short", "signed", "sizeof", "static",
    "struct", "switch", "typedef", "union", "unsigned", "void", "volatile", "while", "bool", "true", "false", "NULL",
    "size_t",
];

fn highlight(lang: Lang, src: &str, font: &FontId, t: &Theme) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut put = |s: &str, c: Color32| job.append(s, 0.0, TextFormat::simple(font.clone(), c));
    let c_lang = lang == Lang::C;
    let words = if c_lang { C_KEYWORDS } else { KEYWORDS };
    let mut rest = src;
    while let Some(c) = rest.chars().next() {
        let until = |f: &dyn Fn(char) -> bool| rest.find(f).unwrap_or(rest.len());
        let (n, color) = if c == '#' && c_lang {
            // `#include`, `#define`: solo la palabra; el resto se colorea normal.
            (1 + rest[1..].find(|c: char| !c.is_alphabetic()).unwrap_or(rest.len() - 1), t.cod_clave)
        } else if c == '#' || (c_lang && rest.starts_with("//")) {
            (until(&|c| c == '\n'), t.cod_comentario)
        } else if c_lang && rest.starts_with("/*") {
            (rest.find("*/").map_or(rest.len(), |n| n + 2), t.cod_comentario)
        } else if c == '"' || c == '\'' {
            (string_len(rest, c), t.cod_texto)
        } else if c.is_ascii_digit() {
            (until(&|c| !(c.is_ascii_alphanumeric() || c == '.' || c == '_')), t.cod_numero)
        } else if c.is_alphabetic() || c == '_' {
            let n = until(&|c| !(c.is_alphanumeric() || c == '_'));
            let color = if words.contains(&&rest[..n]) {
                t.cod_clave
            } else if rest[n..].starts_with('(') {
                t.cod_funcion
            } else {
                t.texto
            };
            (n, color)
        } else {
            let first = c.len_utf8();
            let plain = |c: char| c == '/' || c == '#' || c == '"' || c == '\'' || c == '_' || c.is_alphanumeric();
            (first + rest[first..].find(plain).unwrap_or(rest.len() - first), t.texto)
        };
        put(&rest[..n], color.into());
        rest = &rest[n..];
    }
    job
}

fn string_len(s: &str, q: char) -> usize {
    let triple = s.len() >= 3 && s.as_bytes()[..3].iter().all(|b| *b == q as u8);
    let open = if triple { 3 } else { 1 };
    let close: String = std::iter::repeat_n(q, open).collect();
    let mut i = open;
    while i < s.len() {
        let rest = &s[i..];
        if rest.starts_with(&close) {
            return i + open;
        }
        let mut cs = rest.chars();
        let c = cs.next().unwrap();
        if c == '\n' && !triple {
            return i;
        }
        i += c.len_utf8();
        if c == '\\' {
            i += cs.next().map_or(0, char::len_utf8);
        }
    }
    s.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorea_sin_perder_texto() {
        let font = FontId::monospace(12.0);
        for lang in Lang::ALL {
            for src in ["// ñ\nint a; /* b", "a / b //c", "#inc/", "x = 'sin cerrar\ny = \"\"\"ñ\n\\", "'''a'''#ñ", "¿?€ 1_0.5e3", "\"\\", ""] {
                assert_eq!(highlight(lang, src, &font, &Theme::night()).text, src);
            }
        }
    }
}
