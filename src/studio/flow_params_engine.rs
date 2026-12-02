//! Pure-Rust flow parameter catalog, validation, planning, and atomic metadata
//! replacement engine. Replaces the embedded .NET `FlowParameters.dll` helper
//! while preserving exact JSON formatting, huge numbers, BOM, CRLF/LF, Python
//! NFKC identifier rules, and atomic `ReplaceFileW` guarantees.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde_json::{json, Map, Value};

use crate::runtime::pe_resources::{parse_manifest_resources, sha256_hex};
use crate::runtime::{self, BackendError, Res};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_JSON_DEPTH: usize = 256;
const RESOURCE_PREFIX: &str = "ShadowBot.Runtime.Development.Resources.Zh_CN.";
const PYTHON_KEYWORDS: &[&str] = &[
    "False",
    "None",
    "True",
    "__debug__",
    "and",
    "as",
    "assert",
    "async",
    "await",
    "break",
    "class",
    "continue",
    "def",
    "del",
    "elif",
    "else",
    "except",
    "finally",
    "for",
    "from",
    "global",
    "if",
    "import",
    "in",
    "is",
    "lambda",
    "nonlocal",
    "not",
    "or",
    "pass",
    "raise",
    "return",
    "try",
    "while",
    "with",
    "yield",
];

// Unicode Decimal_Number (Nd) 10-digit block bases (Unicode 16.0).
const UNICODE_ND_BASES: &[u32] = &[
    0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6,
    0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80,
    0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
    0xFF10, 0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450,
    0x114D0, 0x11650, 0x116C0, 0x116D0, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50, 0x11D50,
    0x11DA0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0, 0x1D7CE, 0x1D7D8,
    0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950, 0x1FBF0,
];

// ---------- Raw-token-preserving JSON scanner & AST ----------

#[derive(Clone, Debug, PartialEq, Eq)]
enum RawJson {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<RawJson>),
    Object(Vec<(String, RawJson)>),
}

impl RawJson {
    fn as_object(&self) -> Option<&[(String, RawJson)]> {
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

    fn get_req_str(&self, key: &str) -> Res<&str> {
        match self.get(key) {
            Some(RawJson::String(s)) => Ok(s.as_str()),
            _ => Err(BackendError::new(
                "BAD_INPUT",
                format!("{key} must be a string."),
            )),
        }
    }

    fn get_nonempty_str(&self, key: &str) -> Res<&str> {
        let value = self.get_req_str(key)?;
        if value.trim().is_empty() {
            return Err(BackendError::new(
                "BAD_INPUT",
                format!("{key} cannot be empty."),
            ));
        }
        Ok(value)
    }

    fn get_opt_str(&self, key: &str) -> Res<Option<&str>> {
        match self.get(key) {
            None | Some(RawJson::Null) => Ok(None),
            Some(RawJson::String(s)) => Ok(Some(s.as_str())),
            _ => Err(BackendError::new(
                "BAD_INPUT",
                format!("{key} must be a string."),
            )),
        }
    }

    fn set_key(&mut self, key: &str, value: RawJson) {
        let RawJson::Object(entries) = self else {
            return;
        };
        if let Some((_, existing)) = entries.iter_mut().find(|(k, _)| k == key) {
            *existing = value;
        } else {
            entries.push((key.to_owned(), value));
        }
    }

    fn write_pretty(&self, out: &mut String, depth: usize, newline: &str) {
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

struct ScannedFlow {
    kind: Option<String>,
    blocks_is_array: bool,
    parameters: Vec<RawJson>,
    parameters_range: (usize, usize),
}

fn scan_flow_document(bytes: &[u8]) -> Res<ScannedFlow> {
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

fn find_parameter_range(bytes: &[u8]) -> Res<(usize, usize)> {
    Ok(scan_flow_document(bytes)?.parameters_range)
}

// ---------- File helpers & Windows Unicode/FS primitives ----------

fn read_bounded(path: &Path) -> Res<Vec<u8>> {
    let meta = fs::metadata(path).map_err(|_| {
        BackendError::new(
            "FILE_READ",
            format!("Missing file or file exceeds 64 MiB: {}", path.display()),
        )
    })?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err(BackendError::new(
            "FILE_READ",
            format!("Missing file or file exceeds 64 MiB: {}", path.display()),
        ));
    }
    fs::read(path).map_err(|e| {
        BackendError::new(
            "FILE_READ",
            format!("Failed to read {}: {e}", path.display()),
        )
    })
}

fn parse_serde_json(bytes: &[u8]) -> Res<Value> {
    let bom = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    let text = std::str::from_utf8(&bytes[bom..])
        .map_err(|_| BackendError::new("BAD_JSON", "Invalid UTF-8 in JSON."))?;
    let val: Value = serde_json::from_str(text)
        .map_err(|e| BackendError::new("BAD_JSON", format!("Invalid JSON: {e}")))?;
    if val.is_null() {
        return Err(BackendError::new("BAD_JSON", "Expected JSON, not null."));
    }
    Ok(val)
}

fn normalize_lexical(path: &Path) -> Res<PathBuf> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| BackendError::new("FILE_READ", format!("Failed to resolve path: {e}")))?
            .join(path)
    };
    let mut out = PathBuf::new();
    for comp in abs.components() {
        match comp {
            Component::Prefix(p) => out.push(p.as_os_str()),
            Component::RootDir => out.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(seg) => out.push(seg),
        }
    }
    Ok(out)
}

fn no_links(path: &Path) -> Res<()> {
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    let full = normalize_lexical(path)?;
    let mut current = Some(full.as_path());
    while let Some(p) = current {
        if let Ok(meta) = fs::symlink_metadata(p) {
            if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                return Err(BackendError::new(
                    "PARAMETER_PATH_UNSAFE",
                    format!("Refusing a reparse-point path: {}", p.display()),
                ));
            }
        }
        current = p.parent();
    }
    Ok(())
}

