//! Minimal gettext-style .po loader for the ImGui frontend.
//! The catalog source is compiled into the binary via `include_str!`, so it is
//! always available regardless of the current working directory. Unknown ids
//! fall back to the id itself.
//!
//! We keep a hand-written parser instead of a generic gettext crate: the
//! embedded catalog only needs simple `msgid`/`msgstr` entries, optional
//! comments and blank separators, multi-line strings, and a minimal header.
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    entries: HashMap<String, String>,
}

impl Catalog {
    /// Catalog compiled into the binary; independent of the current directory.
    pub fn embedded() -> Self {
        Self::parse(include_str!("../../../i18n/en.po"))
    }

    fn parse(text: &str) -> Self {
        let mut out = HashMap::new();
        let mut id = String::new();
        let mut val = String::new();
        let mut field = 0u8;
        let flush = |out: &mut HashMap<String, String>, id: &str, val: &str| {
            if !id.is_empty() {
                out.insert(id.to_string(), val.to_string());
            }
        };
        for raw in text.lines() {
            let line = raw.trim();
            if line.starts_with("msgid \"") {
                if field == 2 {
                    flush(&mut out, &id, &val);
                }
                id = unquote(line);
                val.clear();
                field = 1;
            } else if line.starts_with("msgstr \"") {
                val = unquote(line);
                field = 2;
            } else if line.starts_with('"') && field > 0 {
                let v = unquote(line);
                if field == 1 {
                    id.push_str(&v);
                } else {
                    val.push_str(&v);
                }
            }
        }
        if field == 2 {
            flush(&mut out, &id, &val);
        }
        Self { entries: out }
    }

    pub fn tr(&self, id: &str) -> String {
        self.entries
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_string())
    }
}

fn unquote(line: &str) -> String {
    let s = line.trim();
    let start = s.find('"').map(|i| i + 1).unwrap_or(0);
    let end = s.rfind('"').unwrap_or(s.len());
    if start > end {
        return String::new();
    }
    let mut out = String::new();
    let mut it = s[start..end].chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(x) => {
                    out.push('\\');
                    out.push(x);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn basic_po() {
        let c = Catalog::parse("msgid \"\"\nmsgstr \"\"\n\nmsgid \"Hi\"\nmsgstr \"Hello\"\n");
        assert_eq!(c.tr("Hi"), "Hello");
        assert_eq!(c.tr("Unknown"), "Unknown");
    }
    #[test]
    fn embedded_has_menu_entries() {
        let c = Catalog::embedded();
        assert_eq!(c.tr("menu.file"), "File");
        assert_eq!(c.tr("menu.project"), "Project");
    }
}
