//! Bounded rich-text source mode syntax and canonical serialization.
//!
//! Grammar:
//! - Top level: 1..=128 block elements separated by optional ASCII whitespace
//!   (` `, `\t`, `\r`, `\n`). Non-whitespace text outside blocks is rejected.
//! - Blocks (no attributes): `<p>`, `<blockquote>`, `<h1>`..`<h6>`. Blocks cannot
//!   nest inside blocks.
//! - Inline elements inside blocks (max nesting depth 16): `<strong>`, `<b>`,
//!   `<em>`, `<i>`, `<code>`, and `<a href="...">` (`"..."` or `'...'`).
//! - Attributes: only `<a>` accepts attributes and requires a single `href`.
//!   Nested `<a>` links, duplicate/unknown attributes, and closing-tag
//!   attributes are rejected. Link targets follow `RichDocument::new`
//!   (`http://`, `https://`, `mailto:`, <= 2048 bytes, no whitespace/control/`\`).
//! - Entities & character references (text and `href`): `&amp;`, `&lt;`, `&gt;`,
//!   `&quot;`, `&apos;`, decimal `&#N;`, and hex `&#xN;` (rejecting NUL,
//!   surrogates, and non-XML control characters).
//! - Whitespace: ASCII whitespace between blocks is ignored; text whitespace
//!   inside blocks is preserved verbatim (single-paragraph runs reject `\0`,
//!   `\r`, `\n` via `RichDocument::new`).
//! - Bounds: max 131,072 input bytes, max 16 inline depth, max 128 blocks,
//!   max 2,048 runs and max 65,536 text bytes. Serialization uses the same
//!   source byte limit so source mode never opens with an oversized draft.
use glory::prelude::*;

const MAX_SOURCE_BYTES: usize = 131_072;
const MAX_INLINE_DEPTH: usize = 16;
const MAX_BLOCKS: usize = 128;
const MAX_RUNS: usize = 2048;
const MAX_TEXT_BYTES: usize = 65_536;
const MAX_LINK_BYTES: usize = 2048;

pub fn demo(theme: sapid::Theme) -> impl Widget {
    widget(move |scope| {
        let initial = parse("<p>Source code control example</p><p>New line with <strong>bold text</strong></p><p>New line with <em>italic text</em></p>").expect("sample source");
        let document = scope.cage(std::sync::Arc::new(initial));
        let source_mode = scope.cage(false);
        let source = scope.cage(String::new());
        let error = scope.cage(String::new());
        let preview_theme = theme.clone();
        let source_theme = theme.clone();
        sapid::stack()
            .theme(theme.clone())
            .gap(8.)
            .fill((
                sapid::button()
                    .theme(theme.clone())
                    .compact(true)
                    .label(source_mode.map(|editing| {
                        if *editing {
                            "Apply source".to_owned()
                        } else {
                            "Edit source".to_owned()
                        }
                    }))
                    .on_press(move || {
                        if source_mode.get() {
                            match parse(&source.get()) {
                                Ok(doc) => {
                                    document.revise(|v| *v = std::sync::Arc::new(doc));
                                    error.revise(|v| v.clear());
                                    source_mode.revise(|v| *v = false)
                                }
                                Err(e) => error.revise(|v| *v = e),
                            }
                        } else {
                            match serialize(&document.get()) {
                                Ok(text) => {
                                    source.revise(|v| *v = text);
                                    error.revise(|v| v.clear());
                                    source_mode.revise(|v| *v = true);
                                }
                                Err(e) => error.revise(|v| *v = e),
                            }
                        }
                    }),
                when(source_mode, move || {
                    sapid::textarea()
                        .theme(source_theme.clone())
                        .name("Document source")
                        .value(source)
                        .on_value_change(move |v| source.revise(|s| *s = v))
                }),
                when(source_mode.map(|v| !*v), move || {
                    sapid::rich_text_editor()
                        .theme(preview_theme.clone())
                        .name("Source mode editor")
                        .document(document)
                        .on_document_change(move |new| document.revise(|v| *v = new))
                }),
                text().content(error),
            ))
            .show_in(scope)
    })
}