fn nfkc(input: &str) -> Res<String> {
    use windows::Win32::Foundation::{GetLastError, ERROR_INSUFFICIENT_BUFFER};
    use windows::Win32::Globalization::{NormalizationKC, NormalizeString};

    if input.is_empty() {
        return Ok(String::new());
    }
    let src: Vec<u16> = input.encode_utf16().collect();

    unsafe {
        let mut capacity = NormalizeString(NormalizationKC, &src, None);
        if capacity <= 0 {
            return Err(BackendError::new(
                "BAD_INPUT",
                "Failed to NFKC-normalize parameter identifier.",
            ));
        }
        for _ in 0..4 {
            let mut dst = vec![0u16; capacity as usize];
            let written = NormalizeString(NormalizationKC, &src, Some(&mut dst));
            if written > 0 {
                return String::from_utf16(&dst[..written as usize]).map_err(|_| {
                    BackendError::new("BAD_INPUT", "Invalid UTF-16 from NFKC normalization.")
                });
            }
            if GetLastError() == ERROR_INSUFFICIENT_BUFFER {
                capacity = (-written).max(capacity * 2);
                continue;
            }
            return Err(BackendError::new(
                "BAD_INPUT",
                "Failed to NFKC-normalize parameter identifier.",
            ));
        }
    }
    Err(BackendError::new(
        "BAD_INPUT",
        "Failed to NFKC-normalize parameter identifier.",
    ))
}

fn is_nonspacing_mark(ch: char) -> bool {
    use windows::Win32::Globalization::{GetStringTypeW, C3_NONSPACING, CT_CTYPE3};

    let mut units = [0u16; 2];
    let slice = ch.encode_utf16(&mut units);
    let mut ctypes = [0u16; 2];
    let ok = unsafe { GetStringTypeW(CT_CTYPE3, slice, ctypes.as_mut_ptr()).is_ok() };
    ok && (ctypes[0] & (C3_NONSPACING as u16)) != 0
}

fn is_unicode_decimal_digit(ch: char) -> bool {
    let cp = ch as u32;
    UNICODE_ND_BASES
        .iter()
        .any(|&base| (base..base + 10).contains(&cp))
}

fn validate_python_identifier(name: &str) -> Res<()> {
    let bad = || {
        BackendError::new(
            "BAD_INPUT",
            format!("Invalid Python parameter identifier: {name}"),
        )
    };
    if name.is_empty() || name != nfkc(name)? || PYTHON_KEYWORDS.contains(&name) {
        return Err(bad());
    }
    for (idx, ch) in name.chars().enumerate() {
        let cp = ch as u32;
        if ch == '_' {
            continue;
        }
        let nonspacing = !ch.is_ascii() && is_nonspacing_mark(ch);
        let is_start = if ch.is_ascii() {
            ch.is_ascii_alphabetic()
        } else {
            (ch.is_alphabetic() && !nonspacing)
                || matches!(cp, 0x1885 | 0x1886 | 0x2118 | 0x212E | 0x309B | 0x309C)
        };
        let is_continue = is_start
            || if ch.is_ascii() {
                ch.is_ascii_digit()
            } else {
                nonspacing
                    || is_unicode_decimal_digit(ch)
                    || matches!(
                        cp,
                        0x00B7
                            | 0x0387
                            | 0x1369..=0x1371
                            | 0x19DA
                            | 0x203F
                            | 0x2040
                            | 0x2054
                            | 0xFE33
                            | 0xFE34
                            | 0xFE4D..=0xFE4F
                            | 0xFF3F
                    )
            };
        if !(if idx == 0 { is_start } else { is_continue }) {
            return Err(bad());
        }
    }
    Ok(())
}

fn default_initializer(
    type_id: &str,
    definition: Option<&Map<String, Value>>,
    direction: &str,
) -> (&'static str, &'static str) {
    if direction == "Out" {
        return ("Expression", "");
    }
    match type_id {
        "str" | "file" | "directory" => ("Text", ""),
        "int" => ("Expression", "0"),
        "float" => ("Expression", "0.0"),
        "bool" => ("Expression", "False"),
        "list" => ("Expression", "[]"),
        "dict" => ("Expression", "{}"),
        "bytes" => ("Expression", "b''"),
        _ => {
            let is_list_base = definition
                .and_then(|d| d.get("base"))
                .and_then(Value::as_str)
                == Some("list");
            ("Expression", if is_list_base { "[]" } else { "None" })
        }
    }
}

fn canonical_parameter(param: &RawJson) -> Res<Value> {
    Ok(json!({
        "name": param.get_req_str("name")?,
        "direction": param.get_req_str("direction")?,
        "type": param.get_req_str("type")?,
        "kind": param.get_opt_str("kind")?.unwrap_or("Expression"),
        "value": param.get_opt_str("value")?.unwrap_or(""),
        "description": param.get_opt_str("description")?.unwrap_or(""),
    }))
}

fn req_obj<'a>(val: &'a Value, label: &str) -> Res<&'a Map<String, Value>> {
    val.as_object()
        .ok_or_else(|| BackendError::new("BAD_INPUT", format!("{label} must be an object.")))
}

fn req_str<'a>(obj: &'a Map<String, Value>, key: &str) -> Res<&'a str> {
    obj.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| BackendError::new("BAD_INPUT", format!("{key} must be a string.")))
}

fn nonempty_str<'a>(obj: &'a Map<String, Value>, key: &str) -> Res<&'a str> {
    let s = req_str(obj, key)?;
    if s.trim().is_empty() {
        return Err(BackendError::new(
            "BAD_INPUT",
            format!("{key} cannot be empty."),
        ));
    }
    Ok(s)
}

// ---------- Public Engine Entry Points ----------

