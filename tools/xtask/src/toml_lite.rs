// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Minimal strict TOML subset parser for `tools/toolchain-pins.toml` and `kernel/profiles/*.toml`.
//! Keeps `tools/xtask` zero-external-dependency so M0 bootstrap compiles in < 0.3 s.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Val {
    Str(String),
    Int(i64),
    Bool(bool),
    List(Vec<String>),
    InlineTable(BTreeMap<String, Val>),
}

impl Val {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[String]> {
        match self {
            Self::List(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    pub fn as_inline_table(&self) -> Option<&BTreeMap<String, Val>> {
        match self {
            Self::InlineTable(t) => Some(t),
            _ => None,
        }
    }
}

pub type Doc = BTreeMap<String, BTreeMap<String, Val>>;

fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn parse_str(s: &str) -> Result<String, String> {
    let s = s.trim();
    if !(s.starts_with('"') && s.ends_with('"') && s.len() >= 2) {
        return Err(format!("expected quoted string, got {s:?}"));
    }
    // Strict basic-string rules: an unescaped `"` may only appear as the closing
    // delimiter, and only known escapes are accepted — silent pass-through would
    // let a malformed catalogue look like a valid one.
    let interior = &s[1..s.len() - 1];
    let mut out = String::new();
    let mut chars = interior.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('b') => out.push('\u{8}'),
                Some('f') => out.push('\u{c}'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    return Err(format!("unsupported escape `\\{other}` in string {s:?}"));
                }
                None => return Err("dangling escape in string".into()),
            }
        } else if c == '"' {
            return Err(format!("unescaped `\"` inside string {s:?}"));
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

fn split_top_level(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut in_str = false;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '[' | '{' => depth += 1,
            ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let piece = s[start..i].trim();
                if !piece.is_empty() {
                    parts.push(piece);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    let tail = s[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn parse_val(raw: &str) -> Result<Val, String> {
    let s = raw.trim();
    if s == "true" {
        return Ok(Val::Bool(true));
    }
    if s == "false" {
        return Ok(Val::Bool(false));
    }
    if s.starts_with('"') {
        return Ok(Val::Str(parse_str(s)?));
    }
    if s.starts_with('[') && s.ends_with(']') {
        let inner = s[1..s.len() - 1].trim();
        let mut items = Vec::new();
        if !inner.is_empty() {
            for item in split_top_level(inner) {
                items.push(parse_str(item)?);
            }
        }
        return Ok(Val::List(items));
    }
    if s.starts_with('{') && s.ends_with('}') {
        let inner = s[1..s.len() - 1].trim();
        let mut map = BTreeMap::new();
        if !inner.is_empty() {
            for pair in split_top_level(inner) {
                let (k, v) = pair
                    .split_once('=')
                    .ok_or_else(|| format!("bad inline table entry: {pair:?}"))?;
                map.insert(k.trim().to_string(), parse_val(v)?);
            }
        }
        return Ok(Val::InlineTable(map));
    }
    let cleaned = s.replace('_', "");
    if let Ok(n) = cleaned.parse::<i64>() {
        return Ok(Val::Int(n));
    }
    Err(format!("unsupported TOML value: {s:?}"))
}

pub fn parse(input: &str) -> Result<Doc, String> {
    let mut doc: Doc = BTreeMap::new();
    let mut section = String::new();
    for (lineno, raw_line) in input.lines().enumerate() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            if section.is_empty() {
                return Err(format!("line {}: empty section name `[]`", lineno + 1));
            }
            if section.contains('[') || section.contains(']') {
                return Err(format!(
                    "line {}: nested brackets in section name [{section}]",
                    lineno + 1
                ));
            }
            if doc.contains_key(&section) {
                return Err(format!(
                    "line {}: duplicate section [{section}]",
                    lineno + 1
                ));
            }
            doc.insert(section.clone(), BTreeMap::new());
            continue;
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| format!("line {}: expected key = value", lineno + 1))?;
        let key = k.trim().to_string();
        let val = parse_val(v).map_err(|e| format!("line {}: {e}", lineno + 1))?;
        let table = doc.entry(section.clone()).or_default();
        if table.contains_key(&key) {
            return Err(format!(
                "line {}: duplicate key `{key}` in [{section}]",
                lineno + 1
            ));
        }
        table.insert(key, val);
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_lists_and_inline_tables() {
        let src = r#"
# comment
[profile]
name = "desktop"
iommu = "required" # trailing comment
smp = { max_cpus = 256 }
huge_pages = ["2M", "1G"]

[features]
pager = true
"#;
        let doc = parse(src).unwrap();
        assert_eq!(doc["profile"]["name"].as_str(), Some("desktop"));
        assert_eq!(
            doc["profile"]["huge_pages"].as_list(),
            Some(&["2M".into(), "1G".into()][..])
        );
        let smp = doc["profile"]["smp"].as_inline_table().unwrap();
        assert_eq!(smp["max_cpus"].as_int(), Some(256));
        assert_eq!(doc["features"]["pager"].as_bool(), Some(true));
    }

    #[test]
    fn rejects_duplicate_sections_and_keys() {
        let dup_sec = "[a]\nx = 1\n[a]\ny = 2\n";
        assert!(parse(dup_sec).unwrap_err().contains("duplicate section"));

        let dup_key = "[a]\nx = 1\nx = 2\n";
        assert!(parse(dup_key).unwrap_err().contains("duplicate key"));
    }

    #[test]
    fn rejects_malformed_sections_and_strings() {
        // Empty section header must be rejected, not inserted under "".
        assert!(
            parse("[]\nx = 1\n")
                .unwrap_err()
                .contains("empty section name")
        );

        // Nested brackets in a section name must be rejected.
        assert!(
            parse("[a[b]\nx = 1\n")
                .unwrap_err()
                .contains("nested brackets in section name")
        );

        // Unescaped interior quotes must be rejected, not silently joined.
        let bad = "[a]\nname = \"x\" junk \"y\"\n";
        assert!(parse(bad).unwrap_err().contains("unescaped"));

        // Unknown escapes must be rejected instead of passing the letter through.
        let unknown_esc = "[a]\nname = \"bad\\qescape\"\n";
        assert!(
            parse(unknown_esc)
                .unwrap_err()
                .contains("unsupported escape")
        );

        // Dangling escape stays rejected.
        assert!(parse("[a]\nname = \"oops\\\"\n").is_err());
    }

    #[test]
    fn accepts_known_escapes_and_empty_string() {
        let doc = parse("[a]\nname = \"line\\ntab\\tquote\\\"back\\\\\"\nempty = \"\"\n").unwrap();
        assert_eq!(doc["a"]["name"].as_str(), Some("line\ntab\tquote\"back\\"));
        assert_eq!(doc["a"]["empty"].as_str(), Some(""));
    }
}