fn push_escaped(out: &mut String, text: &str) -> std::result::Result<(), String> {
    for ch in text.chars() {
        if decode_xml_scalar(u32::from(ch)).is_none() {
            return Err("Document contains a character outside the source syntax".into());
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
        if out.len() > MAX_SOURCE_BYTES {
            return Err("Serialized document exceeds the source editor limit".into());
        }
    }
    Ok(())
}

fn serialize(doc: &sapid::RichDocument) -> std::result::Result<String, String> {
    let mut out = String::new();
    for (index, block) in doc.blocks.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let tag = match block.kind {
            sapid::RichBlockKind::Paragraph => "p",
            sapid::RichBlockKind::Quote => "blockquote",
            sapid::RichBlockKind::Heading(n) if (1..=6).contains(&n) => match n {
                1 => "h1",
                2 => "h2",
                3 => "h3",
                4 => "h4",
                5 => "h5",
                _ => "h6",
            },
            sapid::RichBlockKind::Heading(_) => return Err("Unsupported rich heading level".into()),
        };
        out.push('<');
        out.push_str(tag);
        out.push('>');
        for run in &block.runs {
            if let Some(url) = &run.marks.link {
                out.push_str("<a href=\"");
                push_escaped(&mut out, url)?;
                out.push_str("\">");
            }
            for (active, name) in [
                (run.marks.code, "code"),
                (run.marks.italic, "em"),
                (run.marks.bold, "strong"),
            ] {
                if active {
                    out.push('<');
                    out.push_str(name);
                    out.push('>');
                }
            }
            push_escaped(&mut out, &run.text)?;
            for (active, name) in [
                (run.marks.bold, "strong"),
                (run.marks.italic, "em"),
                (run.marks.code, "code"),
            ] {
                if active {
                    out.push_str("</");
                    out.push_str(name);
                    out.push('>');
                }
            }
            if run.marks.link.is_some() {
                out.push_str("</a>");
            }
            if out.len() > MAX_SOURCE_BYTES {
                return Err("Serialized document exceeds the source editor limit".into());
            }
        }
        out.push_str("</");
        out.push_str(tag);
        out.push('>');
        if out.len() > MAX_SOURCE_BYTES {
            return Err("Serialized document exceeds the source editor limit".into());
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug)]
struct Pos {
    line: usize,
    col: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InlineTag {
    Strong,
    B,
    Em,
    I,
    Code,
    A,
}

impl InlineTag {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "strong" => Some(Self::Strong),
            "b" => Some(Self::B),
            "em" => Some(Self::Em),
            "i" => Some(Self::I),
            "code" => Some(Self::Code),
            "a" => Some(Self::A),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Strong => "strong",
            Self::B => "b",
            Self::Em => "em",
            Self::I => "i",
            Self::Code => "code",
            Self::A => "a",
        }
    }
}

struct InlineFrame {
    tag: InlineTag,
    prev_marks: sapid::RichMarks,
}

struct Scanner<'a> {
    src: &'a str,
    bytes: &'a [u8],
    index: usize,
    line: usize,
    col: usize,
}

