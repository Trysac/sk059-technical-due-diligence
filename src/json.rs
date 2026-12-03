//! Minimal deterministic JSON writer.

pub enum Json {
    Bool(bool),
    Int(i64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(&'static str, Json)>),
}

fn pad(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let n = u32::from(c);
                out.push_str("\\u00");
                out.push(char::from_digit(n / 16, 16).unwrap_or('0'));
                out.push(char::from_digit(n % 16, 16).unwrap_or('0'));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

impl Json {
    pub fn num<T: TryInto<i64>>(v: T) -> Json {
        Json::Int(v.try_into().unwrap_or(i64::MAX))
    }

    pub fn s(v: &str) -> Json {
        Json::Str(v.to_string())
    }

    /// Plain text of a scalar value (empty for arrays and objects).
    pub fn text(&self) -> String {
        match self {
            Json::Bool(b) => b.to_string(),
            Json::Int(i) => i.to_string(),
            Json::Str(s) => s.clone(),
            _ => String::new(),
        }
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0);
        out.push('\n');
        out
    }

    fn write(&self, out: &mut String, depth: usize) {
        match self {
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Int(i) => out.push_str(&i.to_string()),
            Json::Str(s) => quote(s, out),
            Json::Arr(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push_str("[\n");
                for (i, item) in items.iter().enumerate() {
                    pad(out, depth + 1);
                    item.write(out, depth + 1);
                    if i + 1 < items.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                pad(out, depth);
                out.push(']');
            }
            Json::Obj(fields) => {
                if fields.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push_str("{\n");
                for (i, (key, value)) in fields.iter().enumerate() {
                    pad(out, depth + 1);
                    quote(key, out);
                    out.push_str(": ");
                    value.write(out, depth + 1);
                    if i + 1 < fields.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                pad(out, depth);
                out.push('}');
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Json;

    #[test]
    fn renders_and_escapes() {
        let v = Json::Obj(vec![
            ("a", Json::num(1usize)),
            ("b", Json::Arr(vec![Json::s("x\"y\n"), Json::s("\u{1}")])),
            ("e", Json::Arr(vec![])),
            ("o", Json::Obj(vec![])),
            ("t", Json::Bool(true)),
        ]);
        let out = v.render();
        assert!(out.contains(r#""a": 1,"#));
        assert!(out.contains(r#""x\"y\n""#));
        assert!(out.contains(r"\u0001"));
        assert!(out.contains(r#""e": []"#));
        assert!(out.contains(r#""o": {}"#));
        assert!(out.ends_with("}\n"));
        assert_eq!(Json::render(&Json::s("a\\b\r\t")), "\"a\\\\b\\r\\t\"\n");
    }

    #[test]
    fn text_of_scalars() {
        assert_eq!(Json::Bool(true).text(), "true");
        assert_eq!(Json::Int(-5).text(), "-5");
        assert_eq!(Json::s("x").text(), "x");
        assert_eq!(Json::Arr(vec![]).text(), "");
        assert!(matches!(Json::num(u64::MAX), Json::Int(i64::MAX)));
    }
}
