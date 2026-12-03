//! Secret patterns loaded from the data file `patterns.yaml` (data only, never executed).

use crate::Error;

const DATA: &str = include_str!("patterns.yaml");

#[derive(Debug, Default, Clone)]
pub struct Patterns {
    pub file_names: Vec<String>,
    pub suffixes: Vec<String>,
    pub contains: Vec<String>,
    pub tokens: Vec<(String, usize)>,
}

pub fn builtin() -> Patterns {
    parse(DATA).unwrap_or_default()
}

fn bad(msg: &str) -> Error {
    Error::Data(msg.to_string())
}

fn unquote(s: &str) -> String {
    s.strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .unwrap_or(s)
        .to_string()
}

pub fn parse(text: &str) -> Result<Patterns, Error> {
    let mut p = Patterns::default();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(item) = line.strip_prefix("- ") {
            let v = unquote(item.trim());
            match section.as_str() {
                "file_names" => p.file_names.push(v),
                "suffixes" => p.suffixes.push(v),
                "contains" => p.contains.push(v),
                "tokens" => {
                    let (prefix, len) = v
                        .split_once(' ')
                        .ok_or_else(|| bad("token needs a length"))?;
                    let n = len
                        .trim()
                        .parse::<usize>()
                        .map_err(|_| bad("token length must be a number"))?;
                    p.tokens.push((prefix.to_string(), n));
                }
                _ => return Err(bad("item outside a known section")),
            }
        } else if let Some(name) = line.strip_suffix(':') {
            section = name.to_string();
        } else {
            return Err(bad("unrecognised line"));
        }
    }
    Ok(p)
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

fn token_hit(line: &str, prefix: &str, min: usize) -> bool {
    line.match_indices(prefix).any(|(i, _)| {
        let boundary = line[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !is_token_char(c));
        boundary && line[i..].chars().take_while(|c| is_token_char(*c)).count() >= min
    })
}

impl Patterns {
    /// True when the lower-cased file name looks like a secret-bearing file.
    pub fn path_matches(&self, name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        self.file_names.contains(&lower)
            || self.suffixes.iter().any(|s| lower.ends_with(s.as_str()))
    }

    /// True when any line of the text holds a secret-like value.
    pub fn content_matches(&self, text: &str) -> bool {
        text.lines().any(|line| {
            self.contains.iter().any(|c| line.contains(c.as_str()))
                || self.tokens.iter().any(|(p, n)| token_hit(line, p, *n))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const SAMPLE: &str = concat!("AKIA", "IOSFODNN7EXAMPLE"); // inert sample, never used

    #[test]
    fn builtin_loads() {
        let p = builtin();
        assert_ne!(p.file_names.len(), 0);
        assert_ne!(p.suffixes.len(), 0);
        assert_ne!(p.contains.len(), 0);
        assert_ne!(p.tokens.len(), 0);
    }

    #[test]
    fn path_names() {
        let p = builtin();
        assert!(p.path_matches(".env"));
        assert!(p.path_matches("server.PEM"));
        assert!(!p.path_matches(".env.example"));
        assert!(!p.path_matches("keyboard.rs"));
    }

    #[test]
    fn token_boundaries() {
        let p = builtin();
        assert!(p.content_matches(&format!("key = {SAMPLE}")));
        assert!(p.content_matches(&format!("\"{SAMPLE}\"")));
        assert!(!p.content_matches("AKIAshort"));
        assert!(!p.content_matches(&format!("x{SAMPLE}")));
        assert!(p.content_matches(concat!("-----BEGIN RSA ", "PRIVATE KEY-----")));
    }

    #[test]
    fn parse_errors() {
        assert!(parse("- orphan").is_err());
        assert!(parse("tokens:\n- AKIA").is_err());
        assert!(parse("tokens:\n- AKIA x").is_err());
        assert!(parse("bogus").is_err());
        let ok = parse("suffixes:\n  - \".x\"").unwrap();
        assert_eq!(ok.suffixes, vec![".x".to_string()]);
    }

    proptest! {
        #[test]
        fn matching_never_panics(s in "\\PC*") {
            let p = builtin();
            let _ = p.content_matches(&s);
            let _ = p.path_matches(&s);
        }
    }
}
