//! Zero-dependency XML/XAML parser for `.ssui.xml` declarative UI templates.
//!
//! Supports:
//! - XML declaration (`<?xml ...?>`) and comments (`<!-- ... -->`)
//! - Quoted attributes (`name="value"` or `name='value'`) and shorthand boolean attributes
//! - Entity unescaping (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&#...;`)
//! - Self-closing tags (`<Icon ... />`) and nested children
//! - Exact file:line:col diagnostics on syntax errors

use crate::ast::{Span, XmlAttr, XmlDocument, XmlElement, XmlNode};

#[derive(Debug, Clone)]
pub struct ParseError {
    pub span: Span,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: parse error: {}", self.span, self.message)
    }
}

impl std::error::Error for ParseError {}

struct Cursor<'a> {
    file: &'a str,
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> Cursor<'a> {
    fn new(file: &'a str, src: &'a str) -> Self {
        Self {
            file,
            src,
            bytes: src.as_bytes(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn span(&self) -> Span {
        Span {
            file: self.file.to_string(),
            line: self.line,
            col: self.col,
        }
    }

    fn err(&self, msg: impl Into<String>) -> ParseError {
        ParseError {
            span: self.span(),
            message: msg.into(),
        }
    }

    fn eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn starts_with(&self, s: &str) -> bool {
        self.src[self.pos..].starts_with(s)
    }

    fn bump_char(&mut self) -> Option<char> {
        let ch = self.src[self.pos..].chars().next()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn advance_str(&mut self, s: &str) {
        for _ in s.chars() {
            self.bump_char();
        }
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b.is_ascii_whitespace() {
                self.bump_char();
            } else {
                break;
            }
        }
    }

    fn skip_trivia(&mut self) -> Result<(), ParseError> {
        loop {
            self.skip_ws();
            if self.starts_with("<!--") {
                let start_span = self.span();
                self.advance_str("<!--");
                while !self.eof() && !self.starts_with("-->") {
                    self.bump_char();
                }
                if !self.starts_with("-->") {
                    return Err(ParseError {
                        span: start_span,
                        message: "unterminated XML comment".into(),
                    });
                }
                self.advance_str("-->");
                continue;
            }
            if self.starts_with("<?") {
                let start_span = self.span();
                self.advance_str("<?");
                while !self.eof() && !self.starts_with("?>") {
                    self.bump_char();
                }
                if !self.starts_with("?>") {
                    return Err(ParseError {
                        span: start_span,
                        message: "unterminated XML processing instruction".into(),
                    });
                }
                self.advance_str("?>");
                continue;
            }
            break;
        }
        Ok(())
    }

    fn parse_name(&mut self) -> Result<String, ParseError> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b':' || b == b'.' {
                self.bump_char();
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(self.err("expected identifier"));
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn parse_attr_value(&mut self) -> Result<String, ParseError> {
        let quote = match self.peek() {
            Some(b'"') => '"',
            Some(b'\'') => '\'',
            _ => return Err(self.err("expected quoted attribute value")),
        };
        let start_span = self.span();
        self.bump_char();
        let mut raw = String::new();
        while let Some(ch) = self.bump_char() {
            if ch == quote {
                return unescape_xml(&raw, &start_span);
            }
            raw.push(ch);
        }
        Err(ParseError {
            span: start_span,
            message: "unterminated attribute string".into(),
        })
    }

    fn parse_element(&mut self) -> Result<XmlElement, ParseError> {
        self.skip_trivia()?;
        let span = self.span();
        if self.peek() != Some(b'<') {
            return Err(self.err("expected '<' to start element"));
        }
        self.bump_char();
        if self.peek() == Some(b'/') {
            return Err(self.err("unexpected closing tag"));
        }
        let tag = self.parse_name()?;
        let mut attrs = Vec::new();
        loop {
            self.skip_ws();
            if self.eof() {
                return Err(ParseError {
                    span,
                    message: format!("unterminated opening tag <{tag}>"),
                });
            }
            if self.starts_with("/>") {
                self.advance_str("/>");
                return Ok(XmlElement {
                    tag,
                    attrs,
                    children: Vec::new(),
                    span,
                });
            }
            if self.peek() == Some(b'>') {
                self.bump_char();
                break;
            }
            let attr_span = self.span();
            let name = self.parse_name()?;
            self.skip_ws();
            let value = if self.peek() == Some(b'=') {
                self.bump_char();
                self.skip_ws();
                self.parse_attr_value()?
            } else {
                "true".to_string()
            };
            attrs.push(XmlAttr {
                name,
                value,
                span: attr_span,
            });
        }

        let mut children = Vec::new();
        loop {
            if self.eof() {
                return Err(ParseError {
                    span,
                    message: format!("unclosed element <{tag}>"),
                });
            }
            if self.starts_with("<!--") {
                self.skip_trivia()?;
                continue;
            }
            if self.starts_with("</") {
                let close_span = self.span();
                self.advance_str("</");
                self.skip_ws();
                let close_tag = self.parse_name()?;
                self.skip_ws();
                if self.peek() != Some(b'>') {
                    return Err(self.err("expected '>' after closing tag name"));
                }
                self.bump_char();
                if close_tag != tag {
                    return Err(ParseError {
                        span: close_span,
                        message: format!("mismatched closing tag </{close_tag}>, expected </{tag}>"),
                    });
                }
                break;
            }
            if self.starts_with("<![CDATA[") {
                let cdata_span = self.span();
                self.advance_str("<![CDATA[");
                let start = self.pos;
                while !self.eof() && !self.starts_with("]]>") {
                    self.bump_char();
                }
                if !self.starts_with("]]>") {
                    return Err(ParseError {
                        span: cdata_span,
                        message: "unterminated CDATA section".into(),
                    });
                }
                let content = self.src[start..self.pos].to_string();
                self.advance_str("]]>");
                children.push(XmlNode::Text {
                    content,
                    span: cdata_span,
                });
                continue;
            }
            if self.peek() == Some(b'<') {
                let child = self.parse_element()?;
                children.push(XmlNode::Element(child));
            } else {
                let text_span = self.span();
                let start = self.pos;
                while !self.eof() && self.peek() != Some(b'<') {
                    self.bump_char();
                }
                let raw = &self.src[start..self.pos];
                let unescaped = unescape_xml(raw, &text_span)?;
                if !unescaped.trim().is_empty() {
                    children.push(XmlNode::Text {
                        content: unescaped,
                        span: text_span,
                    });
                }
            }
        }

        Ok(XmlElement {
            tag,
            attrs,
            children,
            span,
        })
    }
}

fn unescape_xml(raw: &str, span: &Span) -> Result<String, ParseError> {
    if !raw.contains('&') {
        return Ok(raw.to_string());
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let Some(semi) = after.find(';') else {
            return Err(ParseError {
                span: span.clone(),
                message: "unterminated XML entity reference (missing ';')".into(),
            });
        };
        let entity = &after[..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            s if s.starts_with("#x") || s.starts_with("#X") => {
                let code = u32::from_str_radix(&s[2..], 16).map_err(|_| ParseError {
                    span: span.clone(),
                    message: format!("invalid hex XML entity '&{s};'"),
                })?;
                let ch = char::from_u32(code).ok_or_else(|| ParseError {
                    span: span.clone(),
                    message: format!("invalid unicode scalar in XML entity '&{s};'"),
                })?;
                out.push(ch);
            }
            s if s.starts_with('#') => {
                let code = s[1..].parse::<u32>().map_err(|_| ParseError {
                    span: span.clone(),
                    message: format!("invalid numeric XML entity '&{s};'"),
                })?;
                let ch = char::from_u32(code).ok_or_else(|| ParseError {
                    span: span.clone(),
                    message: format!("invalid unicode scalar in XML entity '&{s};'"),
                })?;
                out.push(ch);
            }
            other => {
                return Err(ParseError {
                    span: span.clone(),
                    message: format!("unknown XML entity '&{other};'"),
                });
            }
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

pub fn parse_xml(file: &str, src: &str) -> Result<XmlDocument, ParseError> {
    let mut cursor = Cursor::new(file, src);
    cursor.skip_trivia()?;
    let root = cursor.parse_element()?;
    cursor.skip_trivia()?;
    if !cursor.eof() {
        return Err(cursor.err("unexpected trailing content after root element"));
    }
    Ok(XmlDocument { root })
}
