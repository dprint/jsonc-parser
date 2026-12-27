use std::borrow::Cow;

use crate::string::CharProvider;
use crate::string::ParseStringErrorKind;

use super::common::Range;
use super::errors::*;
use super::tokens::Token;

#[cfg(feature = "serde")]
pub(crate) enum ParsedNumber<'a> {
  PosInt(u64),
  NegInt(i64),
  /// Float, hex, unary `+`, `-0`, non-finite, or integer outside the fast digit range.
  Slow(&'a str),
}

/// Converts text into a stream of tokens.
pub struct Scanner<'a> {
  byte_index: usize,
  token_start: usize,
  bytes: &'a [u8],
  current_token: Option<Token<'a>>,
  file_text: &'a str,
  allow_single_quoted_strings: bool,
  allow_hexadecimal_numbers: bool,
  allow_unary_plus_numbers: bool,
  allow_bare_decimal_point_numbers: bool,
  allow_non_finite_numbers: bool,
  allow_extended_string_escapes: bool,
}

/// Options for the scanner.
#[derive(Debug)]
pub struct ScannerOptions {
  /// Allow single-quoted strings (defaults to `true`).
  pub allow_single_quoted_strings: bool,
  /// Allow hexadecimal numbers like 0xFF (defaults to `true`).
  pub allow_hexadecimal_numbers: bool,
  /// Allow unary plus sign on numbers like +42 (defaults to `true`).
  pub allow_unary_plus_numbers: bool,
  /// Allow a leading or trailing decimal point on numbers like .5 or 5. (defaults to `true`).
  pub allow_bare_decimal_point_numbers: bool,
  /// Allow the numbers Infinity, -Infinity and NaN (defaults to `true`).
  pub allow_non_finite_numbers: bool,
  /// Allow JSON5 string escapes like \x41, \v and line continuations (defaults to `true`).
  pub allow_extended_string_escapes: bool,
}

impl Default for ScannerOptions {
  fn default() -> Self {
    Self {
      allow_single_quoted_strings: true,
      allow_hexadecimal_numbers: true,
      allow_unary_plus_numbers: true,
      allow_bare_decimal_point_numbers: true,
      allow_non_finite_numbers: true,
      allow_extended_string_escapes: true,
    }
  }
}

impl<'a> Scanner<'a> {
  /// Creates a new scanner with specific options.
  pub fn new(file_text: &'a str, options: &ScannerOptions) -> Scanner<'a> {
    Scanner {
      byte_index: 0,
      token_start: 0,
      bytes: file_text.as_bytes(),
      current_token: None,
      file_text,
      allow_single_quoted_strings: options.allow_single_quoted_strings,
      allow_hexadecimal_numbers: options.allow_hexadecimal_numbers,
      allow_unary_plus_numbers: options.allow_unary_plus_numbers,
      allow_bare_decimal_point_numbers: options.allow_bare_decimal_point_numbers,
      allow_non_finite_numbers: options.allow_non_finite_numbers,
      allow_extended_string_escapes: options.allow_extended_string_escapes,
    }
  }

  pub fn file_text(&self) -> &str {
    self.file_text
  }

  /// Moves to and returns the next token.
  pub fn scan(&mut self) -> Result<Option<Token<'a>>, ParseError> {
    match self.scan_next() {
      Ok(Some(token)) => {
        self.current_token = Some(token.clone());
        Ok(Some(token))
      }
      Ok(None) => {
        self.current_token = None;
        Ok(None)
      }
      Err(err) => {
        self.current_token = None;
        Err(err)
      }
    }
  }

  /// Gets the start position of the token.
  pub fn token_start(&self) -> usize {
    self.token_start
  }

  /// Gets the end position of the token.
  pub fn token_end(&self) -> usize {
    self.byte_index
  }

