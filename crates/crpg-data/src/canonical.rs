//! Integer-only canonical JSON with duplicate-key rejection.
//!
//! Besides the document reader (`parse`, reachable through `read_document`),
//! this module exposes [`parse_json`], the public strict scanner a plan is read
//! through (T103a). It is a separate reader on purpose: it keeps a fraction
//! literal as exact source text instead of handing it to `serde_json` as an
//! `f64`, and it never changes how a document is read.

use crate::{error::malformed, DataError};
use serde::{
    de::{self, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use serde_json::Value;
use std::{collections::BTreeMap, fmt};

struct StrictValue(Value);

impl<'de> Deserialize<'de> for StrictValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct IntegerJson;
        impl<'de> Visitor<'de> for IntegerJson {
            type Value = StrictValue;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON containing only integer numbers and unique object keys")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Self::Value, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(StrictValue(v.into()))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(StrictValue(Value::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(StrictValue(value)) = seq.next_element()? {
                    values.push(value);
                }
                Ok(StrictValue(Value::Array(values)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut values = BTreeMap::new();
                while let Some(key) = map.next_key::<String>()? {
                    if values.contains_key(&key) {
                        return Err(de::Error::custom(format!("duplicate key {key:?}")));
                    }
                    let StrictValue(value) = map.next_value()?;
                    values.insert(key, value);
                }
                // Insertion is lexical even if preserve_order is feature-unified.
                Ok(StrictValue(Value::Object(values.into_iter().collect())))
            }
        }
        deserializer.deserialize_any(IntegerJson)
    }
}

pub(crate) fn parse(bytes: &[u8]) -> Result<Value, DataError> {
    let text = std::str::from_utf8(bytes).map_err(malformed)?;
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let StrictValue(value) = StrictValue::deserialize(&mut deserializer).map_err(malformed)?;
    deserializer.end().map_err(malformed)?;
    Ok(value)
}

/// Encodes integer JSON with recursive lexical keys, ordered arrays and one LF.
///
/// This encoding utility accepts any JSON root; document validation is separate.
pub fn canonical_json<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, DataError> {
    let raw = serde_json::to_vec(value).map_err(malformed)?;
    let ordered = parse(&raw)?;
    let mut bytes = serde_json::to_vec_pretty(&ordered).map_err(malformed)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// One JSON value read by [`parse_json`]: the document reader's strictness
/// (unique object keys, no exponent, no negative zero, integers within `i64`
/// or `u64`), plus a number with a fraction kept as its source text.
/// [`canonical_json`] writes it; documents never contain a `Decimal`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum JsonValue {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// An integer that fits `i64`; reading always picks this for such a value.
    Integer(i64),
    /// An integer above `i64::MAX`.
    Unsigned(u64),
    /// A number written with a fraction and no exponent, exactly as written:
    /// `-?(0|[1-9][0-9]*)\.[0-9]+`, not negative zero (`10.0` stays `"10.0"`,
    /// never becomes the integer 10). Never read through a float. Serializes
    /// as a string, so [`canonical_json`] writes it as `"1.5"`.
    Decimal(String),
    /// A string.
    Text(String),
    /// An array, in order.
    List(Vec<JsonValue>),
    /// An object, keys in lexical order.
    Map(std::collections::BTreeMap<String, JsonValue>),
}

/// Reads UTF-8 JSON text with a strict hand-written scanner (Reading 27). An
/// exponent number, negative zero, an integer outside `i64`/`u64`, a
/// malformed number, a repeated key, nesting deeper than 127, trailing text or
/// invalid UTF-8 is `DataError::Malformed { path: None, message }` with the
/// B-A1 message. A number with a fraction is `JsonValue::Decimal`. The
/// document reader is a separate function and still refuses `1.5`.
pub fn parse_json(bytes: &[u8]) -> Result<JsonValue, DataError> {
    let text = std::str::from_utf8(bytes).map_err(malformed)?;
    let mut scanner = Scanner {
        text,
        bytes: text.as_bytes(),
        pos: 0,
    };
    let value = scanner.value(0)?;
    scanner.skip_whitespace();
    if scanner.pos != scanner.bytes.len() {
        return Err(scanner.here("trailing characters"));
    }
    Ok(value)
}

