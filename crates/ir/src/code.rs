#![allow(clippy::result_large_err)]
//! Stage 43 code escape hatch: safe GDScript-subset modules stored in the
//! project IR, statically validated into an AST, interpreted identically by
//! the Rust simulator and the generated Godot runtime, and bridged with the
//! stage 42 behaviour graph through declared API calls only.

use crate::types::Project;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const CODE_SCHEMA_VERSION: u32 = 1;
pub const CODE_LANGUAGE: &str = "gdscript-safe-subset";
pub const CODE_MAX_MODULES: usize = 8;
pub const CODE_MAX_SOURCE_BYTES: usize = 8192;
pub const CODE_MAX_LINES: usize = 320;
pub const CODE_MAX_LINE_CHARS: usize = 200;
pub const CODE_MAX_FUNCTIONS: usize = 16;
pub const CODE_MAX_PARAMS: usize = 4;
pub const CODE_MAX_LOOP_SPAN: i64 = 256;
pub const CODE_MAX_LOOP_WORK: i64 = 2048;
pub const CODE_MAX_HISTORY: usize = 20;
pub const CODE_MAX_RUNTIME_OPS: u32 = 5000;
pub const CODE_API_FUNCTIONS: [&str; 7] = [
    "api_add_score",
    "api_get_var",
    "api_set_var",
    "api_play_sound",
    "api_trigger_graph",
    "api_log",
    "api_spawn",
];
pub const CODE_BUILTINS: [&str; 7] = ["str", "int", "float", "bool", "min", "max", "clamp"];
pub const CODE_BANNED_IDENTIFIERS: [&str; 29] = [
    "OS",
    "FileAccess",
    "DirAccess",
    "HTTPRequest",
    "HTTPClient",
    "StreamPeer",
    "StreamPeerTCP",
    "StreamPeerTLS",
    "TCPServer",
    "UDPServer",
    "WebSocketPeer",
    "ResourceLoader",
    "ResourceSaver",
    "ProjectSettings",
    "Engine",
    "ClassDB",
    "Input",
    "DisplayServer",
    "RenderingServer",
    "PhysicsServer",
    "NetworkedMultiplayer",
    "get_tree",
    "get_node",
    "get_parent",
    "queue_free",
    "preload",
    "load",
    "print",
    "while",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CodeSnapshot {
    #[serde(default)]
    pub revision: u32,
    pub source: String,
    #[serde(default)]
    pub summary_fa: String,
    #[serde(default)]
    pub summary_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CodeModule {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default = "default_code_lang")]
    pub language: String,
    #[serde(default)]
    pub source: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Previous source versions captured when the module changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<CodeSnapshot>,
}

fn default_code_lang() -> String {
    CODE_LANGUAGE.into()
}
fn default_true() -> bool {
    true
}
fn default_code_schema() -> u32 {
    CODE_SCHEMA_VERSION
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CodeConfig {
    #[serde(default = "default_code_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub modules: Vec<CodeModule>,
}

impl Default for CodeConfig {
    fn default() -> Self {
        Self {
            schema_version: CODE_SCHEMA_VERSION,
            modules: Vec::new(),
        }
    }
}

impl CodeConfig {
    pub fn is_default(&self) -> bool {
        self.schema_version == CODE_SCHEMA_VERSION && self.modules.is_empty()
    }
    pub fn is_active(&self) -> bool {
        self.modules
            .iter()
            .any(|m| m.enabled && !m.source.trim().is_empty())
    }
    pub fn module(&self, id: &str) -> Option<&CodeModule> {
        self.modules.iter().find(|m| m.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CodeIssue {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    pub hint_fa: String,
    pub hint_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default)]
    pub module_id: String,
}

impl CodeIssue {
    fn new(
        code: &str,
        line: Option<usize>,
        module_id: &str,
        fa: impl Into<String>,
        en: impl Into<String>,
        hint_fa: impl Into<String>,
        hint_en: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            hint_fa: hint_fa.into(),
            hint_en: hint_en.into(),
            line: line.map(|l| l as u32),
            module_id: module_id.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Str(String),
    Bool(bool),
    Null,
    Var(String),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Un(UnOp, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AugOp {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Func {
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
        line: usize,
    },
    Var {
        name: String,
        init: Expr,
        line: usize,
    },
    Assign {
        name: String,
        value: Expr,
        line: usize,
    },
    AugAssign {
        name: String,
        op: AugOp,
        value: Expr,
        line: usize,
    },
    If {
        branches: Vec<(Expr, Vec<Stmt>, usize)>,
        else_body: Vec<Stmt>,
        line: usize,
    },
    For {
        var: String,
        start: i64,
        end: i64,
        body: Vec<Stmt>,
        line: usize,
    },
    Return {
        value: Option<Expr>,
        line: usize,
    },
    ExprStmt {
        expr: Expr,
        line: usize,
    },
    Pass,
    Break {
        line: usize,
    },
    Continue {
        line: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionDef {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub functions: Vec<FunctionDef>,
}

impl Program {
    pub fn function(&self, name: &str) -> Option<&FunctionDef> {
        self.functions.iter().find(|f| f.name == name)
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Op(String),
    LParen,
    RParen,
    Comma,
    Colon,
    Eq,
}

fn tokenize(text: &str, line_no: usize, module_id: &str) -> Result<Vec<Tok>, CodeIssue> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '#' {
            break;
        }
        if c.is_ascii_digit() {
            let start = i;
            let mut dot = false;
            while i < chars.len() && (chars[i].is_ascii_digit() || (chars[i] == '.' && !dot)) {
                if chars[i] == '.' {
                    dot = true;
                }
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            let n = s.parse::<f64>().map_err(|_| {
                CodeIssue::new(
                    "CODE_SYNTAX",
                    Some(line_no),
                    module_id,
                    format!("عدد «{s}» در خط {line_no} خوانده نشد."),
                    format!("Number \"{s}\" on line {line_no} could not be read."),
                    "عدد رو ساده و بدون علامت اضافه بنویس.",
                    "Write a simple number without extra marks.",
                )
            })?;
            out.push(Tok::Num(n));
            continue;
        }
        if c == '"' || c == '\'' {
            let quote = c;
            i += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                let ch = chars[i];
                if ch == '\\' && i + 1 < chars.len() {
                    let nx = chars[i + 1];
                    s.push(match nx {
                        'n' => '\n',
                        't' => '\t',
                        _ => nx,
                    });
                    i += 2;
                    continue;
                }
                if ch == quote {
                    closed = true;
                    i += 1;
                    break;
                }
                s.push(ch);
                i += 1;
            }
            if !closed {
                return Err(CodeIssue::new(
                    "CODE_SYNTAX",
                    Some(line_no),
                    module_id,
                    format!("گیومهٔ متن در خط {line_no} بسته نشده."),
                    format!("A string quote on line {line_no} is not closed."),
                    "آخر متن یک گیومهٔ بسته بذار، مثلاً \"سلام\".",
                    "Close the text with a matching quote, for example \"hello\".",
                ));
            }
            out.push(Tok::Str(s));
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            out.push(Tok::Ident(s));
            continue;
        }
        match c {
            '(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            ',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            ':' => {
                out.push(Tok::Colon);
                i += 1;
            }
            '=' => {
                if i + 1 < chars.len() && chars[i + 1] == '=' {
                    out.push(Tok::Op("==".into()));
                    i += 2;
                } else {
                    out.push(Tok::Eq);
                    i += 1;
                }
            }
            '+' | '-' | '*' | '/' | '%' => {
                if i + 1 < chars.len() && chars[i + 1] == '=' {
                    out.push(Tok::Op(format!("{c}=")));
                    i += 2;
                } else {
                    out.push(Tok::Op(c.to_string()));
                    i += 1;
                }
            }
            '!' if i + 1 < chars.len() && chars[i + 1] == '=' => {
                out.push(Tok::Op("!=".into()));
                i += 2;
            }
            '<' | '>' => {
                if i + 1 < chars.len() && chars[i + 1] == '=' {
                    out.push(Tok::Op(format!("{c}=")));
                    i += 2;
                } else {
                    out.push(Tok::Op(c.to_string()));
                    i += 1;
                }
            }
            _ => {
                return Err(CodeIssue::new(
                    "CODE_SYNTAX",
                    Some(line_no),
                    module_id,
                    format!("نویسهٔ «{c}» در خط {line_no} در کد امن مجاز نیست."),
                    format!("The character \"{c}\" on line {line_no} is not allowed in safe code."),
                    "فقط از نوشتن عدد، متن، متغیر، if و for استفاده کن.",
                    "Use only numbers, text, variables, if and for.",
                ));
            }
        }
    }
    Ok(out)
}

struct ExprParser<'a> {
    toks: Vec<Tok>,
    pos: usize,
    line: usize,
    module_id: &'a str,
}

impl<'a> ExprParser<'a> {
    fn err(
        &self,
        fa: impl Into<String>,
        en: impl Into<String>,
        hfa: impl Into<String>,
        hen: impl Into<String>,
    ) -> CodeIssue {
        CodeIssue::new(
            "CODE_SYNTAX",
            Some(self.line),
            self.module_id,
            fa,
            en,
            hfa,
            hen,
        )
    }
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn parse(&mut self) -> Result<Expr, CodeIssue> {
        let e = self.parse_or()?;
        if self.pos != self.toks.len() {
            return Err(self.err(
                format!("یک بخش اضافه در عبارت خط {} مونده.", self.line),
                format!(
                    "There is an extra part left in the expression on line {}.",
                    self.line
                ),
                "بین عملگرها و پرانتزها رو چک کن.",
                "Check the operators and parentheses.",
            ));
        }
        Ok(e)
    }
    fn parse_or(&mut self) -> Result<Expr, CodeIssue> {
        let mut left = self.parse_and()?;
        while let Some(Tok::Ident(id)) = self.peek() {
            if id == "or" {
                self.next();
                let right = self.parse_and()?;
                left = Expr::Bin(BinOp::Or, Box::new(left), Box::new(right));
            } else {
                break;
            }
        }
        Ok(left)
    }
    fn parse_and(&mut self) -> Result<Expr, CodeIssue> {
        let mut left = self.parse_not()?;
        while let Some(Tok::Ident(id)) = self.peek() {
            if id == "and" {
                self.next();
                let right = self.parse_not()?;
                left = Expr::Bin(BinOp::And, Box::new(left), Box::new(right));
            } else {
                break;
            }
        }
        Ok(left)
    }
    fn parse_not(&mut self) -> Result<Expr, CodeIssue> {
        if let Some(Tok::Ident(id)) = self.peek() {
            if id == "not" {
                self.next();
                let inner = self.parse_not()?;
                return Ok(Expr::Un(UnOp::Not, Box::new(inner)));
            }
        }
        self.parse_cmp()
    }
    fn parse_cmp(&mut self) -> Result<Expr, CodeIssue> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op(o)) => match o.as_str() {
                    "==" => Some(BinOp::Eq),
                    "!=" => Some(BinOp::Ne),
                    "<" => Some(BinOp::Lt),
                    "<=" => Some(BinOp::Le),
                    ">" => Some(BinOp::Gt),
                    ">=" => Some(BinOp::Ge),
                    _ => None,
                },
                _ => None,
            };
            let Some(op) = op else {
                break;
            };
            self.next();
            let right = self.parse_add()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }
    fn parse_add(&mut self) -> Result<Expr, CodeIssue> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op(o)) if o == "+" || o == "-" => {
                    if o == "+" {
                        Some(BinOp::Add)
                    } else {
                        Some(BinOp::Sub)
                    }
                }
                _ => None,
            };
            let Some(op) = op else {
                break;
            };
            self.next();
            let right = self.parse_mul()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }
    fn parse_mul(&mut self) -> Result<Expr, CodeIssue> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op(o)) if o == "*" || o == "/" || o == "%" => match o.as_str() {
                    "*" => Some(BinOp::Mul),
                    "/" => Some(BinOp::Div),
                    _ => Some(BinOp::Mod),
                },
                _ => None,
            };
            let Some(op) = op else {
                break;
            };
            self.next();
            let right = self.parse_unary()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }
    fn parse_unary(&mut self) -> Result<Expr, CodeIssue> {
        if let Some(Tok::Op(o)) = self.peek() {
            if o == "-" {
                self.next();
                let inner = self.parse_unary()?;
                return Ok(Expr::Un(UnOp::Neg, Box::new(inner)));
            }
        }
        self.parse_primary()
    }
    fn parse_primary(&mut self) -> Result<Expr, CodeIssue> {
        match self.next() {
            Some(Tok::Num(n)) => Ok(Expr::Num(n)),
            Some(Tok::Str(s)) => Ok(Expr::Str(s)),
            Some(Tok::LParen) => {
                let e = self.parse_or()?;
                match self.next() {
                    Some(Tok::RParen) => Ok(e),
                    _ => Err(self.err(
                        format!("پرانتز در خط {} بسته نشده.", self.line),
                        format!("A parenthesis on line {} is not closed.", self.line),
                        "یک «)» بذار تا عبارت کامل بشه.",
                        "Add a \")\" to close the expression.",
                    )),
                }
            }
            Some(Tok::Ident(id)) => {
                if id == "true" {
                    return Ok(Expr::Bool(true));
                }
                if id == "false" {
                    return Ok(Expr::Bool(false));
                }
                if id == "null" {
                    return Ok(Expr::Null);
                }
                if self.peek() == Some(&Tok::LParen) {
                    self.next();
                    let mut args = Vec::new();
                    if self.peek() != Some(&Tok::RParen) {
                        loop {
                            args.push(self.parse_or()?);
                            match self.peek() {
                                Some(Tok::Comma) => {
                                    self.next();
                                }
                                _ => break,
                            }
                        }
                    }
                    match self.next() {
                        Some(Tok::RParen) => {}
                        _ => {
                            return Err(self.err(
                                format!("پرانتز صدا زدن «{id}» در خط {} بسته نشده.", self.line),
                                format!(
                                    "The call to \"{id}\" on line {} is not closed.",
                                    self.line
                                ),
                                "آرگومان‌ها رو داخل پرانتز بنویس.",
                                "Put the arguments inside parentheses.",
                            ))
                        }
                    }
                    Ok(Expr::Call(id, args))
                } else {
                    Ok(Expr::Var(id))
                }
            }
            _ => Err(self.err(
                format!("عبارت خط {} ناقص یا نامعتبره.", self.line),
                format!(
                    "The expression on line {} is incomplete or invalid.",
                    self.line
                ),
                "بعد از عملگر یا مساوی یک مقدار بذار، مثلاً ۲ یا \"سلام\".",
                "Put a value after an operator or equals sign, such as 2 or \"hi\".",
            )),
        }
    }
}