  /// Gets the current token.
  pub fn token(&self) -> Option<Token<'a>> {
    self.current_token.as_ref().map(|x| x.to_owned())
  }

  /// Moves to and returns the next token without updating `current_token`.
  #[inline]
  pub(crate) fn scan_next(&mut self) -> Result<Option<Token<'a>>, ParseError> {
    self.skip_whitespace();
    self.token_start = self.byte_index;
    let Some(&b) = self.bytes.get(self.byte_index) else {
      return Ok(None);
    };
    self.scan_token_from_byte(b).map(Some)
  }

  /// Skips whitespace and comments, leaving `token_start == byte_index` at the next non-trivia byte.
  #[inline]
  pub(crate) fn skip_trivia(&mut self, allow_comments: bool) -> Result<Option<u8>, ParseError> {
    if let Some(&b) = self.bytes.get(self.byte_index)
      && b > b' '
      && b < 0x80
      && b != b'/'
    {
      self.token_start = self.byte_index;
      return Ok(Some(b));
    }
    self.skip_trivia_slow(allow_comments)
  }

  /// Peeks the current byte without advancing or skipping trivia.
  #[cfg(feature = "serde")]
  #[inline]
  pub(crate) fn peek_byte(&self) -> Option<u8> {
    self.bytes.get(self.byte_index).copied()
  }

  /// Consumes a single ASCII punctuation byte at the current `byte_index`.
  #[inline]
  pub(crate) fn consume_byte(&mut self) {
    debug_assert!(self.byte_index < self.bytes.len() && self.bytes[self.byte_index] < 0x80);
    self.token_start = self.byte_index;
    self.byte_index += 1;
  }

  /// Rewinds the scanner cursor back to a previously saved byte index.
  #[inline]
  pub(crate) fn rewind_to(&mut self, byte_index: usize) {
    self.byte_index = byte_index;
    self.token_start = byte_index;
  }

  #[inline]
  pub(crate) fn scan_double_quoted_string(&mut self) -> Result<Cow<'a, str>, ParseError> {
    self.token_start = self.byte_index;
    self.parse_string_inner::<b'"'>()
  }

  #[inline]
  pub(crate) fn scan_number_str(&mut self) -> Result<&'a str, ParseError> {
    self.token_start = self.byte_index;
    self.parse_number_str()
  }

  /// Scans a number literal, parsing small decimal integers in a single pass.
  #[cfg(feature = "serde")]
  #[inline]
  pub(crate) fn scan_parsed_number(&mut self) -> Result<ParsedNumber<'a>, ParseError> {
    let start = self.byte_index;
    self.token_start = start;
    let bytes = self.bytes;
    let first = bytes[start];

    if first == b'0' {
      if !matches!(bytes.get(start + 1), Some(b'.' | b'e' | b'E' | b'x' | b'X')) {
        self.byte_index = start + 1;
        return Ok(ParsedNumber::PosInt(0));
      }
      return self.parse_number_str().map(ParsedNumber::Slow);
    }

    if matches!(first, b'1'..=b'9') {
      let mut value = (first - b'0') as u64;
      let mut i = start + 1;
      while i < bytes.len() {
        let d = bytes[i].wrapping_sub(b'0');
        if d > 9 {
          break;
        }
        value = value.wrapping_mul(10).wrapping_add(d as u64);
        i += 1;
      }
      if i - start <= 19 && !matches!(bytes.get(i), Some(b'.' | b'e' | b'E')) {
        self.byte_index = i;
        return Ok(ParsedNumber::PosInt(value));
      }
      self.byte_index = i;
      return self
        .parse_number_fraction_and_exponent(start, false, false)
        .map(ParsedNumber::Slow);
    }

    if first == b'-'
      && let Some(&d0 @ b'1'..=b'9') = bytes.get(start + 1)
    {
      let mut value = (d0 - b'0') as u64;
      let mut i = start + 2;
      while i < bytes.len() {
        let d = bytes[i].wrapping_sub(b'0');
        if d > 9 {
          break;
        }
        value = value.wrapping_mul(10).wrapping_add(d as u64);
        i += 1;
      }
      if i - (start + 1) <= 18 && !matches!(bytes.get(i), Some(b'.' | b'e' | b'E')) {
        self.byte_index = i;
        return Ok(ParsedNumber::NegInt(-(value as i64)));
      }
      self.byte_index = i;
      return self
        .parse_number_fraction_and_exponent(start, false, false)
        .map(ParsedNumber::Slow);
    }

    self.parse_number_str().map(ParsedNumber::Slow)
  }

  #[cfg(feature = "serde")]
  #[inline]
  pub(crate) fn peek_keyword(&self, text: &str) -> bool {
    let end = self.byte_index + text.len();
    if !self.matches_word_at(self.byte_index, text) {
      return false;
    }
    if self.bytes.get(end) == Some(&b'-') && !self.starts_negative_number_at(end) {
      return false;
    }
    true
  }

  #[inline]
  pub(crate) fn try_scan_keyword(&mut self, text: &str) -> bool {
    self.token_start = self.byte_index;
    self.try_move_keyword(text)
  }

  #[inline]
  pub(crate) fn scan_token_from_byte(&mut self, b: u8) -> Result<Token<'a>, ParseError> {
    self.token_start = self.byte_index;
    let token = match b {
      b'{' => {
        self.byte_index += 1;
        Token::OpenBrace
      }
      b'}' => {
        self.byte_index += 1;
        Token::CloseBrace
      }
      b'[' => {
        self.byte_index += 1;
        Token::OpenBracket
      }
      b']' => {
        self.byte_index += 1;
        Token::CloseBracket
      }
      b',' => {
        self.byte_index += 1;
        Token::Comma
      }
      b':' => {
        self.byte_index += 1;
        Token::Colon
      }
      b'\'' => {
        if self.allow_single_quoted_strings {
          Token::String(self.parse_string_inner::<b'\''>()?)
        } else {
          return Err(self.create_error_for_current_token(ParseErrorKind::SingleQuotedStringsNotAllowed));
        }
      }
      b'"' => Token::String(self.parse_string_inner::<b'"'>()?),
      b'/' => match self.bytes.get(self.byte_index + 1) {
        Some(b'/') => self.parse_comment_line(),
        Some(b'*') => self.parse_comment_block()?,
        _ => return Err(self.create_error_for_current_token(ParseErrorKind::UnexpectedToken)),
      },
      b'-' | b'+' | b'0'..=b'9' => Token::Number(self.parse_number_str()?),
      b'.' if matches!(self.bytes.get(self.byte_index + 1), Some(b'0'..=b'9')) => {
        Token::Number(self.parse_number_str()?)
      }
      b'I' if self.allow_non_finite_numbers && self.try_move_keyword("Infinity") => Token::Number("Infinity"),
      b'N' if self.allow_non_finite_numbers && self.try_move_keyword("NaN") => Token::Number("NaN"),
      b't' if self.try_move_keyword("true") => Token::Boolean(true),
      b'f' if self.try_move_keyword("false") => Token::Boolean(false),
      b'n' if self.try_move_keyword("null") => Token::Null,
      _ => self.parse_word()?,
    };
    Ok(token)
  }

  #[cold]
  #[inline(never)]
  pub(super) fn create_error_for_current_token(&self, kind: ParseErrorKind) -> ParseError {
    let end = if self.byte_index > self.token_start {
      // token was fully scanned — use the exact token end
      self.byte_index
    } else if let Some(c) = self.file_text[self.byte_index..].chars().next() {
      // scanner hasn't advanced past token_start — cover the current character
      self.byte_index + c.len_utf8()
    } else {
      self.file_text.len()
    };
    let range = Range {
      start: self.token_start,
      end,
    };
    self.create_error_for_range(range, kind)
  }

  #[cold]
  #[inline(never)]
  pub(super) fn create_error_for_current_char(&self, kind: ParseErrorKind) -> ParseError {
    self.create_error_for_start(self.byte_index, kind)
  }

  #[cold]
  #[inline(never)]
  pub(super) fn create_error_for_start(&self, start: usize, kind: ParseErrorKind) -> ParseError {
    let range = Range {
      start,
      end: if let Some(c) = self.file_text[self.byte_index..].chars().next() {
        self.byte_index + c.len_utf8()
      } else {
        self.file_text.len()
      },
    };
    self.create_error_for_range(range, kind)
  }

  #[cold]
  #[inline(never)]
  pub(super) fn create_error_for_range(&self, range: Range, kind: ParseErrorKind) -> ParseError {
    ParseError::new(range, kind, self.file_text)
  }

  fn parse_string_inner<const QUOTE: u8>(&mut self) -> Result<Cow<'a, str>, ParseError> {
    let token_start = self.byte_index;
    let start = token_start + 1;
    let bytes = self.bytes;
    let table = if QUOTE == b'"' {
      &crate::string::DOUBLE_QUOTE_TABLE
    } else {
      &crate::string::SINGLE_QUOTE_TABLE
    };

    let mut i = start;
    while i < bytes.len() {
      let cls = table[bytes[i] as usize];
      if cls != 0 {
        if cls == 1 {
          let s = &self.file_text[start..i];
          self.byte_index = i + 1;
          return Ok(Cow::Borrowed(s));
        }
        if cls == 2 {
          return self.parse_string_escaped(token_start, QUOTE, i);
        }
        self.byte_index = i;
        return Err(
          self.create_error_for_current_char(ParseErrorKind::String(ParseStringErrorKind::UnexpectedControlCharacter)),
        );
      }
      i += 1;
    }

    self.byte_index = bytes.len();
    Err(self.create_error_for_range(
      Range::new(token_start, bytes.len()),
      ParseErrorKind::String(ParseStringErrorKind::UnterminatedStringLiteral),
    ))
  }

  #[cold]
  #[inline(never)]
  fn parse_string_escaped(
    &mut self,
    token_start: usize,
    quote: u8,
    escape_index: usize,
  ) -> Result<Cow<'a, str>, ParseError> {
    let allow_extended_escapes = self.allow_extended_string_escapes;
    crate::string::parse_string_from_escape(self, token_start, quote, escape_index, allow_extended_escapes).map_err(
      |err| {
        self.create_error_for_range(
          Range::new(err.byte_index, err.end_byte_index),
          ParseErrorKind::String(err.kind),
        )
      },
    )
  }

  fn parse_number_str(&mut self) -> Result<&'a str, ParseError> {
    let start_byte_index = self.byte_index;
    let bytes = self.bytes;
    let mut i = start_byte_index;

    // fast path for unsigned numbers
    let first = bytes[i];
    if first.is_ascii_digit() {
      i += 1;
      if first == b'0' {
        if matches!(bytes.get(i), Some(b'x' | b'X')) {
          self.byte_index = i;
          return self.parse_hex_number(start_byte_index, false);
        }
      } else {
        while i < bytes.len() && bytes[i].is_ascii_digit() {
          i += 1;
        }
      }
      if !matches!(bytes.get(i), Some(b'.' | b'e' | b'E')) {
        self.byte_index = i;
        return Ok(&self.file_text[start_byte_index..i]);
      }
      self.byte_index = i;
      return self.parse_number_fraction_and_exponent(start_byte_index, false, false);
    }

    // handle unary plus, unary minus, or bare leading decimal point
    let (is_negative, has_unary_plus) = match first {
      b'+' => {
        i += 1;
        (false, true)
      }
      b'-' => {
        i += 1;
        (true, false)
      }
      _ => (false, false),
    };

    let mut has_bare_decimal_point = false;

    match bytes.get(i) {
      Some(b'0') => {
        i += 1;
        if matches!(bytes.get(i), Some(b'x' | b'X')) {
          self.byte_index = i;
          return self.parse_hex_number(start_byte_index, has_unary_plus);
        }
      }
      Some(b'1'..=b'9') => {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
          i += 1;
        }
      }
      Some(b'.') if matches!(bytes.get(i + 1), Some(b'0'..=b'9')) => {
        has_bare_decimal_point = true;
      }
      // only reached after a sign, so unlike in `scan` there is no word to keep whole
      Some(&b @ (b'I' | b'N')) => {
        self.byte_index = i;
        let word = if b == b'I' { "Infinity" } else { "NaN" };
        if !self.try_move_word(word) {
          let err_kind = if is_negative {
            ParseErrorKind::ExpectedDigitFollowingNegativeSign
          } else {
            ParseErrorKind::ExpectedDigit
          };
          return Err(self.create_error_for_current_char(err_kind));
        }
        if has_unary_plus && !self.allow_unary_plus_numbers {
          return Err(self.create_error_for_current_token(ParseErrorKind::UnaryPlusNumbersNotAllowed));
        }
        if !self.allow_non_finite_numbers {
          return Err(self.create_error_for_current_token(ParseErrorKind::NonFiniteNumbersNotAllowed));
        }
        return Ok(&self.file_text[start_byte_index..self.byte_index]);
      }
      _ => {
        self.byte_index = i;
        let err_kind = if is_negative {
          ParseErrorKind::ExpectedDigitFollowingNegativeSign
        } else {
          ParseErrorKind::ExpectedDigit
        };
        return Err(self.create_error_for_current_char(err_kind));
      }
    }

    self.byte_index = i;
    self.parse_number_fraction_and_exponent(start_byte_index, has_unary_plus, has_bare_decimal_point)
  }

  #[cold]
  #[inline(never)]
  fn parse_hex_number(&mut self, start_byte_index: usize, has_unary_plus: bool) -> Result<&'a str, ParseError> {
    let bytes = self.bytes;
    debug_assert!(matches!(bytes[self.byte_index], b'x' | b'X'));
    let mut i = self.byte_index + 1;
    let hex_digits_start = i;
    while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
      i += 1;
    }
    self.byte_index = i;

    let has_hex_digits = i > hex_digits_start;
    if has_hex_digits && has_unary_plus && !self.allow_unary_plus_numbers {
      return Err(self.create_error_for_current_token(ParseErrorKind::UnaryPlusNumbersNotAllowed));
    }

    if !self.allow_hexadecimal_numbers {
      return Err(self.create_error_for_current_token(ParseErrorKind::HexadecimalNumbersNotAllowed));
    }

    if !has_hex_digits {
      return Err(self.create_error_for_current_char(ParseErrorKind::ExpectedDigit));
    }

    Ok(&self.file_text[start_byte_index..i])
  }

  fn parse_number_fraction_and_exponent(
    &mut self,
    start_byte_index: usize,
    has_unary_plus: bool,
    mut has_bare_decimal_point: bool,
  ) -> Result<&'a str, ParseError> {
    let bytes = self.bytes;
    let mut i = self.byte_index;

    if bytes.get(i) == Some(&b'.') {
      i += 1;

      if matches!(bytes.get(i), Some(b'0'..=b'9')) {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
          i += 1;
        }
      } else {
        has_bare_decimal_point = true;
      }
    }

    if matches!(bytes.get(i), Some(b'e' | b'E')) {
      let exponent_start = i;
      i += 1;

      let exponent_err = match bytes.get(i) {
        Some(b'-' | b'+') => {
          i += 1;
          if matches!(bytes.get(i), Some(b'0'..=b'9')) {
            None
          } else {
            Some(ParseErrorKind::ExpectedDigit)
          }
        }
        Some(b'0'..=b'9') => None,
        _ => Some(ParseErrorKind::ExpectedPlusMinusOrDigitInNumberLiteral),
      };

      if let Some(err_kind) = exponent_err {
        if has_bare_decimal_point && !self.allow_bare_decimal_point_numbers {
          self.byte_index = exponent_start;
          return Err(self.create_error_for_current_token(ParseErrorKind::BareDecimalPointNumbersNotAllowed));
        }
        self.byte_index = i;
        return Err(self.create_error_for_current_char(err_kind));
      }

      while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
      }
    }

    self.byte_index = i;

    if has_unary_plus && !self.allow_unary_plus_numbers {
      return Err(self.create_error_for_current_token(ParseErrorKind::UnaryPlusNumbersNotAllowed));
    }

    if has_bare_decimal_point && !self.allow_bare_decimal_point_numbers {
      return Err(self.create_error_for_current_token(ParseErrorKind::BareDecimalPointNumbersNotAllowed));
    }

    Ok(&self.file_text[start_byte_index..i])
  }

  fn parse_comment_line(&mut self) -> Token<'a> {
    let start_byte_index = self.byte_index + 2;
    self.skip_comment_line();
    Token::CommentLine(&self.file_text[start_byte_index..self.byte_index])
  }

  fn skip_comment_line(&mut self) {
    let bytes = self.bytes;
    let mut i = self.byte_index;
    debug_assert!(bytes[i] == b'/');
    debug_assert!(bytes[i + 1] == b'/');
    i += 2;

    // scan byte-by-byte for \n or \r, which are ASCII and can never appear as UTF-8 continuation bytes;
    // U+2028 and U+2029 do not end the comment, matching other JSONC parsers
    while i < bytes.len() {
      let b = bytes[i];
      if b == b'\n' || b == b'\r' {
        break;
      }
      i += 1;
    }

    self.byte_index = i;
  }

  fn parse_comment_block(&mut self) -> Result<Token<'a>, ParseError> {
    let start_byte_index = self.byte_index + 2;
    self.skip_comment_block()?;
    Ok(Token::CommentBlock(
      &self.file_text[start_byte_index..self.byte_index - 2],
    ))
  }

  fn skip_comment_block(&mut self) -> Result<(), ParseError> {
    let bytes = self.bytes;
    let mut i = self.byte_index;
    debug_assert!(bytes[i] == b'/');
    debug_assert!(bytes[i + 1] == b'*');
    i += 2;

    // scan byte-by-byte for */; both are ASCII and safe to scan through UTF-8
    while i < bytes.len() {
      if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
        self.byte_index = i + 2;
        return Ok(());
      }
      i += 1;
    }

    self.byte_index = i;
    Err(self.create_error_for_current_token(ParseErrorKind::UnterminatedCommentBlock))
  }

  fn skip_trivia_slow(&mut self, allow_comments: bool) -> Result<Option<u8>, ParseError> {
    loop {
      self.skip_whitespace();
      self.token_start = self.byte_index;
      let Some(&b) = self.bytes.get(self.byte_index) else {
        return Ok(None);
      };
      if b == b'/' {
        match self.bytes.get(self.byte_index + 1) {
          Some(b'/') => {
            self.skip_comment_line();
            if !allow_comments {
              return Err(self.create_error_for_current_token(ParseErrorKind::CommentsNotAllowed));
            }
            continue;
          }
          Some(b'*') => {
            self.skip_comment_block()?;
            if !allow_comments {
              return Err(self.create_error_for_current_token(ParseErrorKind::CommentsNotAllowed));
            }
            continue;
          }
          _ => return Ok(Some(b)),
        }
      }
      return Ok(Some(b));
    }
  }

  fn skip_whitespace(&mut self) {
    let bytes = self.bytes;
    let mut i = self.byte_index;
    while i < bytes.len() {
      let b = bytes[i];
      if b <= b' ' {
        if is_ascii_whitespace(b) {
          i += 1;
          continue;
        }
        break;
      }
      if b < 0x80 {
        break;
      }
      self.byte_index = i;
      if !self.skip_non_ascii_whitespace() {
        return;
      }
      i = self.byte_index;
    }
    self.byte_index = i;
  }

  #[cold]
  #[inline(never)]
  fn skip_non_ascii_whitespace(&mut self) -> bool {
    let c = self.file_text[self.byte_index..].chars().next().unwrap();
    if is_whitespace(c) {
      self.byte_index += c.len_utf8();
      true
    } else {
      false
    }
  }

  /// Matches a keyword or non-finite literal when it is not the prefix of a longer word.
  /// A following `-` continues a word unless it begins a negative number token (so `true-key`
  /// and `NaN-key` scan as single words while `[true-1]` and `[Infinity-1]` split).
  fn try_move_keyword(&mut self, text: &str) -> bool {
    let end = self.byte_index + text.len();
    if !self.matches_word_at(self.byte_index, text) {
      return false;
    }
    if self.bytes.get(end) == Some(&b'-') && !self.starts_negative_number_at(end) {
      return false;
    }
    self.byte_index = end;
    true
  }

  fn try_move_word(&mut self, text: &str) -> bool {
    if self.matches_word_at(self.byte_index, text) {
      self.byte_index += text.len();
      true
    } else {
      false
    }
  }

  fn starts_negative_number_at(&self, mut offset: usize) -> bool {
    loop {
      if self.bytes.get(offset) != Some(&b'-') {
        return false;
      }
      let after_sign = offset + 1;
      let Some(pos) = (match self.bytes.get(after_sign) {
        Some(b'0') => {
          let mut pos = after_sign + 1;
          if self.allow_hexadecimal_numbers && matches!(self.bytes.get(pos), Some(b'x' | b'X')) {
            pos += 1;
            let hex_digits_start = pos;
            while matches!(self.bytes.get(pos), Some(b) if b.is_ascii_hexdigit()) {
              pos += 1;
            }
            (pos > hex_digits_start).then_some(pos)
          } else {
            self.scan_decimal_tail_at(pos, true)
          }
        }
        Some(b'1'..=b'9') => {
          let mut pos = after_sign + 1;
          while matches!(self.bytes.get(pos), Some(b'0'..=b'9')) {
            pos += 1;
          }
          self.scan_decimal_tail_at(pos, true)
        }
        // split bare leading decimals even when disallowed because `.` cannot appear in a word
        Some(b'.') if matches!(self.bytes.get(after_sign + 1), Some(b'0'..=b'9')) => {
          let mut pos = after_sign + 2;
          while matches!(self.bytes.get(pos), Some(b'0'..=b'9')) {
            pos += 1;
          }
          self.scan_decimal_tail_at(pos, false)
        }
        Some(&b @ (b'I' | b'N')) if self.allow_non_finite_numbers => {
          let word = if b == b'I' { "Infinity" } else { "NaN" };
          self
            .matches_word_at(after_sign, word)
            .then_some(after_sign + word.len())
        }
        _ => None,
      }) else {
        return false;
      };

      if self.bytes.get(pos) == Some(&b'-') {
        offset = pos;
        continue;
      }
      return self.is_identifier_boundary(pos);
    }
  }

  fn scan_decimal_tail_at(&self, mut pos: usize, allow_decimal_point: bool) -> Option<usize> {
    if allow_decimal_point && self.bytes.get(pos) == Some(&b'.') {
      pos += 1;
      while matches!(self.bytes.get(pos), Some(b'0'..=b'9')) {
        pos += 1;
      }
    }

    if matches!(self.bytes.get(pos), Some(b'e' | b'E')) {
      pos += 1;
      if matches!(self.bytes.get(pos), Some(b'+' | b'-')) {
        pos += 1;
      }
      let exp_digits_start = pos;
      while matches!(self.bytes.get(pos), Some(b'0'..=b'9')) {
        pos += 1;
      }
      if pos == exp_digits_start {
        return None;
      }
    }

    Some(pos)
  }

  fn matches_word_at(&self, start: usize, text: &str) -> bool {
    let text_bytes = text.as_bytes();
    let end = start + text_bytes.len();
    if end > self.bytes.len() || &self.bytes[start..end] != text_bytes {
      return false;
    }
    self.is_identifier_boundary(end)
  }

  fn is_identifier_boundary(&self, index: usize) -> bool {
    let Some(&next_byte) = self.bytes.get(index) else {
      return true;
    };
    if next_byte.is_ascii_alphanumeric() || next_byte == b'$' || next_byte == b'_' {
      return false;
    }
    if next_byte >= 0x80
      && let Some(c) = self.file_text[index..].chars().next()
      && c.is_alphanumeric()
    {
      return false;
    }
    true
  }

  fn parse_word(&mut self) -> Result<Token<'a>, ParseError> {
    let start_byte_index = self.byte_index;

    while self.byte_index < self.bytes.len() {
      let b = self.bytes[self.byte_index];
      if b < 0x80 {
        // ASCII fast path
        // `$` is valid anywhere in a JSON5 (ECMAScript) identifier
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'$' {
          self.byte_index += 1;
        } else if is_ascii_whitespace(b)
          || matches!(b, b':' | b',' | b'{' | b'}' | b'[' | b']')
          || (b == b'/' && matches!(self.bytes.get(self.byte_index + 1), Some(b'/' | b'*')))
        {
          break;
        } else {
          return Err(self.create_error_for_current_token(ParseErrorKind::UnexpectedToken));
        }
      } else {
        // non-ASCII: decode char
        let c = self.file_text[self.byte_index..].chars().next().unwrap();
        if is_whitespace(c) {
          break;
        }
        if c.is_alphanumeric() {
          self.byte_index += c.len_utf8();
        } else {
          return Err(self.create_error_for_current_token(ParseErrorKind::UnexpectedToken));
        }
      }
    }

    debug_assert!(self.byte_index > start_byte_index);

    Ok(Token::Word(&self.file_text[start_byte_index..self.byte_index]))
  }

  fn current_char(&self) -> Option<char> {
    let &b = self.bytes.get(self.byte_index)?;
    if b < 0x80 {
      Some(b as char)
    } else {
      self.file_text[self.byte_index..].chars().next()
    }
  }

  fn move_next_char(&mut self) -> Option<char> {
    if self.byte_index >= self.bytes.len() {
      return None;
    }
    let b = self.bytes[self.byte_index];
    if b < 0x80 {
      self.byte_index += 1;
    } else {
      let c = self.file_text[self.byte_index..].chars().next().unwrap();
      self.byte_index += c.len_utf8();
    }
    self.current_char()
  }
}