/// Byte-offset cursor over validated UTF-8, as deep as the open containers.
struct Scanner<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn at(&self, message: &str, offset: usize) -> DataError {
        malformed(format!("{message} at byte {offset}"))
    }

    fn here(&self, message: &str) -> DataError {
        self.at(message, self.pos)
    }

    fn unexpected_end(&self) -> DataError {
        self.at("unexpected end of input", self.bytes.len())
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    /// Reads one value; `depth` counts the containers already open around it.
    fn value(&mut self, depth: usize) -> Result<JsonValue, DataError> {
        self.skip_whitespace();
        let byte = match self.peek() {
            Some(byte) => byte,
            None => return Err(self.unexpected_end()),
        };
        match byte {
            b'{' => self.object(depth),
            b'[' => self.list(depth),
            b'"' => Ok(JsonValue::Text(self.string()?)),
            b't' => self.literal(b"true", JsonValue::Bool(true)),
            b'f' => self.literal(b"false", JsonValue::Bool(false)),
            b'n' => self.literal(b"null", JsonValue::Null),
            b'-' | b'0'..=b'9' => self.number(),
            _ => Err(self.here("expected a value")),
        }
    }

    fn literal(&mut self, word: &[u8], value: JsonValue) -> Result<JsonValue, DataError> {
        for &expected in word {
            match self.peek() {
                Some(byte) if byte == expected => self.pos += 1,
                Some(_) => return Err(self.here("expected a value")),
                None => return Err(self.unexpected_end()),
            }
        }
        Ok(value)
    }

    fn object(&mut self, depth: usize) -> Result<JsonValue, DataError> {
        let open = self.pos;
        if depth == 127 {
            return Err(self.at("nesting deeper than 127", open));
        }
        self.pos += 1;
        let mut map = std::collections::BTreeMap::new();
        self.skip_whitespace();
        match self.peek() {
            None => return Err(self.unexpected_end()),
            Some(b'}') => {
                self.pos += 1;
                return Ok(JsonValue::Map(map));
            }
            Some(_) => {}
        }
        loop {
            self.skip_whitespace();
            let quote = self.pos;
            match self.peek() {
                None => return Err(self.unexpected_end()),
                Some(b'"') => {}
                Some(_) => return Err(self.here("expected a string key")),
            }
            let key = self.string()?;
            if map.contains_key(&key) {
                return Err(self.at(&format!("duplicate key {key:?}"), quote));
            }
            self.skip_whitespace();
            match self.peek() {
                None => return Err(self.unexpected_end()),
                Some(b':') => self.pos += 1,
                Some(_) => return Err(self.here("expected :")),
            }
            let value = self.value(depth + 1)?;
            map.insert(key, value);
            self.skip_whitespace();
            match self.peek() {
                None => return Err(self.unexpected_end()),
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Map(map));
                }
                Some(_) => return Err(self.here("expected , or }")),
            }
        }
    }

    fn list(&mut self, depth: usize) -> Result<JsonValue, DataError> {
        let open = self.pos;
        if depth == 127 {
            return Err(self.at("nesting deeper than 127", open));
        }
        self.pos += 1;
        let mut values = Vec::new();
        self.skip_whitespace();
        match self.peek() {
            None => return Err(self.unexpected_end()),
            Some(b']') => {
                self.pos += 1;
                return Ok(JsonValue::List(values));
            }
            Some(_) => {}
        }
        loop {
            values.push(self.value(depth + 1)?);
            self.skip_whitespace();
            match self.peek() {
                None => return Err(self.unexpected_end()),
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::List(values));
                }
                Some(_) => return Err(self.here("expected , or ]")),
            }
        }
    }

    fn string(&mut self) -> Result<String, DataError> {
        self.pos += 1; // the opening quote
        let mut out = String::new();
        loop {
            let byte = match self.peek() {
                Some(byte) => byte,
                None => return Err(self.unexpected_end()),
            };
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    let escape = self.pos;
                    self.pos += 1;
                    self.escape(escape, &mut out)?;
                }
                0x00..=0x1f => return Err(self.here("control character in string")),
                _ => {
                    let ch = self.text[self.pos..].chars().next().expect("valid utf-8");
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    /// Reads one escape body after its backslash, at byte `escape`.
    fn escape(&mut self, escape: usize, out: &mut String) -> Result<(), DataError> {
        let code = match self.peek() {
            Some(code) => code,
            None => return Err(self.unexpected_end()),
        };
        self.pos += 1;
        match code {
            b'"' => out.push('"'),
            b'\\' => out.push('\\'),
            b'/' => out.push('/'),
            b'b' => out.push('\u{0008}'),
            b'f' => out.push('\u{000c}'),
            b'n' => out.push('\n'),
            b'r' => out.push('\r'),
            b't' => out.push('\t'),
            b'u' => {
                let first = self.hex4(escape)?;
                if (0xd800..=0xdbff).contains(&first) {
                    if self.peek() != Some(b'\\') {
                        return Err(self.at("lone surrogate", escape));
                    }
                    self.pos += 1;
                    if self.peek() != Some(b'u') {
                        return Err(self.at("lone surrogate", escape));
                    }
                    self.pos += 1;
                    let second = self.hex4(escape)?;
                    if !(0xdc00..=0xdfff).contains(&second) {
                        return Err(self.at("lone surrogate", escape));
                    }
                    let joined = 0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00);
                    out.push(char::from_u32(joined).expect("valid scalar value"));
                } else if (0xdc00..=0xdfff).contains(&first) {
                    return Err(self.at("lone surrogate", escape));
                } else {
                    out.push(char::from_u32(first).expect("valid scalar value"));
                }
            }
            _ => return Err(self.at("invalid string escape", escape)),
        }
        Ok(())
    }

    fn hex4(&mut self, escape: usize) -> Result<u32, DataError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let digit = match self.peek() {
                Some(digit) => digit,
                None => return Err(self.unexpected_end()),
            };
            let nibble = match digit {
                b'0'..=b'9' => digit - b'0',
                b'a'..=b'f' => digit - b'a' + 10,
                b'A'..=b'F' => digit - b'A' + 10,
                _ => return Err(self.at("invalid string escape", escape)),
            };
            value = value * 16 + u32::from(nibble);
            self.pos += 1;
        }
        Ok(value)
    }

    /// Reads one number literal without ever converting it through a float.
    fn number(&mut self) -> Result<JsonValue, DataError> {
        let start = self.pos;
        let negative = self.peek() == Some(b'-');
        if negative {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.at("invalid number", start));
                }
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.at("invalid number", start)),
        }
        let mut fraction = false;
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let digits = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == digits {
                return Err(self.at("invalid number", start));
            }
            fraction = true;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            return Err(self.at("number with an exponent", start));
        }
        let text = &self.text[start..self.pos];
        if negative && text[1..].bytes().all(|byte| byte == b'0' || byte == b'.') {
            return Err(self.at("negative zero", start));
        }
        if fraction {
            return Ok(JsonValue::Decimal(text.to_string()));
        }
        match text.parse::<i64>() {
            Ok(value) => Ok(JsonValue::Integer(value)),
            Err(_) if !negative => match text.parse::<u64>() {
                Ok(value) => Ok(JsonValue::Unsigned(value)),
                Err(_) => Err(self.at("integer out of range", start)),
            },
            Err(_) => Err(self.at("integer out of range", start)),
        }
    }
}
