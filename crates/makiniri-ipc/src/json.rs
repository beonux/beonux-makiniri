// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! JSON, as RFC 8259 has it, small and strict: read from a line of text
//! and written back. A list or an object may be [`MAX_DEPTH`] deep, so a
//! hostile line cannot exhaust the stack.

use alloc::{
    borrow::ToOwned,
    string::{String, ToString},
    vec::Vec,
};
use core::fmt::Write as _;
use core::iter::Peekable;
use core::str::CharIndices;

/// How deep lists and objects may nest.
pub const MAX_DEPTH: usize = 32;

/// A JSON value. An object keeps its members in the order written.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `null`
    Null,
    /// `true` or `false`
    Bool(bool),
    /// A whole number that fits.
    Whole(i64),
    /// Any other number.
    Real(f64),
    /// Text
    Text(String),
    /// A list
    List(Vec<Value>),
    /// An object
    Map(Vec<(String, Value)>),
}

impl Value {
    /// The member `name` of an object. When it is there twice, the first.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Value> {
        match self {
            Self::Map(members) => members.iter().find(|(n, _)| n == name).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The text, if it is one.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// Whether it is true, if it is `true` or `false`.
    #[must_use]
    pub fn truth(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The whole number, if it is one from 0 up.
    #[must_use]
    pub fn count(&self) -> Option<u64> {
        match self {
            Self::Whole(n) => u64::try_from(*n).ok(),
            _ => None,
        }
    }
}

impl Value {
    /// The number, whole or not.
    #[must_use]
    #[allow(clippy::cast_precision_loss)] // no size or rate comes near 2^52
    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Whole(n) => Some(*n as f64),
            Self::Real(n) => Some(*n),
            _ => None,
        }
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

impl From<u64> for Value {
    fn from(n: u64) -> Self {
        Self::Whole(i64::try_from(n).unwrap_or(i64::MAX))
    }
}

impl From<i32> for Value {
    fn from(n: i32) -> Self {
        Self::Whole(n.into())
    }
}

impl From<f64> for Value {
    /// JSON has no infinity and no "not a number"; those become `null`.
    fn from(n: f64) -> Self {
        if n.is_finite() { Self::Real(n) } else { Self::Null }
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(values: Vec<T>) -> Self {
        Self::List(values.into_iter().map(Into::into).collect())
    }
}

/// An object with these members.
#[must_use]
pub fn map<const N: usize>(members: [(&str, Value); N]) -> Value {
    Value::Map(members.map(|(name, value)| (name.to_owned(), value)).into())
}

impl core::fmt::Display for Value {
    /// On one line, without spaces.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut out = String::with_capacity(64);
        self.write(&mut out);
        f.write_str(&out)
    }
}

impl Value {
    fn write(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Self::Whole(n) => {
                let _ = write!(out, "{n}");
            }
            Self::Real(n) => {
                // Writing to a String cannot fail.
                let _ = write!(out, "{n:?}");
            }
            Self::Text(text) => quote(out, text),
            Self::List(values) => write_list(out, values),
            Self::Map(members) => write_map(out, members),
        }
    }
}

fn write_list(out: &mut String, values: &[Value]) {
    out.push('[');
    for (at, value) in values.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        value.write(out);
    }
    out.push(']');
}

fn write_map(out: &mut String, members: &[(String, Value)]) {
    out.push('{');
    for (at, (name, value)) in members.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        quote(out, name);
        out.push(':');
        value.write(out);
    }
    out.push('}');
}

/// Whether `byte` can start a character that [`quote`] must escape.
/// `0xC2` is the sole UTF-8 lead byte of `U+0080..=U+009F` (`Cc` controls).
#[inline]
fn needs_quote_check(byte: u8) -> bool {
    byte < 0x20 || matches!(byte, b'"' | b'\\' | 0x7F | 0xC2)
}

/// `text` in quotes. Every control character is escaped, so a title can
/// never end the line it is on. Clean spans copy as whole slices.
pub(crate) fn quote(out: &mut String, text: &str) {
    out.push('"');
    let Some(first) = text.bytes().position(needs_quote_check) else {
        out.push_str(text);
        out.push('"');
        return;
    };
    out.push_str(&text[..first]);
    quote_rest(out, &text[first..]);
    out.push('"');
}