impl<'a> Scanner<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            index: 0,
            line: 1,
            col: 1,
        }
    }

    fn pos(&self) -> Pos {
        Pos {
            line: self.line,
            col: self.col,
        }
    }

    fn err(&self, pos: Pos, message: impl std::fmt::Display) -> String {
        format!("{message} at {}:{}", pos.line, pos.col)
    }

    fn eof(&self) -> bool {
        self.index >= self.bytes.len()
    }

    fn peek_byte(&self) -> Option<u8> {
        self.bytes.get(self.index).copied()
    }

    fn starts_with(&self, prefix: &str) -> bool {
        self.src[self.index..].starts_with(prefix)
    }

    fn advance_char(&mut self) -> Option<char> {
        let ch = self.src[self.index..].chars().next()?;
        self.index += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn skip_ascii_ws(&mut self) {
        while matches!(self.peek_byte(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.advance_char();
        }
    }

    fn read_name(&mut self) -> std::result::Result<&'a str, String> {
        let start = self.index;
        let pos = self.pos();
        while let Some(b) = self.peek_byte() {
            if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b':' {
                self.advance_char();
            } else {
                break;
            }
        }
        if self.index == start {
            return Err(self.err(pos, "Expected tag or attribute name"));
        }
        Ok(&self.src[start..self.index])
    }

    fn decode_entity(&mut self) -> std::result::Result<char, String> {
        let pos = self.pos();
        debug_assert_eq!(self.peek_byte(), Some(b'&'));
        self.advance_char();
        let start = self.index;
        while let Some(ch) = self.peek_byte() {
            if ch == b';' {
                let body = &self.src[start..self.index];
                self.advance_char();
                return match body {
                    "amp" => Ok('&'),
                    "lt" => Ok('<'),
                    "gt" => Ok('>'),
                    "quot" => Ok('"'),
                    "apos" => Ok('\''),
                    _ if body.starts_with("#x") => {
                        let hex = &body[2..];
                        if hex.is_empty()
                            || hex.len() > 6
                            || !hex.bytes().all(|ch| ch.is_ascii_hexdigit())
                        {
                            return Err(
                                self.err(pos, format!("Invalid character reference &{body};"))
                            );
                        }
                        let code = u32::from_str_radix(hex, 16).map_err(|_| {
                            self.err(pos, format!("Invalid character reference &{body};"))
                        })?;
                        decode_xml_scalar(code).ok_or_else(|| {
                            self.err(pos, format!("Disallowed character reference &{body};"))
                        })
                    }
                    _ if body.starts_with('#') => {
                        let dec = &body[1..];
                        if dec.is_empty()
                            || dec.len() > 7
                            || !dec.bytes().all(|ch| ch.is_ascii_digit())
                        {
                            return Err(
                                self.err(pos, format!("Invalid character reference &{body};"))
                            );
                        }
                        let code = dec.parse::<u32>().map_err(|_| {
                            self.err(pos, format!("Invalid character reference &{body};"))
                        })?;
                        decode_xml_scalar(code).ok_or_else(|| {
                            self.err(pos, format!("Disallowed character reference &{body};"))
                        })
                    }
                    _ => Err(self.err(pos, format!("Unknown entity &{body};"))),
                };
            }
            if ch == b'<' || ch == b'&' || ch.is_ascii_whitespace() || self.index - start > 16 {
                return Err(self.err(pos, "Unterminated entity reference"));
            }
            self.advance_char();
        }
        Err(self.err(pos, "Unterminated entity reference"))
    }

    fn read_attr_value(&mut self) -> std::result::Result<String, String> {
        let pos = self.pos();
        let Some(quote) = self.peek_byte().filter(|&b| b == b'"' || b == b'\'') else {
            return Err(self.err(pos, "Attribute value must be quoted"));
        };
        self.advance_char();
        let mut out = String::new();
        while !self.eof() {
            match self.peek_byte() {
                Some(b) if b == quote => {
                    self.advance_char();
                    return Ok(out);
                }
                Some(b'<') => {
                    return Err(self.err(self.pos(), "Unescaped '<' in attribute value"));
                }
                Some(b'&') => {
                    out.push(self.decode_entity()?);
                }
                _ => {
                    if let Some(ch) = self.advance_char() {
                        out.push(ch);
                    }
                }
            }
            if out.len() > MAX_LINK_BYTES {
                return Err(self.err(pos, "Attribute value exceeds the link budget"));
            }
        }
        Err(self.err(pos, "Unterminated attribute value"))
    }

    fn read_open_or_empty_tag(
        &mut self,
        tag_pos: Pos,
    ) -> std::result::Result<(&'a str, Option<String>, bool), String> {
        let name = self.read_name()?;
        let mut href: Option<String> = None;
        loop {
            let had_ws = matches!(self.peek_byte(), Some(b' ' | b'\t' | b'\r' | b'\n'));
            self.skip_ascii_ws();
            if self.starts_with("/>") {
                self.advance_char();
                self.advance_char();
                if name == "a" && href.is_none() {
                    return Err(self.err(tag_pos, "A link requires href"));
                }
                return Ok((name, href, true));
            }
            if self.peek_byte() == Some(b'>') {
                self.advance_char();
                if name == "a" && href.is_none() {
                    return Err(self.err(tag_pos, "A link requires href"));
                }
                return Ok((name, href, false));
            }
            if !had_ws {
                return Err(self.err(self.pos(), format!("Malformed tag <{name}>")));
            }
            let attr_pos = self.pos();
            let attr = self.read_name()?;
            self.skip_ascii_ws();
            if self.peek_byte() != Some(b'=') {
                return Err(self.err(attr_pos, format!("Expected '=' after attribute '{attr}'")));
            }
            self.advance_char();
            self.skip_ascii_ws();
            let value = self.read_attr_value()?;
            if name != "a" {
                return Err(self.err(
                    attr_pos,
                    format!("Unsupported attribute '{attr}' on <{name}>"),
                ));
            }
            if attr != "href" {
                return Err(self.err(attr_pos, format!("Unsupported attribute '{attr}' on <a>")));
            }
            if href.is_some() {
                return Err(self.err(attr_pos, "Duplicate 'href' attribute on <a>"));
            }
            let link = sapid::RichMarks {
                link: Some(value),
                ..Default::default()
            };
            link.validate().map_err(|error| self.err(attr_pos, error))?;
            href = link.link;
        }
    }

    fn read_close_tag(&mut self) -> std::result::Result<&'a str, String> {
        let name = self.read_name()?;
        self.skip_ascii_ws();
        if self.peek_byte() != Some(b'>') {
            return Err(self.err(self.pos(), format!("Malformed closing tag </{name}>")));
        }
        self.advance_char();
        Ok(name)
    }
}