pub fn catalog(dll_path: &Path) -> Res<Value> {
    let bytes = read_bounded(dll_path)?;
    let parsed = parse_manifest_resources(&bytes)?;
    let mut types: BTreeMap<String, Value> = BTreeMap::new();
    let mut builtin_count = 0usize;

    for entry in &parsed.entries {
        if !entry.name.starts_with(RESOURCE_PREFIX) {
            continue;
        }
        let builtin = entry.name == format!("{RESOURCE_PREFIX}buildin_types.json");
        if !builtin && !entry.name.ends_with(".blocks.json") {
            continue;
        }
        let payload_bytes = parsed.payload(entry)?;
        let payload = parse_serde_json(payload_bytes)?;
        let definitions = if builtin {
            payload.as_array()
        } else {
            payload.get("types").and_then(Value::as_array)
        };
        let Some(definitions) = definitions else {
            continue;
        };
        for item in definitions {
            let def = req_obj(item, "type definition")?;
            let id = nonempty_str(def, "name")?;
            if id == "password" {
                continue;
            }
            let local_name = def.get("localName").and_then(Value::as_str).unwrap_or(id);
            let record = json!({
                "id": id,
                "name": local_name,
                "scope": def.get("scope").cloned().unwrap_or(Value::Null),
                "base": def.get("base").cloned().unwrap_or(Value::Null),
                "source": entry.name,
            });
            if let Some(old) = types.get(id) {
                if old != &record {
                    return Err(BackendError::new(
                        "PARAMETER_CATALOG_FAILED",
                        format!("Conflicting type definitions: {id}"),
                    ));
                }
            }
            types.insert(id.to_owned(), record);
            if builtin {
                builtin_count += 1;
            }
        }
    }
    if builtin_count == 0 {
        return Err(BackendError::new(
            "PARAMETER_CATALOG_FAILED",
            "No built-in type catalog found.",
        ));
    }
    let count = types.len();
    let list: Vec<Value> = types.into_values().collect();
    Ok(json!({
        "types": list,
        "count": count,
        "artifact": dll_path.to_string_lossy(),
        "sha256": sha256_hex(&bytes),
        "note": "Static client type definitions, not a universal parameter-selectability list. Missing scope is unspecified.",
    }))
}

pub fn resolve_context(users_root: &Path, app_id: &str, flow_id: &str) -> Res<Value> {
    if app_id.trim().is_empty() {
        return Err(BackendError::new("BAD_INPUT", "app_id cannot be empty."));
    }
    if !runtime::is_uuid(app_id) {
        return Err(BackendError::new("BAD_APP_ID", "Invalid app UUID."));
    }
    let users = normalize_lexical(users_root)?;
    no_links(&users)?;

    let mut matches = Vec::new();
    let entries = fs::read_dir(&users).map_err(|e| {
        BackendError::new(
            "FILE_READ",
            format!("Failed to enumerate {}: {e}", users.display()),
        )
    })?;
    for entry in entries.flatten() {
        let user_dir = entry.path();
        if !user_dir.is_dir() {
            continue;
        }
        let package = user_dir.join("apps").join(app_id).join("xbot_robot");
        let manifest = package.join("package.json");
        if !manifest.is_file() {
            continue;
        }
        no_links(&package)?;
        let metadata_val = parse_serde_json(&read_bounded(&manifest)?)?;
        let metadata = req_obj(&metadata_val, "package")?;
        if req_str(metadata, "uuid")? != app_id {
            return Err(BackendError::new(
                "APP_MISMATCH",
                "App directory and package UUID differ.",
            ));
        }
        matches.push(package);
    }

    if matches.len() != 1 {
        return Err(BackendError::new(
            "PARAMETER_APP_AMBIGUOUS",
            format!(
                "Expected exactly one saved app directory; found {}.",
                matches.len()
            ),
        ));
    }
    let package = &matches[0];
    let app_dir = package
        .parent()
        .ok_or_else(|| BackendError::new("FILE_READ", "App directory has no parent."))?;
    let mut view_copy = app_dir.as_os_str().to_os_string();
    view_copy.push("_temp");
    if PathBuf::from(view_copy).is_dir() {
        return Err(BackendError::new(
            "VIEW_MODE_READONLY",
            "A read-only View copy exists.",
        ));
    }
    validate_context(package, app_id, flow_id)
}

pub fn validate_context(package_dir: &Path, app_id: &str, flow_id: &str) -> Res<Value> {
    if app_id.trim().is_empty() {
        return Err(BackendError::new("BAD_INPUT", "app_id cannot be empty."));
    }
    if flow_id.trim().is_empty() {
        return Err(BackendError::new("BAD_INPUT", "flow_id cannot be empty."));
    }
    if flow_id.contains('/')
        || flow_id.contains('\\')
        || flow_id.contains(':')
        || matches!(flow_id, "." | "..")
    {
        return Err(BackendError::new("BAD_INPUT", "Unsafe flow ID."));
    }
    let package = normalize_lexical(package_dir)?;
    let manifest = package.join("package.json");
    let source = package.join(".dev").join(format!("{flow_id}.flow.json"));
    no_links(&manifest)?;
    no_links(&source)?;

    let metadata_val = parse_serde_json(&read_bounded(&manifest)?)?;
    let metadata = req_obj(&metadata_val, "package")?;
    if req_str(metadata, "uuid")? != app_id {
        return Err(BackendError::new("APP_MISMATCH", "Package UUID mismatch."));
    }
    let flows = metadata
        .get("flows")
        .and_then(Value::as_array)
        .ok_or_else(|| BackendError::new("BAD_JSON", "package.flows must be an array."))?;
    let selected: Vec<&Map<String, Value>> = flows
        .iter()
        .filter_map(Value::as_object)
        .filter(|flow| flow.get("filename").and_then(Value::as_str) == Some(flow_id))
        .collect();
    if selected.len() != 1 {
        return Err(BackendError::new(
            "FLOW_NOT_FOUND",
            "Expected exactly one matching saved flow.",
        ));
    }
    let kind = req_str(selected[0], "kind")?.to_ascii_lowercase();
    if kind != "visual" && kind != "code" {
        return Err(BackendError::new(
            "FLOW_KIND_MISMATCH",
            format!("Unsupported saved flow kind: {kind}"),
        ));
    }
    let is_app_main = metadata.get("robot_type").and_then(Value::as_str) == Some("app")
        && metadata.get("startup").and_then(Value::as_str) == Some(flow_id);

    Ok(json!({
        "package_dir": package.to_string_lossy(),
        "manifest": manifest.to_string_lossy(),
        "source": source.to_string_lossy(),
        "app_id": app_id,
        "flow_id": flow_id,
        "flow_kind": kind,
        "is_app_main": is_app_main,
    }))
}

