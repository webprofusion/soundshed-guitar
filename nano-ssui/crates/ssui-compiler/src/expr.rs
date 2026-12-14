//! Language-agnostic expression & action parser for `.ssui.xml` templates.
//!
//! Strictly forbids host-language syntax (Rust closures, `::`, `format!`, C++ `->`, etc.)
//! so every `.ssui.xml` template is guaranteed to compile cleanly to BOTH Rust Rune and
//! C++20 Nano Q (Cycfi Elements).

use crate::ast::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Token(String),
    Path(Vec<String>),
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Call {
        func: String,
        args: Vec<Expr>,
        named_args: Vec<(String, Expr)>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Neg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
}

/// A typed, language-agnostic action invocation, e.g. `SavePreset`, `StepPreset(-1)`, `LoadPreset(item.id)`.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionCall {
    pub name: String,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct ExprError {
    pub span: Span,
    pub message: String,
}

impl std::fmt::Display for ExprError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: expression error: {}", self.span, self.message)
    }
}

impl std::error::Error for ExprError {}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),
    Token(String),
    Dot,
    Comma,
    Eq,
    LParen,
    RParen,
    Question,
    Colon,
    Bang,
    EqEq,
    BangEq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Plus,
    Minus,
    Star,
    Slash,
    Eof,
}

fn tokenize(src: &str, span: &Span) -> Result<Vec<Tok>, ExprError> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Reject obvious host-language leaks immediately with helpful diagnostics
        if b == b'|' && (i + 1 >= bytes.len() || bytes[i + 1] != b'|') {
            return Err(ExprError {
                span: span.clone(),
                message: "closures ('|...|') are forbidden in templates; use a named action like onClick=\"SavePreset\"".into(),
            });
        }
        if b == b':' && i + 1 < bytes.len() && bytes[i + 1] == b':' {
            return Err(ExprError {
                span: span.clone(),
                message: "host path separator '::' is forbidden in templates; use string literals or ViewModel paths".into(),
            });
        }
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'>' {
            return Err(ExprError {
                span: span.clone(),
                message: "C++ '->' is forbidden in templates; use dot paths like 'vm.preset.name'".into(),
            });
        }

        match b {
            b'.' => {
                out.push(Tok::Dot);
                i += 1;
            }
            b',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            b'(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            b')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            b'?' => {
                out.push(Tok::Question);
                i += 1;
            }
            b':' => {
                out.push(Tok::Colon);
                i += 1;
            }
            b'+' => {
                out.push(Tok::Plus);
                i += 1;
            }
            b'-' => {
                out.push(Tok::Minus);
                i += 1;
            }
            b'*' => {
                out.push(Tok::Star);
                i += 1;
            }
            b'/' => {
                out.push(Tok::Slash);
                i += 1;
            }
            b'=' if i + 1 < bytes.len() && bytes[i + 1] == b'=' => {
                out.push(Tok::EqEq);
                i += 2;
            }
            b'=' => {
                out.push(Tok::Eq);
                i += 1;
            }
            b'!' if i + 1 < bytes.len() && bytes[i + 1] == b'=' => {
                out.push(Tok::BangEq);
                i += 2;
            }
            b'!' => {
                out.push(Tok::Bang);
                i += 1;
            }
            b'<' if i + 1 < bytes.len() && bytes[i + 1] == b'=' => {
                out.push(Tok::Le);
                i += 2;
            }
            b'<' => {
                out.push(Tok::Lt);
                i += 1;
            }
            b'>' if i + 1 < bytes.len() && bytes[i + 1] == b'=' => {
                out.push(Tok::Ge);
                i += 2;
            }
            b'>' => {
                out.push(Tok::Gt);
                i += 1;
            }
            b'&' if i + 1 < bytes.len() && bytes[i + 1] == b'&' => {
                out.push(Tok::AndAnd);
                i += 2;
            }
            b'|' if i + 1 < bytes.len() && bytes[i + 1] == b'|' => {
                out.push(Tok::OrOr);
                i += 2;
            }
            b'\'' | b'"' => {
                let q = b;
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < bytes.len() {
                    let ch = src[i..].chars().next().unwrap();
                    i += ch.len_utf8();
                    if ch as u32 == q as u32 {
                        closed = true;
                        break;
                    }
                    if ch == '\\' && i < bytes.len() {
                        let esc = src[i..].chars().next().unwrap();
                        i += esc.len_utf8();
                        match esc {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            '\\' => s.push('\\'),
                            '\'' => s.push('\''),
                            '"' => s.push('"'),
                            other => s.push(other),
                        }
                    } else {
                        s.push(ch);
                    }
                }
                if !closed {
                    return Err(ExprError {
                        span: span.clone(),
                        message: "unterminated string literal in expression".into(),
                    });
                }
                out.push(Tok::Str(s));
            }
            c if c.is_ascii_digit() => {
                let start = i;
                let mut is_float = false;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
                    is_float = true;
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let raw = &src[start..i];
                if is_float {
                    let f = raw.parse::<f64>().map_err(|_| ExprError {
                        span: span.clone(),
                        message: format!("invalid float '{raw}'"),
                    })?;
                    out.push(Tok::Float(f));
                } else {
                    let n = raw.parse::<i64>().map_err(|_| ExprError {
                        span: span.clone(),
                        message: format!("invalid integer '{raw}'"),
                    })?;
                    out.push(Tok::Int(n));
                }
            }
            b'$' => {
                i += 1;
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric()
                        || bytes[i] == b'_'
                        || bytes[i] == b'.'
                        || bytes[i] == b'-')
                {
                    i += 1;
                }
                let name = &src[start..i];
                if name.is_empty() {
                    return Err(ExprError {
                        span: span.clone(),
                        message: "expected design token name after '$' (e.g. $weight.bold)".into(),
                    });
                }
                out.push(Tok::Token(name.to_string()));
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let id = &src[start..i];
                if i < bytes.len() && bytes[i] == b'!' {
                    return Err(ExprError {
                        span: span.clone(),
                        message: format!("Rust macro '{id}!' is forbidden in language-agnostic templates"),
                    });
                }
                out.push(Tok::Ident(id.to_string()));
            }
            other => {
                return Err(ExprError {
                    span: span.clone(),
                    message: format!("unexpected character '{}' in expression '{src}'", other as char),
                });
            }
        }
    }
    out.push(Tok::Eof);
    Ok(out)
}

