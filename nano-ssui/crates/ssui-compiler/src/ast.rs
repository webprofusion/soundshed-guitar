//! Raw XML/XAML AST with source spans for accurate compile-time diagnostics.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub file: String,
    pub line: usize,
    pub col: usize,
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.col)
    }
}

#[derive(Debug, Clone)]
pub struct XmlDocument {
    pub root: XmlElement,
}

#[derive(Debug, Clone)]
pub struct XmlElement {
    pub tag: String,
    pub attrs: Vec<XmlAttr>,
    pub children: Vec<XmlNode>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct XmlAttr {
    pub name: String,
    pub value: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum XmlNode {
    Element(XmlElement),
    Text { content: String, span: Span },
}

impl XmlElement {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.value.as_str())
    }

    pub fn attr_span(&self, name: &str) -> Option<&Span> {
        self.attrs.iter().find(|a| a.name == name).map(|a| &a.span)
    }
}