fn parse_expr(text: &str, line_no: usize, module_id: &str) -> Result<Expr, CodeIssue> {
    let toks = tokenize(text, line_no, module_id)?;
    if toks.is_empty() {
        return Err(CodeIssue::new(
            "CODE_SYNTAX",
            Some(line_no),
            module_id,
            format!("عبارت خط {line_no} خالیه."),
            format!("The expression on line {line_no} is empty."),
            "بعد از «=» یک مقدار بنویس.",
            "Write a value after \"=\".",
        ));
    }
    let mut p = ExprParser {
        toks,
        pos: 0,
        line: line_no,
        module_id,
    };
    p.parse()
}

struct SourceLine {
    line_no: usize,
    indent: usize,
    text: String,
}

fn strip_comment(s: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
            out.push(c);
        } else if c == '#' {
            break;
        } else {
            out.push(c);
        }
        i += 1;
    }
    out.trim_end().to_string()
}

fn split_source(source: &str, module_id: &str) -> Result<Vec<SourceLine>, CodeIssue> {
    if source.len() > CODE_MAX_SOURCE_BYTES {
        return Err(CodeIssue::new(
            "CODE_TOO_LONG",
            None,
            module_id,
            format!("کد از سقف {} بایت بیشتره.", CODE_MAX_SOURCE_BYTES),
            format!(
                "Code is longer than the {} byte limit.",
                CODE_MAX_SOURCE_BYTES
            ),
            "کد رو کوتاه‌تر کن یا بخشی رو به تابع‌های ساده‌تر تقسیم کن.",
            "Shorten the code or split it into simpler functions.",
        ));
    }
    let mut lines = Vec::new();
    let raw: Vec<&str> = source.lines().collect();
    if raw.len() > CODE_MAX_LINES {
        return Err(CodeIssue::new(
            "CODE_TOO_LONG",
            None,
            module_id,
            format!("کد بیشتر از {} خط داره.", CODE_MAX_LINES),
            format!("Code has more than {} lines.", CODE_MAX_LINES),
            "کد رو کوتاه‌تر کن.",
            "Shorten the code.",
        ));
    }
    for (idx, line) in raw.iter().enumerate() {
        let line_no = idx + 1;
        if line.chars().count() > CODE_MAX_LINE_CHARS {
            return Err(CodeIssue::new(
                "CODE_LINE_LONG",
                Some(line_no),
                module_id,
                format!("خط {line_no} از {} نویسه بلندتره.", CODE_MAX_LINE_CHARS),
                format!(
                    "Line {line_no} is longer than {} characters.",
                    CODE_MAX_LINE_CHARS
                ),
                "خط رو به چند خط کوتاه‌تر بشکن.",
                "Split the line into shorter lines.",
            ));
        }
        let expanded = line.replace('\t', "    ");
        let indent = expanded.chars().take_while(|c| *c == ' ').count();
        let text = strip_comment(&expanded[indent..]);
        if text.trim().is_empty() {
            continue;
        }
        if indent % 4 != 0 {
            return Err(CodeIssue::new(
                "CODE_INDENT",
                Some(line_no),
                module_id,
                format!("تورفتگی خط {line_no} با چهار فاصله جور نیست."),
                format!("Indentation on line {line_no} is not a multiple of four spaces."),
                "برای هر سطح تو رفتگی چهار فاصله بذار.",
                "Use four spaces for each indentation level.",
            ));
        }
        lines.push(SourceLine {
            line_no,
            indent: indent / 4,
            text,
        });
    }
    Ok(lines)
}

struct Parser<'a> {
    lines: Vec<SourceLine>,
    pos: usize,
    module_id: &'a str,
    func_names: BTreeSet<String>,
    issues: Vec<CodeIssue>,
}

