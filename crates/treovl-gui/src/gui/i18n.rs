//! Minimal gettext-style .po loader for GUI strings.
//!
//! The shipped `i18n/en.po` is the single source of truth for user-visible
//! text (including icons/emoji). Slint calls `tr(msgid)` through a callback;
//! the file is read once at startup. Unknown ids return the id itself.
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    entries: HashMap<String, String>,
}

impl Catalog {
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        Self::parse(&text)
    }

    fn parse(text: &str) -> Self {
        let mut out = HashMap::new();
        let mut msgid = String::new();
        let mut msgstr = String::new();
        let mut field = 0u8; // 1 = msgid, 2 = msgstr

        let flush = |out: &mut HashMap<String, String>, id: &str, s: &str| {
            if !id.is_empty() {
                out.insert(id.to_string(), s.to_string());
            }
        };

        for raw in text.lines() {
            let line = raw.trim();
            if line.starts_with("msgid \"") {
                if field == 2 {
                    flush(&mut out, &msgid, &msgstr);
                }
                msgid = unquote(line);
                msgstr.clear();
                field = 1;
            } else if line.starts_with("msgstr \"") {
                msgstr = unquote(line);
                field = 2;
            } else if line.starts_with('"') && field > 0 {
                let v = unquote(line);
                if field == 1 {
                    msgid.push_str(&v);
                } else {
                    msgstr.push_str(&v);
                }
            } else if line.is_empty() && field == 2 {
                flush(&mut out, &msgid, &msgstr);
                msgid.clear();
                msgstr.clear();
                field = 0;
            }
        }
        if field == 2 {
            flush(&mut out, &msgid, &msgstr);
        }
        Self { entries: out }
    }

    pub fn tr(&self, msgid: &str) -> String {
        self.entries
            .get(msgid)
            .cloned()
            .unwrap_or_else(|| msgid.to_string())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn unquote(line: &str) -> String {
    let s = line.trim();
    let start = s.find('"').unwrap_or(0) + 1;
    let end = s.rfind('"').unwrap_or(s.len());
    if start > end {
        return String::new();
    }
    let inner = &s[start..end];
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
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
    fn parses_basic_po() {
        let po = "msgid \"\"\nmsgstr \"\"\n\nmsgid \"Hello\"\nmsgstr \"Hallo\"\n";
        let c = Catalog::parse(po);
        assert_eq!(c.tr("Hello"), "Hallo");
        assert_eq!(c.tr("Unknown"), "Unknown");
    }
}
