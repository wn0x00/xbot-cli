//! Raw-token-preserving JSON scanner & AST used by the flow parameter engine.
use crate::runtime::{BackendError, Res};

const MAX_JSON_DEPTH: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RawJson {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<RawJson>),
    Object(Vec<(String, RawJson)>),
}

impl RawJson {
    pub(crate) fn as_object(&self) -> Option<&[(String, RawJson)]> {
        match self {
            RawJson::Object(entries) => Some(entries),
            _ => None,
        }
    }

    fn get(&self, key: &str) -> Option<&RawJson> {
        self.as_object()?
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    pub(crate) fn get_req_str(&self, key: &str) -> Res<&str> {
        match self.get(key) {
            Some(RawJson::String(s)) => Ok(s.as_str()),
            _ => Err(BackendError::new(
                "BAD_INPUT",
                format!("{key} must be a string."),
            )),
        }
    }

    pub(crate) fn get_nonempty_str(&self, key: &str) -> Res<&str> {
        let value = self.get_req_str(key)?;
        if value.trim().is_empty() {
            return Err(BackendError::new(
                "BAD_INPUT",
                format!("{key} cannot be empty."),
            ));
        }
        Ok(value)
    }

    pub(crate) fn get_opt_str(&self, key: &str) -> Res<Option<&str>> {
        match self.get(key) {
            None | Some(RawJson::Null) => Ok(None),
            Some(RawJson::String(s)) => Ok(Some(s.as_str())),
            _ => Err(BackendError::new(
                "BAD_INPUT",
                format!("{key} must be a string."),
            )),
        }
    }

    pub(crate) fn set_key(&mut self, key: &str, value: RawJson) {
        let RawJson::Object(entries) = self else {
            return;
        };
        if let Some((_, existing)) = entries.iter_mut().find(|(k, _)| k == key) {
            *existing = value;
        } else {
            entries.push((key.to_owned(), value));
        }
    }

    pub(crate) fn write_pretty(&self, out: &mut String, depth: usize, newline: &str) {
        match self {
            RawJson::Null => out.push_str("null"),
            RawJson::Bool(true) => out.push_str("true"),
            RawJson::Bool(false) => out.push_str("false"),
            RawJson::Number(raw) => out.push_str(raw),
            RawJson::String(s) => write_json_string(out, s),
            RawJson::Array(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push('[');
                let child_indent = 2 + (depth + 1) * 2;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(newline);
                    push_spaces(out, child_indent);
                    item.write_pretty(out, depth + 1, newline);
                }
                out.push_str(newline);
                push_spaces(out, 2 + depth * 2);
                out.push(']');
            }
            RawJson::Object(entries) => {
                if entries.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push('{');
                let child_indent = 2 + (depth + 1) * 2;
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(newline);
                    push_spaces(out, child_indent);
                    write_json_string(out, k);
                    out.push_str(": ");
                    v.write_pretty(out, depth + 1, newline);
                }
                out.push_str(newline);
                push_spaces(out, 2 + depth * 2);
                out.push('}');
            }
        }
    }
}

fn push_spaces(out: &mut String, count: usize) {
    for _ in 0..count {
        out.push(' ');
    }
}