struct ExprParser<'a> {
    toks: Vec<Tok>,
    pos: usize,
    span: &'a Span,
}

impl<'a> ExprParser<'a> {
    fn peek(&self) -> &Tok {
        self.toks.get(self.pos).unwrap_or(&Tok::Eof)
    }

    fn bump(&mut self) -> Tok {
        let t = self.peek().clone();
        if self.pos < self.toks.len() {
            self.pos += 1;
        }
        t
    }

    fn parse_ternary(&mut self) -> Result<Expr, ExprError> {
        let cond = self.parse_or()?;
        if *self.peek() == Tok::Question {
            self.bump();
            let then_expr = self.parse_ternary()?;
            if *self.peek() != Tok::Colon {
                return Err(ExprError {
                    span: self.span.clone(),
                    message: "expected ':' in ternary expression".into(),
                });
            }
            self.bump();
            let else_expr = self.parse_ternary()?;
            return Ok(Expr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            });
        }
        Ok(cond)
    }

    fn parse_or(&mut self) -> Result<Expr, ExprError> {
        let mut lhs = self.parse_and()?;
        while *self.peek() == Tok::OrOr {
            self.bump();
            let rhs = self.parse_and()?;
            lhs = Expr::Binary {
                op: BinaryOp::Or,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<Expr, ExprError> {
        let mut lhs = self.parse_eq()?;
        while *self.peek() == Tok::AndAnd {
            self.bump();
            let rhs = self.parse_eq()?;
            lhs = Expr::Binary {
                op: BinaryOp::And,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_eq(&mut self) -> Result<Expr, ExprError> {
        let mut lhs = self.parse_cmp()?;
        loop {
            let op = match self.peek() {
                Tok::EqEq => BinaryOp::Eq,
                Tok::BangEq => BinaryOp::Ne,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_cmp()?;
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self) -> Result<Expr, ExprError> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Tok::Lt => BinaryOp::Lt,
                Tok::Le => BinaryOp::Le,
                Tok::Gt => BinaryOp::Gt,
                Tok::Ge => BinaryOp::Ge,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_add()?;
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<Expr, ExprError> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinaryOp::Add,
                Tok::Minus => BinaryOp::Sub,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_mul()?;
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<Expr, ExprError> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Tok::Star => BinaryOp::Mul,
                Tok::Slash => BinaryOp::Div,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_unary()?;
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, ExprError> {
        match self.peek() {
            Tok::Bang => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            Tok::Minus => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, ExprError> {
        match self.bump() {
            Tok::Int(n) => Ok(Expr::Int(n)),
            Tok::Float(f) => Ok(Expr::Float(f)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Token(name) => Ok(Expr::Token(name)),
            Tok::LParen => {
                let inner = self.parse_ternary()?;
                if *self.peek() != Tok::RParen {
                    return Err(ExprError {
                        span: self.span.clone(),
                        message: "expected ')' in expression".into(),
                    });
                }
                self.bump();
                Ok(inner)
            }
            Tok::Ident(id) => {
                if id == "true" {
                    return Ok(Expr::Bool(true));
                }
                if id == "false" {
                    return Ok(Expr::Bool(false));
                }
                if *self.peek() == Tok::LParen {
                    self.bump();
                    let mut args = Vec::new();
                    let mut named_args = Vec::new();
                    if *self.peek() != Tok::RParen {
                        loop {
                            let is_named = matches!(self.peek(), Tok::Ident(_))
                                && self.toks.get(self.pos + 1) == Some(&Tok::Eq);
                            if is_named {
                                let Tok::Ident(k) = self.bump() else { unreachable!() };
                                self.bump(); // '='
                                let v = self.parse_ternary()?;
                                named_args.push((k, v));
                            } else {
                                args.push(self.parse_ternary()?);
                            }
                            if *self.peek() == Tok::Comma {
                                self.bump();
                            } else {
                                break;
                            }
                        }
                    }
                    if *self.peek() != Tok::RParen {
                        return Err(ExprError {
                            span: self.span.clone(),
                            message: format!("expected ')' after arguments to '{id}'"),
                        });
                    }
                    self.bump();
                    return Ok(Expr::Call { func: id, args, named_args });
                }
                let mut segs = vec![id];
                while *self.peek() == Tok::Dot {
                    self.bump();
                    match self.bump() {
                        Tok::Ident(next) => segs.push(next),
                        other => {
                            return Err(ExprError {
                                span: self.span.clone(),
                                message: format!("expected property name after '.', found {other:?}"),
                            });
                        }
                    }
                }
                Ok(Expr::Path(segs))
            }
            other => Err(ExprError {
                span: self.span.clone(),
                message: format!("unexpected token {other:?} in expression"),
            }),
        }
    }
}

pub fn parse_expr(src: &str, span: &Span) -> Result<Expr, ExprError> {
    let toks = tokenize(src, span)?;
    let mut p = ExprParser { toks, pos: 0, span };
    let e = p.parse_ternary()?;
    if *p.peek() != Tok::Eof {
        return Err(ExprError {
            span: span.clone(),
            message: format!("unexpected trailing token {:?} in expression '{src}'", p.peek()),
        });
    }
    Ok(e)
}

pub fn parse_action(src: &str, span: &Span) -> Result<ActionCall, ExprError> {
    let trimmed = src.trim();
    let inner = if trimmed.starts_with('{') && trimmed.ends_with('}') {
        trimmed[1..trimmed.len() - 1].trim()
    } else {
        trimmed
    };
    let toks = tokenize(inner, span)?;
    let mut p = ExprParser { toks, pos: 0, span };
    let name = match p.bump() {
        Tok::Ident(id) => id,
        other => {
            return Err(ExprError {
                span: span.clone(),
                message: format!("expected action name, found {other:?}"),
            });
        }
    };
    let mut args = Vec::new();
    if *p.peek() == Tok::LParen {
        p.bump();
        if *p.peek() != Tok::RParen {
            loop {
                args.push(p.parse_ternary()?);
                if *p.peek() == Tok::Comma {
                    p.bump();
                } else {
                    break;
                }
            }
        }
        if *p.peek() != Tok::RParen {
            return Err(ExprError {
                span: span.clone(),
                message: format!("expected ')' in action '{name}(...)'"),
            });
        }
        p.bump();
    }
    if *p.peek() != Tok::Eof {
        return Err(ExprError {
            span: span.clone(),
            message: format!("unexpected trailing tokens in action '{src}'"),
        });
    }
    Ok(ActionCall { name, args })
}