pub fn plan(
    package_dir: &Path,
    app_id: &str,
    flow_id: &str,
    operations: &Value,
    types: &Value,
) -> Res<Value> {
    let mut context = validate_context(package_dir, app_id, flow_id)?;
    let source_path = PathBuf::from(context["source"].as_str().expect("source"));
    let manifest_path = PathBuf::from(context["manifest"].as_str().expect("manifest"));
    let flow_kind = context["flow_kind"].as_str().expect("flow_kind").to_owned();
    let is_app_main = context["is_app_main"].as_bool().unwrap_or(false);

    let before = read_bounded(&source_path)?;
    let scanned = scan_flow_document(&before)?;
    let model_kind = scanned
        .kind
        .as_deref()
        .ok_or_else(|| BackendError::new("BAD_INPUT", "kind must be a string."))?;
    if model_kind != flow_kind {
        return Err(BackendError::new(
            "FLOW_KIND_MISMATCH",
            "Flow kind differs from package.",
        ));
    }
    if model_kind == "visual" && !scanned.blocks_is_array {
        return Err(BackendError::new(
            "BAD_JSON",
            "VisualFlow blocks must be an array.",
        ));
    }

    let original = scanned.parameters;
    let mut next = original.clone();

    let types_arr = types
        .as_array()
        .ok_or_else(|| BackendError::new("BAD_INPUT", "Missing types."))?;
    let mut types_map: HashMap<String, &Map<String, Value>> = HashMap::new();
    for item in types_arr {
        if let Some(obj) = item.as_object() {
            let id = req_str(obj, "id")?;
            types_map.insert(id.to_owned(), obj);
        }
    }

    let ops = operations
        .as_array()
        .ok_or_else(|| BackendError::new("BAD_INPUT", "Missing operations."))?;
    if ops.is_empty() {
        return Err(BackendError::new(
            "BAD_INPUT",
            "operations cannot be empty.",
        ));
    }

    let mut identities = HashSet::new();
    for item in &next {
        if item.as_object().is_none() {
            return Err(BackendError::new(
                "BAD_INPUT",
                "parameter must be an object.",
            ));
        }
        let identity = nfkc(item.get_nonempty_str("name")?)?;
        if !identities.insert(identity) {
            return Err(BackendError::new(
                "PARAMETER_CONFLICT",
                "Duplicate normalized parameter name.",
            ));
        }
    }

    let mut changes = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    for item in ops {
        let operation = req_obj(item, "operation")?;
        let op = req_str(operation, "op")?;
        let name = nonempty_str(operation, "name")?;
        for field in operation.keys() {
            if !matches!(
                field.as_str(),
                "op" | "name" | "direction" | "type" | "kind" | "value" | "description"
            ) {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    format!("Unknown operation field: {field}"),
                ));
            }
        }
        let index = next
            .iter()
            .position(|node| node.get_opt_str("name").ok().flatten() == Some(name));

        if op == "remove" {
            if operation.len() != 2 {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    "remove only accepts op and name.",
                ));
            }
            let removed = if let Some(idx) = index {
                next.remove(idx);
                true
            } else {
                false
            };
            changes.push(json!({"op": "remove", "name": name, "changed": removed}));
            continue;
        }
        if op != "upsert" {
            return Err(BackendError::new(
                "BAD_INPUT",
                "op must be upsert or remove.",
            ));
        }
        validate_python_identifier(name)?;
        for existing in &next {
            let existing_name = existing.get_req_str("name")?;
            if existing_name != name && nfkc(existing_name)? == name {
                return Err(BackendError::new(
                    "PARAMETER_CONFLICT",
                    "Normalized name collision.",
                ));
            }
        }

        let type_id = nonempty_str(operation, "type")?;
        if type_id == "password" {
            return Err(BackendError::new(
                "BAD_INPUT",
                "password is not a supported flow parameter type.",
            ));
        }
        let direction = req_str(operation, "direction")?;
        if direction != "In" && direction != "Out" {
            return Err(BackendError::new(
                "BAD_INPUT",
                "direction must be In or Out.",
            ));
        }

        let old = index.map(|idx| next[idx].clone());
        if let Some(ref o) = old {
            if o.as_object().is_none() {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    "parameter must be an object.",
                ));
            }
        }
        let same = old.as_ref().is_some_and(|o| {
            o.get_opt_str("type").ok().flatten() == Some(type_id)
                && o.get_opt_str("direction").ok().flatten() == Some(direction)
        });
        let definition = types_map.get(type_id).copied();
        if definition.is_none() && !same {
            return Err(BackendError::new(
                "BAD_INPUT",
                format!("Unknown exact client type ID: {type_id}"),
            ));
        }
        if let Some(scope) = definition
            .and_then(|d| d.get("scope"))
            .and_then(Value::as_str)
        {
            if scope != "appMainFlowParameter" && !same {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    format!("Unverified client type scope: {scope}"),
                ));
            }
            if scope == "appMainFlowParameter" && !is_app_main {
                let w = format!("{type_id} is declared for app main-flow parameters; subflow metadata was accepted in client 6.3.39, but editor selection rules may differ.");
                if !warnings.contains(&w) {
                    warnings.push(w);
                }
            } else if scope != "appMainFlowParameter" {
                let w = format!("Preserved existing parameter with an unverified scope: {name}");
                if !warnings.contains(&w) {
                    warnings.push(w);
                }
            }
        }

        let (fallback_kind, fallback_value) = default_initializer(type_id, definition, direction);
        let mut parameter = old.clone().unwrap_or_else(|| RawJson::Object(Vec::new()));
        parameter.set_key("name", RawJson::String(name.to_owned()));
        parameter.set_key("direction", RawJson::String(direction.to_owned()));
        parameter.set_key("type", RawJson::String(type_id.to_owned()));

        let has_kind = operation.contains_key("kind");
        let has_value = operation.contains_key("value");
        let has_desc = operation.contains_key("description");

        let mut kind = if has_kind {
            req_str(operation, "kind")?
        } else if same {
            old.as_ref()
                .and_then(|o| o.get_opt_str("kind").ok().flatten())
                .unwrap_or(fallback_kind)
        } else {
            fallback_kind
        };
        if has_value && !has_kind {
            let val_text = req_str(operation, "value")?;
            if type_id == "any" && !val_text.is_empty() {
                return Err(BackendError::new(
                    "BAD_INPUT",
                    "any with a value requires explicit kind.",
                ));
            }
            if !same {
                kind = fallback_kind;
            }
        }
        let value = if has_value {
            req_str(operation, "value")?
        } else if same {
            old.as_ref()
                .and_then(|o| o.get_opt_str("value").ok().flatten())
                .unwrap_or("")
        } else {
            fallback_value
        };

        if kind != "Text" && kind != "Expression" {
            return Err(BackendError::new(
                "BAD_INPUT",
                "kind must be Text or Expression.",
            ));
        }
        if direction == "In" && kind == "Expression" && value.trim().is_empty() {
            return Err(BackendError::new(
                "BAD_INPUT",
                "In Expression initializer cannot be empty.",
            ));
        }

        if !same || has_kind {
            parameter.set_key("kind", RawJson::String(kind.to_owned()));
        }
        if !same || has_value {
            parameter.set_key("value", RawJson::String(value.to_owned()));
        }
        if old.is_none() || has_desc {
            let desc = if has_desc {
                req_str(operation, "description")?
            } else {
                ""
            };
            parameter.set_key("description", RawJson::String(desc.to_owned()));
        }

        let changed = old.as_ref() != Some(&parameter);
        if let Some(idx) = index {
            next[idx] = parameter;
        } else {
            next.push(parameter);
        }
        changes.push(json!({
            "op": if old.is_none() { "add" } else { "update" },
            "name": name,
            "type": type_id,
            "changed": changed,
        }));
    }

    let net_change = original != next;
    let (range_start, range_end) = scanned.parameters_range;
    let newline = if before.windows(2).any(|w| w == b"\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let content = if net_change {
        let mut replacement = String::new();
        RawJson::Array(next.clone()).write_pretty(&mut replacement, 0, newline);
        let mut out =
            Vec::with_capacity(before.len() - (range_end - range_start) + replacement.len());
        out.extend_from_slice(&before[..range_start]);
        out.extend_from_slice(replacement.as_bytes());
        out.extend_from_slice(&before[range_end..]);
        out
    } else {
        before.clone()
    };

    let before_params: Vec<Value> = original
        .iter()
        .map(canonical_parameter)
        .collect::<Res<_>>()?;
    let after_params: Vec<Value> = next.iter().map(canonical_parameter).collect::<Res<_>>()?;
    let manifest_bytes = read_bounded(&manifest_path)?;

    context["changed"] = json!(net_change);
    context["before_sha256"] = json!(sha256_hex(&before));
    context["after_sha256"] = json!(sha256_hex(&content));
    context["manifest_sha256"] = json!(sha256_hex(&manifest_bytes));
    context["content_base64"] = json!(base64::engine::general_purpose::STANDARD.encode(&content));
    context["before_parameters"] = json!(before_params);
    context["parameters"] = json!(after_params);
    context["changes"] = json!(changes);
    context["warnings"] = json!(warnings);
    Ok(context)
}

