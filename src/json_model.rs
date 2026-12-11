//! Optional JSON validation/formatting without decoding business numbers or keys.
pub const MAX_JSON_BYTES: usize = 65_536;
pub const MAX_JSON_DEPTH: usize = 128;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JsonFormat {
    #[default]
    PrettyTwo,
    PrettyFour,
    Compact,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonKind {
    Null,
    Boolean,
    Number,
    String,
    Array,
    Object,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonErrorKind {
    Syntax,
    InputBudget,
    OutputBudget,
    DepthBudget,
    Configuration,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonError {
    pub kind: JsonErrorKind,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub message: String,
}
impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for JsonError {}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonValidity {
    Empty,
    Valid(JsonKind),
    Invalid(JsonError),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JsonLimits {
    pub bytes: usize,
    pub depth: usize,
}
impl Default for JsonLimits {
    fn default() -> Self {
        Self {
            bytes: MAX_JSON_BYTES,
            depth: 64,
        }
    }
}
fn error(kind: JsonErrorKind, message: &str) -> JsonError {
    JsonError {
        kind,
        line: None,
        column: None,
        message: message.into(),
    }
}
impl JsonLimits {
    pub fn validate(self) -> Result<(), JsonError> {
        if !(1..=MAX_JSON_BYTES).contains(&self.bytes)
            || !(1..=MAX_JSON_DEPTH).contains(&self.depth)
        {
            Err(error(
                JsonErrorKind::Configuration,
                "JSON limits require 1..=65536 bytes and 1..=128 nesting depth",
            ))
        } else {
            Ok(())
        }
    }
}
pub fn validate_json(value: &str, limits: JsonLimits) -> JsonValidity {
    let validate = (|| -> Result<Option<JsonKind>, JsonError> {
        limits.validate()?;
        if value.len() > limits.bytes {
            return Err(error(
                JsonErrorKind::InputBudget,
                "JSON draft exceeds its byte budget",
            ));
        }
        let trimmed = value.trim_matches([' ', '\t', '\r', '\n']);
        if trimmed.is_empty() {
            return Ok(None);
        }
        let mut quoted = false;
        let mut escaped = false;
        let mut depth = 0usize;
        for byte in trimmed.bytes() {
            if quoted {
                if escaped {
                    escaped = false
                } else if byte == b'\\' {
                    escaped = true
                } else if byte == b'"' {
                    quoted = false
                }
            } else {
                match byte {
                    b'"' => quoted = true,
                    b'{' | b'[' => {
                        depth += 1;
                        if depth > limits.depth {
                            return Err(error(
                                JsonErrorKind::DepthBudget,
                                "JSON draft exceeds its nesting budget",
                            ));
                        }
                    }
                    b'}' | b']' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
        // Budget the nesting before invoking the parser. No business tree is decoded.
        validate_rfc8259(trimmed)?;
        Ok(Some(match trimmed.as_bytes()[0] {
            b'n' => JsonKind::Null,
            b't' | b'f' => JsonKind::Boolean,
            b'"' => JsonKind::String,
            b'[' => JsonKind::Array,
            b'{' => JsonKind::Object,
            _ => JsonKind::Number,
        }))
    })();
    match validate {
        Ok(None) => JsonValidity::Empty,
        Ok(Some(kind)) => JsonValidity::Valid(kind),
        Err(error) => JsonValidity::Invalid(error),
    }
}
pub fn format_json(
    value: &str,
    format: JsonFormat,
    limits: JsonLimits,
) -> Result<String, JsonError> {
    match validate_json(value, limits) {
        JsonValidity::Invalid(error) => return Err(error),
        JsonValidity::Empty => return Ok(String::new()),
        JsonValidity::Valid(_) => {}
    }
    let bytes = value.as_bytes();
    let indent = match format {
        JsonFormat::PrettyTwo => 2,
        JsonFormat::PrettyFour => 4,
        JsonFormat::Compact => 0,
    };
    let mut output = Vec::with_capacity(value.len().min(limits.bytes));
    let mut quoted = false;
    let mut escaped = false;
    let mut level = 0usize;
    let mut previous = None;
    fn push(output: &mut Vec<u8>, bytes: &[u8], limit: usize) -> Result<(), JsonError> {
        if bytes.len() > limit.saturating_sub(output.len()) {
            return Err(error(
                JsonErrorKind::OutputBudget,
                "formatted JSON exceeds its byte budget",
            ));
        }
        output.extend_from_slice(bytes);
        Ok(())
    }
    fn newline(
        output: &mut Vec<u8>,
        level: usize,
        indent: usize,
        limit: usize,
    ) -> Result<(), JsonError> {
        push(output, b"\n", limit)?;
        for _ in 0..level * indent {
            push(output, b" ", limit)?
        }
        Ok(())
    }
    for (index, byte) in bytes.iter().copied().enumerate() {
        if quoted {
            push(&mut output, &[byte], limits.bytes)?;
            if escaped {
                escaped = false
            } else if byte == b'\\' {
                escaped = true
            } else if byte == b'"' {
                quoted = false
            }
            continue;
        }
        if byte.is_ascii_whitespace() {
            continue;
        }
        match byte {
            b'"' => {
                quoted = true;
                push(&mut output, &[byte], limits.bytes)?
            }
            b'{' | b'[' => {
                push(&mut output, &[byte], limits.bytes)?;
                level += 1;
                let next = bytes[index + 1..]
                    .iter()
                    .copied()
                    .find(|value| !value.is_ascii_whitespace());
                if indent > 0 && !matches!(next, Some(b'}' | b']')) {
                    newline(&mut output, level, indent, limits.bytes)?
                }
            }
            b'}' | b']' => {
                level -= 1;
                if indent > 0 && !matches!(previous, Some(b'{' | b'[')) {
                    newline(&mut output, level, indent, limits.bytes)?
                }
                push(&mut output, &[byte], limits.bytes)?
            }
            b',' => {
                push(&mut output, b",", limits.bytes)?;
                if indent > 0 {
                    newline(&mut output, level, indent, limits.bytes)?
                }
            }
            b':' => push(
                &mut output,
                if indent > 0 { b": " } else { b":" },
                limits.bytes,
            )?,
            _ => push(&mut output, &[byte], limits.bytes)?,
        }
        previous = Some(byte);
    }
    // Input was UTF-8; whitespace edits never split or modify quoted/non-ASCII bytes.
    Ok(String::from_utf8(output).expect("JSON whitespace formatting retains UTF-8"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Container {
    Object,
    Array,
}

fn line_column(input: &str, offset: usize) -> (usize, usize) {
    let clamped = offset.min(input.len());
    let mut line = 1usize;
    let mut column = 0usize;
    for ch in input[..clamped].chars() {
        if ch == '\n' {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }
    if clamped < input.len() {
        column += 1;
    }
    (line, column)
}

fn syntax_error(input: &str, offset: usize, detail: &str) -> JsonError {
    let (line, column) = line_column(input, offset);
    JsonError {
        kind: JsonErrorKind::Syntax,
        line: Some(line),
        column: Some(column),
        message: format!("{detail} at line {line} column {column}"),
    }
}

fn hex_nibble(byte: u8) -> Option<u16> {
    match byte {
        b'0'..=b'9' => Some(u16::from(byte - b'0')),
        b'a'..=b'f' => Some(u16::from(byte - b'a' + 10)),
        b'A'..=b'F' => Some(u16::from(byte - b'A' + 10)),
        _ => None,
    }
}

fn parse_hex4(input: &str, bytes: &[u8], cursor: &mut usize) -> Result<u16, JsonError> {
    let mut value = 0u16;
    for _ in 0..4 {
        let Some(&byte) = bytes.get(*cursor) else {
            return Err(syntax_error(
                input,
                *cursor,
                "EOF while parsing Unicode escape",
            ));
        };
        let Some(nibble) = hex_nibble(byte) else {
            return Err(syntax_error(input, *cursor, "invalid Unicode escape"));
        };
        value = (value << 4) | nibble;
        *cursor += 1;
    }
    Ok(value)
}

fn skip_json_ws(bytes: &[u8], cursor: &mut usize) {
    while matches!(bytes.get(*cursor), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        *cursor += 1;
    }
}

fn scan_string(input: &str, bytes: &[u8], cursor: &mut usize) -> Result<(), JsonError> {
    parse_json_string(input, bytes, cursor, None)
}

fn parse_json_string(
    input: &str,
    bytes: &[u8],
    cursor: &mut usize,
    mut out: Option<&mut String>,
) -> Result<(), JsonError> {
    let Some(&first) = bytes.get(*cursor) else {
        return Err(syntax_error(input, *cursor, "EOF while parsing string"));
    };
    if first != b'"' {
        return Err(syntax_error(input, *cursor, "expected string"));
    }
    *cursor += 1;
    while *cursor < bytes.len() {
        let start = *cursor;
        while *cursor < bytes.len()
            && bytes[*cursor] != b'"'
            && bytes[*cursor] != b'\\'
            && bytes[*cursor] >= 0x20
        {
            *cursor += 1;
        }
        if *cursor > start
            && let Some(buf) = out.as_deref_mut()
        {
            buf.push_str(&input[start..*cursor]);
        }
        if *cursor >= bytes.len() {
            break;
        }
        match bytes[*cursor] {
            b'"' => {
                *cursor += 1;
                return Ok(());
            }
            0x00..=0x1F => {
                return Err(syntax_error(
                    input,
                    *cursor,
                    "control character while parsing string",
                ));
            }
            b'\\' => {
                *cursor += 1;
                let Some(&esc) = bytes.get(*cursor) else {
                    return Err(syntax_error(input, *cursor, "EOF while parsing string"));
                };
                let decoded = match esc {
                    b'"' => {
                        *cursor += 1;
                        '"'
                    }
                    b'\\' => {
                        *cursor += 1;
                        '\\'
                    }
                    b'/' => {
                        *cursor += 1;
                        '/'
                    }
                    b'b' => {
                        *cursor += 1;
                        '\x08'
                    }
                    b'f' => {
                        *cursor += 1;
                        '\x0c'
                    }
                    b'n' => {
                        *cursor += 1;
                        '\n'
                    }
                    b'r' => {
                        *cursor += 1;
                        '\r'
                    }
                    b't' => {
                        *cursor += 1;
                        '\t'
                    }
                    b'u' => {
                        *cursor += 1;
                        let code = parse_hex4(input, bytes, cursor)?;
                        let scalar = if (0xD800..=0xDBFF).contains(&code) {
                            if bytes.get(*cursor..*cursor + 2) != Some(b"\\u") {
                                return Err(syntax_error(
                                    input,
                                    *cursor,
                                    "lone leading surrogate in hex escape",
                                ));
                            }
                            *cursor += 2;
                            let low = parse_hex4(input, bytes, cursor)?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(syntax_error(
                                    input,
                                    *cursor,
                                    "lone leading surrogate in hex escape",
                                ));
                            }
                            0x10000 + ((u32::from(code) - 0xD800) << 10) + (u32::from(low) - 0xDC00)
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err(syntax_error(
                                input,
                                *cursor,
                                "lone trailing surrogate in hex escape",
                            ));
                        } else {
                            u32::from(code)
                        };
                        char::from_u32(scalar)
                            .ok_or_else(|| syntax_error(input, *cursor, "invalid Unicode scalar"))?
                    }
                    _ => return Err(syntax_error(input, *cursor, "invalid escape")),
                };
                if let Some(buf) = out.as_deref_mut() {
                    buf.push(decoded);
                }
            }
            _ => unreachable!("non-plain ASCII handled in match"),
        }
    }
    Err(syntax_error(input, *cursor, "EOF while parsing string"))
}

fn scan_number(input: &str, bytes: &[u8], cursor: &mut usize) -> Result<(), JsonError> {
    if bytes.get(*cursor) == Some(&b'-') {
        *cursor += 1;
    }
    match bytes.get(*cursor) {
        Some(b'0') => *cursor += 1,
        Some(b'1'..=b'9') => {
            *cursor += 1;
            while matches!(bytes.get(*cursor), Some(b'0'..=b'9')) {
                *cursor += 1;
            }
        }
        _ => return Err(syntax_error(input, *cursor, "invalid number")),
    }
    if bytes.get(*cursor) == Some(&b'.') {
        *cursor += 1;
        if !matches!(bytes.get(*cursor), Some(b'0'..=b'9')) {
            return Err(syntax_error(input, *cursor, "invalid number"));
        }
        while matches!(bytes.get(*cursor), Some(b'0'..=b'9')) {
            *cursor += 1;
        }
    }
    if matches!(bytes.get(*cursor), Some(b'e' | b'E')) {
        *cursor += 1;
        if matches!(bytes.get(*cursor), Some(b'+' | b'-')) {
            *cursor += 1;
        }
        if !matches!(bytes.get(*cursor), Some(b'0'..=b'9')) {
            return Err(syntax_error(input, *cursor, "invalid number"));
        }
        while matches!(bytes.get(*cursor), Some(b'0'..=b'9')) {
            *cursor += 1;
        }
    }
    Ok(())
}

fn scan_literal(
    input: &str,
    bytes: &[u8],
    cursor: &mut usize,
    expected: &[u8],
) -> Result<(), JsonError> {
    for &byte in expected {
        if bytes.get(*cursor) != Some(&byte) {
            return Err(syntax_error(input, *cursor, "expected ident"));
        }
        *cursor += 1;
    }
    Ok(())
}

fn validate_rfc8259(input: &str) -> Result<(), JsonError> {
    let bytes = input.as_bytes();
    let mut cursor = 0usize;
    let mut stack = Vec::new();

    'value: loop {
        skip_json_ws(bytes, &mut cursor);
        let Some(&byte) = bytes.get(cursor) else {
            return Err(syntax_error(input, cursor, "EOF while parsing a value"));
        };
        match byte {
            b'{' => {
                cursor += 1;
                skip_json_ws(bytes, &mut cursor);
                if bytes.get(cursor) == Some(&b'}') {
                    cursor += 1;
                } else {
                    if stack.len() == MAX_JSON_DEPTH {
                        return Err(error(
                            JsonErrorKind::DepthBudget,
                            "JSON draft exceeds its nesting budget",
                        ));
                    }
                    stack.push(Container::Object);
                    scan_string(input, bytes, &mut cursor)?;
                    skip_json_ws(bytes, &mut cursor);
                    if bytes.get(cursor) != Some(&b':') {
                        return Err(syntax_error(input, cursor, "expected `:`"));
                    }
                    cursor += 1;
                    continue 'value;
                }
            }
            b'[' => {
                cursor += 1;
                skip_json_ws(bytes, &mut cursor);
                if bytes.get(cursor) == Some(&b']') {
                    cursor += 1;
                } else {
                    if stack.len() == MAX_JSON_DEPTH {
                        return Err(error(
                            JsonErrorKind::DepthBudget,
                            "JSON draft exceeds its nesting budget",
                        ));
                    }
                    stack.push(Container::Array);
                    continue 'value;
                }
            }
            b'"' => scan_string(input, bytes, &mut cursor)?,
            b't' => scan_literal(input, bytes, &mut cursor, b"true")?,
            b'f' => scan_literal(input, bytes, &mut cursor, b"false")?,
            b'n' => scan_literal(input, bytes, &mut cursor, b"null")?,
            b'-' | b'0'..=b'9' => scan_number(input, bytes, &mut cursor)?,
            _ => return Err(syntax_error(input, cursor, "expected value")),
        }

        loop {
            let Some(&container) = stack.last() else {
                break 'value;
            };
            skip_json_ws(bytes, &mut cursor);
            match (container, bytes.get(cursor)) {
                (Container::Array, Some(b',')) => {
                    cursor += 1;
                    continue 'value;
                }
                (Container::Array, Some(b']')) => {
                    cursor += 1;
                    stack.pop();
                }
                (Container::Array, _) => {
                    return Err(syntax_error(input, cursor, "expected `,` or `]`"));
                }
                (Container::Object, Some(b',')) => {
                    cursor += 1;
                    skip_json_ws(bytes, &mut cursor);
                    scan_string(input, bytes, &mut cursor)?;
                    skip_json_ws(bytes, &mut cursor);
                    if bytes.get(cursor) != Some(&b':') {
                        return Err(syntax_error(input, cursor, "expected `:`"));
                    }
                    cursor += 1;
                    continue 'value;
                }
                (Container::Object, Some(b'}')) => {
                    cursor += 1;
                    stack.pop();
                }
                (Container::Object, _) => {
                    return Err(syntax_error(input, cursor, "expected `,` or `}`"));
                }
            }
        }
    }

    skip_json_ws(bytes, &mut cursor);
    if cursor < bytes.len() {
        return Err(syntax_error(input, cursor, "trailing characters"));
    }
    Ok(())
}

pub(crate) fn decode_json_string(raw: &str) -> Result<String, JsonError> {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2
        && bytes[0] == b'"'
        && bytes[bytes.len() - 1] == b'"'
        && !bytes[1..bytes.len() - 1]
            .iter()
            .any(|&b| b == b'\\' || b < 0x20 || b == b'"')
    {
        return Ok(raw[1..raw.len() - 1].to_owned());
    }
    let mut cursor = 0usize;
    let mut out = String::with_capacity(raw.len().saturating_sub(2));
    parse_json_string(raw, bytes, &mut cursor, Some(&mut out))?;
    if cursor != bytes.len() {
        return Err(syntax_error(raw, cursor, "trailing characters"));
    }
    Ok(out)
}

pub(crate) fn encode_json_string(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u8;
                out.push_str("\\u00");
                out.push(HEX[usize::from(code >> 4)] as char);
                out.push(HEX[usize::from(code & 0x0F)] as char);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