impl<'a> Parser<'a> {
    fn parse_func_header(
        &mut self,
        text: &str,
        line: usize,
    ) -> Result<(String, Vec<String>), CodeIssue> {
        let rest = text.trim_start_matches("func").trim();
        let Some((name, args)) = rest.split_once('(') else {
            return Err(CodeIssue::new(
                "CODE_SYNTAX",
                Some(line),
                self.module_id,
                format!("ساختار تابع در خط {line} درست نیست."),
                format!("Function syntax on line {line} is not right."),
                "به شکل `func name():` بنویس.",
                "Write it as `func name():`.",
            ));
        };
        let Some(args) = args.trim_end().strip_suffix("):") else {
            return Err(CodeIssue::new(
                "CODE_SYNTAX",
                Some(line),
                self.module_id,
                format!("پرانتز تابع در خط {line} بسته نشده."),
                format!("The function parenthesis on line {line} is not closed."),
                "به شکل `func name():` بنویس.",
                "Write it as `func name():`.",
            ));
        };
        let name = name.trim().to_string();
        if name.is_empty()
            || name.len() > 48
            || !name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            || !name
                .chars()
                .next()
                .map(|c| c.is_ascii_alphabetic() || c == '_')
                .unwrap_or(false)
        {
            return Err(CodeIssue::new(
                "CODE_BAD_NAME",
                Some(line),
                self.module_id,
                format!("نام تابع «{name}» در خط {line} مجاز نیست."),
                format!("Function name \"{name}\" on line {line} is not allowed."),
                "نام تابع رو با حروف کوچک انگلیسی و زیرخط بنویس، مثل `award_coin`.",
                "Use lowercase English letters and underscores, like `award_coin`.",
            ));
        }
        if CODE_API_FUNCTIONS.contains(&name.as_str())
            || CODE_BANNED_IDENTIFIERS.contains(&name.as_str())
        {
            return Err(CodeIssue::new(
                "CODE_BAD_NAME",
                Some(line),
                self.module_id,
                format!("نام تابع «{name}» رزرو شده."),
                format!("The function name \"{name}\" is reserved."),
                "یک نام دیگه برای تابع انتخاب کن.",
                "Pick a different function name.",
            ));
        }
        let mut params = Vec::new();
        let inner = args.trim();
        if !inner.is_empty() {
            for raw in inner.split(',') {
                let p = raw
                    .trim()
                    .split(':')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if p.is_empty()
                    || !p
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    || params.contains(&p)
                {
                    return Err(CodeIssue::new(
                        "CODE_SYNTAX",
                        Some(line),
                        self.module_id,
                        format!("پارامتر تابع در خط {line} معتبر نیست."),
                        format!("A function parameter on line {line} is not valid."),
                        "پارامترها رو با کاما جدا کن، مثل `func greet(name):`.",
                        "Separate parameters with commas, like `func greet(name):`.",
                    ));
                }
                params.push(p);
            }
        }
        if params.len() > CODE_MAX_PARAMS {
            return Err(CodeIssue::new(
                "CODE_TOO_MANY_PARAMS",
                Some(line),
                self.module_id,
                format!("تابع «{name}» بیشتر از {CODE_MAX_PARAMS} پارامتر داره."),
                format!("Function \"{name}\" has more than {CODE_MAX_PARAMS} parameters."),
                "تعداد پارامترها رو کمتر کن.",
                "Use fewer parameters.",
            ));
        }
        Ok((name, params))
    }
    fn parse_block(
        &mut self,
        indent: usize,
        scope: &mut BTreeSet<String>,
        loop_depth: usize,
        loop_work: i64,
    ) -> Result<Vec<Stmt>, CodeIssue> {
        let mut out = Vec::new();
        while self.pos < self.lines.len() {
            let (line_no, line_indent, text) = {
                let l = &self.lines[self.pos];
                (l.line_no, l.indent, l.text.clone())
            };
            if line_indent < indent {
                break;
            }
            if line_indent > indent {
                return Err(CodeIssue::new(
                    "CODE_INDENT",
                    Some(line_no),
                    self.module_id,
                    format!("تو رفتگی خط {line_no} اضافه‌ست."),
                    format!("The indentation on line {line_no} is unexpected."),
                    "خط‌های هم‌سطح باید تو رفتگی یکسان داشته باشن.",
                    "Lines at the same level must share the same indentation.",
                ));
            }
            self.pos += 1;
            if text.starts_with("func ") {
                return Err(CodeIssue::new(
                    "CODE_NESTED_FUNC",
                    Some(line_no),
                    self.module_id,
                    format!("تابع درون تابع در خط {line_no} مجاز نیست."),
                    format!("A nested function on line {line_no} is not allowed."),
                    "تابع‌ها رو بیرون و هم‌سطح هم بنویس.",
                    "Write functions at top level, side by side.",
                ));
            }
            if text == "pass" {
                out.push(Stmt::Pass);
                continue;
            }
            if text == "break" {
                if loop_depth == 0 {
                    return Err(CodeIssue::new(
                        "CODE_LOOP_CONTROL",
                        Some(line_no),
                        self.module_id,
                        format!("«break» در خط {line_no} بیرون از حلقه نیست."),
                        format!("\"break\" on line {line_no} is outside a loop."),
                        "«break» فقط داخل حلقهٔ for مجازه.",
                        "\"break\" is only allowed inside a for loop.",
                    ));
                }
                out.push(Stmt::Break { line: line_no });
                continue;
            }
            if text == "continue" {
                if loop_depth == 0 {
                    return Err(CodeIssue::new(
                        "CODE_LOOP_CONTROL",
                        Some(line_no),
                        self.module_id,
                        format!("«continue» در خط {line_no} بیرون از حلقه نیست."),
                        format!("\"continue\" on line {line_no} is outside a loop."),
                        "«continue» فقط داخل حلقهٔ for مجازه.",
                        "\"continue\" is only allowed inside a for loop.",
                    ));
                }
                out.push(Stmt::Continue { line: line_no });
                continue;
            }
            if text.starts_with("if ") || text == "if:" {
                let mut branches = Vec::new();
                let cond_text = text.trim_start_matches("if").trim();
                let Some(cond_text) = cond_text.strip_suffix(':') else {
                    return Err(CodeIssue::new(
                        "CODE_SYNTAX",
                        Some(line_no),
                        self.module_id,
                        format!("خط {line_no} با «:» تموم نشده."),
                        format!("Line {line_no} does not end with \":\"."),
                        "شرط if باید دو نقطه آخرش داشته باشه، مثل `if score > 3:`.",
                        "An if condition must end with a colon, like `if score > 3:`.",
                    ));
                };
                let mut cond = parse_expr(cond_text, line_no, self.module_id)?;
                validate_expr(
                    &cond,
                    scope,
                    self.module_id,
                    line_no,
                    &self.func_names,
                    &mut self.issues,
                );
                let body_indent = self
                    .lines
                    .get(self.pos)
                    .map(|l| l.indent)
                    .unwrap_or(indent + 1);
                if body_indent <= indent {
                    return Err(CodeIssue::new(
                        "CODE_EMPTY_BLOCK",
                        Some(line_no),
                        self.module_id,
                        format!("بدنهٔ if در خط {line_no} خالیه."),
                        format!("The if body on line {line_no} is empty."),
                        "زیر if با چهار فاصله دستور بنویس.",
                        "Write an indented statement under the if.",
                    ));
                }
                let mut body_scope = scope.clone();
                let body = self.parse_block(body_indent, &mut body_scope, loop_depth, loop_work)?;
                branches.push((cond, body, line_no));
                let mut else_body = Vec::new();
                while self.pos < self.lines.len() {
                    let l = &self.lines[self.pos];
                    if l.indent != indent {
                        break;
                    }
                    if let Some(rest) = l.text.strip_prefix("elif ") {
                        let lno = l.line_no;
                        self.pos += 1;
                        let Some(ct) = rest.strip_suffix(':') else {
                            return Err(CodeIssue::new(
                                "CODE_SYNTAX",
                                Some(lno),
                                self.module_id,
                                format!("خط {lno} با «:» تموم نشده."),
                                format!("Line {lno} does not end with \":\"."),
                                "شرط elif باید دو نقطه آخرش داشته باشه.",
                                "An elif condition must end with a colon.",
                            ));
                        };
                        cond = parse_expr(ct, lno, self.module_id)?;
                        validate_expr(
                            &cond,
                            scope,
                            self.module_id,
                            lno,
                            &self.func_names,
                            &mut self.issues,
                        );
                        let bi = self
                            .lines
                            .get(self.pos)
                            .map(|x| x.indent)
                            .unwrap_or(indent + 1);
                        if bi <= indent {
                            return Err(CodeIssue::new(
                                "CODE_EMPTY_BLOCK",
                                Some(lno),
                                self.module_id,
                                format!("بدنهٔ elif در خط {lno} خالیه."),
                                format!("The elif body on line {lno} is empty."),
                                "زیر elif با چهار فاصله دستور بنویس.",
                                "Write an indented statement under the elif.",
                            ));
                        }
                        let mut bs = scope.clone();
                        let body = self.parse_block(bi, &mut bs, loop_depth, loop_work)?;
                        branches.push((cond, body, lno));
                    } else if l.text == "else:" {
                        let lno = l.line_no;
                        self.pos += 1;
                        let bi = self
                            .lines
                            .get(self.pos)
                            .map(|x| x.indent)
                            .unwrap_or(indent + 1);
                        if bi <= indent {
                            return Err(CodeIssue::new(
                                "CODE_EMPTY_BLOCK",
                                Some(lno),
                                self.module_id,
                                format!("بدنهٔ else در خط {lno} خالیه."),
                                format!("The else body on line {lno} is empty."),
                                "زیر else با چهار فاصله دستور بنویس.",
                                "Write an indented statement under the else.",
                            ));
                        }
                        let mut bs = scope.clone();
                        else_body = self.parse_block(bi, &mut bs, loop_depth, loop_work)?;
                        break;
                    } else {
                        break;
                    }
                }
                out.push(Stmt::If {
                    branches,
                    else_body,
                    line: line_no,
                });
                continue;
            }
            if text.starts_with("for ") {
                let rest = text.trim_start_matches("for ").trim();
                let Some(rest) = rest.strip_suffix(':') else {
                    return Err(CodeIssue::new(
                        "CODE_SYNTAX",
                        Some(line_no),
                        self.module_id,
                        format!("خط {line_no} با «:» تموم نشده."),
                        format!("Line {line_no} does not end with \":\"."),
                        "حلقه باید دو نقطه آخرش داشته باشه، مثل `for i in range(0, 3):`.",
                        "A loop must end with a colon, like `for i in range(0, 3):`.",
                    ));
                };
                let Some((var_raw, iter)) = rest.split_once(" in ") else {
                    return Err(CodeIssue::new(
                        "CODE_LOOP_FORM",
                        Some(line_no),
                        self.module_id,
                        format!("فرم حلقه در خط {line_no} پشتیبانی نمی‌شه."),
                        format!("The loop form on line {line_no} is not supported."),
                        "فقط `for i in range(0, 5):` مجازه؛ while ممنوعه.",
                        "Only `for i in range(0, 5):` is allowed; while is banned.",
                    ));
                };
                let var = var_raw.trim().to_string();
                if var.is_empty()
                    || !var
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                {
                    return Err(CodeIssue::new(
                        "CODE_SYNTAX",
                        Some(line_no),
                        self.module_id,
                        format!("نام متغیر حلقه در خط {line_no} معتبر نیست."),
                        format!("The loop variable name on line {line_no} is not valid."),
                        "نام حلقه رو مثل `i` بنویس.",
                        "Use a simple loop name like `i`.",
                    ));
                }
                let iter = iter.trim();
                let Some(args) = iter
                    .strip_prefix("range(")
                    .and_then(|s| s.strip_suffix(')'))
                else {
                    return Err(CodeIssue::new(
                        "CODE_LOOP_FORM",
                        Some(line_no),
                        self.module_id,
                        format!("حلقهٔ خط {line_no} باید از range با عدد ثابت استفاده کنه."),
                        format!("The loop on line {line_no} must use range with constant numbers."),
                        "مثال: `for i in range(0, 4):`.",
                        "Example: `for i in range(0, 4):`.",
                    ));
                };
                let nums: Vec<&str> = args.split(',').map(|x| x.trim()).collect();
                if nums.is_empty() || nums.len() > 2 {
                    return Err(CodeIssue::new(
                        "CODE_LOOP_FORM",
                        Some(line_no),
                        self.module_id,
                        format!("range در خط {line_no} باید یک یا دو عدد ثابت داشته باشه."),
                        format!("range on line {line_no} needs one or two constant numbers."),
                        "مثال: `for i in range(4):` یا `range(0, 4)`.",
                        "Example: `for i in range(4):` or `range(0, 4)`.",
                    ));
                }
                let parse_int = |s: &str| -> Option<i64> {
                    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) {
                        None
                    } else {
                        s.parse::<i64>().ok()
                    }
                };
                let (start, end) = if nums.len() == 1 {
                    (0, parse_int(nums[0]))
                } else {
                    (parse_int(nums[0]).unwrap_or(-1), parse_int(nums[1]))
                };
                let Some(end) = end else {
                    return Err(CodeIssue::new(
                        "CODE_LOOP_FORM",
                        Some(line_no),
                        self.module_id,
                        format!("عددهای range در خط {line_no} باید عدد ثابت مثبت باشن."),
                        format!("range numbers on line {line_no} must be non-negative constants."),
                        "مثال: `for i in range(0, 4):`.",
                        "Example: `for i in range(0, 4):`.",
                    ));
                };
                if start < 0 || end < start || end - start > CODE_MAX_LOOP_SPAN {
                    return Err(CodeIssue::new(
                        "CODE_LOOP_LIMIT",
                        Some(line_no),
                        self.module_id,
                        format!(
                            "حلقهٔ خط {line_no} باید بین ۰ تا {CODE_MAX_LOOP_SPAN} بار تکرار بشه."
                        ),
                        format!(
                            "The loop on line {line_no} must repeat between 0 and {CODE_MAX_LOOP_SPAN} times."
                        ),
                        "عدد پایان range رو کمتر کن.",
                        "Lower the range end number.",
                    ));
                }
                if loop_depth >= 2 {
                    return Err(CodeIssue::new(
                        "CODE_LOOP_LIMIT",
                        Some(line_no),
                        self.module_id,
                        format!("حلقهٔ خط {line_no} بیش از دو سطح تو در تو نیست."),
                        format!("The loop on line {line_no} is nested more than two levels."),
                        "حلقه‌های تو در تو رو ساده‌تر کن.",
                        "Flatten the nested loops.",
                    ));
                }
                let span = (end - start).max(0);
                let work = (loop_work.max(1)).saturating_mul(span.max(1));
                if work > CODE_MAX_LOOP_WORK {
                    return Err(CodeIssue::new(
                        "CODE_LOOP_LIMIT",
                        Some(line_no),
                        self.module_id,
                        format!(
                            "مجموع تکرار حلقه‌ها در خط {line_no} از {CODE_MAX_LOOP_WORK} بیشتره."
                        ),
                        format!("Total loop work on line {line_no} exceeds {CODE_MAX_LOOP_WORK}."),
                        "تعداد تکرارها رو کمتر کن.",
                        "Reduce the loop counts.",
                    ));
                }
                let bi = self
                    .lines
                    .get(self.pos)
                    .map(|l| l.indent)
                    .unwrap_or(indent + 1);
                if bi <= indent {
                    return Err(CodeIssue::new(
                        "CODE_EMPTY_BLOCK",
                        Some(line_no),
                        self.module_id,
                        format!("بدنهٔ حلقه در خط {line_no} خالیه."),
                        format!("The loop body on line {line_no} is empty."),
                        "زیر for با چهار فاصله دستور بنویس.",
                        "Write an indented statement under the for.",
                    ));
                }
                let mut body_scope = scope.clone();
                body_scope.insert(var.clone());
                let body = self.parse_block(bi, &mut body_scope, loop_depth + 1, work)?;
                out.push(Stmt::For {
                    var,
                    start,
                    end,
                    body,
                    line: line_no,
                });
                continue;
            }
            if text.starts_with("return") {
                let rest = text.trim_start_matches("return").trim();
                let value = if rest.is_empty() {
                    None
                } else {
                    let e = parse_expr(rest, line_no, self.module_id)?;
                    validate_expr(
                        &e,
                        scope,
                        self.module_id,
                        line_no,
                        &self.func_names,
                        &mut self.issues,
                    );
                    Some(e)
                };
                out.push(Stmt::Return {
                    value,
                    line: line_no,
                });
                continue;
            }
            if text.starts_with("var ") {
                let rest = text.trim_start_matches("var ").trim();
                let Some((lhs, rhs)) = rest.split_once('=') else {
                    return Err(CodeIssue::new(
                        "CODE_SYNTAX",
                        Some(line_no),
                        self.module_id,
                        format!("متغیر خط {line_no} مقدار اولیه نداره."),
                        format!("The variable on line {line_no} has no initial value."),
                        "به شکل `var name = 0` بنویس.",
                        "Write it as `var name = 0`.",
                    ));
                };
                let name = lhs
                    .trim()
                    .split(':')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if name.is_empty()
                    || !name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    || !name
                        .chars()
                        .next()
                        .map(|c| c.is_ascii_alphabetic() || c == '_')
                        .unwrap_or(false)
                {
                    return Err(CodeIssue::new(
                        "CODE_BAD_NAME",
                        Some(line_no),
                        self.module_id,
                        format!("نام متغیر «{name}» در خط {line_no} مجاز نیست."),
                        format!("Variable name \"{name}\" on line {line_no} is not allowed."),
                        "نام متغیر رو با حروف کوچک انگلیسی بنویس.",
                        "Use lowercase English letters for variable names.",
                    ));
                }
                if CODE_BANNED_IDENTIFIERS.contains(&name.as_str())
                    || CODE_API_FUNCTIONS.contains(&name.as_str())
                {
                    return Err(CodeIssue::new(
                        "CODE_BAD_NAME",
                        Some(line_no),
                        self.module_id,
                        format!("نام «{name}» در خط {line_no} رزرو شده."),
                        format!("The name \"{name}\" on line {line_no} is reserved."),
                        "یک نام دیگه انتخاب کن.",
                        "Pick another name.",
                    ));
                }
                let init = parse_expr(rhs, line_no, self.module_id)?;
                validate_expr(
                    &init,
                    scope,
                    self.module_id,
                    line_no,
                    &self.func_names,
                    &mut self.issues,
                );
                scope.insert(name.clone());
                out.push(Stmt::Var {
                    name,
                    init,
                    line: line_no,
                });
                continue;
            }
            // Assignment / augmented assignment / expression statement.
            let toks = tokenize(&text, line_no, self.module_id)?;
            let eq_pos = toks.iter().position(|t| matches!(t, Tok::Eq));
            let aug_pos = toks.iter().position(
                |t| matches!(t, Tok::Op(o) if matches!(o.as_str(), "+=" | "-=" | "*=" | "/=")),
            );
            if let Some(assign_at) = eq_pos.or(aug_pos) {
                if eq_pos.is_some_and(|p| p != 1) {
                    return Err(CodeIssue::new(
                        "CODE_SYNTAX",
                        Some(line_no),
                        self.module_id,
                        format!("سمت چپ مساوی در خط {line_no} باید یک نام متغیر باشه."),
                        format!("The left side of the assignment on line {line_no} must be one variable name."),
                        "فقط به یک متغیر مقدار بده، مثل `score = score + 1`.",
                        "Assign to a single variable, like `score = score + 1`.",
                    ));
                }
                let Some(Tok::Ident(name)) = toks.first().cloned() else {
                    return Err(CodeIssue::new(
                        "CODE_SYNTAX",
                        Some(line_no),
                        self.module_id,
                        format!("نام متغیر سمت چپ مساوی در خط {line_no} نیست."),
                        format!("There is no variable name on the left of line {line_no}."),
                        "سمت چپ مساوی یک نام متغیر بنویس.",
                        "Write a variable name on the left.",
                    ));
                };
                if !scope.contains(&name) {
                    return Err(CodeIssue::new(
                        "CODE_UNKNOWN_VAR",
                        Some(line_no),
                        self.module_id,
                        format!("متغیر «{name}» در خط {line_no} قبل از استفاده تعریف نشده."),
                        format!(
                            "Variable \"{name}\" is used on line {line_no} before it is defined."
                        ),
                        format!("اول `var {name} = 0` رو بالای تابع بنویس."),
                        format!("Add `var {name} = 0` at the top of the function first."),
                    ));
                }
                let rhs_toks = &toks[assign_at + 1..];
                let mut p = ExprParser {
                    toks: rhs_toks.to_vec(),
                    pos: 0,
                    line: line_no,
                    module_id: self.module_id,
                };
                let value = p.parse()?;
                validate_expr(
                    &value,
                    scope,
                    self.module_id,
                    line_no,
                    &self.func_names,
                    &mut self.issues,
                );
                if let Some(ap) = aug_pos {
                    let op = match &toks[ap] {
                        Tok::Op(o) if o == "+=" => AugOp::Add,
                        Tok::Op(o) if o == "-=" => AugOp::Sub,
                        Tok::Op(o) if o == "*=" => AugOp::Mul,
                        _ => AugOp::Div,
                    };
                    out.push(Stmt::AugAssign {
                        name,
                        op,
                        value,
                        line: line_no,
                    });
                } else {
                    out.push(Stmt::Assign {
                        name,
                        value,
                        line: line_no,
                    });
                }
                continue;
            }
            // Expression statement (calls only).
            let expr = parse_expr(&text, line_no, self.module_id)?;
            match &expr {
                Expr::Call(_, _) => {}
                _ => {
                    return Err(CodeIssue::new(
                        "CODE_SYNTAX",
                        Some(line_no),
                        self.module_id,
                        format!("دستور خط {line_no} باید صدا زدن یک تابع باشه."),
                        format!("The statement on line {line_no} must be a function call."),
                        "مثلاً `api_add_score(1)` یا `award_coin()` بنویس.",
                        "Write something like `api_add_score(1)` or `award_coin()`.",
                    ));
                }
            }
            validate_expr(
                &expr,
                scope,
                self.module_id,
                line_no,
                &self.func_names,
                &mut self.issues,
            );
            out.push(Stmt::ExprStmt {
                expr,
                line: line_no,
            });
        }
        Ok(out)
    }
}