impl<'a> CharProvider<'a> for Scanner<'a> {
  fn current_char(&mut self) -> Option<char> {
    Scanner::current_char(self)
  }

  fn move_next_char(&mut self) -> Option<char> {
    Scanner::move_next_char(self)
  }

  fn byte_index(&self) -> usize {
    self.byte_index
  }

  fn text(&self) -> &'a str {
    self.file_text
  }

  fn move_to(&mut self, byte_index: usize) {
    self.byte_index = byte_index;
  }
}

/// ASCII whitespace including vertical tab (`0x0B`), which `u8::is_ascii_whitespace` omits.
#[inline]
fn is_ascii_whitespace(b: u8) -> bool {
  b == b' ' || matches!(b, 0x09..=0x0D)
}

/// Unicode whitespace (excluding U+0085 NEL, which is not valid whitespace in JSON, JSON5, or
/// ECMAScript), plus U+FEFF (the byte order mark), which JSON5 and ECMAScript count as whitespace
/// even though Unicode doesn't.
fn is_whitespace(c: char) -> bool {
  (c.is_whitespace() && c != '\u{0085}') || c == '\u{FEFF}'
}

#[cfg(test)]
mod tests {
  use std::borrow::Cow;

  use super::super::tokens::Token;
  use super::*;
  use pretty_assertions::assert_eq;

