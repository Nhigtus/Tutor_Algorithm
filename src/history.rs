//! Deshacer y rehacer. Es una sola historia para lo escrito y para los bloques.

use std::time::{Duration, Instant};

const LIMIT: usize = 300;
/// Lo que se escribe seguido se deshace de una vez.
const PAUSE: Duration = Duration::from_millis(900);

pub struct History {
    current: String,
    undo: Vec<String>,
    redo: Vec<String>,
    last_typing: Option<Instant>,
}

impl History {
    pub fn new(text: &str) -> Self {
        History { current: text.into(), undo: vec![], redo: vec![], last_typing: None }
    }

    pub fn record(&mut self, text: &str, typing: bool) {
        if text == self.current {
            return;
        }
        let now = Instant::now();
        let same_burst = typing && self.last_typing.is_some_and(|t| now - t < PAUSE);
        let old = std::mem::replace(&mut self.current, text.into());
        if !same_burst {
            self.undo.push(old);
            if self.undo.len() > LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last_typing = typing.then_some(now);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Devuelve el texto al que se vuelve y la línea donde cambió.
    pub fn undo(&mut self) -> Option<(String, usize)> {
        let text = self.undo.pop()?;
        self.redo.push(self.current.clone());
        Some(self.switch(text))
    }

    pub fn redo(&mut self) -> Option<(String, usize)> {
        let text = self.redo.pop()?;
        self.undo.push(self.current.clone());
        Some(self.switch(text))
    }

    fn switch(&mut self, text: String) -> (String, usize) {
        self.last_typing = None;
        let line = first_change(&self.current, &text);
        self.current = text.clone();
        (text, line)
    }
}

/// Primera línea distinta, contando desde 1.
pub fn first_change(a: &str, b: &str) -> usize {
    let same = a.lines().zip(b.lines()).take_while(|(x, y)| x == y).count();
    (same + 1).min(b.lines().count().max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mezcla_escritura_y_bloques() {
        let mut h = History::new("a");
        h.record("ab", true);
        h.record("abc", true); // misma ráfaga
        h.record("abc\nx", false);
        assert_eq!(h.undo().unwrap(), ("abc".into(), 1));
        assert_eq!(h.undo().unwrap().0, "a");
        assert!(h.undo().is_none());
        h.redo();
        assert_eq!(h.redo().unwrap(), ("abc\nx".into(), 2));
        h.undo();
        h.record("otro", false);
        assert!(!h.can_redo());
    }
}