struct TempCleanup(PathBuf);

impl Drop for TempCleanup {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn replace_file_atomic(source: &Path, replacement: &Path) -> Res<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{ReplaceFileW, REPLACE_FILE_FLAGS};

    let src_w: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let rep_w: Vec<u16> = replacement
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        ReplaceFileW(
            PCWSTR(src_w.as_ptr()),
            PCWSTR(rep_w.as_ptr()),
            PCWSTR::null(),
            REPLACE_FILE_FLAGS(0),
            None,
            None,
        )
        .map_err(|e| {
            BackendError::new(
                "PARAMETER_ADAPTER_FAILED",
                format!("Failed to replace {}: {e}", source.display()),
            )
        })
    }
}

pub fn apply(plan: &Value) -> Res<Value> {
    let mut written = false;
    let res = apply_inner(plan, &mut written);
    res.map_err(|err| {
        if err.data.is_some() {
            err
        } else {
            err.with_data(json!({"written": written}))
                .with_retryable(false)
        }
    })
}

fn apply_inner(plan: &Value, written: &mut bool) -> Res<Value> {
    let plan_obj = req_obj(plan, "plan")?;
    let package_dir = PathBuf::from(nonempty_str(plan_obj, "package_dir")?);
    let app_id = nonempty_str(plan_obj, "app_id")?;
    let flow_id = nonempty_str(plan_obj, "flow_id")?;
    let context = validate_context(&package_dir, app_id, flow_id)?;

    let source = PathBuf::from(context["source"].as_str().expect("source"));
    let manifest = PathBuf::from(context["manifest"].as_str().expect("manifest"));
    let before_sha = req_str(plan_obj, "before_sha256")?;
    let after_sha = req_str(plan_obj, "after_sha256")?;
    let manifest_sha = req_str(plan_obj, "manifest_sha256")?;
    let content_b64 = req_str(plan_obj, "content_base64")?;

    let before = read_bounded(&source)?;
    let check_unchanged = || -> Res<()> {
        if sha256_hex(&read_bounded(&source)?) != before_sha
            || sha256_hex(&read_bounded(&manifest)?) != manifest_sha
        {
            return Err(BackendError::new(
                "PARAMETER_CONFLICT",
                "App metadata changed after planning; nothing was replaced.",
            ));
        }
        Ok(())
    };
    check_unchanged()?;

    let after = base64::engine::general_purpose::STANDARD
        .decode(content_b64)
        .map_err(|_| BackendError::new("BAD_INPUT", "Invalid base64 in plan content."))?;
    if sha256_hex(&after) != after_sha {
        return Err(BackendError::new(
            "BAD_INPUT",
            "Plan content hash mismatch.",
        ));
    }

    let (old_start, old_end) = find_parameter_range(&before)?;
    let (new_start, new_end) = find_parameter_range(&after)?;
    if before[..old_start] != after[..new_start] || before[old_end..] != after[new_end..] {
        return Err(BackendError::new(
            "BAD_INPUT",
            "Plan attempted to change non-parameter bytes.",
        ));
    }

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut temp_os = source.as_os_str().to_os_string();
    temp_os.push(format!(".xbot-cli-{}-{nonce}-{seq}", std::process::id()));
    let temp_path = PathBuf::from(temp_os);
    let _cleanup = TempCleanup(temp_path.clone());

    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&temp_path)
            .map_err(|e| {
                BackendError::new(
                    "PARAMETER_ADAPTER_FAILED",
                    format!("Failed to create temporary parameter file: {e}"),
                )
            })?;
        file.write_all(&after).map_err(|e| {
            BackendError::new(
                "PARAMETER_ADAPTER_FAILED",
                format!("Failed to write temporary parameter file: {e}"),
            )
        })?;
        file.sync_all().map_err(|e| {
            BackendError::new(
                "PARAMETER_ADAPTER_FAILED",
                format!("Failed to flush temporary parameter file: {e}"),
            )
        })?;
    }

    check_unchanged()?;
    replace_file_atomic(&source, &temp_path)?;
    *written = true;

    if sha256_hex(&read_bounded(&source)?) != after_sha {
        return Err(BackendError::new(
            "PARAMETER_CONFLICT",
            "File changed immediately after replacement.",
        ));
    }
    Ok(json!({
        "written": true,
        "path": source.to_string_lossy(),
        "sha256": after_sha,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_ID: &str = "12345678-1234-1234-1234-123456789abc";

    fn sample_types() -> Value {
        let mut items = Vec::new();
        for id in [
            "any", "str", "int", "float", "bool", "list", "dict", "bytes", "datetime",
        ] {
            items.push(json!({"id": id, "name": id}));
        }
        for id in ["file", "directory"] {
            items.push(json!({"id": id, "name": id, "scope": "appMainFlowParameter"}));
        }
        items.push(json!({"id": "xbot._web.browser.WebBrowser", "name": "网页对象"}));
        items.push(json!({"id": "openpyxl.Workbook", "name": "Excel对象"}));
        items.push(json!({"id": "list<row>", "name": "行列表", "base": "list"}));
        Value::Array(items)
    }

    fn upsert(name: &str, type_id: &str) -> Value {
        json!({"op": "upsert", "name": name, "type": type_id, "direction": "In"})
    }

    fn upsert_extra(name: &str, type_id: &str, extra: Value) -> Value {
        let mut base = upsert(name, type_id);
        for (k, v) in extra.as_object().unwrap() {
            base[k] = v.clone();
        }
        base
    }

    struct Fixture {
        root: PathBuf,
        users: PathBuf,
        package_dir: PathBuf,
        manifest: PathBuf,
        source: PathBuf,
        before: Vec<u8>,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    impl Fixture {
        fn new(kind: &str) -> Self {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let root = std::env::temp_dir().join(format!(
                "xbot-cli parameter tests {}-{}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            let users = root.join("users");
            let package_dir = users
                .join("account-a")
                .join("apps")
                .join(APP_ID)
                .join("xbot_robot");
            let dev = package_dir.join(".dev");
            fs::create_dir_all(&dev).unwrap();
            let manifest = package_dir.join("package.json");
            let source = dev.join("process2.flow.json");
            fs::write(
                &manifest,
                serde_json::to_vec(&json!({
                    "uuid": APP_ID,
                    "startup": "main",
                    "robot_type": "app",
                    "flows": [{
                        "filename": "process2",
                        "name": "子流程2",
                        "kind": if kind == "visual" { "Visual" } else { "Code" }
                    }]
                }))
                .unwrap(),
            )
            .unwrap();
            let blocks_line = if kind == "visual" {
                "  \"blocks\": [{\"id\": 900719925474099312345, \"overflow\": 1e400, \"negative\": -0}],\r\n"
            } else {
                ""
            };
            let text = format!(
                "\u{FEFF}{{\r\n  \"name\": \"子流程2\",\r\n  \"kind\": \"{kind}\",\r\n{blocks_line}  \"parameters\": [{{\"name\":\"keep\",\"direction\":\"In\",\"type\":\"str\",\"kind\":\"Text\",\"value\":\"已有值\",\"description\":\"保留\",\"extra\":900719925474099312345}}],\r\n  \"unrelated\": {{\"spelling\":1.0000e+007,\"text\":\"中文\"}}\r\n}}\r\n"
            );
            fs::write(&source, text.as_bytes()).unwrap();
            fs::write(package_dir.join("process2.py"), "# existing user code\n").unwrap();
            let before = fs::read(&source).unwrap();
            Self {
                root,
                users,
                package_dir,
                manifest,
                source,
                before,
            }
        }

        fn plan(&self, operations: Value) -> Res<Value> {
            plan(
                &self.package_dir,
                APP_ID,
                "process2",
                &operations,
                &sample_types(),
            )
        }
    }

    #[test]
    fn writes_exact_type_ids_defaults_and_out_without_touching_other_bytes() {
        let f = Fixture::new("visual");
        let planned = f
            .plan(json!([
                upsert("items", "list"),
                upsert("mapping", "dict"),
                upsert("data", "bytes"),
                upsert("page", "xbot._web.browser.WebBrowser"),
                upsert("rows", "list<row>"),
                upsert_extra("result", "openpyxl.Workbook", json!({"direction": "Out"})),
            ]))
            .unwrap();
        let params = planned["parameters"].as_array().unwrap();
        let find = |n: &str| params.iter().find(|p| p["name"] == n).unwrap();
        assert_eq!(find("items")["value"], "[]");
        assert_eq!(find("mapping")["value"], "{}");
        assert_eq!(find("data")["value"], "b''");
        assert_eq!(find("page")["type"], "xbot._web.browser.WebBrowser");
        assert_eq!(find("page")["value"], "None");
        assert_eq!(find("rows")["value"], "[]");
        assert_eq!(find("result")["kind"], "Expression");
        assert_eq!(find("result")["value"], "");
        assert_eq!(fs::read(&f.source).unwrap(), f.before);

        assert_eq!(apply(&planned).unwrap()["written"], true);
        let after = fs::read_to_string(&f.source).unwrap();
        let before = String::from_utf8(f.before.clone()).unwrap();
        assert_eq!(
            &after[..after.find("\"parameters\"").unwrap()],
            &before[..before.find("\"parameters\"").unwrap()]
        );
        assert_eq!(
            &after[after.find("  \"unrelated\"").unwrap()..],
            &before[before.find("  \"unrelated\"").unwrap()..]
        );
        assert!(after.contains("900719925474099312345"));
        assert!(after.contains("\"overflow\": 1e400"));
        assert!(after.contains("\"negative\": -0"));
        assert!(after.starts_with('\u{FEFF}'));
        assert!(!after.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn codeflow_metadata_uses_same_engine_and_never_rewrites_python() {
        let f = Fixture::new("code");
        let planned = f
            .plan(json!([upsert("page", "xbot._web.browser.WebBrowser")]))
            .unwrap();
        assert_eq!(planned["flow_kind"], "code");
        assert_eq!(apply(&planned).unwrap()["written"], true);
        assert_eq!(
            fs::read_to_string(f.package_dir.join("process2.py")).unwrap(),
            "# existing user code\n"
        );
    }

    #[test]
    fn same_contract_updates_preserve_omitted_values_unknown_fields_and_noop_bytes() {
        let f = Fixture::new("visual");
        let no_op = f
            .plan(json!([
                upsert("keep", "str"),
                {"op": "remove", "name": "missing"}
            ]))
            .unwrap();
        assert_eq!(no_op["changed"], false);
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(no_op["content_base64"].as_str().unwrap())
                .unwrap(),
            f.before
        );
        let update = f
            .plan(json!([upsert_extra(
                "keep",
                "str",
                json!({"description": "更新说明"})
            )]))
            .unwrap();
        assert_eq!(update["parameters"][0]["value"], "已有值");
        apply(&update).unwrap();
        let after = fs::read_to_string(&f.source).unwrap();
        assert!(
            after.contains("\"extra\": 900719925474099312345"),
            "{after}"
        );
    }

    #[test]
    fn unchanged_out_preserves_client_null_or_absent_initializers_byte_for_byte() {
        let f = Fixture::new("visual");
        let text = serde_json::to_string(&json!({
            "name": "子流程2",
            "kind": "visual",
            "blocks": [],
            "parameters": [
                {"name": "result", "type": "list", "direction": "Out", "kind": "Expression", "value": null},
                {"name": "other", "type": "str", "direction": "Out"}
            ]
        }))
        .unwrap();
        fs::write(&f.source, &text).unwrap();
        let before = fs::read(&f.source).unwrap();

        let no_op = f
            .plan(json!([
                upsert_extra("result", "list", json!({"direction": "Out"})),
                upsert_extra("other", "str", json!({"direction": "Out"}))
            ]))
            .unwrap();
        assert_eq!(no_op["changed"], false);
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(no_op["content_base64"].as_str().unwrap())
                .unwrap(),
            before
        );

        let desc = f
            .plan(json!([upsert_extra(
                "result",
                "list",
                json!({"direction": "Out", "description": "仅改说明"})
            )]))
            .unwrap();
        let after_bytes = base64::engine::general_purpose::STANDARD
            .decode(desc["content_base64"].as_str().unwrap())
            .unwrap();
        let after: Value = serde_json::from_slice(&after_bytes).unwrap();
        assert!(after["parameters"][0]["value"].is_null());
        assert!(after["parameters"][1]
            .as_object()
            .unwrap()
            .get("value")
            .is_none());
    }

    #[test]
    fn type_and_direction_changes_reset_stale_initializers_without_eval() {
        let f = Fixture::new("visual");
        let planned = f
            .plan(json!([
                upsert("keep", "list"),
                upsert_extra("out", "str", json!({"direction": "Out"})),
                upsert_extra(
                    "expression",
                    "any",
                    json!({"kind": "Expression", "value": "__import__(\"os\").system(\"not executed\")"})
                )
            ]))
            .unwrap();
        assert_eq!(planned["parameters"][0]["value"], "[]");
        assert_eq!(planned["parameters"][0]["kind"], "Expression");
        assert_eq!(planned["parameters"][1]["value"], "");
        assert_eq!(
            planned["parameters"][2]["value"],
            "__import__(\"os\").system(\"not executed\")"
        );
        assert_eq!(fs::read(&f.source).unwrap(), f.before);
    }

    #[test]
    fn invalid_batches_never_write_and_ambiguous_any_requires_kind() {
        let f = Fixture::new("visual");
        for operations in [
            json!([{"op": "remove", "name": "keep"}, upsert("bad", "invented.type")]),
            json!([upsert("bad", "password")]),
            json!([upsert_extra("bad", "any", json!({"value": "123"}))]),
            json!([upsert_extra(
                "bad",
                "list",
                json!({"kind": "Expression", "value": ""})
            )]),
            json!([{"op": "remove", "name": "keep", "type": "str"}]),
            json!([upsert_extra("bad", "str", json!({"unknown": true}))]),
        ] {
            assert!(f.plan(operations).is_err());
            assert_eq!(fs::read(&f.source).unwrap(), f.before);
        }
    }

    #[test]
    fn validates_python_names_nfkc_collisions_and_chinese_identifiers() {
        let f = Fixture::new("visual");
        for name in [
            "class",
            "1name",
            "x;print(1)",
            "ｋｅｅｐ",
            "bad/name",
            "①bad",
        ] {
            assert!(f.plan(json!([upsert(name, "str")])).is_err(), "{name}");
        }
        assert!(f.plan(json!([upsert("中文参数", "str")])).is_ok());

        let collision = serde_json::to_string(&json!({
            "name": "子流程2",
            "kind": "visual",
            "blocks": [],
            "parameters": [
                {"name": "keep", "direction": "In", "type": "str", "kind": "Text", "value": ""},
                {"name": "ｋｅｅｐ", "direction": "In", "type": "str", "kind": "Text", "value": ""}
            ]
        }))
        .unwrap();
        fs::write(&f.source, collision).unwrap();
        assert_eq!(
            f.plan(json!([upsert("other", "str")])).unwrap_err().code,
            "PARAMETER_CONFLICT"
        );
    }

    #[test]
    fn declared_main_flow_scopes_warn_on_subflow_and_stay_clean_on_startup() {
        let f = Fixture::new("visual");
        for type_id in ["file", "directory"] {
            let planned = f.plan(json!([upsert("new_param", type_id)])).unwrap();
            assert_eq!(planned["warnings"].as_array().unwrap().len(), 1);
        }
        let mut manifest: Value = serde_json::from_slice(&fs::read(&f.manifest).unwrap()).unwrap();
        manifest["startup"] = json!("process2");
        fs::write(&f.manifest, serde_json::to_vec(&manifest).unwrap()).unwrap();

        let planned = f
            .plan(json!([
                upsert("file_value", "file"),
                upsert("directory_value", "directory")
            ]))
            .unwrap();
        assert_eq!(planned["warnings"].as_array().unwrap().len(), 0);
        apply(&planned).unwrap();

        manifest["startup"] = json!("main");
        fs::write(&f.manifest, serde_json::to_vec(&manifest).unwrap()).unwrap();
        let legacy = f
            .plan(json!([upsert_extra(
                "file_value",
                "file",
                json!({"description": "保持既有契约"})
            )]))
            .unwrap();
        assert_eq!(legacy["warnings"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn source_or_manifest_changes_after_planning_prevent_atomic_replacement() {
        let f = Fixture::new("visual");
        let first = f.plan(json!([upsert("items", "list")])).unwrap();
        let mut modified = f.before.clone();
        modified.push(b' ');
        fs::write(&f.source, &modified).unwrap();
        assert_eq!(apply(&first).unwrap_err().code, "PARAMETER_CONFLICT");
        assert_eq!(fs::read(&f.source).unwrap(), modified);

        let second = f.plan(json!([upsert("items", "list")])).unwrap();
        let mut manifest_bytes = fs::read(&f.manifest).unwrap();
        manifest_bytes.push(b'\n');
        fs::write(&f.manifest, &manifest_bytes).unwrap();
        let err = apply(&second).unwrap_err();
        assert_eq!(err.code, "PARAMETER_CONFLICT");
        assert_eq!(err.data.unwrap()["written"], false);
    }

    #[test]
    fn apply_rejects_plans_that_alter_non_parameter_bytes_even_with_valid_hash() {
        let f = Fixture::new("visual");
        let mut planned = f.plan(json!([upsert("items", "list")])).unwrap();
        let raw = base64::engine::general_purpose::STANDARD
            .decode(planned["content_base64"].as_str().unwrap())
            .unwrap();
        let tampered = String::from_utf8(raw)
            .unwrap()
            .replace("\"子流程2\"", "\"changed\"");
        planned["content_base64"] =
            json!(base64::engine::general_purpose::STANDARD.encode(tampered.as_bytes()));
        planned["after_sha256"] = json!(sha256_hex(tampered.as_bytes()));
        assert_eq!(apply(&planned).unwrap_err().code, "BAD_INPUT");
        assert_eq!(fs::read(&f.source).unwrap(), f.before);
    }

    #[test]
    fn context_rejects_account_ambiguity_view_copies_and_unsafe_flow_paths() {
        let f = Fixture::new("visual");
        assert!(resolve_context(&f.users, APP_ID, "process2").is_ok());

        let other = f
            .users
            .join("account-b")
            .join("apps")
            .join(APP_ID)
            .join("xbot_robot");
        fs::create_dir_all(&other).unwrap();
        fs::copy(&f.manifest, other.join("package.json")).unwrap();
        assert_eq!(
            resolve_context(&f.users, APP_ID, "process2")
                .unwrap_err()
                .code,
            "PARAMETER_APP_AMBIGUOUS"
        );
        fs::remove_dir_all(f.users.join("account-b")).unwrap();

        let mut view_dir = f.package_dir.parent().unwrap().as_os_str().to_os_string();
        view_dir.push("_temp");
        fs::create_dir(&view_dir).unwrap();
        assert_eq!(
            resolve_context(&f.users, APP_ID, "process2")
                .unwrap_err()
                .code,
            "VIEW_MODE_READONLY"
        );
        assert!(f.plan(json!([upsert("safe", "str")])).is_ok());
        assert_eq!(
            plan(
                &f.package_dir,
                APP_ID,
                "../process2",
                &json!([upsert("safe", "str")]),
                &sample_types(),
            )
            .unwrap_err()
            .code,
            "BAD_INPUT"
        );
    }

    #[test]
    fn existing_unknown_types_can_be_preserved_or_removed_but_not_invented() {
        let f = Fixture::new("visual");
        let text = serde_json::to_string(&json!({
            "name": "子流程2",
            "kind": "visual",
            "blocks": [],
            "parameters": [
                {"name": "keep", "direction": "In", "type": "plugin.custom.Type", "kind": "Text", "value": "x"}
            ]
        }))
        .unwrap();
        fs::write(&f.source, text).unwrap();
        assert!(f
            .plan(json!([upsert("keep", "plugin.custom.Type")]))
            .is_ok());
        assert!(f
            .plan(json!([upsert("new_name", "plugin.custom.Type")]))
            .is_err());
        assert!(f.plan(json!([{"op": "remove", "name": "keep"}])).is_ok());
    }
}