fn decode_xml_scalar(code: u32) -> Option<char> {
    let ch = char::from_u32(code)?;
    match code {
        0x09 | 0x0A | 0x0D => Some(ch),
        0x00..=0x1F | 0xFFFE..=0xFFFF => None,
        _ => Some(ch),
    }
}

fn block_kind(tag: &str) -> Option<sapid::RichBlockKind> {
    match tag {
        "p" => Some(sapid::RichBlockKind::Paragraph),
        "blockquote" => Some(sapid::RichBlockKind::Quote),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            Some(sapid::RichBlockKind::Heading(tag.as_bytes()[1] - b'0'))
        }
        _ => None,
    }
}

fn parse(source: &str) -> std::result::Result<sapid::RichDocument, String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err("Source exceeds the editor document limit".into());
    }
    let mut scanner = Scanner::new(source);
    let mut blocks = Vec::new();
    let mut total_runs = 0usize;
    let mut total_text_bytes = 0usize;

    loop {
        scanner.skip_ascii_ws();
        if scanner.eof() {
            break;
        }
        let pos = scanner.pos();
        if scanner.peek_byte() != Some(b'<') {
            return Err(scanner.err(pos, "Unexpected text outside block element"));
        }
        scanner.advance_char();
        if scanner.peek_byte() == Some(b'/') {
            scanner.advance_char();
            let name = scanner.read_close_tag()?;
            return Err(scanner.err(pos, format!("Unexpected closing tag </{name}>")));
        }
        if matches!(scanner.peek_byte(), Some(b'!' | b'?')) {
            return Err(scanner.err(pos, "Unsupported XML directive or comment"));
        }
        let (block_tag, _, self_closing) = scanner.read_open_or_empty_tag(pos)?;
        let kind = block_kind(block_tag)
            .ok_or_else(|| scanner.err(pos, format!("Unsupported block <{block_tag}>")))?;
        if blocks.len() >= MAX_BLOCKS {
            return Err(scanner.err(pos, "Document exceeds the 128-block budget"));
        }

        let mut runs = Vec::new();
        if !self_closing {
            let mut stack: Vec<InlineFrame> = Vec::new();
            let mut marks = sapid::RichMarks::default();
            let mut text_buf = String::new();
            let mut closed_block = false;

            while !scanner.eof() {
                match scanner.peek_byte() {
                    Some(b'<') => {
                        if !text_buf.is_empty() {
                            total_runs += 1;
                            if total_runs > MAX_RUNS {
                                return Err(
                                    scanner.err(scanner.pos(), "Document exceeds the run budget")
                                );
                            }
                            runs.push(sapid::RichRun {
                                text: std::mem::take(&mut text_buf),
                                marks: marks.clone(),
                            });
                        }
                        let tag_pos = scanner.pos();
                        scanner.advance_char();
                        if scanner.peek_byte() == Some(b'/') {
                            scanner.advance_char();
                            let close_name = scanner.read_close_tag()?;
                            if let Some(frame) = stack.pop() {
                                if frame.tag.as_str() != close_name {
                                    return Err(scanner.err(
                                        tag_pos,
                                        format!(
                                            "Mismatched closing tag </{close_name}>, expected </{}>",
                                            frame.tag.as_str()
                                        ),
                                    ));
                                }
                                marks = frame.prev_marks;
                            } else if close_name == block_tag {
                                closed_block = true;
                                break;
                            } else {
                                return Err(scanner.err(
                                    tag_pos,
                                    format!(
                                        "Mismatched closing tag </{close_name}>, expected </{block_tag}>"
                                    ),
                                ));
                            }
                        } else if matches!(scanner.peek_byte(), Some(b'!' | b'?')) {
                            return Err(
                                scanner.err(tag_pos, "Unsupported XML directive or comment")
                            );
                        } else {
                            let (inline_name, href, inline_empty) =
                                scanner.read_open_or_empty_tag(tag_pos)?;
                            let inline = InlineTag::from_name(inline_name).ok_or_else(|| {
                                scanner.err(
                                    tag_pos,
                                    format!("Unsupported inline element <{inline_name}>"),
                                )
                            })?;
                            if inline == InlineTag::A && marks.link.is_some() {
                                return Err(scanner.err(tag_pos, "Nested links are not allowed"));
                            }
                            if stack.len() >= MAX_INLINE_DEPTH {
                                return Err(scanner.err(
                                    tag_pos,
                                    "Inline markup exceeds the nesting depth limit",
                                ));
                            }
                            if !inline_empty {
                                let prev_marks = marks.clone();
                                match inline {
                                    InlineTag::Strong | InlineTag::B => marks.bold = true,
                                    InlineTag::Em | InlineTag::I => marks.italic = true,
                                    InlineTag::Code => marks.code = true,
                                    InlineTag::A => marks.link = href,
                                }
                                stack.push(InlineFrame {
                                    tag: inline,
                                    prev_marks,
                                });
                            }
                        }
                    }
                    Some(b'&') => {
                        let ch = scanner.decode_entity()?;
                        total_text_bytes += ch.len_utf8();
                        if total_text_bytes > MAX_TEXT_BYTES {
                            return Err(
                                scanner.err(scanner.pos(), "Document exceeds the text byte budget")
                            );
                        }
                        text_buf.push(ch);
                    }
                    _ => {
                        let pos = scanner.pos();
                        if let Some(ch) = scanner.advance_char() {
                            if decode_xml_scalar(u32::from(ch)).is_none() {
                                return Err(scanner.err(pos, "Disallowed text character"));
                            }
                            total_text_bytes += ch.len_utf8();
                            if total_text_bytes > MAX_TEXT_BYTES {
                                return Err(scanner
                                    .err(scanner.pos(), "Document exceeds the text byte budget"));
                            }
                            text_buf.push(ch);
                        }
                    }
                }
            }
            if !closed_block {
                if let Some(unclosed) = stack.last() {
                    return Err(scanner.err(
                        scanner.pos(),
                        format!("Unclosed inline tag <{}>", unclosed.tag.as_str()),
                    ));
                }
                return Err(scanner.err(scanner.pos(), format!("Unclosed block tag <{block_tag}>")));
            }
        }
        if runs.is_empty() {
            total_runs += 1;
            if total_runs > MAX_RUNS {
                return Err(scanner.err(pos, "Document exceeds the run budget"));
            }
        }
        blocks.push(sapid::RichBlock { kind, runs });
    }

    sapid::RichDocument::new(blocks).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_round_trip_preserves_escaped_text_and_nested_marks() {
        let source = "<h2>A &amp; B</h2>\n<p><strong><em>both</em></strong> <a href=\"https://example.org/a?b=2&amp;c=3\">link</a></p>\n<blockquote>  spaced <code>x &lt; y &amp; &quot;z&quot; &#39;q&#39; &#x2713;</code>  </blockquote>";
        let document = parse(source).unwrap();
        assert_eq!(
            document.plain_text(),
            "A & B\nboth link\n  spaced x < y & \"z\" 'q' ✓  "
        );
        let serialized = serialize(&document).unwrap();
        let reparsed = parse(&serialized).unwrap();
        assert_eq!(reparsed, document);
        assert_eq!(
            reparsed.blocks.iter().map(|b| b.kind).collect::<Vec<_>>(),
            vec![
                sapid::RichBlockKind::Heading(2),
                sapid::RichBlockKind::Paragraph,
                sapid::RichBlockKind::Quote,
            ]
        );
    }

    #[test]
    fn adjacent_identical_mark_runs_canonicalize_and_unicode_round_trips() {
        let source =
            "<p><strong>你好</strong><strong> 世界 🚀</strong> <b>&amp;</b> <i>斜体</i></p>";
        let document = parse(source).unwrap();
        assert_eq!(document.blocks[0].runs.len(), 5);
        assert_eq!(document.blocks[0].runs[0].text, "你好 世界 🚀");
        assert!(document.blocks[0].runs[0].marks.bold);
        assert_eq!(document.blocks[0].runs[1].text, " ");
        assert_eq!(document.blocks[0].runs[2].text, "&");
        assert!(document.blocks[0].runs[2].marks.bold);
        assert_eq!(document.blocks[0].runs[3].text, " ");
        assert_eq!(document.blocks[0].runs[4].text, "斜体");
        assert!(document.blocks[0].runs[4].marks.italic);
        assert_eq!(parse(&serialize(&document).unwrap()).unwrap(), document);
    }

    #[test]
    fn unsupported_elements_attributes_mismatches_and_budgets_report_source_locations() {
        assert!(parse("<table/>").unwrap_err().contains("1:1"));
        assert!(parse("<p><unknown/></p>").unwrap_err().contains("1:4"));
        assert!(parse("<p><a href=\"unknown:example\">link</a></p>").is_err());
        assert!(parse("<p><a href=\"https://example.org\"><a href=\"https://example.org\">nested</a></a></p>").unwrap_err().contains("Nested links"));
        assert!(
            parse("<p data-x=\"1\">hi</p>")
                .unwrap_err()
                .contains("Unsupported attribute")
        );
        assert!(
            parse("<p><a title=\"x\" href=\"https://example.org\">hi</a></p>")
                .unwrap_err()
                .contains("Unsupported attribute")
        );
        assert!(
            parse("<p><a>missing</a></p>")
                .unwrap_err()
                .contains("requires href")
        );
        assert!(parse("<p><strong>a</em></p>").unwrap_err().contains("1:13"));
        assert!(
            parse("<p>unclosed")
                .unwrap_err()
                .contains("Unclosed block tag")
        );
        assert!(
            parse("<p>&unknown;</p>")
                .unwrap_err()
                .contains("Unknown entity")
        );
        assert!(
            parse("<p>&#0;</p>")
                .unwrap_err()
                .contains("Disallowed character reference")
        );
        for source in ["<p>&#xFFFF;</p>", "<p>&#+1;</p>", "<p>\u{1}</p>"] {
            assert!(parse(source).unwrap_err().contains("1:4"));
        }
        assert!(parse("stray").unwrap_err().contains("1:1"));
        assert!(parse(&format!("<p>{}</p>", "a".repeat(MAX_SOURCE_BYTES))).is_err());
        let deep = format!(
            "<p>{}hi{}</p>",
            "<strong>".repeat(MAX_INLINE_DEPTH + 1),
            "</strong>".repeat(MAX_INLINE_DEPTH + 1)
        );
        assert!(parse(&deep).unwrap_err().contains("nesting depth"));
    }

    #[test]
    fn serialized_source_fits_the_parser_budget_and_empty_links_are_validated() {
        let escaped = parse(&format!("<p>{}</p>", "&amp;".repeat(1_000))).unwrap();
        assert_eq!(parse(&serialize(&escaped).unwrap()).unwrap(), escaped);

        let oversized = sapid::RichDocument::new(vec![sapid::RichBlock {
            kind: sapid::RichBlockKind::Paragraph,
            runs: vec![sapid::RichRun {
                text: "&".repeat(MAX_SOURCE_BYTES / 5),
                marks: sapid::RichMarks::default(),
            }],
        }])
        .unwrap();
        assert!(
            serialize(&oversized)
                .unwrap_err()
                .contains("source editor limit")
        );
        assert!(
            parse("<p><a href='invalid:target'/></p>")
                .unwrap_err()
                .contains("1:7")
        );
    }

    #[test]
    fn failed_apply_keeps_draft_and_previous_accepted_document_and_recovers() {
        let app = glory::ui::App::memory();
        app.mount(demo(sapid::Theme::default())).unwrap();
        let all = |app: &glory::ui::App| {
            let mut pending = app.tree().roots().to_vec();
            let mut out = Vec::new();
            while let Some(id) = pending.pop() {
                pending.extend(app.tree().node(id).unwrap().children.iter().copied());
                out.push(id);
            }
            out
        };
        let button = |app: &glory::ui::App, label: &str| {
            all(app)
                .into_iter()
                .find(|id| {
                    matches!(
                        app.tree().node(*id).unwrap().descriptor.view().props,
                        glory::render::Props::Button(p) if p.label == label
                    )
                })
                .unwrap()
        };
        let textarea = |app: &glory::ui::App| {
            all(app).into_iter().find(|id| {
                matches!(
                    app.tree().node(*id).unwrap().descriptor.view().props,
                    glory::render::Props::Input(_)
                ) && app
                    .tree()
                    .node(*id)
                    .unwrap()
                    .descriptor
                    .view()
                    .name
                    .as_deref()
                    == Some("Document source")
            })
        };
        let input_props = |app: &glory::ui::App, id| {
            let tree = app.tree();
            let glory::render::Props::Input(props) = tree.node(id).unwrap().descriptor.view().props
            else {
                panic!("expected textarea input");
            };
            props.clone()
        };

        // Switch to source mode.
        app.dispatch(button(&app, "Edit source"), glory::render::Event::Activate)
            .unwrap();
        let input = textarea(&app).unwrap();
        let initial_props = input_props(&app, input);

        // Enter invalid source and try to apply.
        let bad = "<p><strong>broken</em></p>";
        app.dispatch(
            input,
            glory::render::Event::ValueChanged {
                value: bad.into(),
                revision: initial_props.revision,
                composing: false,
            },
        )
        .unwrap();
        app.dispatch(button(&app, "Apply source"), glory::render::Event::Activate)
            .unwrap();

        // Remains in source mode, keeps user's draft, and displays error location.
        let ta = textarea(&app).unwrap();
        let props = input_props(&app, ta);
        assert_eq!(props.value, bad);
        assert!(all(&app).into_iter().any(|id| {
            matches!(
                app.tree().node(id).unwrap().descriptor.view().props,
                glory::render::Props::Text(t) if t.content.contains("Mismatched closing tag")
            )
        }));

        // Fix source and apply; returns to rich editor preview and clears error.
        let good = "<h1>Updated</h1>";
        app.dispatch(
            ta,
            glory::render::Event::ValueChanged {
                value: good.into(),
                revision: props.revision,
                composing: false,
            },
        )
        .unwrap();
        app.dispatch(button(&app, "Apply source"), glory::render::Event::Activate)
            .unwrap();
        assert!(textarea(&app).is_none());
        assert!(all(&app).into_iter().any(|id| {
            matches!(
                app.tree().node(id).unwrap().descriptor.view().props,
                glory::render::Props::RichEditor(r) if r.document.plain_text() == "Updated"
            )
        }));
    }
}