fn quote_rest(out: &mut String, rest: &str) {
    let mut from = 0;
    for (at, c) in rest.char_indices() {
        let escaped = matches!(c, '"' | '\\') || c.is_control();
        if !escaped {
            continue;
        }
        out.push_str(&rest[from..at]);
        if c.is_control() {
            push_control(out, u32::from(c));
        } else {
            out.extend(['\\', c]);
        }
        from = at + c.len_utf8();
    }
    out.push_str(&rest[from..]);
}

fn push_control(out: &mut String, code: u32) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let buf = [
        b'\\',
        b'u',
        HEX[((code >> 12) & 0xF) as usize],
        HEX[((code >> 8) & 0xF) as usize],
        HEX[((code >> 4) & 0xF) as usize],
        HEX[(code & 0xF) as usize],
    ];
    out.push_str(core::str::from_utf8(&buf).unwrap_or_default());
}

/// Read one value; nothing but white space may follow it.
///
/// # Errors
///
/// What is wrong with the text.
pub fn parse(text: &str) -> Result<Value, &'static str> {
    let mut reader = Reader {
        text,
        rest: text.char_indices().peekable(),
    };
    let value = reader.value(MAX_DEPTH)?;
    match reader.next_solid() {
        None => Ok(value),
        Some(_) => Err("more after the value"),
    }
}

struct Reader<'a> {
    text: &'a str,
    rest: Peekable<CharIndices<'a>>,
}

impl Reader<'_> {
    /// Skip white space; the next character, still to be read.
    fn next_solid(&mut self) -> Option<char> {
        while self
            .rest
            .next_if(|(_, c)| matches!(c, ' ' | '\t' | '\n' | '\r'))
            .is_some()
        {}
        self.rest.peek().map(|(_, c)| *c)
    }

    fn at(&mut self) -> usize {
        self.rest.peek().map_or(self.text.len(), |(at, _)| *at)
    }

    /// Read `c` if it comes next, after white space.
    fn take(&mut self, c: char) -> bool {
        self.next_solid() == Some(c) && self.rest.next().is_some()
    }

    fn value(&mut self, depth: usize) -> Result<Value, &'static str> {
        match self.next_solid() {
            Some('"') => self.string().map(Value::Text),
            Some('[' | '{') if depth == 0 => Err("too deep"),
            Some('[') => self.list(depth - 1),
            Some('{') => self.object(depth - 1),
            _ => self.word(),
        }
    }

    fn list(&mut self, depth: usize) -> Result<Value, &'static str> {
        self.take('[');
        let mut values = Vec::new();
        if self.take(']') {
            return Ok(Value::List(values));
        }
        loop {
            values.push(self.value(depth)?);
            if self.take(']') {
                return Ok(Value::List(values));
            }
            if !self.take(',') {
                return Err("a list needs , or ]");
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, &'static str> {
        self.take('{');
        let mut members = Vec::new();
        if self.take('}') {
            return Ok(Value::Map(members));
        }
        loop {
            if self.next_solid() != Some('"') {
                return Err("an object needs a name in quotes");
            }
            let name = self.string()?;
            if !self.take(':') {
                return Err("a name needs :");
            }
            members.push((name, self.value(depth)?));
            if self.take('}') {
                return Ok(Value::Map(members));
            }
            if !self.take(',') {
                return Err("an object needs , or }");
            }
        }
    }

    /// `null`, `true`, `false` or a number.
    fn word(&mut self) -> Result<Value, &'static str> {
        let from = self.at();
        while self.rest.next_if(|(_, c)| is_word_char(*c)).is_some() {}
        parse_word(&self.text[from..self.at()])
    }

    /// Text in quotes; the opening one is next.
    fn string(&mut self) -> Result<String, &'static str> {
        self.rest.next();
        let mut out = String::new();
        loop {
            match self.rest.next().map(|(_, c)| c) {
                None => return Err("text without an end"),
                Some('"') => return Ok(out),
                Some('\\') => out.push(self.escape()?),
                Some(c) if c < ' ' => return Err("a control character in text"),
                Some(c) => out.push(c),
            }
        }
    }

    fn escape(&mut self) -> Result<char, &'static str> {
        match self.rest.next().map(|(_, c)| c) {
            Some(c @ ('"' | '\\' | '/')) => Ok(c),
            Some('b') => Ok('\u{8}'),
            Some('f') => Ok('\u{c}'),
            Some('n') => Ok('\n'),
            Some('r') => Ok('\r'),
            Some('t') => Ok('\t'),
            Some('u') => self.unicode(),
            _ => Err("an unknown escape"),
        }
    }

    /// The four digits after `\u`, and the second half of a pair.
    fn unicode(&mut self) -> Result<char, &'static str> {
        const HALF: &str = "half a character";
        let first = self.hex()?;
        if !(0xD800..0xDC00).contains(&first) {
            return char::from_u32(first).ok_or(HALF);
        }
        let joined =
            self.rest.next().is_some_and(|(_, c)| c == '\\') && self.rest.next().is_some_and(|(_, c)| c == 'u');
        let second = if joined { self.hex()? } else { 0 };
        if (0xDC00..0xE000).contains(&second) {
            let code = 0x1_0000 + ((first - 0xD800) << 10) + (second - 0xDC00);
            return char::from_u32(code).ok_or(HALF);
        }
        Err(HALF)
    }

    fn hex(&mut self) -> Result<u32, &'static str> {
        let mut code = 0;
        for _ in 0..4 {
            let digit = self.rest.next().and_then(|(_, c)| c.to_digit(16));
            code = code * 16 + digit.ok_or("\\u needs four digits")?;
        }
        Ok(code)
    }
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')
}