fn write_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct JsonScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonScanner<'a> {
    fn new(bytes: &'a [u8]) -> Res<Self> {
        let bom = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };
        // Validate strict UTF-8 up front so all string slices are guaranteed valid UTF-8.
        std::str::from_utf8(&bytes[bom..])
            .map_err(|_| BackendError::new("BAD_JSON", "Invalid UTF-8 in JSON file."))?;
        Ok(Self { bytes, pos: bom })
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect_byte(&mut self, expected: u8) -> Res<()> {
        if self.peek() == Some(expected) {
            self.pos += 1;
            Ok(())
        } else {
            Err(BackendError::new("BAD_JSON", "Unexpected JSON token."))
        }
    }

    fn read_hex4(&mut self) -> Res<u16> {
        let slice = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| BackendError::new("BAD_JSON", "Truncated \\u escape."))?;
        let text = std::str::from_utf8(slice)
            .map_err(|_| BackendError::new("BAD_JSON", "Invalid \\u escape."))?;
        let val = u16::from_str_radix(text, 16)
            .map_err(|_| BackendError::new("BAD_JSON", "Invalid hex in \\u escape."))?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_string(&mut self) -> Res<String> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        let mut chunk_start = self.pos;
        while let Some(&b) = self.bytes.get(self.pos) {
            if b == b'"' {
                out.push_str(std::str::from_utf8(&self.bytes[chunk_start..self.pos]).unwrap());
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                out.push_str(std::str::from_utf8(&self.bytes[chunk_start..self.pos]).unwrap());
                self.pos += 1;
                let esc = self
                    .bytes
                    .get(self.pos)
                    .copied()
                    .ok_or_else(|| BackendError::new("BAD_JSON", "Unterminated escape."))?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let first = self.read_hex4()?;
                        if (0xD800..=0xDBFF).contains(&first) {
                            if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                return Err(BackendError::new(
                                    "BAD_JSON",
                                    "Missing low surrogate in JSON string.",
                                ));
                            }
                            self.pos += 2;
                            let second = self.read_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&second) {
                                return Err(BackendError::new(
                                    "BAD_JSON",
                                    "Invalid low surrogate in JSON string.",
                                ));
                            }
                            let cp = 0x10000
                                + (((first as u32) - 0xD800) << 10)
                                + ((second as u32) - 0xDC00);
                            let ch = char::from_u32(cp).ok_or_else(|| {
                                BackendError::new("BAD_JSON", "Invalid surrogate.")
                            })?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&first) {
                            return Err(BackendError::new(
                                "BAD_JSON",
                                "Unpaired low surrogate in JSON string.",
                            ));
                        } else {
                            let ch = char::from_u32(first as u32).ok_or_else(|| {
                                BackendError::new("BAD_JSON", "Invalid codepoint.")
                            })?;
                            out.push(ch);
                        }
                    }
                    _ => {
                        return Err(BackendError::new(
                            "BAD_JSON",
                            "Invalid escape sequence in JSON string.",
                        ))
                    }
                }
                chunk_start = self.pos;
            } else if b < 0x20 {
                return Err(BackendError::new(
                    "BAD_JSON",
                    "Unescaped control character in JSON string.",
                ));
            } else {
                self.pos += 1;
            }
        }
        Err(BackendError::new("BAD_JSON", "Unterminated JSON string."))
    }

    fn scan_number(&mut self) -> Res<&'a str> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(BackendError::new("BAD_JSON", "Invalid JSON number.")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(BackendError::new("BAD_JSON", "Invalid JSON fraction."));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(BackendError::new("BAD_JSON", "Invalid JSON exponent."));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        Ok(std::str::from_utf8(&self.bytes[start..self.pos]).unwrap())
    }

    fn skip_literal(&mut self, literal: &[u8]) -> Res<()> {
        if self.bytes.get(self.pos..self.pos + literal.len()) == Some(literal) {
            self.pos += literal.len();
            Ok(())
        } else {
            Err(BackendError::new("BAD_JSON", "Invalid JSON literal."))
        }
    }

    fn skip_value(&mut self, depth: usize) -> Res<()> {
        if depth > MAX_JSON_DEPTH {
            return Err(BackendError::new(
                "BAD_JSON",
                "JSON nesting depth exceeded.",
            ));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'"') => {
                let _ = self.parse_string()?;
                Ok(())
            }
            Some(b'-' | b'0'..=b'9') => {
                let _ = self.scan_number()?;
                Ok(())
            }
            Some(b't') => self.skip_literal(b"true"),
            Some(b'f') => self.skip_literal(b"false"),
            Some(b'n') => self.skip_literal(b"null"),
            Some(b'[') => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.skip_value(depth + 1)?;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => return Err(BackendError::new("BAD_JSON", "Malformed JSON array.")),
                    }
                }
            }
            Some(b'{') => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.skip_ws();
                    let _ = self.parse_string()?;
                    self.skip_ws();
                    self.expect_byte(b':')?;
                    self.skip_value(depth + 1)?;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            return Ok(());
                        }
                        _ => return Err(BackendError::new("BAD_JSON", "Malformed JSON object.")),
                    }
                }
            }
            _ => Err(BackendError::new("BAD_JSON", "Unexpected JSON value.")),
        }
    }

    fn parse_value(&mut self, depth: usize) -> Res<RawJson> {
        if depth > MAX_JSON_DEPTH {
            return Err(BackendError::new(
                "BAD_JSON",
                "JSON nesting depth exceeded.",
            ));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'"') => Ok(RawJson::String(self.parse_string()?)),
            Some(b'-' | b'0'..=b'9') => Ok(RawJson::Number(self.scan_number()?.to_owned())),
            Some(b't') => {
                self.skip_literal(b"true")?;
                Ok(RawJson::Bool(true))
            }
            Some(b'f') => {
                self.skip_literal(b"false")?;
                Ok(RawJson::Bool(false))
            }
            Some(b'n') => {
                self.skip_literal(b"null")?;
                Ok(RawJson::Null)
            }
            Some(b'[') => {
                self.pos += 1;
                self.skip_ws();
                let mut items = Vec::new();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(RawJson::Array(items));
                }
                loop {
                    items.push(self.parse_value(depth + 1)?);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            return Ok(RawJson::Array(items));
                        }
                        _ => return Err(BackendError::new("BAD_JSON", "Malformed JSON array.")),
                    }
                }
            }
            Some(b'{') => {
                self.pos += 1;
                self.skip_ws();
                let mut entries = Vec::new();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Ok(RawJson::Object(entries));
                }
                loop {
                    self.skip_ws();
                    let key = self.parse_string()?;
                    self.skip_ws();
                    self.expect_byte(b':')?;
                    let val = self.parse_value(depth + 1)?;
                    entries.push((key, val));
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            return Ok(RawJson::Object(entries));
                        }
                        _ => return Err(BackendError::new("BAD_JSON", "Malformed JSON object.")),
                    }
                }
            }
            _ => Err(BackendError::new("BAD_JSON", "Unexpected JSON value.")),
        }
    }
}