fn api_arity(name: &str) -> Option<(usize, usize)> {
    match name {
        "api_add_score" => Some((1, 1)),
        "api_get_var" => Some((1, 1)),
        "api_set_var" => Some((2, 2)),
        "api_play_sound" => Some((1, 1)),
        "api_trigger_graph" => Some((1, 2)),
        "api_log" => Some((1, 1)),
        "api_spawn" => Some((1, 1)),
        _ => None,
    }
}

fn builtin_arity(name: &str) -> Option<(usize, usize)> {
    match name {
        "str" | "int" | "float" | "bool" => Some((1, 1)),
        "min" | "max" => Some((2, 2)),
        "clamp" => Some((3, 3)),
        _ => None,
    }
}

fn validate_expr(
    expr: &Expr,
    scope: &BTreeSet<String>,
    module_id: &str,
    line: usize,
    funcs: &BTreeSet<String>,
    issues: &mut Vec<CodeIssue>,
) {
    match expr {
        Expr::Num(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Null => {}
        Expr::Var(name) => {
            if !scope.contains(name) {
                issues.push(CodeIssue::new(
                    "CODE_UNKNOWN_VAR",
                    Some(line),
                    module_id,
                    format!("متغیر «{name}» در خط {line} تعریف نشده."),
                    format!("Variable \"{name}\" on line {line} is not defined."),
                    format!("اول `var {name} = 0` بنویس یا اسم رو درست کن."),
                    format!("Add `var {name} = 0` first or fix the name."),
                ));
            }
        }
        Expr::Bin(_, a, b) => {
            validate_expr(a, scope, module_id, line, funcs, issues);
            validate_expr(b, scope, module_id, line, funcs, issues);
        }
        Expr::Un(_, a) => validate_expr(a, scope, module_id, line, funcs, issues),
        Expr::Call(name, args) => {
            for a in args {
                validate_expr(a, scope, module_id, line, funcs, issues);
            }
            if let Some((min, max)) = api_arity(name) {
                if args.len() < min || args.len() > max {
                    issues.push(CodeIssue::new(
                        "CODE_API_ARGS",
                        Some(line),
                        module_id,
                        format!("تعداد ورودی‌های «{name}» در خط {line} درست نیست."),
                        format!("The number of arguments for \"{name}\" on line {line} is wrong."),
                        format!("این تابع {min} تا {max} ورودی می‌گیره."),
                        format!("This function takes {min} to {max} arguments."),
                    ));
                }
            } else if let Some((min, max)) = builtin_arity(name) {
                if args.len() < min || args.len() > max {
                    issues.push(CodeIssue::new(
                        "CODE_API_ARGS",
                        Some(line),
                        module_id,
                        format!("تعداد ورودی‌های «{name}» در خط {line} درست نیست."),
                        format!("The number of arguments for \"{name}\" on line {line} is wrong."),
                        format!("این تابع {min} تا {max} ورودی می‌گیره."),
                        format!("This function takes {min} to {max} arguments."),
                    ));
                }
            } else if funcs.contains(name) {
                // User function arity is checked after parsing all functions.
            } else if CODE_BANNED_IDENTIFIERS.contains(&name.as_str()) {
                issues.push(CodeIssue::new(
                    "CODE_BANNED_API",
                    Some(line),
                    module_id,
                    format!("«{name}» در خط {line} در کد امن مجاز نیست؛ کد به فایل، شبکه یا موتور دسترسی نداره."),
                    format!("\"{name}\" on line {line} is not allowed in safe code; code has no file, network or engine access."),
                    "به‌جاش از توابع api_ مثل `api_add_score` یا `api_trigger_graph` استفاده کن.",
                    "Use api helpers such as `api_add_score` or `api_trigger_graph` instead.",
                ));
            } else {
                issues.push(CodeIssue::new(
                    "CODE_UNKNOWN_CALL",
                    Some(line),
                    module_id,
                    format!("تابع «{name}» در خط {line} شناخته شده نیست."),
                    format!("The function \"{name}\" on line {line} is not recognised."),
                    "فقط توابع خودت یا api_های مجاز رو صدا بزن.",
                    "Call only your own functions or the allowed api_ helpers.",
                ));
            }
        }
    }
}

/// Statically analyzes source into an AST, collecting translated fa/en issues.
pub fn analyze_source(source: &str, module_id: &str) -> Result<Program, Vec<CodeIssue>> {
    let lines = match split_source(source, module_id) {
        Ok(l) => l,
        Err(e) => return Err(vec![e]),
    };
    // Pre-scan identifiers outside strings for banned engine/file/network APIs.
    for l in &lines {
        let chars: Vec<char> = l.text.chars().collect();
        let mut i = 0usize;
        let mut quote: Option<char> = None;
        while i < chars.len() {
            let c = chars[i];
            if let Some(q) = quote {
                if c == '\\' {
                    i += 2;
                    continue;
                }
                if c == q {
                    quote = None;
                }
                i += 1;
                continue;
            }
            if c == '"' || c == '\'' {
                quote = Some(c);
                i += 1;
                continue;
            }
            if c.is_ascii_alphabetic() || c == '_' {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                if CODE_BANNED_IDENTIFIERS.contains(&word.as_str()) {
                    return Err(vec![CodeIssue::new(
                        "CODE_BANNED_API",
                        Some(l.line_no),
                        module_id,
                        format!("«{word}» در خط {} در کد امن مجاز نیست؛ کد به فایل، شبکه یا موتور دسترسی نداره.", l.line_no),
                        format!("\"{word}\" on line {} is not allowed in safe code; code has no file, network or engine access.", l.line_no),
                        "به‌جاش از توابع api_ مثل `api_add_score` یا `api_trigger_graph` استفاده کن.",
                        "Use api helpers such as `api_add_score` or `api_trigger_graph` instead.",
                    )]);
                }
                continue;
            }
            i += 1;
        }
    }
    let mut funcs = BTreeSet::new();
    let mut func_sigs: BTreeMap<String, (Vec<String>, usize)> = BTreeMap::new();
    // First pass: collect function names/signatures for forward calls.
    for l in &lines {
        if l.indent == 0 && l.text.starts_with("func ") {
            let mut dummy = Parser {
                lines: Vec::new(),
                pos: 0,
                module_id,
                func_names: BTreeSet::new(),
                issues: Vec::new(),
            };
            match dummy.parse_func_header(&l.text, l.line_no) {
                Ok((name, params)) => {
                    if !funcs.insert(name.clone()) {
                        return Err(vec![CodeIssue::new(
                            "CODE_DUPLICATE_FUNCTION",
                            Some(l.line_no),
                            module_id,
                            format!("تابع «{name}» دو بار در خط {} تعریف شده.", l.line_no),
                            format!(
                                "Function \"{name}\" is defined twice on line {}.",
                                l.line_no
                            ),
                            "اسم یکی رو عوض کن.",
                            "Rename one of the functions.",
                        )]);
                    }
                    func_sigs.insert(name, (params, l.line_no));
                }
                Err(e) => return Err(vec![e]),
            }
        }
    }
    if funcs.len() > CODE_MAX_FUNCTIONS {
        return Err(vec![CodeIssue::new(
            "CODE_TOO_MANY_FUNCTIONS",
            None,
            module_id,
            format!("تعداد تابع‌ها از {CODE_MAX_FUNCTIONS} بیشتره."),
            format!("There are more than {CODE_MAX_FUNCTIONS} functions."),
            "تعداد تابع‌ها رو کمتر کن.",
            "Use fewer functions.",
        )]);
    }
    if funcs.is_empty() {
        return Err(vec![CodeIssue::new(
            "CODE_NO_FUNCTION",
            None,
            module_id,
            "کد باید حداقل یک تابع داشته باشه، مثلاً `func on_start():`.",
            "Code needs at least one function, for example `func on_start():`.",
            "یک تابع ساده با `func on_start():` اضافه کن.",
            "Add a simple `func on_start():` function.",
        )]);
    }
    let mut parser = Parser {
        lines,
        pos: 0,
        module_id,
        func_names: funcs.clone(),
        issues: Vec::new(),
    };
    let mut functions = Vec::new();
    while parser.pos < parser.lines.len() {
        let (line_no, indent, text) = {
            let l = &parser.lines[parser.pos];
            (l.line_no, l.indent, l.text.clone())
        };
        if indent != 0 {
            return Err(vec![CodeIssue::new(
                "CODE_INDENT",
                Some(line_no),
                module_id,
                format!("خط {line_no} باید بدون تو رفتگی و هم‌سطح تابع‌ها باشه."),
                format!("Line {line_no} must start at top level, aligned with functions."),
                "تابع‌ها رو از اول خط بنویس.",
                "Start functions at the beginning of the line.",
            )]);
        }
        if !text.starts_with("func ") {
            return Err(vec![CodeIssue::new(
                "CODE_TOP_LEVEL",
                Some(line_no),
                module_id,
                format!("خط {line_no} بیرون از تابع مجاز نیست."),
                format!("Line {line_no} is not allowed outside a function."),
                "همهٔ دستورها رو داخل `func on_start():` یا تابع‌های دیگه بنویس.",
                "Put all statements inside `func on_start():` or other functions.",
            )]);
        }
        parser.pos += 1;
        let (name, params) = match parser.parse_func_header(&text, line_no) {
            Ok(x) => x,
            Err(e) => return Err(vec![e]),
        };
        let body_indent = parser.lines.get(parser.pos).map(|l| l.indent).unwrap_or(1);
        if body_indent == 0 {
            return Err(vec![CodeIssue::new(
                "CODE_EMPTY_BLOCK",
                Some(line_no),
                module_id,
                format!("بدنهٔ تابع «{name}» خالیه."),
                format!("The body of function \"{name}\" is empty."),
                "زیر تابع با چهار فاصله دستور بنویس یا `pass` بذار.",
                "Write an indented statement or `pass` under the function.",
            )]);
        }
        let mut scope: BTreeSet<String> = params.iter().cloned().collect();
        let body = match parser.parse_block(body_indent, &mut scope, 0, 1) {
            Ok(b) => b,
            Err(e) => return Err(vec![e]),
        };
        functions.push(FunctionDef {
            name,
            params,
            body,
            line: line_no,
        });
    }
    if !parser.issues.is_empty() {
        return Err(parser.issues);
    }
    // User function arity + acyclic call graph.
    let mut calls: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for f in &functions {
        let mut set = BTreeSet::new();
        collect_calls_stmts(&f.body, &mut set);
        for c in &set {
            if let Some((params, _)) = func_sigs.get(c) {
                // find call args count from AST for this function; validated in check_call_arities
                let _ = params;
            }
        }
        calls.insert(f.name.clone(), set);
    }
    let mut issues = Vec::new();
    for f in &functions {
        check_stmt_arities(&f.body, &func_sigs, module_id, &mut issues);
    }
    // Cycle detection.
    let mut state: BTreeMap<String, u8> = BTreeMap::new();
    fn visit(
        n: &str,
        calls: &BTreeMap<String, BTreeSet<String>>,
        state: &mut BTreeMap<String, u8>,
    ) -> bool {
        match state.get(n).copied().unwrap_or(0) {
            1 => return false,
            2 => return true,
            _ => {}
        }
        state.insert(n.to_string(), 1);
        if let Some(nexts) = calls.get(n) {
            for nx in nexts {
                if !visit(nx, calls, state) {
                    return false;
                }
            }
        }
        state.insert(n.to_string(), 2);
        true
    }
    for f in &functions {
        if !visit(&f.name, &calls, &mut state) {
            issues.push(CodeIssue::new(
                "CODE_RECURSION",
                Some(f.line),
                module_id,
                format!(
                    "تابع «{}» به خودش برمی‌گرده؛ فراخوانی حلقه‌ای مجاز نیست.",
                    f.name
                ),
                format!(
                    "Function \"{}\" calls itself indirectly; recursive calls are not allowed.",
                    f.name
                ),
                "فراخوانی تابع رو ساده و بدون دور کن.",
                "Make the function calls linear without cycles.",
            ));
            break;
        }
    }
    if issues.is_empty() {
        Ok(Program { functions })
    } else {
        Err(issues)
    }
}

fn collect_calls_expr(e: &Expr, out: &mut BTreeSet<String>) {
    match e {
        Expr::Call(name, args) => {
            out.insert(name.clone());
            for a in args {
                collect_calls_expr(a, out);
            }
        }
        Expr::Bin(_, a, b) => {
            collect_calls_expr(a, out);
            collect_calls_expr(b, out);
        }
        Expr::Un(_, a) => collect_calls_expr(a, out),
        _ => {}
    }
}
fn collect_calls_stmts(stmts: &[Stmt], out: &mut BTreeSet<String>) {
    for s in stmts {
        match s {
            Stmt::Var { init, .. } => collect_calls_expr(init, out),
            Stmt::Assign { value, .. } | Stmt::AugAssign { value, .. } => {
                collect_calls_expr(value, out)
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (c, b, _) in branches {
                    collect_calls_expr(c, out);
                    collect_calls_stmts(b, out);
                }
                collect_calls_stmts(else_body, out);
            }
            Stmt::For { body, .. } => collect_calls_stmts(body, out),
            Stmt::Return { value: Some(v), .. } => collect_calls_expr(v, out),
            Stmt::ExprStmt { expr, .. } => collect_calls_expr(expr, out),
            _ => {}
        }
    }
}

fn check_expr_arities(
    e: &Expr,
    funcs: &BTreeMap<String, (Vec<String>, usize)>,
    module_id: &str,
    issues: &mut Vec<CodeIssue>,
    line: usize,
) {
    match e {
        Expr::Call(name, args) => {
            for a in args {
                check_expr_arities(a, funcs, module_id, issues, line);
            }
            if let Some((params, _)) = funcs.get(name) {
                if args.len() != params.len() {
                    issues.push(CodeIssue::new(
                        "CODE_API_ARGS",
                        Some(line),
                        module_id,
                        format!(
                            "تابع «{name}» {} ورودی می‌خواد ولی {} تا داده شده.",
                            params.len(),
                            args.len()
                        ),
                        format!(
                            "Function \"{name}\" takes {} arguments but {} were given.",
                            params.len(),
                            args.len()
                        ),
                        "تعداد ورودی‌ها رو با تعریف تابع جور کن.",
                        "Match the call arguments to the function definition.",
                    ));
                }
            }
        }
        Expr::Bin(_, a, b) => {
            check_expr_arities(a, funcs, module_id, issues, line);
            check_expr_arities(b, funcs, module_id, issues, line);
        }
        Expr::Un(_, a) => check_expr_arities(a, funcs, module_id, issues, line),
        _ => {}
    }
}
fn check_stmt_arities(
    stmts: &[Stmt],
    funcs: &BTreeMap<String, (Vec<String>, usize)>,
    module_id: &str,
    issues: &mut Vec<CodeIssue>,
) {
    for s in stmts {
        match s {
            Stmt::Var { init, line, .. } => {
                check_expr_arities(init, funcs, module_id, issues, *line)
            }
            Stmt::Assign { value, line, .. } | Stmt::AugAssign { value, line, .. } => {
                check_expr_arities(value, funcs, module_id, issues, *line)
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (c, b, l) in branches {
                    check_expr_arities(c, funcs, module_id, issues, *l);
                    check_stmt_arities(b, funcs, module_id, issues);
                }
                check_stmt_arities(else_body, funcs, module_id, issues);
            }
            Stmt::For { body, .. } => check_stmt_arities(body, funcs, module_id, issues),
            Stmt::Return {
                value: Some(v),
                line,
            } => {
                check_expr_arities(v, funcs, module_id, issues, *line);
            }
            Stmt::ExprStmt { expr, line } => {
                check_expr_arities(expr, funcs, module_id, issues, *line)
            }
            _ => {}
        }
    }
}

fn valid_module_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CodeFunctionInfo {
    pub name: String,
    pub params: Vec<String>,
    pub line: u32,
    pub is_entry: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CodeAnalysis {
    pub valid: bool,
    pub functions: Vec<CodeFunctionInfo>,
    pub issues: Vec<CodeIssue>,
    pub line_count: usize,
}

pub fn analyze_module(module: &CodeModule) -> CodeAnalysis {
    let line_count = module.source.lines().count();
    let mut issues = Vec::new();
    let mut functions = Vec::new();
    match analyze_source(&module.source, &module.id) {
        Ok(program) => {
            for f in &program.functions {
                functions.push(CodeFunctionInfo {
                    name: f.name.clone(),
                    params: f.params.clone(),
                    line: f.line as u32,
                    is_entry: matches!(f.name.as_str(), "on_start" | "on_tick" | "on_event"),
                });
            }
            CodeAnalysis {
                valid: true,
                functions,
                issues,
                line_count,
            }
        }
        Err(errs) => {
            issues.extend(errs);
            CodeAnalysis {
                valid: false,
                functions,
                issues,
                line_count,
            }
        }
    }
}

/// Translates a Godot/runtime error string into a beginner fa/en hint.
pub fn translate_runtime_error(raw: &str) -> (String, String) {
    let lower = raw.to_lowercase();
    if lower.contains("parse") || lower.contains("syntax") {
        (
            "کد خطای نوشتاری داره؛ خط مشخص‌شده رو با راهنمای کنارش درست کن.".into(),
            "The code has a syntax error; fix the marked line using the hint beside it.".into(),
        )
    } else if lower.contains("identifier") && lower.contains("not declared") {
        (
            "یک نام در کد تعریف نشده؛ اول با var تعریفش کن.".into(),
            "A name in the code is not defined; define it with var first.".into(),
        )
    } else if lower.contains("404") || lower.contains("403") || lower.contains("denied") {
        (
            "کد درخواست خارج از API امن کرده؛ فقط api_های مجاز در دسترس‌اند.".into(),
            "The code requested something outside the safe API; only allowed api_ helpers are available.".into(),
        )
    } else {
        (
            "اجرای کد با خطا متوقف شد؛ بازی سالم موند و این پیام برای فهمیدن مشکل ثبت شد.".into(),
            "Code execution stopped with an error; the game stayed safe and this message explains what happened.".into(),
        )
    }
}

pub fn validate_code_config(config: &CodeConfig) -> Vec<CodeIssue> {
    let mut issues = Vec::new();
    if config.schema_version != CODE_SCHEMA_VERSION {
        issues.push(CodeIssue::new(
            "CODE_SCHEMA",
            None,
            "",
            "نسخهٔ کد با این برنامه هم‌خوانی نداره.",
            "This code schema is not supported by this app version.",
            "پروژه رو با نسخهٔ فعلی تریادیا باز کن.",
            "Open the project with the current Triadia version.",
        ));
    }
    if config.modules.len() > CODE_MAX_MODULES {
        issues.push(CodeIssue::new(
            "CODE_TOO_MANY_MODULES",
            None,
            "",
            format!("حداکثر {CODE_MAX_MODULES} ماژول کد مجازه."),
            format!("At most {CODE_MAX_MODULES} code modules are allowed."),
            "چند ماژول رو ادغام کن.",
            "Merge some modules.",
        ));
    }
    let mut ids = BTreeSet::new();
    let mut global_funcs = BTreeMap::new();
    for m in &config.modules {
        if !valid_module_id(&m.id) || !ids.insert(m.id.clone()) {
            issues.push(CodeIssue::new(
                "CODE_BAD_ID",
                None,
                &m.id,
                "شناسهٔ ماژول کد باید یکتا و از حروف کوچک انگلیسی، عدد، خط تیره یا زیرخط باشه.",
                "A code module id must be unique and use lowercase letters, digits, dashes or underscores.",
                "یک شناسهٔ تازه مثل `my_code` انتخاب کن.",
                "Pick a fresh id like `my_code`.",
            ));
        }
        if m.name_fa.trim().is_empty() || m.name_en.trim().is_empty() {
            issues.push(CodeIssue::new(
                "CODE_NAME",
                None,
                &m.id,
                "نام فارسی و انگلیسی ماژول کد لازمه.",
                "Both Persian and English module names are required.",
                "نام هر دو زبان رو پر کن.",
                "Fill both language names.",
            ));
        }
        if m.language != CODE_LANGUAGE {
            issues.push(CodeIssue::new(
                "CODE_LANGUAGE",
                None,
                &m.id,
                format!("زبان کد «{}» پشتیبانی نمی‌شه.", m.language),
                format!("Code language \"{}\" is not supported.", m.language),
                format!("زبان مجاز `{CODE_LANGUAGE}` است."),
                format!("The allowed language is `{CODE_LANGUAGE}`."),
            ));
        }
        if m.history.len() > CODE_MAX_HISTORY {
            issues.push(CodeIssue::new(
                "CODE_HISTORY_LIMIT",
                None,
                &m.id,
                format!("تاریخچهٔ کد بیشتر از {CODE_MAX_HISTORY} نسخه داره."),
                format!("Code history has more than {CODE_MAX_HISTORY} versions."),
                "نسخه‌های قدیمی‌تر رو حذف کن.",
                "Trim older versions.",
            ));
        }
        match analyze_source(&m.source, &m.id) {
            Ok(program) => {
                for f in program.functions {
                    if let Some(prev) = global_funcs.get(&f.name) {
                        if prev != &m.id {
                            issues.push(CodeIssue::new(
                                "CODE_DUPLICATE_FUNCTION",
                                Some(f.line),
                                &m.id,
                                format!("تابع «{}» در ماژول «{prev}» هم هست.", f.name),
                                format!(
                                    "Function \"{}\" also exists in module \"{prev}\".",
                                    f.name
                                ),
                                "اسم تابع رو یکتا کن.",
                                "Make the function name unique.",
                            ));
                        }
                    } else {
                        global_funcs.insert(f.name.clone(), m.id.clone());
                    }
                }
            }
            Err(errs) => issues.extend(errs),
        }
    }
    issues
}

pub fn code_has_errors(issues: &[CodeIssue]) -> bool {
    !issues.is_empty()
}

pub fn code_snippets() -> Vec<Value> {
    vec![
        json!({
            "id": "start-score",
            "nameFa": "امتیاز اول بازی",
            "nameEn": "Starting score",
            "descriptionFa": "وقتی بازی شروع می‌شه ۵ امتیاز اضافه می‌کنه و یک پیام کوتاه ثبت می‌کنه.",
            "descriptionEn": "Adds 5 points when the game starts and logs a short message.",
            "source": "func on_start():\n    api_add_score(5)\n    api_log(\"ready\")\n",
        }),
        json!({
            "id": "tick-spawn",
            "nameFa": "ساختن جعبه با شمارش",
            "nameEn": "Spawn with a counter",
            "descriptionFa": "در هر فریم یک شمارنده رو زیاد می‌کنه و هر ۶۰ فریم یک جعبه با برچسب spark می‌سازه.",
            "descriptionEn": "Increments a counter each frame and spawns a box tagged spark every 60 frames.",
            "source": "func on_tick(delta):\n    var frames = api_get_var(\"frames\") + 1\n    if frames >= 60:\n        frames = 0\n        api_spawn(\"spark\")\n    api_set_var(\"frames\", frames)\n",
        }),
        json!({
            "id": "graph-bridge",
            "nameFa": "پل کد و گراف",
            "nameEn": "Bridge to the graph",
            "descriptionFa": "یک تابع برای صدا زدن از گراف داره که امتیاز می‌ده و رویداد start_timer گراف رو روشن می‌کنه.",
            "descriptionEn": "Defines a function for the graph to call that adds score and triggers the graph event start_timer.",
            "source": "func award_coin():\n    api_add_score(12)\n    api_set_var(\"coins\", api_get_var(\"coins\") + 1)\n    api_play_sound(\"pickup\")\n    api_trigger_graph(\"start_timer\")\n",
        }),
    ]
}

pub fn code_api_help() -> Vec<Value> {
    vec![
        json!({"name": "api_add_score", "args": "amount", "fa": "به امتیاز بازی اضافه می‌کنه.", "en": "Adds to the game score."}),
        json!({"name": "api_get_var", "args": "name", "fa": "مقدار متغیر گراف رو برمی‌گردونه.", "en": "Returns a graph variable value."}),
        json!({"name": "api_set_var", "args": "name, value", "fa": "مقدار متغیر گراف رو تنظیم می‌کنه.", "en": "Sets a graph variable value."}),
        json!({"name": "api_play_sound", "args": "hook", "fa": "صدای مجاز بازی رو پخش می‌کنه.", "en": "Plays an allowed game sound hook."}),
        json!({"name": "api_trigger_graph", "args": "event, payload=\"\"", "fa": "رویداد گراف با برچسب event رو روشن می‌کنه.", "en": "Fires graph event-code nodes tagged event."}),
        json!({"name": "api_log", "args": "text", "fa": "یک پیام کوتاه در بازی و گزارش ثبت می‌کنه.", "en": "Records a short message in the game and report."}),
        json!({"name": "api_spawn", "args": "tag", "fa": "یک جعبه با برچسب مشخص می‌سازه.", "en": "Spawns a box with a tag."}),
    ]
}

/// Returns the enabled modules concatenated into one validated program, plus
/// a lookup of all functions. Used by both simulator and codegen.
pub fn combined_program(code: &CodeConfig) -> Result<Program, Vec<CodeIssue>> {
    let issues = validate_code_config(code);
    if !issues.is_empty() {
        return Err(issues);
    }
    let mut functions = Vec::new();
    for m in &code.modules {
        if !m.enabled || m.source.trim().is_empty() {
            continue;
        }
        let p = analyze_source(&m.source, &m.id)?;
        functions.extend(p.functions);
    }
    Ok(Program { functions })
}

pub fn code_report(project: &Project) -> Value {
    let config = &project.code;
    let issues = validate_code_config(config);
    let modules: Vec<Value> = config
        .modules
        .iter()
        .map(|m| {
            let a = analyze_module(m);
            json!({
                "id": m.id,
                "nameFa": m.name_fa,
                "nameEn": m.name_en,
                "language": m.language,
                "source": m.source,
                "enabled": m.enabled,
                "history": m.history,
                "analysis": a,
            })
        })
        .collect();
    json!({
        "schemaVersion": CODE_SCHEMA_VERSION,
        "language": CODE_LANGUAGE,
        "active": config.is_active(),
        "modules": modules,
        "issues": issues,
        "snippets": code_snippets(),
        "apiHelp": code_api_help(),
        "apiFunctions": CODE_API_FUNCTIONS,
        "builtins": CODE_BUILTINS,
        "limits": {
            "maxModules": CODE_MAX_MODULES,
            "maxSourceBytes": CODE_MAX_SOURCE_BYTES,
            "maxLines": CODE_MAX_LINES,
            "maxFunctions": CODE_MAX_FUNCTIONS,
            "maxLoopSpan": CODE_MAX_LOOP_SPAN,
            "maxLoopWork": CODE_MAX_LOOP_WORK,
            "maxRuntimeOps": CODE_MAX_RUNTIME_OPS,
            "maxHistory": CODE_MAX_HISTORY,
        },
        "runtimeErrors": {
            "syntax": {"fa": translate_runtime_error("parse error").0, "en": translate_runtime_error("parse error").1},
            "undeclared": {"fa": translate_runtime_error("identifier not declared").0, "en": translate_runtime_error("identifier not declared").1},
            "denied": {"fa": translate_runtime_error("403 denied").0, "en": translate_runtime_error("403 denied").1},
        },
        "runtimeFile": "res://scripts/graph_runtime.gd",
    })
}

/// Upserts a module and records a history snapshot of the previous source.
pub fn upsert_module(mut config: CodeConfig, incoming: CodeModule) -> CodeConfig {
    let mut module = incoming;
    if let Some(prev) = config.modules.iter().find(|m| m.id == module.id) {
        if prev.source != module.source {
            let mut history = prev.history.clone();
            history.push(CodeSnapshot {
                revision: prev.history.len() as u32 + 1,
                source: prev.source.clone(),
                summary_fa: format!("نسخهٔ قبلی ماژول {}", prev.name_fa),
                summary_en: format!("Previous version of module {}", prev.name_en),
            });
            if history.len() > CODE_MAX_HISTORY {
                let drop = history.len() - CODE_MAX_HISTORY;
                history.drain(0..drop);
            }
            if module.history.is_empty() {
                module.history = history;
            }
        } else if module.history.is_empty() {
            module.history = prev.history.clone();
        }
    }
    config.modules.retain(|m| m.id != module.id);
    config.modules.push(module);
    config
}

/// Records history snapshots for changed modules when `next` is applied over
/// `old` (called by the Command Bus before replacing the project code config).
pub fn record_history(old: &CodeConfig, next: &mut CodeConfig) {
    for m in next.modules.iter_mut() {
        if let Some(prev) = old.modules.iter().find(|p| p.id == m.id) {
            if prev.source != m.source {
                if m.history.is_empty()
                    || m.history.last().map(|s| s.source.as_str()) != Some(prev.source.as_str())
                {
                    m.history.push(CodeSnapshot {
                        revision: m.history.len() as u32 + 1,
                        source: prev.source.clone(),
                        summary_fa: format!("نسخهٔ قبلی ماژول {}", prev.name_fa),
                        summary_en: format!("Previous version of module {}", prev.name_en),
                    });
                }
                if m.history.len() > CODE_MAX_HISTORY {
                    let drop = m.history.len() - CODE_MAX_HISTORY;
                    m.history.drain(0..drop);
                }
            } else if m.history.is_empty() && !prev.history.is_empty() {
                m.history = prev.history.clone();
            }
        }
    }
}

/// Graph used by the stage 43 graph+code hybrid demo: the coin handler calls
/// code through `action_call_code`, and the code triggers a graph event code.
pub fn hybrid_demo_graph() -> crate::graph::BehaviorGraph {
    use crate::graph::*;
    use serde_json::{json, Value};
    let node =
        |id: &str, kind: &str, text: &str, var: &str, op: &str, value: Value, x: f64, y: f64| {
            GraphNode {
                id: id.into(),
                kind: kind.into(),
                var: var.into(),
                op: op.into(),
                amount: 1.0,
                flag: false,
                text: text.into(),
                seconds: 0.0,
                value,
                x,
                y,
            }
        };
    let edge = |id: &str, from: &str, fp: &str, to: &str, tp: &str| GraphEdge {
        id: id.into(),
        from: from.into(),
        from_pin: fp.into(),
        to: to.into(),
        to_pin: tp.into(),
    };
    BehaviorGraph {
        id: "hybrid-demo".into(),
        name_fa: "نمایش ترکیبی گراف و کد".into(),
        name_en: "Graph and code hybrid demo".into(),
        description_fa: "با دست زدن به سکه، تابع کد award_coin صدا زده می‌شه که امتیاز و صدا و رویداد گراف رو مدیریت می‌کنه.".into(),
        description_en: "Touching a coin calls the code function award_coin, which manages score, sound and a graph event.".into(),
        template_id: "hybrid-demo".into(),
        nodes: vec![
            node("n_start", "event_start", "", "", "", Value::Null, 40.0, 40.0),
            node("n_hello", "action_text", "mission", "", "", Value::Null, 300.0, 40.0),
            node("n_touch", "event_touch", "coin", "", "", Value::Null, 40.0, 190.0),
            node("n_check", "condition_compare", "", "coins", "gte", json!(2), 300.0, 190.0),
            node("n_win", "action_win", "", "", "", Value::Null, 560.0, 130.0),
            node("n_code", "action_call_code", "award_coin", "", "", Value::Null, 560.0, 230.0),
            node("n_code_timer", "event_code", "start_timer", "", "", Value::Null, 40.0, 360.0),
            node("n_start_timer", "action_timer", "wave", "", "", Value::Null, 300.0, 360.0),
            node("n_timer", "event_timer", "wave", "", "", Value::Null, 40.0, 480.0),
            node("n_spawn", "action_spawn", "spark", "", "", Value::Null, 300.0, 480.0),
        ],
        edges: vec![
            edge("e_start", "n_start", "exec", "n_hello", "exec"),
            edge("e_touch", "n_touch", "exec", "n_check", "exec"),
            edge("e_true", "n_check", "true", "n_win", "exec"),
            edge("e_false", "n_check", "false", "n_code", "exec"),
            edge("e_code_bridge", "n_code_timer", "exec", "n_start_timer", "exec"),
            edge("e_timer_event", "n_timer", "exec", "n_spawn", "exec"),
        ],
        variables: vec![
            GraphVariable {
                id: "score".into(),
                name_fa: "امتیاز".into(),
                name_en: "Score".into(),
                kind: "number".into(),
                initial: json!(0),
                scope: "game".into(),
            },
            GraphVariable {
                id: "coins".into(),
                name_fa: "سکه‌ها".into(),
                name_en: "Coins".into(),
                kind: "number".into(),
                initial: json!(0),
                scope: "scene".into(),
            },
        ],
        timers: vec![GraphTimer {
            id: "wave".into(),
            name_fa: "تایمر موج".into(),
            name_en: "Wave timer".into(),
            seconds: 0.5,
            repeating: false,
        }],
    }
}

/// Safe code module paired with `hybrid_demo_graph()`.
pub fn hybrid_demo_code() -> CodeConfig {
    CodeConfig {
        schema_version: CODE_SCHEMA_VERSION,
        modules: vec![CodeModule {
            id: "hybrid-demo-code".into(),
            name_fa: "کد نمایشی ترکیبی".into(),
            name_en: "Hybrid demo code".into(),
            language: CODE_LANGUAGE.into(),
            source: "func on_start():\n    api_add_score(0)\n\nfunc award_coin():\n    api_add_score(12)\n    api_set_var(\"coins\", api_get_var(\"coins\") + 1)\n    api_play_sound(\"pickup\")\n    api_trigger_graph(\"start_timer\")\n".into(),
            enabled: true,
            history: Vec::new(),
        }],
    }
}