  #[test]
  fn it_tokenizes_string() {
    assert_has_tokens(
      r#""t\"est", "\t\r\n\n\u0020 test\n other","#,
      vec![
        Token::String(Cow::Borrowed(r#"t"est"#)),
        Token::Comma,
        Token::String(Cow::Borrowed("\t\r\n\n  test\n other")),
        Token::Comma,
      ],
    );
  }

  #[test]
  fn it_tokenizes_text_around_escapes() {
    // the text between the escapes is skipped over, including characters that are more than a
    // byte right before a backslash or the closing quote, and the other kind of quote
    assert_has_tokens(
      r#""ab\ncdé\t€fg\\'h'ü", 'a\'"b"é\n', "\nx", "é\n€", "xéyz","#,
      vec![
        Token::String(Cow::Borrowed("ab\ncdé\t€fg\\'h'ü")),
        Token::Comma,
        Token::String(Cow::Borrowed("a'\"b\"é\n")),
        Token::Comma,
        Token::String(Cow::Borrowed("\nx")),
        Token::Comma,
        Token::String(Cow::Borrowed("é\n€")),
        Token::Comma,
        Token::String(Cow::Borrowed("xéyz")),
        Token::Comma,
      ],
    );
  }

  #[test]
  fn it_errors_for_an_unterminated_string_with_escapes() {
    assert_has_error(r#""a\nbcé"#, "Unterminated string literal on line 1 column 1");
    assert_has_error(r#""a\nbc\"#, "Unterminated string literal on line 1 column 1");
  }

  #[test]
  fn it_errors_escaping_single_quote_in_double_quote() {
    assert_has_error_with_options(
      r#""t\'est""#,
      "Invalid escape in double quote string on line 1 column 3",
      &no_extended_string_escapes(),
    );
  }

  #[test]
  fn it_tokenizes_single_quote_string() {
    assert_has_tokens(
      r#"'t\'est','a',"#,
      vec![
        Token::String(Cow::Borrowed(r#"t'est"#)),
        Token::Comma,
        Token::String(Cow::Borrowed("a")),
        Token::Comma,
      ],
    );
  }

  #[test]
  fn it_errors_escaping_double_quote_in_single_quote() {
    assert_has_error_with_options(
      r#"'t\"est'"#,
      "Invalid escape in single quote string on line 1 column 3",
      &no_extended_string_escapes(),
    );
  }

  #[test]
  fn it_tokenizes_extended_string_escapes() {
    assert_has_tokens(
      "\"it\\'s\", 'say \\\"hi\\\"', '\\v\\0\\x41\\a', 'a\\\nb', 'a\\\rb', 'a\\\r\nb', 'a\\\u{2028}b', 'a\\\u{2029}b'",
      vec![
        Token::String(Cow::Borrowed("it's")),
        Token::Comma,
        Token::String(Cow::Borrowed("say \"hi\"")),
        Token::Comma,
        Token::String(Cow::Borrowed("\u{0B}\0Aa")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
      ],
    );
  }

  #[test]
  fn it_errors_invalid_extended_string_escapes() {
    assert_has_error(r#""\1""#, "Invalid escape on line 1 column 2");
    assert_has_error(r#""\01""#, "Invalid escape on line 1 column 2");
    assert_has_error(r#""\x4""#, "Expected two hex digits on line 1 column 2");
    assert_has_error_with_options(
      r#""\v""#,
      "Invalid escape on line 1 column 2",
      &no_extended_string_escapes(),
    );
    assert_has_error_with_options(
      "\"a\\\nb\"",
      "Invalid escape on line 1 column 3",
      &no_extended_string_escapes(),
    );
  }

  #[test]
  fn it_reports_exact_ranges_for_string_escape_errors() {
    let cases = [
      (
        r#""\uD834""#,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("D834 (unpaired high surrogate)".to_string()),
        Range::new(1, 7),
        "Invalid unicode escape sequence. 'D834 (unpaired high surrogate)' is not a valid UTF8 character on line 1 column 2",
      ),
      (
        r#""\uD834😀""#,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("D834 (unpaired high surrogate)".to_string()),
        Range::new(1, 7),
        "Invalid unicode escape sequence. 'D834 (unpaired high surrogate)' is not a valid UTF8 character on line 1 column 2",
      ),
      (
        r#""\uD834\n""#,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("D834 (unpaired high surrogate)".to_string()),
        Range::new(1, 7),
        "Invalid unicode escape sequence. 'D834 (unpaired high surrogate)' is not a valid UTF8 character on line 1 column 2",
      ),
      (
        r#""\uD834\x41""#,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("D834 (unpaired high surrogate)".to_string()),
        Range::new(1, 7),
        "Invalid unicode escape sequence. 'D834 (unpaired high surrogate)' is not a valid UTF8 character on line 1 column 2",
      ),
      (
        r#""\uDC00""#,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("DC00 (unpaired low surrogate)".to_string()),
        Range::new(1, 7),
        "Invalid unicode escape sequence. 'DC00 (unpaired low surrogate)' is not a valid UTF8 character on line 1 column 2",
      ),
      (
        r#""\uD834\u0041""#,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence(
          "D834 (high surrogate not followed by low surrogate)".to_string(),
        ),
        Range::new(1, 13),
        "Invalid unicode escape sequence. 'D834 (high surrogate not followed by low surrogate)' is not a valid UTF8 character on line 1 column 2",
      ),
      (
        r#""\uD834\u12""#,
        ParseStringErrorKind::ExpectedFourHexDigits,
        Range::new(7, 11),
        "Expected four hex digits on line 1 column 8",
      ),
      (
        r#""\uD834\u""#,
        ParseStringErrorKind::ExpectedFourHexDigits,
        Range::new(7, 9),
        "Expected four hex digits on line 1 column 8",
      ),
      (
        r#""\u12""#,
        ParseStringErrorKind::ExpectedFourHexDigits,
        Range::new(1, 5),
        "Expected four hex digits on line 1 column 2",
      ),
      (
        r#""\u12😀""#,
        ParseStringErrorKind::ExpectedFourHexDigits,
        Range::new(1, 5),
        "Expected four hex digits on line 1 column 2",
      ),
      (
        r#""\u""#,
        ParseStringErrorKind::ExpectedFourHexDigits,
        Range::new(1, 3),
        "Expected four hex digits on line 1 column 2",
      ),
      (
        r#""\x4""#,
        ParseStringErrorKind::ExpectedTwoHexDigits,
        Range::new(1, 4),
        "Expected two hex digits on line 1 column 2",
      ),
      (
        r#""\x4😀""#,
        ParseStringErrorKind::ExpectedTwoHexDigits,
        Range::new(1, 4),
        "Expected two hex digits on line 1 column 2",
      ),
      (
        r#""\x""#,
        ParseStringErrorKind::ExpectedTwoHexDigits,
        Range::new(1, 3),
        "Expected two hex digits on line 1 column 2",
      ),
      (
        r#""\01""#,
        ParseStringErrorKind::InvalidEscape,
        Range::new(1, 4),
        "Invalid escape on line 1 column 2",
      ),
      (
        r#""\09""#,
        ParseStringErrorKind::InvalidEscape,
        Range::new(1, 4),
        "Invalid escape on line 1 column 2",
      ),
      (
        r#""\1""#,
        ParseStringErrorKind::InvalidEscape,
        Range::new(1, 3),
        "Invalid escape on line 1 column 2",
      ),
      (
        r#""a\nbcé"#,
        ParseStringErrorKind::UnterminatedStringLiteral,
        Range::new(0, 8),
        "Unterminated string literal on line 1 column 1",
      ),
      (
        r#""a\nbc\"#,
        ParseStringErrorKind::UnterminatedStringLiteral,
        Range::new(0, 7),
        "Unterminated string literal on line 1 column 1",
      ),
    ];

    for (input, expected_kind, expected_range, expected_msg) in cases {
      let mut scanner = Scanner::new(input, &Default::default());
      let err = scanner.scan().unwrap_err();
      let ParseErrorKind::String(kind) = err.kind() else {
        panic!("expected string error for input={input:?}, got {err:?}");
      };
      assert_eq!(kind, &expected_kind, "input={input:?}");
      assert_eq!(err.range(), expected_range, "input={input:?}");
      assert_eq!(err.to_string(), expected_msg, "input={input:?}");
    }

    for (input, expected_kind, expected_range, expected_msg) in [
      (
        r#""t\'est""#,
        ParseStringErrorKind::InvalidEscapeInDoubleQuoteString,
        Range::new(2, 4),
        "Invalid escape in double quote string on line 1 column 3",
      ),
      (
        r#"'t\"est'"#,
        ParseStringErrorKind::InvalidEscapeInSingleQuoteString,
        Range::new(2, 4),
        "Invalid escape in single quote string on line 1 column 3",
      ),
      (
        r#""\z""#,
        ParseStringErrorKind::InvalidEscape,
        Range::new(1, 3),
        "Invalid escape on line 1 column 2",
      ),
      (
        r#""\😀""#,
        ParseStringErrorKind::InvalidEscape,
        Range::new(1, 6),
        "Invalid escape on line 1 column 2",
      ),
      (
        r#""\01""#,
        ParseStringErrorKind::InvalidEscape,
        Range::new(1, 3),
        "Invalid escape on line 1 column 2",
      ),
    ] {
      let mut scanner = Scanner::new(input, &no_extended_string_escapes());
      let err = scanner.scan().unwrap_err();
      let ParseErrorKind::String(kind) = err.kind() else {
        panic!("expected string error for input={input:?}, got {err:?}");
      };
      assert_eq!(kind, &expected_kind, "input={input:?}");
      assert_eq!(err.range(), expected_range, "input={input:?}");
      assert_eq!(err.to_string(), expected_msg, "input={input:?}");
    }

    assert_has_tokens(r#""\uD834\uDD1E""#, vec![Token::String(Cow::Borrowed("𝄞"))]);
  }

  #[test]
  fn it_errors_on_unescaped_control_characters_in_strings() {
    let cases = [
      // fast path (no escapes)
      (
        "\"a\x00b\"",
        Range::new(2, 3),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      (
        "\"a\tb\"",
        Range::new(2, 3),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      (
        "\"line1\nline2\"",
        Range::new(6, 7),
        "Unexpected control character in string literal on line 1 column 7",
      ),
      (
        "\"line1\rline2\"",
        Range::new(6, 7),
        "Unexpected control character in string literal on line 1 column 7",
      ),
      (
        "\"a\x1fb\"",
        Range::new(2, 3),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      (
        "\"ñ\nb\"",
        Range::new(3, 4),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      (
        "\"a\x00ñ\"",
        Range::new(2, 3),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      (
        "\"a\n\\n\"",
        Range::new(2, 3),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      (
        "\"\x00\"",
        Range::new(1, 2),
        "Unexpected control character in string literal on line 1 column 2",
      ),
      (
        "\"a\nb",
        Range::new(2, 3),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      // slow path (after an escape)
      (
        "\"\\n\x00\"",
        Range::new(3, 4),
        "Unexpected control character in string literal on line 1 column 4",
      ),
      (
        "\"\\t\n\"",
        Range::new(3, 4),
        "Unexpected control character in string literal on line 1 column 4",
      ),
      (
        "\"\\u0041\r\"",
        Range::new(7, 8),
        "Unexpected control character in string literal on line 1 column 8",
      ),
      (
        "\"\\nab\x1fc\"",
        Range::new(5, 6),
        "Unexpected control character in string literal on line 1 column 6",
      ),
      (
        "\"\\nañ\x00b\"",
        Range::new(6, 7),
        "Unexpected control character in string literal on line 1 column 6",
      ),
      (
        "\"\\na\x00ñ\"",
        Range::new(4, 5),
        "Unexpected control character in string literal on line 1 column 5",
      ),
      (
        "\"\\na\nb",
        Range::new(4, 5),
        "Unexpected control character in string literal on line 1 column 5",
      ),
    ];

    for options in [ScannerOptions::default(), no_extended_string_escapes()] {
      for (input, expected_range, expected_msg) in cases {
        let mut scanner = Scanner::new(input, &options);
        let err = scanner.scan().unwrap_err();
        assert!(
          matches!(
            err.kind(),
            ParseErrorKind::String(ParseStringErrorKind::UnexpectedControlCharacter)
          ),
          "input={input:?}, err={err:?}",
        );
        assert_eq!(err.range(), expected_range, "input={input:?}");
        assert_eq!(err.to_string(), expected_msg, "input={input:?}");
      }

      for byte in 0x00u8..=0x1Fu8 {
        let ctrl = byte as char;
        for (input, expected_range, expected_col) in [
          (format!("\"a{ctrl}b\""), Range::new(2, 3), 3),
          (format!("\"\\n{ctrl}\""), Range::new(3, 4), 4),
          (format!("\"\\nab{ctrl}\""), Range::new(5, 6), 6),
        ] {
          let mut scanner = Scanner::new(&input, &options);
          let err = scanner.scan().unwrap_err();
          assert!(
            matches!(
              err.kind(),
              ParseErrorKind::String(ParseStringErrorKind::UnexpectedControlCharacter)
            ),
            "byte=0x{byte:02x}, input={input:?}",
          );
          assert_eq!(err.range(), expected_range, "byte=0x{byte:02x}, input={input:?}");
          assert_eq!(err.line_display(), 1, "byte=0x{byte:02x}, input={input:?}");
          assert_eq!(err.column_display(), expected_col, "byte=0x{byte:02x}, input={input:?}");
        }
      }
    }

    for (input, expected_range, expected_msg) in [
      (
        "'a\tb'",
        Range::new(2, 3),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      (
        "'a\\'b\t'",
        Range::new(5, 6),
        "Unexpected control character in string literal on line 1 column 6",
      ),
      (
        "\"a\\\n\tb\"",
        Range::new(4, 5),
        "Unexpected control character in string literal on line 2 column 1",
      ),
      (
        "\"a\\\r\n\nb\"",
        Range::new(5, 6),
        "Unexpected control character in string literal on line 2 column 1",
      ),
      (
        "\"a\\\r\tb\"",
        Range::new(4, 5),
        "Unexpected control character in string literal on line 2 column 1",
      ),
      (
        "\"a\\\u{2028}\tb\"",
        Range::new(6, 7),
        "Unexpected control character in string literal on line 1 column 5",
      ),
      (
        "\"a\\\u{2029}\nb\"",
        Range::new(6, 7),
        "Unexpected control character in string literal on line 1 column 5",
      ),
    ] {
      let mut scanner = Scanner::new(input, &Default::default());
      let err = scanner.scan().unwrap_err();
      assert!(
        matches!(
          err.kind(),
          ParseErrorKind::String(ParseStringErrorKind::UnexpectedControlCharacter)
        ),
        "input={input:?}, err={err:?}",
      );
      assert_eq!(err.range(), expected_range, "input={input:?}");
      assert_eq!(err.to_string(), expected_msg, "input={input:?}");
    }

    // 4-byte UTF-8 immediately before a control character in the slow-path skip-ahead
    {
      let mut scanner = Scanner::new("\"\\na😀\x00\"", &Default::default());
      let err = scanner.scan().unwrap_err();
      assert!(matches!(
        err.kind(),
        ParseErrorKind::String(ParseStringErrorKind::UnexpectedControlCharacter)
      ));
      assert_eq!(err.range(), Range::new(8, 9));
      assert_eq!(err.line_display(), 1);
      assert_eq!(
        err.column_display(),
        if cfg!(feature = "error_unicode_width") { 7 } else { 6 }
      );
    }
  }

  #[test]
  fn it_tokenizes_string_control_character_boundaries() {
    for options in [ScannerOptions::default(), no_extended_string_escapes()] {
      assert_has_tokens_with_options(
        "\" ~\u{007F}\", \"\\n ~\u{007F}\", \"\\t\\n\\r\\b\\f\\u0000\\u001f\"",
        vec![
          Token::String(Cow::Borrowed(" ~\u{007F}")),
          Token::Comma,
          Token::String(Cow::Borrowed("\n ~\u{007F}")),
          Token::Comma,
          Token::String(Cow::Borrowed("\t\n\r\u{08}\u{0C}\0\x1f")),
        ],
        &options,
      );
    }

    assert_has_tokens(
      "\"\\0\", \"\\v\\x00\\x1f\\a\\'\\\"\", \"\\ \\\u{007F}\", \"a\\\nb\", \"a\\\rb\", \"a\\\r\nb\", \"a\\\u{2028}b\", \"a\\\u{2029}b\"",
      vec![
        Token::String(Cow::Borrowed("\0")),
        Token::Comma,
        Token::String(Cow::Borrowed("\u{0B}\0\x1fa'\"")),
        Token::Comma,
        Token::String(Cow::Borrowed(" \u{007F}")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
        Token::Comma,
        Token::String(Cow::Borrowed("ab")),
      ],
    );
  }

  #[test]
  fn it_errors_on_backslash_escaped_control_characters_in_strings() {
    let mut checked = 0;
    for byte in 0x00u8..=0x1Fu8 {
      if matches!(byte, b'\n' | b'\r') {
        continue;
      }
      checked += 1;
      let ctrl = byte as char;
      for (input, expected_range, expected_col) in [
        (format!("\"\\{ctrl}\""), Range::new(2, 3), 3),
        (format!("'\\{ctrl}'"), Range::new(2, 3), 3),
        (format!("\"a\\{ctrl}b\""), Range::new(3, 4), 4),
        (format!("'a\\{ctrl}b'"), Range::new(3, 4), 4),
        (format!("\"ñ\\{ctrl}b\""), Range::new(4, 5), 4),
        (format!("'ñ\\{ctrl}b'"), Range::new(4, 5), 4),
      ] {
        let mut scanner = Scanner::new(&input, &Default::default());
        let err = scanner.scan().unwrap_err();
        assert!(
          matches!(
            err.kind(),
            ParseErrorKind::String(ParseStringErrorKind::UnexpectedControlCharacter)
          ),
          "byte=0x{byte:02x}, input={input:?}, err={err:?}",
        );
        assert_eq!(err.range(), expected_range, "byte=0x{byte:02x}, input={input:?}");
        assert_eq!(err.line_display(), 1, "byte=0x{byte:02x}, input={input:?}");
        assert_eq!(err.column_display(), expected_col, "byte=0x{byte:02x}, input={input:?}");
      }
    }
    assert_eq!(checked, 30);

    for (input, expected_range, expected_msg) in [
      (
        "\"\\\x00",
        Range::new(2, 3),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      (
        "'\\\t",
        Range::new(2, 3),
        "Unexpected control character in string literal on line 1 column 3",
      ),
      (
        "\"\\\\\\\x00\"",
        Range::new(4, 5),
        "Unexpected control character in string literal on line 1 column 5",
      ),
      (
        "\"a\\\n\\\tb\"",
        Range::new(5, 6),
        "Unexpected control character in string literal on line 2 column 2",
      ),
      (
        "\"a\\\r\n\\\x00b\"",
        Range::new(6, 7),
        "Unexpected control character in string literal on line 2 column 2",
      ),
      (
        "\"a\\\r\\\x1fb\"",
        Range::new(5, 6),
        "Unexpected control character in string literal on line 2 column 2",
      ),
      (
        "'a\\\u{2028}\\\tb'",
        Range::new(7, 8),
        "Unexpected control character in string literal on line 1 column 6",
      ),
      (
        "'a\\\u{2029}\\\x07b'",
        Range::new(7, 8),
        "Unexpected control character in string literal on line 1 column 6",
      ),
    ] {
      let mut scanner = Scanner::new(input, &Default::default());
      let err = scanner.scan().unwrap_err();
      assert!(
        matches!(
          err.kind(),
          ParseErrorKind::String(ParseStringErrorKind::UnexpectedControlCharacter)
        ),
        "input={input:?}, err={err:?}",
      );
      assert_eq!(err.range(), expected_range, "input={input:?}");
      assert_eq!(err.to_string(), expected_msg, "input={input:?}");
    }
  }

  #[test]
  fn it_ends_comment_line_at_a_lone_carriage_return() {
    assert_has_tokens(
      "//a\r1,//b\u{2028}2\n3",
      vec![
        Token::CommentLine("a"),
        Token::Number("1"),
        Token::Comma,
        Token::CommentLine("b\u{2028}2"),
        Token::Number("3"),
      ],
    );
    assert_has_error("//x\r@", "Unexpected token on line 2 column 1");
    assert_has_error("//x\r\n@", "Unexpected token on line 2 column 1");
  }

  #[test]
  fn it_skips_byte_order_mark_as_whitespace() {
    assert_has_tokens(
      "\u{FEFF}{\u{FEFF}a\u{FEFF}:\u{FEFF}1,\u{A0}2\u{FEFF}}",
      vec![
        Token::OpenBrace,
        Token::Word("a"),
        Token::Colon,
        Token::Number("1"),
        Token::Comma,
        Token::Number("2"),
        Token::CloseBrace,
      ],
    );
    assert_has_tokens("\u{FEFF}", vec![]);
    assert_has_tokens("\u{FEFF}\u{FEFF}1", vec![Token::Number("1")]);
    assert_has_tokens(
      "{café\u{FEFF}: 1}",
      vec![
        Token::OpenBrace,
        Token::Word("café"),
        Token::Colon,
        Token::Number("1"),
        Token::CloseBrace,
      ],
    );
    assert_has_tokens(
      "[true\u{FEFF}, false\u{FEFF}, null\u{FEFF}, Infinity\u{FEFF}, NaN\u{FEFF}]",
      vec![
        Token::OpenBracket,
        Token::Boolean(true),
        Token::Comma,
        Token::Boolean(false),
        Token::Comma,
        Token::Null,
        Token::Comma,
        Token::Number("Infinity"),
        Token::Comma,
        Token::Number("NaN"),
        Token::CloseBracket,
      ],
    );
    // keep BOM intact inside strings and comments
    assert_has_tokens(
      "\"\u{FEFF}\", \"\u{FEFF}\\n\", //\u{FEFF}line\n/*\u{FEFF}*/1",
      vec![
        Token::String(Cow::Borrowed("\u{FEFF}")),
        Token::Comma,
        Token::String(Cow::Borrowed("\u{FEFF}\n")),
        Token::Comma,
        Token::CommentLine("\u{FEFF}line"),
        Token::CommentBlock("\u{FEFF}"),
        Token::Number("1"),
      ],
    );

    // errors after a leading BOM report the byte range after the 3-byte UTF-8 BOM
    let mut scanner = Scanner::new("\u{FEFF}@", &Default::default());
    let err = scanner.scan().unwrap_err();
    assert_eq!(err.range(), Range::new(3, 4));
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedToken));
  }

  #[test]
  fn it_rejects_nel_as_whitespace() {
    let default_options = ScannerOptions::default();

    for (input, message, range) in [
      ("\u{0085}", "Unexpected token on line 1 column 1", Range::new(0, 2)),
      ("\u{0085}1", "Unexpected token on line 1 column 1", Range::new(0, 2)),
      ("[\u{0085}1]", "Unexpected token on line 1 column 2", Range::new(1, 3)),
      ("[1\u{0085}]", "Unexpected token on line 1 column 3", Range::new(2, 4)),
      (
        "{ \u{0085}\"a\": 1 }",
        "Unexpected token on line 1 column 3",
        Range::new(2, 4),
      ),
      (
        "foo\u{0085}bar",
        "Unexpected token on line 1 column 1",
        Range::new(0, 3),
      ),
      (
        "{a\u{0085}: 1}",
        "Unexpected token on line 1 column 2",
        Range::new(1, 2),
      ),
      ("café\u{0085}", "Unexpected token on line 1 column 1", Range::new(0, 5)),
      ("true\u{0085}", "Unexpected token on line 1 column 5", Range::new(4, 6)),
    ] {
      let err = assert_has_error_with_range(input, message, range, &default_options);
      assert!(
        matches!(err.kind(), ParseErrorKind::UnexpectedToken),
        "input: {input:?}"
      );
    }

    // keep NEL intact inside strings and comments
    assert_has_tokens(
      "\"\u{0085}\", //\u{0085}line\n/*\u{0085}*/1",
      vec![
        Token::String(Cow::Borrowed("\u{0085}")),
        Token::Comma,
        Token::CommentLine("\u{0085}line"),
        Token::CommentBlock("\u{0085}"),
        Token::Number("1"),
      ],
    );
  }

  #[test]
  fn it_clears_current_token_on_scan_error() {
    let default_options = ScannerOptions::default();
    let no_unary_plus = ScannerOptions {
      allow_unary_plus_numbers: false,
      ..Default::default()
    };
    let no_single_quotes = ScannerOptions {
      allow_single_quoted_strings: false,
      ..Default::default()
    };

    for (input, options) in [
      ("[ @", &default_options),
      ("[ \u{0085}", &default_options),
      ("[ +a", &no_unary_plus),
      ("[ \"unterminated", &default_options),
      ("[ /*unterminated", &default_options),
      ("[ +42", &no_unary_plus),
      ("[ 'a'", &no_single_quotes),
    ] {
      let mut scanner = Scanner::new(input, options);
      assert_eq!(scanner.scan().unwrap(), Some(Token::OpenBracket), "input: {input:?}");
      assert_eq!(scanner.token(), Some(Token::OpenBracket), "input: {input:?}");
      assert!(scanner.scan().is_err(), "input: {input:?}");
      assert_eq!(scanner.token(), None, "input: {input:?}");
    }
  }

  fn no_extended_string_escapes() -> ScannerOptions {
    ScannerOptions {
      allow_extended_string_escapes: false,
      ..Default::default()
    }
  }

  #[test]
  fn it_errors_for_word_starting_with_invalid_token() {
    assert_has_error(r#"{ &test }"#, "Unexpected token on line 1 column 3");
  }

  #[test]
  fn it_tokenizes_numbers() {
    assert_has_tokens(
      "0, 0.123, -198, 0e-345, 0.3e+025, 1e1,",
      vec![
        Token::Number("0"),
        Token::Comma,
        Token::Number("0.123"),
        Token::Comma,
        Token::Number("-198"),
        Token::Comma,
        Token::Number("0e-345"),
        Token::Comma,
        Token::Number("0.3e+025"),
        Token::Comma,
        Token::Number("1e1"),
        Token::Comma,
      ],
    );
  }

  #[test]
  fn it_tokenizes_hexadecimal_numbers() {
    assert_has_tokens(
      "0x7DF, 0xFF, 0x123ABC, 0xabc, 0X1F",
      vec![
        Token::Number("0x7DF"),
        Token::Comma,
        Token::Number("0xFF"),
        Token::Comma,
        Token::Number("0x123ABC"),
        Token::Comma,
        Token::Number("0xabc"),
        Token::Comma,
        Token::Number("0X1F"),
      ],
    );
  }

  #[test]
  fn it_tokenizes_unary_plus_numbers() {
    assert_has_tokens(
      "+42, +0.5, +1e10, +0xFF",
      vec![
        Token::Number("+42"),
        Token::Comma,
        Token::Number("+0.5"),
        Token::Comma,
        Token::Number("+1e10"),
        Token::Comma,
        Token::Number("+0xFF"),
      ],
    );
  }

  #[test]
  fn it_tokenizes_bare_decimal_point_numbers() {
    assert_has_tokens(
      ".5, -.5, +.5, 5., -5., 5.e3",
      vec![
        Token::Number(".5"),
        Token::Comma,
        Token::Number("-.5"),
        Token::Comma,
        Token::Number("+.5"),
        Token::Comma,
        Token::Number("5."),
        Token::Comma,
        Token::Number("-5."),
        Token::Comma,
        Token::Number("5.e3"),
      ],
    );
    assert_has_error(".", "Unexpected token on line 1 column 1");
    assert_has_error("-.", "Expected digit following negative sign on line 1 column 2");
  }

  #[test]
  fn it_tokenizes_non_finite_numbers() {
    assert_has_tokens(
      "Infinity, -Infinity, +Infinity, NaN, -NaN, Infinityx",
      vec![
        Token::Number("Infinity"),
        Token::Comma,
        Token::Number("-Infinity"),
        Token::Comma,
        Token::Number("+Infinity"),
        Token::Comma,
        Token::Number("NaN"),
        Token::Comma,
        Token::Number("-NaN"),
        Token::Comma,
        Token::Word("Infinityx"),
      ],
    );
    assert_has_error("-Infinit", "Expected digit following negative sign on line 1 column 2");
    for invalid in [
      "-NaN_",
      "-NaN$",
      "-NaNx",
      "-NaNé",
      "-Infinity_",
      "-Infinity$",
      "-Infinityx",
    ] {
      assert_has_error(invalid, "Expected digit following negative sign on line 1 column 2");
    }
    for invalid in ["+NaN_", "+NaN$", "+Infinity_", "+Infinity$"] {
      assert_has_error(invalid, "Expected digit on line 1 column 2");
    }
    // with missing commas, signed and unsigned non-finite numbers split before another signed number
    assert_has_tokens(
      "-Infinity-1, -NaN-1, Infinity-1, NaN-1, Infinity-.5, NaN-.5, Infinity+1, Infinity-NaN, NaN-Infinity",
      vec![
        Token::Number("-Infinity"),
        Token::Number("-1"),
        Token::Comma,
        Token::Number("-NaN"),
        Token::Number("-1"),
        Token::Comma,
        Token::Number("Infinity"),
        Token::Number("-1"),
        Token::Comma,
        Token::Number("NaN"),
        Token::Number("-1"),
        Token::Comma,
        Token::Number("Infinity"),
        Token::Number("-.5"),
        Token::Comma,
        Token::Number("NaN"),
        Token::Number("-.5"),
        Token::Comma,
        Token::Number("Infinity"),
        Token::Number("+1"),
        Token::Comma,
        Token::Number("Infinity"),
        Token::Number("-NaN"),
        Token::Comma,
        Token::Number("NaN"),
        Token::Number("-Infinity"),
      ],
    );
  }

  #[test]
  fn it_errors_invalid_exponent() {
    assert_has_error(
      r#"1ea"#,
      "Expected plus, minus, or digit in number literal on line 1 column 3",
    );
    assert_has_error(r#"1e-a"#, "Expected digit on line 1 column 4");
  }

  #[test]
  fn it_errors_with_expected_digit_for_invalid_unary_plus_and_negative_sign_for_minus() {
    let default_options = ScannerOptions::default();

    for (input, range) in [
      ("+", Range::new(1, 1)),
      ("+a", Range::new(1, 2)),
      ("+.", Range::new(1, 2)),
      ("+Inf", Range::new(1, 2)),
      ("+-1", Range::new(1, 2)),
      ("++1", Range::new(1, 2)),
      ("+NaN_", Range::new(1, 2)),
    ] {
      let err = assert_has_error_with_range(input, "Expected digit on line 1 column 2", range, &default_options);
      assert!(matches!(err.kind(), ParseErrorKind::ExpectedDigit), "input: {input:?}");
    }

    for (input, range) in [
      ("-", Range::new(1, 1)),
      ("-a", Range::new(1, 2)),
      ("-.", Range::new(1, 2)),
      ("-Inf", Range::new(1, 2)),
    ] {
      let err = assert_has_error_with_range(
        input,
        "Expected digit following negative sign on line 1 column 2",
        range,
        &default_options,
      );
      assert!(
        matches!(err.kind(), ParseErrorKind::ExpectedDigitFollowingNegativeSign),
        "input: {input:?}"
      );
    }
  }

  #[test]
  fn it_errors_with_full_range_for_disallowed_hexadecimal_numbers() {
    let no_hex = ScannerOptions {
      allow_hexadecimal_numbers: false,
      ..Default::default()
    };

    for (input, message, range) in [
      (
        "0xFF",
        "Hexadecimal numbers are not allowed on line 1 column 1",
        Range::new(0, 4),
      ),
      (
        "-0xFF",
        "Hexadecimal numbers are not allowed on line 1 column 1",
        Range::new(0, 5),
      ),
      (
        "+0xFF",
        "Hexadecimal numbers are not allowed on line 1 column 1",
        Range::new(0, 5),
      ),
      (
        "0x",
        "Hexadecimal numbers are not allowed on line 1 column 1",
        Range::new(0, 2),
      ),
      (
        "-0x",
        "Hexadecimal numbers are not allowed on line 1 column 1",
        Range::new(0, 3),
      ),
      (
        r#"{ "key": 0xFF }"#,
        "Hexadecimal numbers are not allowed on line 1 column 10",
        Range::new(9, 13),
      ),
    ] {
      let err = assert_has_error_with_range(input, message, range, &no_hex);
      assert!(
        matches!(err.kind(), ParseErrorKind::HexadecimalNumbersNotAllowed),
        "input: {input:?}"
      );
    }

    let default_options = ScannerOptions::default();
    for (input, range) in [("0x", Range::new(2, 2)), ("0xG", Range::new(2, 3))] {
      let err = assert_has_error_with_range(input, "Expected digit on line 1 column 3", range, &default_options);
      assert!(matches!(err.kind(), ParseErrorKind::ExpectedDigit), "input: {input:?}");
    }
  }

  #[test]
  fn it_errors_with_full_range_for_disallowed_bare_decimal_point_numbers() {
    let no_bare_decimal = ScannerOptions {
      allow_bare_decimal_point_numbers: false,
      ..Default::default()
    };

    for (input, message, range) in [
      (
        ".5",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 2),
      ),
      (
        "-.5",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 3),
      ),
      (
        "+.5",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 3),
      ),
      (
        "5.",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 2),
      ),
      (
        "-5.",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 3),
      ),
      (
        "5.e3",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 4),
      ),
      (
        "-.5e+2",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 6),
      ),
      (
        "5.e",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 2),
      ),
      (
        "5.e+",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 2),
      ),
      (
        ".5e",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 2),
      ),
      (
        "-.5e+",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 3),
      ),
      (
        "[true-.5]",
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 6",
        Range::new(5, 8),
      ),
    ] {
      let err = assert_has_error_with_range(input, message, range, &no_bare_decimal);
      assert!(
        matches!(err.kind(), ParseErrorKind::BareDecimalPointNumbersNotAllowed),
        "input: {input:?}"
      );
    }

    let default_options = ScannerOptions::default();
    let err = assert_has_error_with_range(
      "5.e",
      "Expected plus, minus, or digit in number literal on line 1 column 4",
      Range::new(3, 3),
      &default_options,
    );
    assert!(matches!(
      err.kind(),
      ParseErrorKind::ExpectedPlusMinusOrDigitInNumberLiteral
    ));

    let err = assert_has_error_with_range(
      "5.e+",
      "Expected digit on line 1 column 5",
      Range::new(4, 4),
      &default_options,
    );
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedDigit));
  }

  #[test]
  fn it_errors_with_full_range_for_disallowed_unary_plus_numbers() {
    let no_unary_plus = ScannerOptions {
      allow_unary_plus_numbers: false,
      ..Default::default()
    };
    let strict_options = ScannerOptions {
      allow_single_quoted_strings: false,
      allow_hexadecimal_numbers: false,
      allow_unary_plus_numbers: false,
      allow_bare_decimal_point_numbers: false,
      allow_non_finite_numbers: false,
      allow_extended_string_escapes: false,
    };

    for options in [&no_unary_plus, &strict_options] {
      for (input, message, range) in [
        (
          "+0",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 2),
        ),
        (
          "+42",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 3),
        ),
        (
          "+0.5",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 4),
        ),
        (
          "+1e10",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 5),
        ),
        (
          "+1e+10",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 6),
        ),
        (
          "+0xFF",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 5),
        ),
        (
          "+0X1F",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 5),
        ),
        (
          "+.5",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 3),
        ),
        (
          "+5.",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 3),
        ),
        (
          "+5.e3",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 5),
        ),
        (
          "+Infinity",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 9),
        ),
        (
          "+NaN",
          "Unary plus on numbers is not allowed on line 1 column 1",
          Range::new(0, 4),
        ),
        (
          r#"{ "key": +42 }"#,
          "Unary plus on numbers is not allowed on line 1 column 10",
          Range::new(9, 12),
        ),
        (
          "[+0.5]",
          "Unary plus on numbers is not allowed on line 1 column 2",
          Range::new(1, 5),
        ),
      ] {
        let err = assert_has_error_with_range(input, message, range, options);
        assert!(
          matches!(err.kind(), ParseErrorKind::UnaryPlusNumbersNotAllowed),
          "input: {input:?}"
        );
      }

      for (input, message, range) in [
        ("+", "Expected digit on line 1 column 2", Range::new(1, 1)),
        ("+a", "Expected digit on line 1 column 2", Range::new(1, 2)),
        ("+.", "Expected digit on line 1 column 2", Range::new(1, 2)),
        ("+Inf", "Expected digit on line 1 column 2", Range::new(1, 2)),
        ("+ 1", "Expected digit on line 1 column 2", Range::new(1, 2)),
        ("++1", "Expected digit on line 1 column 2", Range::new(1, 2)),
        ("+-1", "Expected digit on line 1 column 2", Range::new(1, 2)),
        ("+NaN_", "Expected digit on line 1 column 2", Range::new(1, 2)),
        ("+Infinityx", "Expected digit on line 1 column 2", Range::new(1, 2)),
        ("+1e+", "Expected digit on line 1 column 5", Range::new(4, 4)),
      ] {
        let err = assert_has_error_with_range(input, message, range, options);
        assert!(matches!(err.kind(), ParseErrorKind::ExpectedDigit), "input: {input:?}");
      }

      for (input, message, range) in [
        (
          "+1e",
          "Expected plus, minus, or digit in number literal on line 1 column 4",
          Range::new(3, 3),
        ),
        (
          "+1ea",
          "Expected plus, minus, or digit in number literal on line 1 column 4",
          Range::new(3, 4),
        ),
        (
          "+0.5e",
          "Expected plus, minus, or digit in number literal on line 1 column 6",
          Range::new(5, 5),
        ),
      ] {
        let err = assert_has_error_with_range(input, message, range, options);
        assert!(
          matches!(err.kind(), ParseErrorKind::ExpectedPlusMinusOrDigitInNumberLiteral),
          "input: {input:?}"
        );
      }
    }

    // when hexadecimal / bare decimal numbers are allowed, incomplete `+0x`, `+5.e`, and `+.5e` report syntax errors
    for (input, message, range) in [
      ("+0x", "Expected digit on line 1 column 4", Range::new(3, 3)),
      ("+0xG", "Expected digit on line 1 column 4", Range::new(3, 4)),
      ("+5.e+", "Expected digit on line 1 column 6", Range::new(5, 5)),
      ("+.5e+", "Expected digit on line 1 column 6", Range::new(5, 5)),
    ] {
      let err = assert_has_error_with_range(input, message, range, &no_unary_plus);
      assert!(matches!(err.kind(), ParseErrorKind::ExpectedDigit), "input: {input:?}");
    }
    for (input, range) in [("+5.e", Range::new(4, 4)), ("+.5e", Range::new(4, 4))] {
      let err = assert_has_error_with_range(
        input,
        "Expected plus, minus, or digit in number literal on line 1 column 5",
        range,
        &no_unary_plus,
      );
      assert!(
        matches!(err.kind(), ParseErrorKind::ExpectedPlusMinusOrDigitInNumberLiteral),
        "input: {input:?}"
      );
    }

    // when unary plus is disallowed alongside hex or bare decimal, incomplete prefixes report those errors
    let err = assert_has_error_with_range(
      "+0x",
      "Hexadecimal numbers are not allowed on line 1 column 1",
      Range::new(0, 3),
      &strict_options,
    );
    assert!(matches!(err.kind(), ParseErrorKind::HexadecimalNumbersNotAllowed));
    for input in ["+5.e", "+5.e+", "+.5e", "+.5e+"] {
      let err = assert_has_error_with_range(
        input,
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 1",
        Range::new(0, 3),
        &strict_options,
      );
      assert!(
        matches!(err.kind(), ParseErrorKind::BareDecimalPointNumbersNotAllowed),
        "input: {input:?}"
      );
    }

    // when unary plus is allowed and non-finite numbers are disallowed, report NonFiniteNumbersNotAllowed
    let no_non_finite = ScannerOptions {
      allow_non_finite_numbers: false,
      ..Default::default()
    };
    for (input, range) in [("+Infinity", Range::new(0, 9)), ("+NaN", Range::new(0, 4))] {
      let err = assert_has_error_with_range(
        input,
        "Infinity and NaN are not allowed on line 1 column 1",
        range,
        &no_non_finite,
      );
      assert!(
        matches!(err.kind(), ParseErrorKind::NonFiniteNumbersNotAllowed),
        "input: {input:?}"
      );
    }
  }

  #[test]
  fn it_tokenizes_simple_tokens() {
    assert_has_tokens(
      "{}[],:true,false,null,",
      vec![
        Token::OpenBrace,
        Token::CloseBrace,
        Token::OpenBracket,
        Token::CloseBracket,
        Token::Comma,
        Token::Colon,
        Token::Boolean(true),
        Token::Comma,
        Token::Boolean(false),
        Token::Comma,
        Token::Null,
        Token::Comma,
      ],
    );
  }

  #[test]
  fn it_tokenizes_words_starting_with_keywords_and_underscore() {
    assert_has_tokens(
      "true_: true_count false_: false_flag null_: null_value true-1, false-1, null-1",
      vec![
        Token::Word("true_"),
        Token::Colon,
        Token::Word("true_count"),
        Token::Word("false_"),
        Token::Colon,
        Token::Word("false_flag"),
        Token::Word("null_"),
        Token::Colon,
        Token::Word("null_value"),
        Token::Boolean(true),
        Token::Number("-1"),
        Token::Comma,
        Token::Boolean(false),
        Token::Number("-1"),
        Token::Comma,
        Token::Null,
        Token::Number("-1"),
      ],
    );
  }

  #[test]
  fn it_tokenizes_hyphen_boundaries_for_keywords_and_non_finite_numbers() {
    assert_has_tokens(
      "true-key: false-key: null-key: true-: false-: null-: true--: NaN-key: Infinity-count: NaN-: Infinity-: true-Inf: true-Infinityx: true-Infinity_: true-Infinity$: true-NaN_: true-NaN$: true-Infinity-key: true-NaN-key: true-NaN-: true-é",
      vec![
        Token::Word("true-key"),
        Token::Colon,
        Token::Word("false-key"),
        Token::Colon,
        Token::Word("null-key"),
        Token::Colon,
        Token::Word("true-"),
        Token::Colon,
        Token::Word("false-"),
        Token::Colon,
        Token::Word("null-"),
        Token::Colon,
        Token::Word("true--"),
        Token::Colon,
        Token::Word("NaN-key"),
        Token::Colon,
        Token::Word("Infinity-count"),
        Token::Colon,
        Token::Word("NaN-"),
        Token::Colon,
        Token::Word("Infinity-"),
        Token::Colon,
        Token::Word("true-Inf"),
        Token::Colon,
        Token::Word("true-Infinityx"),
        Token::Colon,
        Token::Word("true-Infinity_"),
        Token::Colon,
        Token::Word("true-Infinity$"),
        Token::Colon,
        Token::Word("true-NaN_"),
        Token::Colon,
        Token::Word("true-NaN$"),
        Token::Colon,
        Token::Word("true-Infinity-key"),
        Token::Colon,
        Token::Word("true-NaN-key"),
        Token::Colon,
        Token::Word("true-NaN-"),
        Token::Colon,
        Token::Word("true-é"),
      ],
    );

    assert_has_tokens(
      "true-.5, false-.5, null-.5, true-0xFF, true-Infinity, false-NaN, null-Infinity, true-Infinity-1, true-Infinity-NaN",
      vec![
        Token::Boolean(true),
        Token::Number("-.5"),
        Token::Comma,
        Token::Boolean(false),
        Token::Number("-.5"),
        Token::Comma,
        Token::Null,
        Token::Number("-.5"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-0xFF"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-Infinity"),
        Token::Comma,
        Token::Boolean(false),
        Token::Number("-NaN"),
        Token::Comma,
        Token::Null,
        Token::Number("-Infinity"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-Infinity"),
        Token::Number("-1"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-Infinity"),
        Token::Number("-NaN"),
      ],
    );

    assert_has_tokens(
      "{ true-key/*c*/: 1 }",
      vec![
        Token::OpenBrace,
        Token::Word("true-key"),
        Token::CommentBlock("c"),
        Token::Colon,
        Token::Number("1"),
        Token::CloseBrace,
      ],
    );

    // when non-finite numbers are disabled, `-Infinity`/`-NaN` do not start a number
    let no_non_finite = ScannerOptions {
      allow_non_finite_numbers: false,
      ..Default::default()
    };
    assert_has_tokens_with_options(
      "true-Infinity, false-NaN, Infinity-1, NaN-1",
      vec![
        Token::Word("true-Infinity"),
        Token::Comma,
        Token::Word("false-NaN"),
        Token::Comma,
        Token::Word("Infinity-1"),
        Token::Comma,
        Token::Word("NaN-1"),
      ],
      &no_non_finite,
    );

    // bare decimal point disabled still splits `-.5` as a negative number token, while `-.a` stays a word error
    let no_bare_decimal = ScannerOptions {
      allow_bare_decimal_point_numbers: false,
      ..Default::default()
    };
    assert_has_error_with_options(
      "[true-.5]",
      "Leading or trailing decimal points on numbers are not allowed on line 1 column 6",
      &no_bare_decimal,
    );
    assert_has_error("{ true-.a: 1 }", "Unexpected token on line 1 column 3");
  }

  #[test]
  fn it_validates_negative_number_lookahead_after_keywords() {
    // hyphenated words with digit-starting segments stay single words
    for word in [
      "true-1-key",
      "true-1-",
      "true-Infinity-1-key",
      "true-Infinity-1-",
      "true-1e2-key",
      "true-1e-2-key",
      "true-1st",
      "false-2nd",
      "null-3rd",
      "Infinity-1st",
      "NaN-2nd",
      "true-1_",
      "true-1$",
      "true-1é",
      "true-01",
      "true-00",
      "true-0-key",
      "true-01-2",
      "true-1-01",
      "true-0x",
      "true-0X",
      "true-0x-1",
      "true-0x1-key",
      "true-0x1-",
      "true-0x1g",
      "true-0x1_",
      "true-0x1$",
      "true-0x1é",
      "true-0x1e-key",
      "true-1e",
      "true-1E",
      "true-1e-",
      "true-1e-key",
      "true-1e2a",
      "true-1e2_",
      "true-1e2$",
      "true-1e2é",
      "true-1e2e3",
      "true-1e--2",
      "true-1e-0x1",
      "true--1",
      "true-1--2",
      "Infinity-1-key",
      "NaN-1-key",
    ] {
      let input = format!("{{ {word}: 1 }}");
      assert_has_tokens(
        &input,
        vec![
          Token::OpenBrace,
          Token::Word(word),
          Token::Colon,
          Token::Number("1"),
          Token::CloseBrace,
        ],
      );
    }

    // valid negative numbers and chains split cleanly after keywords
    assert_has_tokens(
      "true-1-2, true-0-1, true-0.5-1, true-1.5, true-5., true-5.-1, true-.5, true-.5-1, true-.5e2, true-.5e+2, true-.5e-2, true-1e2, true-1E2, true-1e+2, true-1e-2, true-1e-2-3, true-1.e2, true-0xFF, true-0X1a, true-0x1-2, true-0x1-0x2, true-0x1e-2, true-Infinity, true-Infinity-1, true-Infinity-1-2, true-Infinity-NaN, true-1-Infinity, Infinity-1-2, NaN-1e2",
      vec![
        Token::Boolean(true),
        Token::Number("-1"),
        Token::Number("-2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-0"),
        Token::Number("-1"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-0.5"),
        Token::Number("-1"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-1.5"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-5."),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-5."),
        Token::Number("-1"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-.5"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-.5"),
        Token::Number("-1"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-.5e2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-.5e+2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-.5e-2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-1e2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-1E2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-1e+2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-1e-2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-1e-2"),
        Token::Number("-3"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-1.e2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-0xFF"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-0X1a"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-0x1"),
        Token::Number("-2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-0x1"),
        Token::Number("-0x2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-0x1e"),
        Token::Number("-2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-Infinity"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-Infinity"),
        Token::Number("-1"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-Infinity"),
        Token::Number("-1"),
        Token::Number("-2"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-Infinity"),
        Token::Number("-NaN"),
        Token::Comma,
        Token::Boolean(true),
        Token::Number("-1"),
        Token::Number("-Infinity"),
        Token::Comma,
        Token::Number("Infinity"),
        Token::Number("-1"),
        Token::Number("-2"),
        Token::Comma,
        Token::Number("NaN"),
        Token::Number("-1e2"),
      ],
    );

    // when hexadecimal numbers are disabled, `-0x...` stays part of the word
    let no_hex = ScannerOptions {
      allow_hexadecimal_numbers: false,
      ..Default::default()
    };
    assert_has_tokens_with_options(
      "{ true-0x1: 1, true-0XFF: 2, false-0x1: 3, null-0x1: 4, Infinity-0x1: 5, NaN-0x1: 6, true-1-0x1: 7, true-0x1-2: 8, true-0x: 9 }",
      vec![
        Token::OpenBrace,
        Token::Word("true-0x1"),
        Token::Colon,
        Token::Number("1"),
        Token::Comma,
        Token::Word("true-0XFF"),
        Token::Colon,
        Token::Number("2"),
        Token::Comma,
        Token::Word("false-0x1"),
        Token::Colon,
        Token::Number("3"),
        Token::Comma,
        Token::Word("null-0x1"),
        Token::Colon,
        Token::Number("4"),
        Token::Comma,
        Token::Word("Infinity-0x1"),
        Token::Colon,
        Token::Number("5"),
        Token::Comma,
        Token::Word("NaN-0x1"),
        Token::Colon,
        Token::Number("6"),
        Token::Comma,
        Token::Word("true-1-0x1"),
        Token::Colon,
        Token::Number("7"),
        Token::Comma,
        Token::Word("true-0x1-2"),
        Token::Colon,
        Token::Number("8"),
        Token::Comma,
        Token::Word("true-0x"),
        Token::Colon,
        Token::Number("9"),
        Token::CloseBrace,
      ],
      &no_hex,
    );
    assert_has_tokens_with_options(
      r#"{ "a": true-0x1 }"#,
      vec![
        Token::OpenBrace,
        Token::String(Cow::Borrowed("a")),
        Token::Colon,
        Token::Word("true-0x1"),
        Token::CloseBrace,
      ],
      &no_hex,
    );

    // strict mode reports UnexpectedWord over the full `true-0x1` token
    let strict_options = crate::ParseOptions {
      allow_comments: false,
      allow_trailing_commas: false,
      allow_loose_object_property_names: false,
      allow_missing_commas: false,
      allow_single_quoted_strings: false,
      allow_hexadecimal_numbers: false,
      allow_unary_plus_numbers: false,
      allow_bare_decimal_point_numbers: false,
      allow_non_finite_numbers: false,
      allow_extended_string_escapes: false,
    };
    let err = crate::parse_to_value(r#"{ "a": true-0x1 }"#, &strict_options).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedWord));
    assert_eq!(err.range(), Range::new(7, 15));

    // when non-finite numbers are disabled, chained `-Infinity`/`-NaN` stay part of the word
    let no_non_finite = ScannerOptions {
      allow_non_finite_numbers: false,
      ..Default::default()
    };
    assert_has_tokens_with_options(
      "true-1-Infinity, true-1-NaN, true-Infinity-1",
      vec![
        Token::Word("true-1-Infinity"),
        Token::Comma,
        Token::Word("true-1-NaN"),
        Token::Comma,
        Token::Word("true-Infinity-1"),
      ],
      &no_non_finite,
    );

    // bare decimals after keywords report BareDecimalPointNumbersNotAllowed when disallowed
    let no_bare_decimal = ScannerOptions {
      allow_bare_decimal_point_numbers: false,
      ..Default::default()
    };
    for (input, range) in [
      ("[true-.5]", Range::new(5, 8)),
      ("[true-.5e+2]", Range::new(5, 11)),
      ("[true-5.]", Range::new(5, 8)),
      ("[true-5.e2]", Range::new(5, 10)),
    ] {
      let err = assert_has_error_with_range(
        input,
        "Leading or trailing decimal points on numbers are not allowed on line 1 column 6",
        range,
        &no_bare_decimal,
      );
      assert!(
        matches!(err.kind(), ParseErrorKind::BareDecimalPointNumbersNotAllowed),
        "input: {input:?}"
      );
    }

    // long negative-number chains scan iteratively in linear time
    let chained_numbers = format!("true{}", "-1".repeat(5_000));
    let mut expected_tokens = Vec::with_capacity(5_001);
    expected_tokens.push(Token::Boolean(true));
    expected_tokens.extend(std::iter::repeat_n(Token::Number("-1"), 5_000));
    assert_has_tokens(&chained_numbers, expected_tokens);

    let chained_word = format!("true{}-key", "-1".repeat(5_000));
    assert_has_tokens(&chained_word, vec![Token::Word(&chained_word)]);
  }

  #[test]
  fn it_tokenizes_comment_line() {
    assert_has_tokens(
      "//test\n//t\r\n// test\n,",
      vec![
        Token::CommentLine("test"),
        Token::CommentLine("t"),
        Token::CommentLine(" test"),
        Token::Comma,
      ],
    );
  }

  #[test]
  fn it_tokenizes_comment_blocks() {
    assert_has_tokens(
      "/*test\n *//* test*/,",
      vec![
        Token::CommentBlock("test\n "),
        Token::CommentBlock(" test"),
        Token::Comma,
      ],
    );
  }

  #[test]
  fn it_errors_on_invalid_utf8_char_for_issue_6() {
    assert_has_error(
      "\"\\uDF06\"",
      "Invalid unicode escape sequence. 'DF06 (unpaired low surrogate)' is not a valid UTF8 character on line 1 column 2",
    );
  }

  #[test]
  fn it_ends_word_at_vertical_tab_and_form_feed() {
    assert_has_tokens(
      "{a\x0B:\x0B1, b\x0C:\x0C2, café\x0B: 3}",
      vec![
        Token::OpenBrace,
        Token::Word("a"),
        Token::Colon,
        Token::Number("1"),
        Token::Comma,
        Token::Word("b"),
        Token::Colon,
        Token::Number("2"),
        Token::Comma,
        Token::Word("café"),
        Token::Colon,
        Token::Number("3"),
        Token::CloseBrace,
      ],
    );
    assert_has_tokens("\x0Ba\x0B", vec![Token::Word("a")]);
    assert_has_tokens(
      "[a\x0B]",
      vec![Token::OpenBracket, Token::Word("a"), Token::CloseBracket],
    );
    assert_has_error("{a\x08: 1}", "Unexpected token on line 1 column 2");
  }

  #[test]
  fn it_ends_word_at_comments_and_structural_punctuation() {
    assert_has_tokens(
      "{ foo/*comment*/: 1 }",
      vec![
        Token::OpenBrace,
        Token::Word("foo"),
        Token::CommentBlock("comment"),
        Token::Colon,
        Token::Number("1"),
        Token::CloseBrace,
      ],
    );
    assert_has_tokens(
      "{ foo//comment\n: 1 }",
      vec![
        Token::OpenBrace,
        Token::Word("foo"),
        Token::CommentLine("comment"),
        Token::Colon,
        Token::Number("1"),
        Token::CloseBrace,
      ],
    );
    assert_has_tokens(
      "{ foo//comment\r: 1, bar//comment\r\n: 2 }",
      vec![
        Token::OpenBrace,
        Token::Word("foo"),
        Token::CommentLine("comment"),
        Token::Colon,
        Token::Number("1"),
        Token::Comma,
        Token::Word("bar"),
        Token::CommentLine("comment"),
        Token::Colon,
        Token::Number("2"),
        Token::CloseBrace,
      ],
    );
    assert_has_tokens(
      "{ café/*comment*/: 1, café//comment\n: 2 }",
      vec![
        Token::OpenBrace,
        Token::Word("café"),
        Token::CommentBlock("comment"),
        Token::Colon,
        Token::Number("1"),
        Token::Comma,
        Token::Word("café"),
        Token::CommentLine("comment"),
        Token::Colon,
        Token::Number("2"),
        Token::CloseBrace,
      ],
    );
    assert_has_tokens(
      "[foo]",
      vec![Token::OpenBracket, Token::Word("foo"), Token::CloseBracket],
    );
    assert_has_tokens(
      "[café]",
      vec![Token::OpenBracket, Token::Word("café"), Token::CloseBracket],
    );
    assert_has_tokens(
      r#"{"a": foo}"#,
      vec![
        Token::OpenBrace,
        Token::String(Cow::Borrowed("a")),
        Token::Colon,
        Token::Word("foo"),
        Token::CloseBrace,
      ],
    );
    assert_has_tokens(
      r#"{"a": foo, "b": 1}"#,
      vec![
        Token::OpenBrace,
        Token::String(Cow::Borrowed("a")),
        Token::Colon,
        Token::Word("foo"),
        Token::Comma,
        Token::String(Cow::Borrowed("b")),
        Token::Colon,
        Token::Number("1"),
        Token::CloseBrace,
      ],
    );
    assert_has_tokens(
      "{ foo{}, bar[] }",
      vec![
        Token::OpenBrace,
        Token::Word("foo"),
        Token::OpenBrace,
        Token::CloseBrace,
        Token::Comma,
        Token::Word("bar"),
        Token::OpenBracket,
        Token::CloseBracket,
        Token::CloseBrace,
      ],
    );

    // a lone slash that does not start a comment does not split the word
    let mut scanner = Scanner::new("foo/bar", &Default::default());
    let err = scanner.scan().unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedToken));
    assert_eq!(err.range(), Range::new(0, 3));

    assert_has_error("{ foo/bar: 1 }", "Unexpected token on line 1 column 3");
    assert_has_error("{ foo/: 1 }", "Unexpected token on line 1 column 3");
    assert_has_error("foo/", "Unexpected token on line 1 column 1");
    assert_has_error("{ café/bar: 1 }", "Unexpected token on line 1 column 3");
    assert_has_error("{ a&b: 1 }", "Unexpected token on line 1 column 3");
    assert_has_error("{ foo\"bar\": 1 }", "Unexpected token on line 1 column 3");
    assert_has_error("{ foo'bar': 1 }", "Unexpected token on line 1 column 3");
    assert_has_error("@", "Unexpected token on line 1 column 1");
    assert_has_error("{ foo/*unterminated", "Unterminated comment block on line 1 column 6");
  }

  fn assert_has_tokens(text: &str, tokens: Vec<Token>) {
    assert_has_tokens_with_options(text, tokens, &Default::default());
  }

  #[track_caller]
  fn assert_has_tokens_with_options(text: &str, tokens: Vec<Token>, options: &ScannerOptions) {
    let mut scanner = Scanner::new(text, options);
    let mut scanned_tokens = Vec::new();

    loop {
      match scanner.scan() {
        Ok(Some(token)) => scanned_tokens.push(token),
        Ok(None) => break,
        Err(err) => panic!("Error parsing: {:?}", err),
      }
    }

    assert_eq!(scanned_tokens, tokens);
  }

  fn assert_has_error(text: &str, message: &str) {
    assert_has_error_with_options(text, message, &Default::default());
  }

  #[track_caller]
  fn assert_has_error_with_options(text: &str, message: &str, options: &ScannerOptions) {
    let mut scanner = Scanner::new(text, options);
    let mut error_message = String::new();

    loop {
      match scanner.scan() {
        Ok(Some(_)) => {}
        Ok(None) => break,
        Err(err) => {
          error_message = err.to_string();
          break;
        }
      }
    }

    assert_eq!(error_message, message);
  }

  #[track_caller]
  fn assert_has_error_with_range(text: &str, message: &str, range: Range, options: &ScannerOptions) -> ParseError {
    let mut scanner = Scanner::new(text, options);

    loop {
      match scanner.scan() {
        Ok(Some(_)) => {}
        Ok(None) => panic!("Expected error for {text:?}, but did not find one."),
        Err(err) => {
          assert_eq!(err.to_string(), message, "input: {text:?}");
          assert_eq!(err.range(), range, "input: {text:?}");
          return err;
        }
      }
    }
  }
}