pub(crate) struct ScannedFlow {
    pub(crate) kind: Option<String>,
    pub(crate) blocks_is_array: bool,
    pub(crate) parameters: Vec<RawJson>,
    pub(crate) parameters_range: (usize, usize),
}

pub(crate) fn scan_flow_document(bytes: &[u8]) -> Res<ScannedFlow> {
    let mut scanner = JsonScanner::new(bytes)?;
    scanner.skip_ws();
    if scanner.peek() != Some(b'{') {
        return Err(BackendError::new("BAD_INPUT", "flow must be an object."));
    }
    scanner.pos += 1;
    scanner.skip_ws();

    let mut kind: Option<String> = None;
    let mut blocks_is_array = false;
    let mut parameters: Option<Vec<RawJson>> = None;
    let mut parameters_range: Option<(usize, usize)> = None;

    if scanner.peek() != Some(b'}') {
        loop {
            scanner.skip_ws();
            let key = scanner.parse_string()?;
            scanner.skip_ws();
            scanner.expect_byte(b':')?;
            scanner.skip_ws();
            match key.as_str() {
                "kind" => {
                    if scanner.peek() == Some(b'"') {
                        kind = Some(scanner.parse_string()?);
                    } else {
                        scanner.skip_value(1)?;
                        kind = None;
                    }
                }
                "blocks" => {
                    blocks_is_array = scanner.peek() == Some(b'[');
                    scanner.skip_value(1)?;
                }
                "parameters" => {
                    if parameters_range.is_some() {
                        return Err(BackendError::new(
                            "BAD_JSON",
                            "Duplicate top-level parameters field.",
                        ));
                    }
                    if scanner.peek() != Some(b'[') {
                        return Err(BackendError::new(
                            "BAD_JSON",
                            "parameters must be an array.",
                        ));
                    }
                    let start = scanner.pos;
                    let value = scanner.parse_value(1)?;
                    let end = scanner.pos;
                    let RawJson::Array(items) = value else {
                        return Err(BackendError::new(
                            "BAD_JSON",
                            "parameters must be an array.",
                        ));
                    };
                    parameters = Some(items);
                    parameters_range = Some((start, end));
                }
                _ => scanner.skip_value(1)?,
            }
            scanner.skip_ws();
            match scanner.peek() {
                Some(b',') => scanner.pos += 1,
                Some(b'}') => {
                    scanner.pos += 1;
                    break;
                }
                _ => return Err(BackendError::new("BAD_JSON", "Malformed JSON object.")),
            }
        }
    } else {
        scanner.pos += 1;
    }

    scanner.skip_ws();
    if scanner.pos != bytes.len() {
        return Err(BackendError::new(
            "BAD_JSON",
            "Trailing content after JSON object.",
        ));
    }

    let (Some(parameters), Some(parameters_range)) = (parameters, parameters_range) else {
        return Err(BackendError::new("BAD_JSON", "Missing parameters array."));
    };
    Ok(ScannedFlow {
        kind,
        blocks_is_array,
        parameters,
        parameters_range,
    })
}

pub(crate) fn find_parameter_range(bytes: &[u8]) -> Res<(usize, usize)> {
    Ok(scan_flow_document(bytes)?.parameters_range)
}