fn parse_word(word: &str) -> Result<Value, &'static str> {
    match word {
        "null" => Ok(Value::Null),
        "true" => Ok(Value::Bool(true)),
        "false" => Ok(Value::Bool(false)),
        word if is_number(word) => number(word),
        _ => Err("not a value"),
    }
}

/// Whether `word` is a number as JSON writes it: no leading `+` or zeros,
/// digits on both sides of the point.
fn is_number(word: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let word = word.strip_prefix('-').unwrap_or(word);
    let (number, power) = word.split_once(['e', 'E']).unwrap_or((word, "0"));
    let (whole, part) = number.split_once('.').unwrap_or((number, "0"));
    let power = power.strip_prefix(['+', '-']).unwrap_or(power);
    digits(whole) && digits(part) && digits(power) && (whole == "0" || !whole.starts_with('0'))
}

fn number(word: &str) -> Result<Value, &'static str> {
    if let Ok(whole) = word.parse() {
        return Ok(Value::Whole(whole));
    }
    match word.parse::<f64>() {
        Ok(n) if n.is_finite() => Ok(Value::Real(n)),
        _ => Err("a number out of range"),
    }
}

/// Feed arbitrary wire bytes through [`crate::Inbox`], [`crate::Request::parse`],
/// [`parse`] and [`Value::to_string`] without panicking, checking that every
/// formatted line has no control characters and round-trips through [`parse`].
///
/// # Errors
///
/// What invariant failed.
pub fn check(data: &[u8]) -> Result<(), &'static str> {
    let mut inbox = crate::Inbox::default();
    let lines = inbox.push(data).unwrap_or_default();
    let sound = lines.iter().all(|line| check_line(line));
    sound.then_some(()).ok_or("ipc json invariant failed")
}

fn check_line(line: &str) -> bool {
    let _ = crate::Request::parse(line);
    let quoted = Value::from(line).to_string();
    let text_ok = !quoted.contains(char::is_control) && parse(&quoted) == Ok(Value::Text(line.to_owned()));
    let value_ok = match parse(line) {
        Ok(value) => {
            let again = value.to_string();
            !again.contains(char::is_control) && parse(&again) == Ok(value)
        }
        Err(_) => true,
    };
    text_ok && value_ok
}

#[cfg(test)]
#[path = "json_tests.rs"]
mod tests;
