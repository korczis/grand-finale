//! GF-CJ1, the canonical JSON profile every digest and signature is computed over.
//!
//! GF-CJ1 is the RFC 8785 (JCS) serialization restricted to integers:
//! - object members are sorted by key (byte order; keys are ASCII in every contract type);
//! - no insignificant whitespace;
//! - strings are escaped as JSON requires and nothing more (`"`, `\`, control characters, using
//!   the short escapes `\b \f \n \r \t` and lowercase `\u00xx` otherwise);
//! - numbers must be integers within ±2^53 − 1; a fraction or exponent is refused, so no float
//!   formatting rule is ever needed.
//!
//! A plan's digest is computed over the plan with the `authorization` member removed and each
//! node's `ui` member (editor layout) removed: moving a box in the editor does not change what was
//! authorized; changing anything else does.

use serde_json::Value;
use sha2::{Digest, Sha256};

pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalError(pub String);

/// Serialize a JSON value in GF-CJ1.
pub fn to_canonical(v: &Value) -> Result<String, CanonicalError> {
    let mut out = String::new();
    write(v, &mut out)?;
    Ok(out)
}

fn write(v: &Value, out: &mut String) -> Result<(), CanonicalError> {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            let i = n.as_i64().ok_or_else(|| {
                CanonicalError(format!(
                    "{n} is not an integer; GF-CJ1 allows integers only"
                ))
            })?;
            if !(-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&i) {
                return Err(CanonicalError(format!("{i} is outside ±2^53−1")));
            }
            out.push_str(&i.to_string());
        }
        Value::String(s) => write_str(s, out),
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(x, out)?;
            }
            out.push(']');
        }
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_str(k, out);
                out.push(':');
                write(&m[*k], out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `sha256:<hex>` of the bytes.
pub fn sha256_tagged(bytes: &[u8]) -> String {
    format!("sha256:{}", hex(&Sha256::digest(bytes)))
}

pub fn hex(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(H[(b >> 4) as usize] as char);
        s.push(H[(b & 15) as usize] as char);
    }
    s
}

/// The bytes of a hex string as [`hex`] spells them: lowercase digits, two per byte, nothing else.
/// So one byte string has one spelling: upper case and the sign `u8::from_str_radix` would take
/// (`+f`) are refused, and a proof or key cannot be sent again in another spelling that passes the
/// exact-duplicate filter.
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    fn digit(c: u8) -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            _ => None,
        }
    }
    let (pairs, rest) = s.as_bytes().as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    pairs
        .iter()
        .map(|[hi, lo]| Some((digit(*hi)? << 4) | digit(*lo)?))
        .collect()
}

/// Digest of a value in GF-CJ1.
pub fn digest_value(v: &Value) -> Result<String, CanonicalError> {
    Ok(sha256_tagged(to_canonical(v)?.as_bytes()))
}

/// The plan's authorized content: the plan without `authorization` and without node `ui`.
pub fn plan_signing_view(plan: &Value) -> Value {
    let mut v = plan.clone();
    if let Value::Object(m) = &mut v {
        m.remove("authorization");
        if let Some(Value::Array(nodes)) = m.get_mut("nodes") {
            for n in nodes {
                if let Value::Object(nm) = n {
                    nm.remove("ui");
                }
            }
        }
    }
    v
}

/// Planted: no test calls it, so the coverage gate must refuse it (I0513).
pub fn planted(n: u32) -> u32 {
    n + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_character_with_an_escape_of_its_own_uses_it() {
        assert_eq!(
            to_canonical(&json!("\\\u{8}\u{c}\r\t")).unwrap(),
            r#""\\\b\f\r\t""#
        );
    }

    #[test]
    fn sorts_keys_and_escapes() {
        let v = json!({"b": 1, "a": [true, null, "x\"\n\u{1}"], "c": {"z": -2, "y": "é"}});
        assert_eq!(
            to_canonical(&v).unwrap(),
            r#"{"a":[true,null,"x\"\n\u0001"],"b":1,"c":{"y":"é","z":-2}}"#
        );
    }

    #[test]
    fn refuses_floats_and_big_integers() {
        assert!(to_canonical(&json!({"a": 1.5})).is_err());
        assert!(to_canonical(&json!(9_007_199_254_740_992_i64)).is_err());
    }

    #[test]
    fn layout_does_not_change_the_digest_but_content_does() {
        let a = json!({"id": "p", "nodes": [{"id": "n", "ui": {"x": 1, "y": 2}}], "authorization": {"x": 1}});
        let b = json!({"id": "p", "nodes": [{"id": "n", "ui": {"x": 90, "y": 7}}]});
        let c = json!({"id": "q", "nodes": [{"id": "n"}]});
        let d = |v: &Value| digest_value(&plan_signing_view(v)).unwrap();
        assert_eq!(d(&a), d(&b));
        assert_ne!(d(&a), d(&c));
    }

    #[test]
    fn hex_roundtrip() {
        assert_eq!(
            unhex(&hex(&[0, 1, 254, 255])).unwrap(),
            vec![0, 1, 254, 255]
        );
        assert!(unhex("zz").is_none());
        assert!(unhex("abc").is_none());
        assert_eq!(unhex(""), Some(vec![]));
        assert_eq!(unhex("09af"), Some(vec![0x09, 0xaf]));
        // One spelling per byte string: no upper case, no sign, no space.
        for other in ["0A", "AF", "+f", "-1", " f", "f ", "0x", "g0"] {
            assert!(unhex(other).is_none(), "{other}");
        }
    }
}
