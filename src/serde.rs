use std::borrow::Cow;
use std::cell::Cell;
use std::marker::PhantomData;

use ::serde::de::DeserializeSeed;
use ::serde::de::EnumAccess;
use ::serde::de::MapAccess;
use ::serde::de::SeqAccess;
use ::serde::de::Unexpected;
use ::serde::de::VariantAccess;
use ::serde::de::Visitor;
use ::serde::forward_to_deserialize_any;

use super::ParseOptions;
use super::common::Range;
use super::errors::ParseError;
use super::errors::ParseErrorKind;
use super::scanner::ParsedNumber;
use super::tokens::Token;
use crate::parser::JsoncParser;

/// Parses a string containing JSONC to a `serde_json::Value` or any
/// type that implements `serde::de::DeserializeOwned`.
///
/// Requires the "serde" cargo feature:
///
/// ```toml
/// jsonc-parser = { version = "...", features = ["serde"] }
/// ```
///
/// # Example
///
/// Parsing to a `serde_json::Value`:
///
/// ```
/// use jsonc_parser::parse_to_serde_value;
///
/// let json_value: serde_json::Value = parse_to_serde_value(
///   r#"{ "test": 5 } // test"#,
///   &Default::default(),
/// ).unwrap();
/// assert_eq!(json_value["test"], 5);
/// ```
///
/// Or to a concrete type:
///
/// ```
/// use jsonc_parser::parse_to_serde_value;
///
/// #[derive(serde::Deserialize)]
/// struct Config {
///   test: u32,
/// }
///
/// let config: Config = parse_to_serde_value(
///   r#"{ "test": 5 } // test"#,
///   &Default::default(),
/// ).unwrap();
/// assert_eq!(config.test, 5);
/// ```
///
/// Empty, whitespace-only, or comment-only input deserializes as `null`, which means
/// `Option<T>` will produce `None` while other types will return a
/// type-mismatch error.
pub fn parse_to_serde_value<T: ::serde::de::DeserializeOwned>(
  text: &str,
  parse_options: &ParseOptions,
) -> Result<T, ParseError> {
  let mut parser = JsoncParser::new(text, parse_options);

  let Some(b) = parser.skip_trivia()? else {
    let eof = parser.scanner.token_start();
    return T::deserialize(EmptyNullDeserializer).map_err(|e| attach_range_pos(&parser, Range::new(eof, eof), e));
  };
  let value = deserialize_value_at_byte(&mut parser, b, |p| T::deserialize(p))?;
  if parser.scan()?.is_some() {
    return Err(
      parser
        .scanner
        .create_error_for_current_token(ParseErrorKind::MultipleRootJsonValues),
    );
  }
  Ok(value)
}

impl ::serde::de::Error for ParseError {
  fn custom<T: std::fmt::Display>(msg: T) -> Self {
    ParseError::custom_err(msg.to_string())
  }
}

macro_rules! impl_deserialize_number {
  ($($method:ident),* $(,)?) => {
    $(
      fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        deserialize_number_fast(self, visitor)
      }
    )*
  };
}

impl<'de> ::serde::Deserializer<'de> for &mut JsoncParser<'de> {
  type Error = ParseError;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    let Some(b) = self.skip_trivia()? else {
      return Err(unexpected_eof_error(self));
    };
    deserialize_any_from_byte(self, b, visitor)
  }

  fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    let Some(b) = self.skip_trivia()? else {
      return Err(unexpected_eof_error(self));
    };
    match b {
      b't' if self.scanner.try_scan_keyword("true") => {
        visitor.visit_bool(true).map_err(|e| attach_current_token_pos(self, e))
      }
      b'f' if self.scanner.try_scan_keyword("false") => {
        visitor.visit_bool(false).map_err(|e| attach_current_token_pos(self, e))
      }
      _ => deserialize_any_from_byte(self, b, visitor),
    }
  }

  impl_deserialize_number! {
    deserialize_i8, deserialize_i16, deserialize_i32, deserialize_i64,
    deserialize_u8, deserialize_u16, deserialize_u32, deserialize_u64,
    deserialize_f64,
  }

  fn deserialize_i128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    deserialize_number_with(self, visitor, visit_i128)
  }

  fn deserialize_u128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    deserialize_number_with(self, visitor, visit_u128)
  }

  fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    deserialize_number_with(self, visitor, visit_f32)
  }

  fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    deserialize_string_fast(self, visitor)
  }

  fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    deserialize_string_fast(self, visitor)
  }

  fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    deserialize_string_fast(self, visitor)
  }

  fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    let Some(b) = self.skip_trivia()? else {
      return Err(unexpected_eof_error(self));
    };
    if b == b'n' && self.scanner.try_scan_keyword("null") {
      visitor.visit_unit().map_err(|e| attach_current_token_pos(self, e))
    } else {
      deserialize_any_from_byte(self, b, visitor)
    }
  }

  fn deserialize_unit_struct<V: Visitor<'de>>(self, _name: &'static str, visitor: V) -> Result<V::Value, Self::Error> {
    self.deserialize_unit(visitor)
  }

  fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    let Some(b) = self.skip_trivia()? else {
      return Err(unexpected_eof_error(self));
    };
    if b == b'[' {
      self.scanner.consume_byte();
      deserialize_seq_body(self, visitor)
    } else {
      deserialize_any_from_byte(self, b, visitor)
    }
  }

  fn deserialize_tuple<V: Visitor<'de>>(self, _len: usize, visitor: V) -> Result<V::Value, Self::Error> {
    self.deserialize_seq(visitor)
  }

  fn deserialize_tuple_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _len: usize,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    self.deserialize_seq(visitor)
  }

  fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    let Some(b) = self.skip_trivia()? else {
      return Err(unexpected_eof_error(self));
    };
    if b == b'{' {
      self.scanner.consume_byte();
      deserialize_map_body(self, visitor)
    } else {
      deserialize_any_from_byte(self, b, visitor)
    }
  }

  fn deserialize_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _fields: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    self.deserialize_map(visitor)
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    let Some(b) = self.skip_trivia()? else {
      return Err(unexpected_eof_error(self));
    };
    if b == b'n' && self.scanner.try_scan_keyword("null") {
      return visitor.visit_none().map_err(|e| attach_current_token_pos(self, e));
    }
    deserialize_value_at_byte(self, b, |p| visitor.visit_some(p))
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    let Some(b) = self.skip_trivia()? else {
      return Err(unexpected_or_expected_error(
        self,
        None,
        "expected a string or object for enum",
      ));
    };
    match b {
      b'"' => {
        let s = self.scanner.scan_double_quoted_string()?;
        visitor
          .visit_enum(UnitEnumAccess(s))
          .map_err(|e| attach_current_token_pos(self, e))
      }
      b'{' => {
        let open_start = self.scanner.token_start();
        self.scanner.consume_byte();
        self.enter_container()?;
        let result = deserialize_enum_object(self, visitor);
        self.exit_container();
        result.map_err(|e| attach_range_pos(self, Range::new(open_start, open_start + 1), e))
      }
      _ => deserialize_enum_slow(self, b, visitor),
    }
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_newtype_struct(self)
  }

  forward_to_deserialize_any! {
    char bytes byte_buf ignored_any
  }
}

#[inline]
fn deserialize_string_fast<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  visitor: V,
) -> Result<V::Value, ParseError> {
  let Some(b) = parser.skip_trivia()? else {
    return Err(unexpected_eof_error(parser));
  };
  if b == b'"' {
    let s = parser.scanner.scan_double_quoted_string()?;
    let res = match s {
      Cow::Borrowed(b) => visitor.visit_borrowed_str(b),
      Cow::Owned(o) => visitor.visit_string(o),
    };
    res.map_err(|e| attach_current_token_pos(parser, e))
  } else {
    deserialize_any_from_byte(parser, b, visitor)
  }
}

#[inline]
fn deserialize_number_fast<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  visitor: V,
) -> Result<V::Value, ParseError> {
  let Some(b) = parser.skip_trivia()? else {
    return Err(unexpected_eof_error(parser));
  };
  match b {
    b'0'..=b'9' | b'-' | b'+' => {
      let res = match parser.scanner.scan_parsed_number()? {
        ParsedNumber::PosInt(v) => visitor.visit_u64(v),
        ParsedNumber::NegInt(v) => visitor.visit_i64(v),
        ParsedNumber::Slow(raw) => visit_number_slow(raw, visitor),
      };
      res.map_err(|e| attach_current_token_pos(parser, e))
    }
    _ => deserialize_any_from_byte(parser, b, visitor),
  }
}

#[inline]
fn deserialize_any_from_byte<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  b: u8,
  visitor: V,
) -> Result<V::Value, ParseError> {
  match b {
    b'"' => {
      let s = parser.scanner.scan_double_quoted_string()?;
      let res = match s {
        Cow::Borrowed(b) => visitor.visit_borrowed_str(b),
        Cow::Owned(o) => visitor.visit_string(o),
      };
      res.map_err(|e| attach_current_token_pos(parser, e))
    }
    b'0'..=b'9' | b'-' | b'+' => {
      let res = match parser.scanner.scan_parsed_number()? {
        ParsedNumber::PosInt(v) => visitor.visit_u64(v),
        ParsedNumber::NegInt(v) => visitor.visit_i64(v),
        ParsedNumber::Slow(raw) => visit_number_slow(raw, visitor),
      };
      res.map_err(|e| attach_current_token_pos(parser, e))
    }
    b'{' => {
      parser.scanner.consume_byte();
      deserialize_map_body(parser, visitor)
    }
    b'[' => {
      parser.scanner.consume_byte();
      deserialize_seq_body(parser, visitor)
    }
    b't' if parser.scanner.try_scan_keyword("true") => visitor
      .visit_bool(true)
      .map_err(|e| attach_current_token_pos(parser, e)),
    b'f' if parser.scanner.try_scan_keyword("false") => visitor
      .visit_bool(false)
      .map_err(|e| attach_current_token_pos(parser, e)),
    b'n' if parser.scanner.try_scan_keyword("null") => {
      visitor.visit_unit().map_err(|e| attach_current_token_pos(parser, e))
    }
    _ => deserialize_any_slow(parser, b, visitor),
  }
}

#[cold]
#[inline(never)]
fn deserialize_any_slow<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  b: u8,
  visitor: V,
) -> Result<V::Value, ParseError> {
  let token = parser.scanner.scan_token_from_byte(b)?;
  let res = match token {
    Token::String(s) => match s {
      Cow::Borrowed(b) => visitor.visit_borrowed_str(b),
      Cow::Owned(o) => visitor.visit_string(o),
    },
    Token::Number(raw) => visit_number_slow(raw, visitor),
    Token::Boolean(b) => visitor.visit_bool(b),
    Token::Null => visitor.visit_unit(),
    other => return Err(parser.unexpected_token_error(&other)),
  };
  res.map_err(|e| attach_current_token_pos(parser, e))
}

#[cold]
#[inline(never)]
fn deserialize_enum_slow<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  b: u8,
  visitor: V,
) -> Result<V::Value, ParseError> {
  let token = parser.scanner.scan_token_from_byte(b)?;
  match token {
    Token::String(s) => visitor
      .visit_enum(UnitEnumAccess(s))
      .map_err(|e| attach_current_token_pos(parser, e)),
    other => Err(unexpected_or_expected_error(
      parser,
      Some(other),
      "expected a string or object for enum",
    )),
  }
}

fn deserialize_seq_body<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  visitor: V,
) -> Result<V::Value, ParseError> {
  let open_start = parser.scanner.token_start();
  parser.enter_container()?;
  if parser.scanner.peek_byte() == Some(b']') {
    parser.scanner.consume_byte();
    parser.exit_container();
    return visitor
      .visit_seq(EmptySeqAccess)
      .map_err(|e| attach_range_pos(parser, Range::new(open_start, open_start + 1), e));
  }
  let seq_state = Cell::new(SeqState::BeforeFirst);
  let result = visitor.visit_seq(ScannerSeqAccess {
    parser,
    state: &seq_state,
  });
  if result.is_ok()
    && seq_state.get() != SeqState::Finished
    && let Err(e) = drain_array(parser, seq_state.get() == SeqState::BeforeFirst)
  {
    parser.exit_container();
    return Err(e);
  }
  parser.exit_container();
  result.map_err(|e| attach_range_pos(parser, Range::new(open_start, open_start + 1), e))
}

struct EmptySeqAccess;

impl<'de> SeqAccess<'de> for EmptySeqAccess {
  type Error = ParseError;

  fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, _seed: T) -> Result<Option<T::Value>, Self::Error> {
    Ok(None)
  }
}

fn deserialize_map_body<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  visitor: V,
) -> Result<V::Value, ParseError> {
  let open_start = parser.scanner.token_start();
  parser.enter_container()?;
  let map_state = Cell::new(MapState::BeforeFirst);
  let result = visitor.visit_map(ScannerMapAccess {
    parser,
    state: &map_state,
  });
  if result.is_ok()
    && map_state.get() != MapState::Finished
    && let Err(e) = drain_object(parser, map_state.get())
  {
    parser.exit_container();
    return Err(e);
  }
  parser.exit_container();
  result.map_err(|e| {
    // errors raised immediately after next_key_seed (e.g. duplicate_field) belong to that key
    let err_range = if map_state.get() == MapState::PendingValue {
      Range::new(parser.scanner.token_start(), parser.scanner.token_end())
    } else {
      Range::new(open_start, open_start + 1)
    };
    attach_range_pos(parser, err_range, e)
  })
}

#[inline]
fn deserialize_value<'de, T: DeserializeSeed<'de>>(
  parser: &mut JsoncParser<'de>,
  seed: T,
) -> Result<T::Value, ParseError> {
  let Some(b) = parser.skip_trivia()? else {
    return Err(unexpected_eof_error(parser));
  };
  deserialize_value_at_byte(parser, b, |p| seed.deserialize(p))
}

/// Validates that `b` starts a value token, invokes `f` directly at the current scanner position,
/// and drains any unread value if `f` returns without consuming input.
#[inline]
fn deserialize_value_at_byte<'de, T>(
  parser: &mut JsoncParser<'de>,
  b: u8,
  f: impl FnOnce(&mut JsoncParser<'de>) -> Result<T, ParseError>,
) -> Result<T, ParseError> {
  let value_start = parser.scanner.token_start();
  let is_fast_value_start = matches!(b, b'"' | b'{' | b'[' | b'0'..=b'9' | b'-')
    || (b == b't' && parser.scanner.peek_keyword("true"))
    || (b == b'f' && parser.scanner.peek_keyword("false"))
    || (b == b'n' && parser.scanner.peek_keyword("null"));
  if !is_fast_value_start {
    validate_slow_value_start(parser, b, value_start)?;
  }
  match f(parser) {
    Ok(value) => {
      if parser.scanner.token_end() == value_start {
        drain_unconsumed_value(parser)?;
      }
      Ok(value)
    }
    Err(e) => Err(finish_value_error(parser, b, value_start, e)),
  }
}

#[cold]
#[inline(never)]
fn validate_slow_value_start(parser: &mut JsoncParser, b: u8, value_start: usize) -> Result<(), ParseError> {
  let token = parser.scanner.scan_token_from_byte(b)?;
  if !token.is_value_start() {
    return Err(parser.unexpected_token_error(&token));
  }
  parser.scanner.rewind_to(value_start);
  Ok(())
}

#[cold]
#[inline(never)]
fn drain_unconsumed_value(parser: &mut JsoncParser) -> Result<(), ParseError> {
  <::serde::de::IgnoredAny as ::serde::Deserialize>::deserialize(&mut *parser)?;
  Ok(())
}

#[cold]
#[inline(never)]
fn finish_value_error(parser: &mut JsoncParser, b: u8, value_start: usize, err: ParseError) -> ParseError {
  if parser.scanner.token_end() == value_start {
    // deserializer returned an error before reading the value; measure the first token's span
    // and drain any unread container so parser state stays consistent
    let end = match parser.scanner.scan_token_from_byte(b) {
      Ok(token) => {
        let end = parser.scanner.token_end();
        match token {
          Token::OpenBracket if parser.enter_container().is_ok() => {
            let _ = drain_array(parser, true);
            parser.exit_container();
          }
          Token::OpenBrace if parser.enter_container().is_ok() => {
            let _ = drain_object(parser, MapState::BeforeFirst);
            parser.exit_container();
          }
          _ => {}
        }
        end
      }
      Err(scan_err) => return scan_err,
    };
    err.with_position(Range::new(value_start, end), parser.text)
  } else {
    err.with_position(Range::new(value_start, parser.scanner.token_end()), parser.text)
  }
}

/// Deserializes empty, whitespace-only, or comment-only root input as `null`.
struct EmptyNullDeserializer;

impl<'de> ::serde::Deserializer<'de> for EmptyNullDeserializer {
  type Error = ParseError;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    visitor.visit_unit()
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    visitor.visit_none()
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_newtype_struct(self)
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    _visitor: V,
  ) -> Result<V::Value, Self::Error> {
    Err(ParseError::custom_err(
      "expected a string or object for enum".to_string(),
    ))
  }

  forward_to_deserialize_any! {
    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64
    char str string bytes byte_buf unit unit_struct
    seq tuple tuple_struct map struct identifier ignored_any
  }
}

// number handling

#[inline(never)]
fn visit_number_slow<'de, V: Visitor<'de>>(raw: &str, visitor: V) -> Result<V::Value, ParseError> {
  if let Some((negative, hex)) = parse_hex_prefix(raw) {
    return match parse_hex_int(negative, hex)? {
      HexInt::Unsigned(v) => visitor.visit_u64(v),
      HexInt::Signed(v) => visitor.visit_i64(v),
    };
  }

  let num_str = raw.strip_prefix('+').unwrap_or(raw);
  let bytes = num_str.as_bytes();
  // floats contain '.', 'e', or 'E'; skip integer parsing directly to f64::from_str
  let has_float_marker = bytes.iter().any(|&b| matches!(b, b'.' | b'e' | b'E'));
  if !has_float_marker {
    if bytes.first() == Some(&b'-') {
      if let Ok(v) = num_str.parse::<i64>() {
        // `-0` parses as `0i64` and loses the sign; visit `-0.0` to match serde_json
        if v == 0 {
          return visitor.visit_f64(-0.0);
        }
        return visitor.visit_i64(v);
      }
    } else if let Ok(v) = num_str.parse::<u64>() {
      return visitor.visit_u64(v);
    }
  }
  match num_str.parse::<f64>() {
    Ok(v) if v.is_finite() => visitor.visit_f64(v),
    // `parse` resolves to infinity instead of erroring for numbers that are
    // too large and the scanner only ever provides numbers an f64 can parse
    _ => Err(number_out_of_range_error()),
  }
}

fn deserialize_number_with<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  visitor: V,
  visit: impl FnOnce(&str, V) -> Result<V::Value, ParseError>,
) -> Result<V::Value, ParseError> {
  let Some(b) = parser.skip_trivia()? else {
    return Err(unexpected_eof_error(parser));
  };
  match b {
    b'0'..=b'9' | b'-' | b'+' => {
      let raw = parser.scanner.scan_number_str()?;
      visit(raw, visitor).map_err(|e| attach_current_token_pos(parser, e))
    }
    _ => match parser.scanner.scan_token_from_byte(b)? {
      Token::Number(raw) => visit(raw, visitor).map_err(|e| attach_current_token_pos(parser, e)),
      token => deserialize_token_slow(parser, token, visitor),
    },
  }
}

#[cold]
#[inline(never)]
fn deserialize_token_slow<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  token: Token<'de>,
  visitor: V,
) -> Result<V::Value, ParseError> {
  let res = match token {
    Token::Null => visitor.visit_unit(),
    Token::Boolean(b) => visitor.visit_bool(b),
    Token::Number(raw) => visit_number_slow(raw, visitor),
    Token::String(s) => match s {
      Cow::Borrowed(b) => visitor.visit_borrowed_str(b),
      Cow::Owned(o) => visitor.visit_string(o),
    },
    Token::OpenBracket => return deserialize_seq_body(parser, visitor),
    Token::OpenBrace => return deserialize_map_body(parser, visitor),
    other => return Err(parser.unexpected_token_error(&other)),
  };
  res.map_err(|e| attach_current_token_pos(parser, e))
}

fn visit_i128<'de, V: Visitor<'de>>(raw: &str, visitor: V) -> Result<V::Value, ParseError> {
  if let Some((negative, hex)) = parse_hex_prefix(raw) {
    let Ok(val) = u128::from_str_radix(hex, 16) else {
      return Err(number_out_of_range_error());
    };
    return if negative {
      if val <= i128::MIN.unsigned_abs() {
        visitor.visit_i128(val.wrapping_neg() as i128)
      } else {
        Err(number_out_of_range_error())
      }
    } else if let Ok(v) = i128::try_from(val) {
      visitor.visit_i128(v)
    } else {
      Err(number_out_of_range_error())
    };
  }

  let num_str = raw.strip_prefix('+').unwrap_or(raw);
  if let Ok(v) = num_str.parse::<i128>() {
    // `-0` parses as `0i128` and loses the sign; visit `-0.0` to match serde_json
    if v == 0 && num_str.starts_with('-') {
      return visitor.visit_f64(-0.0);
    }
    return visitor.visit_i128(v);
  }
  if is_decimal_integer(num_str) {
    return Err(number_out_of_range_error());
  }
  visit_number_slow(raw, visitor)
}

fn visit_u128<'de, V: Visitor<'de>>(raw: &str, visitor: V) -> Result<V::Value, ParseError> {
  if let Some((negative, hex)) = parse_hex_prefix(raw) {
    let Ok(val) = u128::from_str_radix(hex, 16) else {
      return Err(number_out_of_range_error());
    };
    if !negative || val == 0 {
      return visitor.visit_u128(val);
    }
    if val <= i128::MIN.unsigned_abs() {
      return visit_signed_int(val.wrapping_neg() as i128, visitor);
    }
    return Err(number_out_of_range_error());
  }

  let num_str = raw.strip_prefix('+').unwrap_or(raw);
  if let Ok(v) = num_str.parse::<u128>() {
    return visitor.visit_u128(v);
  }
  if is_decimal_integer(num_str) {
    if let Ok(v) = num_str.parse::<i128>() {
      // `-0` parses as `0i128` and loses the sign; visit `-0.0` to match serde_json
      if v == 0 && num_str.starts_with('-') {
        return visitor.visit_f64(-0.0);
      }
      return visit_signed_int(v, visitor);
    }
    return Err(number_out_of_range_error());
  }
  visit_number_slow(raw, visitor)
}

fn visit_f32<'de, V: Visitor<'de>>(raw: &str, visitor: V) -> Result<V::Value, ParseError> {
  if let Some((negative, hex)) = parse_hex_prefix(raw) {
    let value = match parse_hex_int(negative, hex)? {
      HexInt::Unsigned(v) => v as f32,
      HexInt::Signed(v) => v as f32,
    };
    return visitor.visit_f32(value);
  }

  let num_str = raw.strip_prefix('+').unwrap_or(raw);
  match num_str.parse::<f32>() {
    Ok(v) if v.is_finite() => visitor.visit_f32(v),
    _ => Err(number_out_of_range_error()),
  }
}

fn visit_signed_int<'de, V: Visitor<'de>>(v: i128, visitor: V) -> Result<V::Value, ParseError> {
  if let Ok(v) = i64::try_from(v) {
    visitor.visit_i64(v)
  } else {
    visitor.visit_i128(v)
  }
}

enum HexInt {
  Unsigned(u64),
  Signed(i64),
}

fn parse_hex_int(negative: bool, hex: &str) -> Result<HexInt, ParseError> {
  let Ok(val) = u64::from_str_radix(hex, 16) else {
    return Err(number_out_of_range_error());
  };
  if !negative || val == 0 {
    return Ok(HexInt::Unsigned(val));
  }
  if val <= i64::MIN.unsigned_abs() {
    Ok(HexInt::Signed(val.wrapping_neg() as i64))
  } else {
    Err(number_out_of_range_error())
  }
}

fn parse_hex_prefix(raw: &str) -> Option<(bool, &str)> {
  let (negative, unsigned) = if let Some(rest) = raw.strip_prefix('-') {
    (true, rest)
  } else if let Some(rest) = raw.strip_prefix('+') {
    (false, rest)
  } else {
    (false, raw)
  };
  let hex = unsigned.strip_prefix("0x").or_else(|| unsigned.strip_prefix("0X"))?;
  if hex.is_empty() {
    return None;
  }
  Some((negative, hex))
}

fn is_decimal_integer(s: &str) -> bool {
  let digits = s.strip_prefix('-').unwrap_or(s);
  !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Errors instead of silently changing the value's JSON type, which is what
/// visiting a non-finite float would do (ex. `serde_json::Value` turns those
/// into `null`).
fn number_out_of_range_error() -> ParseError {
  ParseError::custom_err("Number is out of range".to_string())
}

// array handling

/// Consumes remaining array elements and the closing `]` when a visitor
/// (e.g. for a tuple or zero-length array) stops reading before the end of the array.
#[cold]
#[inline(never)]
fn drain_array(parser: &mut JsoncParser, mut first: bool) -> Result<(), ParseError> {
  loop {
    let next_byte = if first {
      first = false;
      match parser.skip_trivia()? {
        Some(b']') => {
          parser.scanner.consume_byte();
          return Ok(());
        }
        Some(b) => Some(b),
        None => {
          return Err(
            parser
              .scanner
              .create_error_for_current_token(ParseErrorKind::UnterminatedArray),
          );
        }
      }
    } else {
      parser.scan_array_next_byte_after_element()?
    };
    match next_byte {
      None => return Ok(()),
      Some(b) => {
        deserialize_any_from_byte(parser, b, ::serde::de::IgnoredAny)?;
      }
    }
  }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum SeqState {
  BeforeFirst,
  AfterElement,
  Finished,
}

struct ScannerSeqAccess<'a, 'b> {
  parser: &'b mut JsoncParser<'a>,
  state: &'b Cell<SeqState>,
}

impl<'de, 'b> SeqAccess<'de> for ScannerSeqAccess<'de, 'b> {
  type Error = ParseError;

  fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Self::Error> {
    let next_byte = match self.state.get() {
      SeqState::BeforeFirst => match self.parser.skip_trivia()? {
        Some(b']') => {
          self.parser.scanner.consume_byte();
          self.state.set(SeqState::Finished);
          return Ok(None);
        }
        Some(b) => {
          self.state.set(SeqState::AfterElement);
          b
        }
        None => {
          return Err(
            self
              .parser
              .scanner
              .create_error_for_current_token(ParseErrorKind::UnterminatedArray),
          );
        }
      },
      SeqState::AfterElement => match self.parser.scan_array_next_byte_after_element()? {
        Some(b) => b,
        None => {
          self.state.set(SeqState::Finished);
          return Ok(None);
        }
      },
      SeqState::Finished => return Ok(None),
    };

    deserialize_value_at_byte(self.parser, next_byte, |p| seed.deserialize(p)).map(Some)
  }
}

// object handling

/// Consumes remaining object entries and the closing `}` when a visitor
/// stops reading before the end of the object.
#[cold]
#[inline(never)]
fn drain_object(parser: &mut JsoncParser, state: MapState) -> Result<(), ParseError> {
  let mut first = match state {
    MapState::BeforeFirst => true,
    MapState::PendingValue => {
      parser.scan_object_colon()?;
      <::serde::de::IgnoredAny as ::serde::Deserialize>::deserialize(&mut *parser)?;
      false
    }
    MapState::AfterEntry => false,
    MapState::Finished => return Ok(()),
  };

  loop {
    match parser.scan_object_entry(first)? {
      None => return Ok(()),
      Some(_) => {
        first = false;
        parser.scan_object_colon()?;
        <::serde::de::IgnoredAny as ::serde::Deserialize>::deserialize(&mut *parser)?;
      }
    }
  }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum MapState {
  BeforeFirst,
  PendingValue,
  AfterEntry,
  Finished,
}

struct ScannerMapAccess<'a, 'b> {
  parser: &'b mut JsoncParser<'a>,
  state: &'b Cell<MapState>,
}

impl<'de, 'b> MapAccess<'de> for ScannerMapAccess<'de, 'b> {
  type Error = ParseError;

  fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Self::Error> {
    let first = match self.state.get() {
      MapState::BeforeFirst => true,
      MapState::PendingValue => {
        self.parser.scan_object_colon()?;
        self.state.set(MapState::AfterEntry);
        <::serde::de::IgnoredAny as ::serde::Deserialize>::deserialize(&mut *self.parser)?;
        false
      }
      MapState::AfterEntry => false,
      MapState::Finished => return Ok(None),
    };
    let key = self.parser.scan_object_entry(first)?;

    match key {
      None => {
        self.state.set(MapState::Finished);
        Ok(None)
      }
      Some(key) => {
        self.state.set(MapState::PendingValue);
        // borrow the key from the source when it's clean, only allocating for
        // owned (escaped) keys — mirrors the value path's `Cow` keys
        seed
          .deserialize(MapKeyDeserializer(key.into_cow()))
          .map(Some)
          .map_err(|e| attach_current_token_pos(self.parser, e))
      }
    }
  }

  fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Self::Error> {
    if self.state.get() != MapState::PendingValue {
      return Err(
        self
          .parser
          .scanner
          .create_error_for_current_token(ParseErrorKind::Custom(
            "next_value_seed called before next_key_seed".to_string(),
          )),
      );
    }
    self.parser.scan_object_colon()?;
    self.state.set(MapState::AfterEntry);
    deserialize_value(self.parser, seed)
  }

  fn next_entry_seed<K: DeserializeSeed<'de>, V: DeserializeSeed<'de>>(
    &mut self,
    kseed: K,
    vseed: V,
  ) -> Result<Option<(K::Value, V::Value)>, Self::Error> {
    let first = match self.state.get() {
      MapState::BeforeFirst => true,
      MapState::PendingValue => {
        self.parser.scan_object_colon()?;
        self.state.set(MapState::AfterEntry);
        <::serde::de::IgnoredAny as ::serde::Deserialize>::deserialize(&mut *self.parser)?;
        false
      }
      MapState::AfterEntry => false,
      MapState::Finished => return Ok(None),
    };
    let Some(key) = self.parser.scan_object_entry(first)? else {
      self.state.set(MapState::Finished);
      return Ok(None);
    };
    self.state.set(MapState::PendingValue);
    let k = kseed
      .deserialize(MapKeyDeserializer(key.into_cow()))
      .map_err(|e| attach_current_token_pos(self.parser, e))?;
    self.parser.scan_object_colon()?;
    self.state.set(MapState::AfterEntry);
    let v = deserialize_value(self.parser, vseed)?;
    Ok(Some((k, v)))
  }
}

struct MapKeyDeserializer<'de>(Cow<'de, str>);

macro_rules! forward_int_key {
  ($($method:ident => $helper:ident),* $(,)?) => {
    $(
      fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        $helper(self.0.as_ref(), visitor)
      }
    )*
  };
}

macro_rules! deserialize_float_key {
  ($method:ident, $visit:ident, $ty:ty) => {
    fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
      let s = self.0.as_ref();
      if !is_valid_json_float(s) {
        return Err(::serde::de::Error::invalid_type(Unexpected::Str(s), &visitor));
      }
      match s.parse::<$ty>() {
        Ok(v) if v.is_finite() => visitor.$visit(v),
        _ => Err(number_out_of_range_error()),
      }
    }
  };
}

impl<'de> ::serde::Deserializer<'de> for MapKeyDeserializer<'de> {
  type Error = ParseError;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.0 {
      Cow::Borrowed(s) => visitor.visit_borrowed_str(s),
      Cow::Owned(s) => visitor.visit_string(s),
    }
  }

  fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.0.as_ref() {
      "true" => visitor.visit_bool(true),
      "false" => visitor.visit_bool(false),
      _ => Err(::serde::de::Error::invalid_type(Unexpected::Str(&self.0), &visitor)),
    }
  }

  forward_int_key! {
    deserialize_i8 => deserialize_int_key,
    deserialize_i16 => deserialize_int_key,
    deserialize_i32 => deserialize_int_key,
    deserialize_i64 => deserialize_int_key,
    deserialize_i128 => deserialize_i128_key,
    deserialize_u8 => deserialize_int_key,
    deserialize_u16 => deserialize_int_key,
    deserialize_u32 => deserialize_int_key,
    deserialize_u64 => deserialize_int_key,
    deserialize_u128 => deserialize_u128_key,
  }
  deserialize_float_key!(deserialize_f32, visit_f32, f32);
  deserialize_float_key!(deserialize_f64, visit_f64, f64);

  fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.0 {
      Cow::Borrowed(s) => visitor.visit_borrowed_bytes(s.as_bytes()),
      Cow::Owned(s) => visitor.visit_byte_buf(s.into_bytes()),
    }
  }

  fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    self.deserialize_bytes(visitor)
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    // map keys cannot be null; match serde_json by always visiting Some
    visitor.visit_some(self)
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_newtype_struct(self)
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_enum(UnitEnumAccess(self.0))
  }

  forward_to_deserialize_any! {
    char str string unit unit_struct
    seq tuple tuple_struct map struct identifier ignored_any
  }
}

enum IntKeyResult<T> {
  Value(T),
  InvalidSyntax,
  Overflow,
}

fn parse_json_int_key_u64(s: &str) -> IntKeyResult<(bool, u64)> {
  if s == "0" {
    return IntKeyResult::Value((false, 0));
  }
  let bytes = s.as_bytes();
  let (negative, digits) = if let Some(rest) = bytes.strip_prefix(b"-") {
    (true, rest)
  } else {
    (false, bytes)
  };
  let Some(&first @ b'1'..=b'9') = digits.first() else {
    return IntKeyResult::InvalidSyntax;
  };
  let mut value = (first - b'0') as u64;
  for (idx, &b) in digits[1..].iter().enumerate() {
    let d = b.wrapping_sub(b'0');
    if d > 9 {
      return IntKeyResult::InvalidSyntax;
    }
    match value.checked_mul(10).and_then(|v| v.checked_add(d as u64)) {
      Some(next) => value = next,
      None => {
        return if digits[idx + 2..].iter().all(|b| b.is_ascii_digit()) {
          IntKeyResult::Overflow
        } else {
          IntKeyResult::InvalidSyntax
        };
      }
    }
  }
  IntKeyResult::Value((negative, value))
}

fn parse_json_int_key_u128(s: &str) -> IntKeyResult<(bool, u128)> {
  if s == "0" {
    return IntKeyResult::Value((false, 0));
  }
  let bytes = s.as_bytes();
  let (negative, digits) = if let Some(rest) = bytes.strip_prefix(b"-") {
    (true, rest)
  } else {
    (false, bytes)
  };
  let Some(&first @ b'1'..=b'9') = digits.first() else {
    return IntKeyResult::InvalidSyntax;
  };
  let mut value = (first - b'0') as u128;
  for (idx, &b) in digits[1..].iter().enumerate() {
    let d = b.wrapping_sub(b'0');
    if d > 9 {
      return IntKeyResult::InvalidSyntax;
    }
    match value.checked_mul(10).and_then(|v| v.checked_add(d as u128)) {
      Some(next) => value = next,
      None => {
        return if digits[idx + 2..].iter().all(|b| b.is_ascii_digit()) {
          IntKeyResult::Overflow
        } else {
          IntKeyResult::InvalidSyntax
        };
      }
    }
  }
  IntKeyResult::Value((negative, value))
}

fn deserialize_int_key<'de, V: Visitor<'de>>(s: &str, visitor: V) -> Result<V::Value, ParseError> {
  match parse_json_int_key_u64(s) {
    IntKeyResult::InvalidSyntax => Err(::serde::de::Error::invalid_type(Unexpected::Str(s), &visitor)),
    IntKeyResult::Overflow => Err(number_out_of_range_error()),
    IntKeyResult::Value((false, v)) => visitor.visit_u64(v),
    IntKeyResult::Value((true, v)) => {
      if v <= i64::MIN.unsigned_abs() {
        visitor.visit_i64(v.wrapping_neg() as i64)
      } else {
        Err(number_out_of_range_error())
      }
    }
  }
}

fn deserialize_i128_key<'de, V: Visitor<'de>>(s: &str, visitor: V) -> Result<V::Value, ParseError> {
  match parse_json_int_key_u128(s) {
    IntKeyResult::InvalidSyntax => Err(::serde::de::Error::invalid_type(Unexpected::Str(s), &visitor)),
    IntKeyResult::Overflow => Err(number_out_of_range_error()),
    IntKeyResult::Value((false, v)) => {
      if let Ok(v) = i128::try_from(v) {
        visitor.visit_i128(v)
      } else {
        visitor.visit_u128(v)
      }
    }
    IntKeyResult::Value((true, v)) => {
      if v <= i128::MIN.unsigned_abs() {
        visitor.visit_i128(v.wrapping_neg() as i128)
      } else {
        Err(number_out_of_range_error())
      }
    }
  }
}

fn deserialize_u128_key<'de, V: Visitor<'de>>(s: &str, visitor: V) -> Result<V::Value, ParseError> {
  match parse_json_int_key_u128(s) {
    IntKeyResult::InvalidSyntax => Err(::serde::de::Error::invalid_type(Unexpected::Str(s), &visitor)),
    IntKeyResult::Overflow => Err(number_out_of_range_error()),
    IntKeyResult::Value((false, v)) => visitor.visit_u128(v),
    IntKeyResult::Value((true, v)) => {
      if v <= i128::MIN.unsigned_abs() {
        visit_signed_int(v.wrapping_neg() as i128, visitor)
      } else {
        Err(number_out_of_range_error())
      }
    }
  }
}

fn is_valid_json_float(s: &str) -> bool {
  let bytes = s.as_bytes();
  let mut i = usize::from(bytes.first() == Some(&b'-'));
  match bytes.get(i) {
    Some(b'0') => i += 1,
    Some(b'1'..=b'9') => {
      i += 1;
      while matches!(bytes.get(i), Some(b'0'..=b'9')) {
        i += 1;
      }
    }
    _ => return false,
  }
  if bytes.get(i) == Some(&b'.') {
    i += 1;
    if !matches!(bytes.get(i), Some(b'0'..=b'9')) {
      return false;
    }
    while matches!(bytes.get(i), Some(b'0'..=b'9')) {
      i += 1;
    }
  }
  if matches!(bytes.get(i), Some(b'e' | b'E')) {
    i += 1;
    if matches!(bytes.get(i), Some(b'+' | b'-')) {
      i += 1;
    }
    if !matches!(bytes.get(i), Some(b'0'..=b'9')) {
      return false;
    }
    while matches!(bytes.get(i), Some(b'0'..=b'9')) {
      i += 1;
    }
  }
  i == bytes.len()
}

// enum handling

struct UnitEnumAccess<'de>(Cow<'de, str>);

impl<'de> EnumAccess<'de> for UnitEnumAccess<'de> {
  type Error = ParseError;
  type Variant = UnitOnlyVariantAccess;

  fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Self::Variant), Self::Error> {
    seed
      .deserialize(UnitVariantStrDeserializer(self.0))
      .map(|v| (v, UnitOnlyVariantAccess))
  }
}

/// Deserializes a string-form or map-key enum variant tag without coercing strings to primitives.
struct UnitVariantStrDeserializer<'de>(Cow<'de, str>);

impl<'de> ::serde::Deserializer<'de> for UnitVariantStrDeserializer<'de> {
  type Error = ParseError;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.0 {
      Cow::Borrowed(s) => visitor.visit_borrowed_str(s),
      Cow::Owned(s) => visitor.visit_string(s),
    }
  }

  fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.0 {
      Cow::Borrowed(s) => visitor.visit_borrowed_bytes(s.as_bytes()),
      Cow::Owned(s) => visitor.visit_byte_buf(s.into_bytes()),
    }
  }

  fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    self.deserialize_bytes(visitor)
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    visitor.visit_some(self)
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_newtype_struct(self)
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_enum(UnitEnumAccess(self.0))
  }

  forward_to_deserialize_any! {
    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64
    char str string unit unit_struct
    seq tuple tuple_struct map struct identifier ignored_any
  }
}

struct UnitOnlyVariantAccess;

impl<'de> VariantAccess<'de> for UnitOnlyVariantAccess {
  type Error = ParseError;

  fn unit_variant(self) -> Result<(), Self::Error> {
    Ok(())
  }

  fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, _seed: T) -> Result<T::Value, Self::Error> {
    Err(::serde::de::Error::invalid_type(
      Unexpected::UnitVariant,
      &"newtype variant",
    ))
  }

  fn tuple_variant<V: Visitor<'de>>(self, _len: usize, _visitor: V) -> Result<V::Value, Self::Error> {
    Err(::serde::de::Error::invalid_type(
      Unexpected::UnitVariant,
      &"tuple variant",
    ))
  }

  fn struct_variant<V: Visitor<'de>>(
    self,
    _fields: &'static [&'static str],
    _visitor: V,
  ) -> Result<V::Value, Self::Error> {
    Err(::serde::de::Error::invalid_type(
      Unexpected::UnitVariant,
      &"struct variant",
    ))
  }
}

fn deserialize_enum_object<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  visitor: V,
) -> Result<V::Value, ParseError> {
  let key = match parser.scan_object_entry(true)? {
    Some(key) => key,
    None => {
      return Err(
        parser
          .scanner
          .create_error_for_current_token(ParseErrorKind::Custom("expected a key for enum variant".to_string())),
      );
    }
  };
  let variant_range = Range::new(parser.scanner.token_start(), parser.scanner.token_end());
  parser.scan_object_colon()?;

  let value_consumed = Cell::new(false);
  let value = visitor.visit_enum(ObjectEnumAccess {
    parser,
    variant: key.into_cow(),
    variant_range,
    value_consumed: &value_consumed,
  })?;

  if !value_consumed.get() {
    <::serde::de::IgnoredAny as ::serde::Deserialize>::deserialize(&mut *parser)?;
  }

  match parser.scan_object_entry(false)? {
    None => Ok(value),
    Some(_) => Err(
      parser
        .scanner
        .create_error_for_current_token(ParseErrorKind::Custom("unexpected extra property in enum".to_string())),
    ),
  }
}

struct ObjectEnumAccess<'a, 'b> {
  parser: &'b mut JsoncParser<'a>,
  variant: Cow<'a, str>,
  variant_range: Range,
  value_consumed: &'b Cell<bool>,
}

impl<'de, 'b> EnumAccess<'de> for ObjectEnumAccess<'de, 'b> {
  type Error = ParseError;
  type Variant = ObjectVariantAccess<'de, 'b>;

  fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Self::Variant), Self::Error> {
    let text = self.parser.text;
    let variant = seed
      .deserialize(MapKeyDeserializer(self.variant))
      .map_err(|e| e.with_position(self.variant_range, text))?;
    Ok((
      variant,
      ObjectVariantAccess {
        parser: self.parser,
        value_consumed: self.value_consumed,
      },
    ))
  }
}

struct ObjectVariantAccess<'a, 'b> {
  parser: &'b mut JsoncParser<'a>,
  value_consumed: &'b Cell<bool>,
}

impl<'de, 'b> VariantAccess<'de> for ObjectVariantAccess<'de, 'b> {
  type Error = ParseError;

  fn unit_variant(self) -> Result<(), Self::Error> {
    self.value_consumed.set(true);
    deserialize_value(self.parser, PhantomData::<()>)
  }

  fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Self::Error> {
    self.value_consumed.set(true);
    deserialize_value(self.parser, seed)
  }

  fn tuple_variant<V: Visitor<'de>>(self, _len: usize, visitor: V) -> Result<V::Value, Self::Error> {
    self.value_consumed.set(true);
    match self.parser.skip_trivia()? {
      Some(b'[') => {
        self.parser.scanner.consume_byte();
        deserialize_seq_body(self.parser, visitor)
      }
      other => {
        let token = match other {
          Some(b) => Some(self.parser.scanner.scan_token_from_byte(b)?),
          None => None,
        };
        Err(unexpected_or_expected_error(
          self.parser,
          token,
          "expected an array for tuple variant",
        ))
      }
    }
  }

  fn struct_variant<V: Visitor<'de>>(
    self,
    _fields: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    self.value_consumed.set(true);
    match self.parser.skip_trivia()? {
      Some(b'{') => {
        self.parser.scanner.consume_byte();
        deserialize_map_body(self.parser, visitor)
      }
      other => {
        let token = match other {
          Some(b) => Some(self.parser.scanner.scan_token_from_byte(b)?),
          None => None,
        };
        Err(unexpected_or_expected_error(
          self.parser,
          token,
          "expected an object for struct variant",
        ))
      }
    }
  }
}

#[cold]
#[inline(never)]
fn unexpected_eof_error(parser: &JsoncParser) -> ParseError {
  parser
    .scanner
    .create_error_for_current_token(ParseErrorKind::Custom("unexpected end of input".to_string()))
}

#[cold]
#[inline(never)]
fn attach_current_token_pos(parser: &JsoncParser, err: ParseError) -> ParseError {
  err.with_position(
    Range::new(parser.scanner.token_start(), parser.scanner.token_end()),
    parser.text,
  )
}

#[cold]
#[inline(never)]
fn attach_range_pos(parser: &JsoncParser, range: Range, err: ParseError) -> ParseError {
  err.with_position(range, parser.text)
}

fn unexpected_or_expected_error(parser: &JsoncParser, token: Option<Token>, expected_msg: &str) -> ParseError {
  match token {
    Some(token) if token.is_value_start() => parser
      .scanner
      .create_error_for_current_token(ParseErrorKind::Custom(expected_msg.to_string())),
    Some(other) => parser.unexpected_token_error(&other),
    None => parser
      .scanner
      .create_error_for_current_token(ParseErrorKind::Custom("unexpected end of input".to_string())),
  }
}

#[cfg(test)]
mod tests {
  use std::collections::HashMap;
  use std::num::Saturating;
  use std::str::FromStr;

  use pretty_assertions::assert_eq;
  use serde_json::Value as SerdeValue;

  use super::*;

  #[test]
  fn it_should_error_when_has_error() {
    assert_has_error(
      "[][]",
      "Text cannot contain more than one JSON value on line 1 column 3",
    );
  }

  fn assert_has_error(text: &str, message: &str) {
    let result = parse_to_serde_value::<SerdeValue>(text, &Default::default());
    match result {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), message),
    }
  }

  #[test]
  fn it_should_parse_to_serde_value() {
    let result = parse_to_serde_value::<SerdeValue>(
      r#"{ "a": { "a1": 5 }, "b": [0.3e+025], "c": "c1", "d": true, "e": false, "f": null }"#,
      &Default::default(),
    )
    .unwrap();

    let mut expected_value = serde_json::map::Map::new();
    expected_value.insert("a".to_string(), {
      let mut inner_obj = serde_json::map::Map::new();
      inner_obj.insert(
        "a1".to_string(),
        SerdeValue::Number(serde_json::Number::from_str("5").unwrap()),
      );
      SerdeValue::Object(inner_obj)
    });
    expected_value.insert("b".to_string(), {
      let inner_array = vec![SerdeValue::Number(serde_json::Number::from_str("0.3e+025").unwrap())];
      SerdeValue::Array(inner_array)
    });
    expected_value.insert("c".to_string(), SerdeValue::String("c1".to_string()));
    expected_value.insert("d".to_string(), SerdeValue::Bool(true));
    expected_value.insert("e".to_string(), SerdeValue::Bool(false));
    expected_value.insert("f".to_string(), SerdeValue::Null);

    assert_eq!(result, SerdeValue::Object(expected_value));
  }

  #[test]
  fn it_should_parse_hexadecimal_numbers_to_decimal() {
    let result = parse_to_serde_value::<SerdeValue>(
      r#"{
        "hex1": 0x7DF,
        "hex2": 0xFF,
        "hex3": 0x10
      }"#,
      &Default::default(),
    )
    .unwrap();

    let mut expected_value = serde_json::map::Map::new();
    expected_value.insert("hex1".to_string(), SerdeValue::Number(serde_json::Number::from(2015)));
    expected_value.insert("hex2".to_string(), SerdeValue::Number(serde_json::Number::from(255)));
    expected_value.insert("hex3".to_string(), SerdeValue::Number(serde_json::Number::from(16)));

    assert_eq!(result, SerdeValue::Object(expected_value));
  }

  #[test]
  fn it_should_parse_keywords_as_loose_property_names() {
    let result = parse_to_serde_value::<SerdeValue>(
      r#"{ true: 1, false: 2 null: 3, true_count: 4, false_flag: 5, null_value: 6 }"#,
      &Default::default(),
    )
    .unwrap();
    assert_eq!(
      result,
      serde_json::json!({
        "true": 1,
        "false": 2,
        "null": 3,
        "true_count": 4,
        "false_flag": 5,
        "null_value": 6,
      })
    );
    assert_has_strict_error(
      r#"{ null: 1 }"#,
      "Expected string for object property on line 1 column 3",
    );
    assert_has_strict_error(
      r#"{ true_count: 1 }"#,
      "Expected string for object property on line 1 column 3",
    );
    assert_has_strict_error(r#"{ "a": 1 true: 2 }"#, "Expected comma on line 1 column 9");
  }

  #[test]
  fn it_should_parse_unary_plus_numbers() {
    let result = parse_to_serde_value::<SerdeValue>(
      r#"{
        "pos1": +42,
        "pos2": +0.5,
        "pos3": +1e10
      }"#,
      &Default::default(),
    )
    .unwrap();

    let mut expected_value = serde_json::map::Map::new();
    expected_value.insert("pos1".to_string(), SerdeValue::Number(serde_json::Number::from(42)));
    expected_value.insert(
      "pos2".to_string(),
      SerdeValue::Number(serde_json::Number::from_str("0.5").unwrap()),
    );
    expected_value.insert(
      "pos3".to_string(),
      SerdeValue::Number(serde_json::Number::from_str("1e10").unwrap()),
    );

    assert_eq!(result, SerdeValue::Object(expected_value));
  }

  #[test]
  fn it_should_parse_bare_decimal_point_numbers() {
    let result = parse_to_serde_value::<SerdeValue>(r#"[.5, -.5, 5., 5.e3]"#, &Default::default()).unwrap();
    assert_eq!(result, serde_json::json!([0.5, -0.5, 5.0, 5000.0]));
    assert!(result[2].is_f64());
  }

  #[test]
  fn it_should_parse_negative_zero() {
    let options = ParseOptions::default();

    let val_f64: f64 = parse_to_serde_value("-0", &options).unwrap();
    assert_eq!(val_f64, 0.0);
    assert!(val_f64.is_sign_negative());
    let sj_f64: f64 = serde_json::from_str("-0").unwrap();
    assert!(sj_f64.is_sign_negative());

    let val_f32: f32 = parse_to_serde_value("-0", &options).unwrap();
    assert_eq!(val_f32, 0.0);
    assert!(val_f32.is_sign_negative());
    let sj_f32: f32 = serde_json::from_str("-0").unwrap();
    assert!(sj_f32.is_sign_negative());

    let val: SerdeValue = parse_to_serde_value("-0", &options).unwrap();
    let sj_val: SerdeValue = serde_json::from_str("-0").unwrap();
    assert!(val.is_f64());
    assert!(!val.is_i64());
    assert!(!val.is_u64());
    assert!(val.as_f64().unwrap().is_sign_negative());
    assert_eq!(val, sj_val);
    assert_eq!(val.to_string(), sj_val.to_string());

    let strict_val: SerdeValue = parse_to_serde_value_strict("-0").unwrap();
    assert!(strict_val.is_f64());
    assert!(strict_val.as_f64().unwrap().is_sign_negative());
    let strict_f64: f64 = parse_to_serde_value_strict("-0").unwrap();
    assert!(strict_f64.is_sign_negative());

    let arr: Vec<f64> = parse_to_serde_value("[-0, 0]", &options).unwrap();
    assert!(arr[0].is_sign_negative());
    assert!(arr[1].is_sign_positive());

    let opt: Option<f64> = parse_to_serde_value("-0", &options).unwrap();
    assert!(opt.unwrap().is_sign_negative());

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct WithIgnored {
      kept: f64,
    }
    let obj: WithIgnored = parse_to_serde_value(r#"{ "kept": -0, "ignored": -0 }"#, &options).unwrap();
    assert!(obj.kept.is_sign_negative());

    // serde_json rejects `-0` for 8..64-bit ints and u128 (and from_value rejects i128 too)
    assert!(serde_json::from_str::<i8>("-0").is_err());
    assert!(serde_json::from_str::<i16>("-0").is_err());
    assert!(serde_json::from_str::<i32>("-0").is_err());
    assert!(serde_json::from_str::<i64>("-0").is_err());
    assert!(serde_json::from_str::<u8>("-0").is_err());
    assert!(serde_json::from_str::<u16>("-0").is_err());
    assert!(serde_json::from_str::<u32>("-0").is_err());
    assert!(serde_json::from_str::<u64>("-0").is_err());
    assert!(serde_json::from_str::<u128>("-0").is_err());
    assert!(serde_json::from_value::<i128>(sj_val).is_err());

    for err in [
      parse_to_serde_value::<i8>("-0", &options).unwrap_err(),
      parse_to_serde_value::<i16>("-0", &options).unwrap_err(),
      parse_to_serde_value::<i32>("-0", &options).unwrap_err(),
      parse_to_serde_value::<i64>("-0", &options).unwrap_err(),
      parse_to_serde_value::<i128>("-0", &options).unwrap_err(),
      parse_to_serde_value::<u8>("-0", &options).unwrap_err(),
      parse_to_serde_value::<u16>("-0", &options).unwrap_err(),
      parse_to_serde_value::<u32>("-0", &options).unwrap_err(),
      parse_to_serde_value::<u64>("-0", &options).unwrap_err(),
      parse_to_serde_value::<u128>("-0", &options).unwrap_err(),
    ] {
      assert_eq!(err.range(), Range::new(0, 2));
      assert_eq!(err.line_display(), 1);
      assert_eq!(err.column_display(), 1);
      assert!(err.to_string().contains("invalid type"), "got: {}", err);
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct IntField {
      v: i64,
    }
    let err = parse_to_serde_value::<IntField>("{\n  \"v\": -0\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(9, 11));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 8);
    assert!(err.to_string().contains("invalid type"), "got: {}", err);
  }

  #[test]
  fn it_should_parse_all_forms_of_zero_consistently() {
    let options = ParseOptions::default();

    let assert_neg_zero_value = |v: &SerdeValue, raw: &str| {
      assert!(v.is_f64(), "expected f64 for {raw}, got {v:?}");
      assert!(!v.is_i64(), "expected !is_i64 for {raw}, got {v:?}");
      assert!(!v.is_u64(), "expected !is_u64 for {raw}, got {v:?}");
      let f = v.as_f64().unwrap();
      assert_eq!(f, 0.0, "expected 0.0 for {raw}");
      assert!(f.is_sign_negative(), "expected -0.0 for {raw}");
    };

    let assert_pos_float_zero_value = |v: &SerdeValue, raw: &str| {
      assert!(v.is_f64(), "expected f64 for {raw}, got {v:?}");
      assert!(!v.is_i64(), "expected !is_i64 for {raw}, got {v:?}");
      assert!(!v.is_u64(), "expected !is_u64 for {raw}, got {v:?}");
      let f = v.as_f64().unwrap();
      assert_eq!(f, 0.0, "expected 0.0 for {raw}");
      assert!(f.is_sign_positive(), "expected +0.0 for {raw}");
    };

    let assert_int_zero_value = |v: &SerdeValue, raw: &str| {
      assert!(v.is_i64(), "expected is_i64 for {raw}, got {v:?}");
      assert!(v.is_u64(), "expected is_u64 for {raw}, got {v:?}");
      assert!(!v.is_f64(), "expected !is_f64 for {raw}, got {v:?}");
      assert_eq!(v.as_i64(), Some(0), "expected 0 for {raw}");
    };

    for raw in [
      "-0", "-0.0", "-0.", "-.0", "-0e0", "-0E0", "-0e+0", "-0e-0", "-0.0e0", "-0.e0", "-.0e0",
    ] {
      let val: SerdeValue = parse_to_serde_value(raw, &options).unwrap();
      assert_neg_zero_value(&val, raw);

      let f64_val: f64 = parse_to_serde_value(raw, &options).unwrap();
      assert_eq!(f64_val, 0.0);
      assert!(f64_val.is_sign_negative(), "expected -0.0f64 for {raw}");

      let f32_val: f32 = parse_to_serde_value(raw, &options).unwrap();
      assert_eq!(f32_val, 0.0);
      assert!(f32_val.is_sign_negative(), "expected -0.0f32 for {raw}");

      assert!(parse_to_serde_value::<i64>(raw, &options).is_err(), "{raw}");
      assert!(parse_to_serde_value::<u64>(raw, &options).is_err(), "{raw}");
      assert!(parse_to_serde_value::<i128>(raw, &options).is_err(), "{raw}");
      assert!(parse_to_serde_value::<u128>(raw, &options).is_err(), "{raw}");

      if let Ok(sj_val) = serde_json::from_str::<SerdeValue>(raw) {
        assert_neg_zero_value(&sj_val, raw);
        assert_eq!(val, sj_val, "{raw}");
      }

      #[cfg(feature = "serde_json")]
      {
        let ast = crate::parse_to_ast(raw, &Default::default(), &options).unwrap();
        let ast_val: SerdeValue = ast.value.unwrap().into();
        assert_neg_zero_value(&ast_val, raw);
        assert_eq!(val, ast_val, "{raw}");
      }

      #[cfg(all(feature = "cst", feature = "serde_json"))]
      {
        let cst = crate::cst::CstRootNode::parse(raw, &options).unwrap();
        let cst_val = cst.to_serde_value().unwrap();
        assert_neg_zero_value(&cst_val, raw);
        assert_eq!(val, cst_val, "{raw}");
      }
    }

    for raw in ["0.0", "+0.0", "0.", "+0.", ".0", "+.0", "0e0", "+0e0"] {
      let val: SerdeValue = parse_to_serde_value(raw, &options).unwrap();
      assert_pos_float_zero_value(&val, raw);

      let f64_val: f64 = parse_to_serde_value(raw, &options).unwrap();
      assert_eq!(f64_val, 0.0);
      assert!(f64_val.is_sign_positive(), "expected +0.0f64 for {raw}");

      let f32_val: f32 = parse_to_serde_value(raw, &options).unwrap();
      assert_eq!(f32_val, 0.0);
      assert!(f32_val.is_sign_positive(), "expected +0.0f32 for {raw}");

      assert!(parse_to_serde_value::<i64>(raw, &options).is_err(), "{raw}");
      assert!(parse_to_serde_value::<u64>(raw, &options).is_err(), "{raw}");
      assert!(parse_to_serde_value::<i128>(raw, &options).is_err(), "{raw}");
      assert!(parse_to_serde_value::<u128>(raw, &options).is_err(), "{raw}");

      #[cfg(feature = "serde_json")]
      {
        let ast = crate::parse_to_ast(raw, &Default::default(), &options).unwrap();
        let ast_val: SerdeValue = ast.value.unwrap().into();
        assert_pos_float_zero_value(&ast_val, raw);
        assert_eq!(val, ast_val, "{raw}");
      }

      #[cfg(all(feature = "cst", feature = "serde_json"))]
      {
        let cst = crate::cst::CstRootNode::parse(raw, &options).unwrap();
        let cst_val = cst.to_serde_value().unwrap();
        assert_pos_float_zero_value(&cst_val, raw);
        assert_eq!(val, cst_val, "{raw}");
      }
    }

    // hex `-0x0` stays integer `0` to match AST and CST
    for raw in ["0", "+0", "0x0", "+0x0", "-0x0", "-0X0", "-0x00"] {
      let val: SerdeValue = parse_to_serde_value(raw, &options).unwrap();
      assert_int_zero_value(&val, raw);

      let f64_val: f64 = parse_to_serde_value(raw, &options).unwrap();
      assert_eq!(f64_val, 0.0);
      assert!(f64_val.is_sign_positive(), "expected +0.0f64 for {raw}");

      let f32_val: f32 = parse_to_serde_value(raw, &options).unwrap();
      assert_eq!(f32_val, 0.0);
      assert!(f32_val.is_sign_positive(), "expected +0.0f32 for {raw}");

      assert_eq!(parse_to_serde_value::<i64>(raw, &options).unwrap(), 0);
      assert_eq!(parse_to_serde_value::<i32>(raw, &options).unwrap(), 0);
      assert_eq!(parse_to_serde_value::<u64>(raw, &options).unwrap(), 0);
      assert_eq!(parse_to_serde_value::<u32>(raw, &options).unwrap(), 0);
      assert_eq!(parse_to_serde_value::<i128>(raw, &options).unwrap(), 0);
      assert_eq!(parse_to_serde_value::<u128>(raw, &options).unwrap(), 0);

      #[cfg(feature = "serde_json")]
      {
        let ast = crate::parse_to_ast(raw, &Default::default(), &options).unwrap();
        let ast_val: SerdeValue = ast.value.unwrap().into();
        assert_int_zero_value(&ast_val, raw);
        assert_eq!(val, ast_val, "{raw}");
      }

      #[cfg(all(feature = "cst", feature = "serde_json"))]
      {
        let cst = crate::cst::CstRootNode::parse(raw, &options).unwrap();
        let cst_val = cst.to_serde_value().unwrap();
        assert_int_zero_value(&cst_val, raw);
        assert_eq!(val, cst_val, "{raw}");
      }
    }
  }

  #[test]
  fn it_should_error_for_non_finite_numbers() {
    // serde_json has no representation for these
    assert_has_error(r#"{ "a": Infinity }"#, "Number is out of range on line 1 column 8");
    assert_has_error("[-Infinity]", "Number is out of range on line 1 column 2");
    assert_has_error("NaN", "Number is out of range on line 1 column 1");
    let value = parse_to_serde_value::<f64>("-Infinity", &Default::default());
    assert!(value.is_err());
  }

  #[test]
  fn it_should_error_when_number_is_out_of_f64_range() {
    assert_has_error(r#"{ "amount": 1e400 }"#, "Number is out of range on line 1 column 13");
    assert_has_error("[-1e400]", "Number is out of range on line 1 column 2");
    assert_has_error("1.7976931348623159e308", "Number is out of range on line 1 column 1");

    // deserializing to a float should error as well instead of resolving to infinity
    let err = parse_to_serde_value::<f64>("1e400", &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 1 column 1");

    // the number being out of range still errors when the value is ignored
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Amount {
      amount: u32,
    }
    let err = parse_to_serde_value::<Amount>(r#"{ "amount": 1, "other": 1e400 }"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 1 column 25");

    // numbers that underflow are fine
    let result = parse_to_serde_value::<f64>("1e-400", &Default::default()).unwrap();
    assert_eq!(result, 0.0);
    let result = parse_to_serde_value::<f64>("-1e-400", &Default::default()).unwrap();
    assert_eq!(result, -0.0);
    assert!(result.is_sign_negative());

    // the largest finite f64 is fine
    let result = parse_to_serde_value::<f64>("1.7976931348623157e308", &Default::default()).unwrap();
    assert_eq!(result, f64::MAX);
  }

  #[test]
  fn it_should_error_when_hexadecimal_number_is_out_of_range() {
    assert_has_error(
      r#"{ "value": 0xFFFFFFFFFFFFFFFFFF }"#,
      "Number is out of range on line 1 column 12",
    );
    assert_has_error("-0x8000000000000001", "Number is out of range on line 1 column 1");

    // hexadecimal numbers that don't fit in an i64, but fit in a u64
    let result = parse_to_serde_value::<u64>("0x8000000000000000", &Default::default()).unwrap();
    assert_eq!(result, 9223372036854775808);

    // i64::MIN
    let result = parse_to_serde_value::<i64>("-0x8000000000000000", &Default::default()).unwrap();
    assert_eq!(result, i64::MIN);
  }

  #[test]
  fn it_should_deserialize_u128() {
    let options = ParseOptions::default();

    for (raw, expected) in [
      ("0", 0u128),
      ("+0", 0),
      ("-0x0", 0),
      ("-0X0", 0),
      ("-0x00", 0),
      ("18446744073709551615", u64::MAX as u128),
      ("18446744073709551616", u64::MAX as u128 + 1),
      ("+18446744073709551616", u64::MAX as u128 + 1),
      ("340282366920938463463374607431768211455", u128::MAX),
      ("+340282366920938463463374607431768211455", u128::MAX),
      ("0x10000000000000000", u64::MAX as u128 + 1),
      ("+0x10000000000000000", u64::MAX as u128 + 1),
      ("0xffffffffffffffffffffffffffffffff", u128::MAX),
      ("0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF", u128::MAX),
      ("0XFfFfFfFfFfFfFfFfFfFfFfFfFfFfFfFf", u128::MAX),
      ("0x0000000000000000000000000000000000000001", 1),
    ] {
      assert_eq!(parse_to_serde_value::<u128>(raw, &options).unwrap(), expected, "{raw}");
    }

    assert_eq!(
      parse_to_serde_value_strict::<u128>("340282366920938463463374607431768211455").unwrap(),
      u128::MAX
    );
    assert!(matches!(
      parse_to_serde_value_strict::<u128>("0x10000000000000000")
        .unwrap_err()
        .kind(),
      ParseErrorKind::HexadecimalNumbersNotAllowed
    ));
    assert!(matches!(
      parse_to_serde_value_strict::<u128>("+18446744073709551616")
        .unwrap_err()
        .kind(),
      ParseErrorKind::UnaryPlusNumbersNotAllowed
    ));

    for raw in [
      "340282366920938463463374607431768211456",
      "+340282366920938463463374607431768211456",
      "0x100000000000000000000000000000000",
      "-170141183460469231731687303715884105729",
      "-0x80000000000000000000000000000001",
      "-0x100000000000000000000000000000000",
      "Infinity",
      "-Infinity",
      "NaN",
      "1e400",
    ] {
      let err = parse_to_serde_value::<u128>(raw, &options).unwrap_err();
      assert_eq!(err.to_string(), "Number is out of range on line 1 column 1", "{raw}");
      assert_eq!(err.range(), Range::new(0, raw.len()), "{raw}");
    }

    for raw in ["-1", "-0x1"] {
      let err = parse_to_serde_value::<u128>(raw, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(0, raw.len()), "{raw}");
      assert!(err.to_string().contains("invalid value"), "raw: {raw}, got: {err}");
      assert!(err.to_string().contains("expected u128"), "raw: {raw}, got: {err}");
    }

    for raw in [
      "-9223372036854775809",
      "-170141183460469231731687303715884105728",
      "-0x8000000000000001",
      "-0x80000000000000000000000000000000",
    ] {
      let err = parse_to_serde_value::<u128>(raw, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(0, raw.len()), "{raw}");
      assert!(err.to_string().contains("expected u128"), "raw: {raw}, got: {err}");
      assert!(!err.to_string().contains("floating point"), "raw: {raw}, got: {err}");
    }

    for raw in ["-0", "1.5", "340282366920938463463374607431768211456.5", "1e5"] {
      let err = parse_to_serde_value::<u128>(raw, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(0, raw.len()), "{raw}");
      assert!(
        err.to_string().contains("invalid type: floating point"),
        "raw: {raw}, got: {err}"
      );
    }

    for raw in [r#""str""#, "true", "null", "{}", "[]", ""] {
      let err = parse_to_serde_value::<u128>(raw, &options).unwrap_err();
      assert_eq!(err.line_display(), 1, "{raw}");
      assert_eq!(err.column_display(), 1, "{raw}");
      assert!(err.to_string().contains("invalid type"), "raw: {raw}, got: {err}");
    }

    assert_eq!(parse_to_serde_value::<Option<u128>>("", &options).unwrap(), None);
    let err = parse_to_serde_value::<u128>("18446744073709551616 1", &options).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::MultipleRootJsonValues));
    assert_eq!(err.column_display(), 22);
  }

  #[test]
  fn it_should_deserialize_i128() {
    let options = ParseOptions::default();

    for (raw, expected) in [
      ("0", 0i128),
      ("+0", 0),
      ("-0x0", 0),
      ("-0X0", 0),
      ("-0x00", 0),
      ("-9223372036854775808", i64::MIN as i128),
      ("-9223372036854775809", i64::MIN as i128 - 1),
      ("-170141183460469231731687303715884105728", i128::MIN),
      ("170141183460469231731687303715884105727", i128::MAX),
      ("+170141183460469231731687303715884105727", i128::MAX),
      ("-0x8000000000000001", i64::MIN as i128 - 1),
      ("-0x80000000000000000000000000000000", i128::MIN),
      ("-0X80000000000000000000000000000000", i128::MIN),
      ("0x7fffffffffffffffffffffffffffffff", i128::MAX),
      ("0X7fFfFfFfFfFfFfFfFfFfFfFfFfFfFfFf", i128::MAX),
      ("+0x7fffffffffffffffffffffffffffffff", i128::MAX),
      ("0x0000000000000000000000000000000000000001", 1),
    ] {
      assert_eq!(parse_to_serde_value::<i128>(raw, &options).unwrap(), expected, "{raw}");
    }

    assert_eq!(
      parse_to_serde_value_strict::<i128>("-170141183460469231731687303715884105728").unwrap(),
      i128::MIN
    );
    assert_eq!(
      parse_to_serde_value_strict::<i128>("170141183460469231731687303715884105727").unwrap(),
      i128::MAX
    );

    for raw in [
      "170141183460469231731687303715884105728",
      "+170141183460469231731687303715884105728",
      "-170141183460469231731687303715884105729",
      "0x80000000000000000000000000000000",
      "-0x80000000000000000000000000000001",
      "0x100000000000000000000000000000000",
      "Infinity",
      "-Infinity",
      "NaN",
      "1e400",
    ] {
      let err = parse_to_serde_value::<i128>(raw, &options).unwrap_err();
      assert_eq!(err.to_string(), "Number is out of range on line 1 column 1", "{raw}");
      assert_eq!(err.range(), Range::new(0, raw.len()), "{raw}");
    }

    for raw in ["-0", "1.5", "170141183460469231731687303715884105728.5", "1e5"] {
      let err = parse_to_serde_value::<i128>(raw, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(0, raw.len()), "{raw}");
      assert!(
        err.to_string().contains("invalid type: floating point"),
        "raw: {raw}, got: {err}"
      );
    }

    for raw in [r#""str""#, "true", "null", "{}", "[]", ""] {
      let err = parse_to_serde_value::<i128>(raw, &options).unwrap_err();
      assert_eq!(err.line_display(), 1, "{raw}");
      assert_eq!(err.column_display(), 1, "{raw}");
      assert!(err.to_string().contains("invalid type"), "raw: {raw}, got: {err}");
    }

    assert_eq!(parse_to_serde_value::<Option<i128>>("", &options).unwrap(), None);
  }

  #[test]
  fn it_should_deserialize_128bit_integers_in_containers_and_report_error_positions() {
    let options = ParseOptions::default();

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Record {
      signed: i128,
      unsigned: u128,
      opt_signed: Option<i128>,
      opt_unsigned: Option<u128>,
    }

    let record: Record = parse_to_serde_value(
      r#"{
        "signed": -170141183460469231731687303715884105728,
        "unsigned": 340282366920938463463374607431768211455,
        "opt_signed": 170141183460469231731687303715884105727,
        "opt_unsigned": null
      }"#,
      &options,
    )
    .unwrap();
    assert_eq!(
      record,
      Record {
        signed: i128::MIN,
        unsigned: u128::MAX,
        opt_signed: Some(i128::MAX),
        opt_unsigned: None,
      }
    );

    let signed_vec: Vec<i128> = parse_to_serde_value(
      "[-170141183460469231731687303715884105728, 0, 170141183460469231731687303715884105727]",
      &options,
    )
    .unwrap();
    assert_eq!(signed_vec, vec![i128::MIN, 0, i128::MAX]);

    let unsigned_vec: Vec<u128> = parse_to_serde_value(
      "[0, 18446744073709551616, 340282366920938463463374607431768211455]",
      &options,
    )
    .unwrap();
    assert_eq!(unsigned_vec, vec![0, u64::MAX as u128 + 1, u128::MAX]);

    let map: HashMap<String, u128> = parse_to_serde_value(
      r#"{ "a": 18446744073709551616, "b": 0xffffffffffffffffffffffffffffffff }"#,
      &options,
    )
    .unwrap();
    assert_eq!(map.get("a"), Some(&(u64::MAX as u128 + 1)));
    assert_eq!(map.get("b"), Some(&u128::MAX));

    let pair: (i128, u128) = parse_to_serde_value("[-9223372036854775809, 18446744073709551616]", &options).unwrap();
    assert_eq!(pair, (i64::MIN as i128 - 1, u64::MAX as u128 + 1));

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Id(u128);
    assert_eq!(
      parse_to_serde_value::<Id>("340282366920938463463374607431768211455", &options).unwrap(),
      Id(u128::MAX)
    );

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum Value128 {
      Signed(i128),
      Unsigned(u128),
    }
    assert_eq!(
      parse_to_serde_value::<Value128>(r#"{ "Signed": -170141183460469231731687303715884105728 }"#, &options).unwrap(),
      Value128::Signed(i128::MIN)
    );
    assert_eq!(
      parse_to_serde_value::<Value128>(r#"{ "Unsigned": 340282366920938463463374607431768211455 }"#, &options).unwrap(),
      Value128::Unsigned(u128::MAX)
    );
    let err = parse_to_serde_value::<Value128>(r#"{ "Unsigned": 340282366920938463463374607431768211456 }"#, &options)
      .unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 1 column 15");

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct UnsignedField {
      n: u128,
    }

    let err = parse_to_serde_value::<UnsignedField>("{\n  \"n\": 340282366920938463463374607431768211456\n}", &options)
      .unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 8");
    assert_eq!(err.range(), Range::new(9, 48));

    let err = parse_to_serde_value::<UnsignedField>(r#"{"n":"#, &options).unwrap_err();
    assert_eq!(err.to_string(), "unexpected end of input on line 1 column 6");

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct SignedField {
      n: i128,
    }

    let err = parse_to_serde_value::<SignedField>("{\n  \"n\": -170141183460469231731687303715884105729\n}", &options)
      .unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 8");
    assert_eq!(err.range(), Range::new(9, 49));

    let err = parse_to_serde_value::<SignedField>("{\n  \"n\": \"abc\"\n}", &options).unwrap_err();
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 8);
    assert_eq!(err.range(), Range::new(9, 14));
    assert!(err.to_string().contains("invalid type"), "got: {err}");

    let err = parse_to_serde_value::<SignedField>(r#"{"n":"#, &options).unwrap_err();
    assert_eq!(err.to_string(), "unexpected end of input on line 1 column 6");

    let err = parse_to_serde_value::<Vec<u128>>("[\n  1,\n  \"bad\"\n]", &options).unwrap_err();
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("invalid type"), "got: {err}");

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct OptSignedField {
      n: Option<i128>,
    }

    let err =
      parse_to_serde_value::<OptSignedField>("{\n  \"n\": 170141183460469231731687303715884105728\n}", &options)
        .unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 8");
    assert_eq!(err.range(), Range::new(9, 48));
  }

  #[test]
  fn it_should_dispatch_non_negative_integers_via_visit_u64() {
    struct U64OnlyVisitor;

    impl<'de> Visitor<'de> for U64OnlyVisitor {
      type Value = u64;

      fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("an unsigned 64-bit integer")
      }

      fn visit_u64<E: ::serde::de::Error>(self, value: u64) -> Result<Self::Value, E> {
        Ok(value)
      }
    }

    #[derive(Debug)]
    struct ViaU64(u64);
    impl<'de> ::serde::Deserialize<'de> for ViaU64 {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_u64(U64OnlyVisitor).map(ViaU64)
      }
    }

    struct ViaU32(u64);
    impl<'de> ::serde::Deserialize<'de> for ViaU32 {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_u32(U64OnlyVisitor).map(ViaU32)
      }
    }

    struct ViaU16(u64);
    impl<'de> ::serde::Deserialize<'de> for ViaU16 {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_u16(U64OnlyVisitor).map(ViaU16)
      }
    }

    struct ViaU8(u64);
    impl<'de> ::serde::Deserialize<'de> for ViaU8 {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_u8(U64OnlyVisitor).map(ViaU8)
      }
    }

    #[derive(Debug, PartialEq)]
    enum DispatchedNumber {
      U64(u64),
      I64(i64),
      F64(f64),
    }

    impl<'de> ::serde::Deserialize<'de> for DispatchedNumber {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DispatchVisitor;

        impl<'de> Visitor<'de> for DispatchVisitor {
          type Value = DispatchedNumber;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a number")
          }

          fn visit_u64<E: ::serde::de::Error>(self, value: u64) -> Result<Self::Value, E> {
            Ok(DispatchedNumber::U64(value))
          }

          fn visit_i64<E: ::serde::de::Error>(self, value: i64) -> Result<Self::Value, E> {
            Ok(DispatchedNumber::I64(value))
          }

          fn visit_f64<E: ::serde::de::Error>(self, value: f64) -> Result<Self::Value, E> {
            Ok(DispatchedNumber::F64(value))
          }
        }

        deserializer.deserialize_any(DispatchVisitor)
      }
    }

    let options = ParseOptions::default();

    for (raw, expected) in [
      ("0", 0u64),
      ("+0", 0),
      ("0x0", 0),
      ("+0x0", 0),
      ("-0x0", 0),
      ("-0X0", 0),
      ("-0x00", 0),
      ("42", 42),
      ("+42", 42),
      ("0x10", 16),
      ("+0x10", 16),
      ("9223372036854775807", i64::MAX as u64),
      ("9223372036854775808", i64::MAX as u64 + 1),
      ("18446744073709551615", u64::MAX),
      ("0x7fffffffffffffff", i64::MAX as u64),
      ("0x8000000000000000", i64::MAX as u64 + 1),
      ("0xffffffffffffffff", u64::MAX),
    ] {
      assert_eq!(
        parse_to_serde_value::<ViaU64>(raw, &options).unwrap().0,
        expected,
        "{raw}"
      );
      assert_eq!(
        parse_to_serde_value::<ViaU32>(raw, &options).unwrap().0,
        expected,
        "{raw}"
      );
      assert_eq!(
        parse_to_serde_value::<ViaU16>(raw, &options).unwrap().0,
        expected,
        "{raw}"
      );
      assert_eq!(
        parse_to_serde_value::<ViaU8>(raw, &options).unwrap().0,
        expected,
        "{raw}"
      );
      assert_eq!(
        parse_to_serde_value::<DispatchedNumber>(raw, &options).unwrap(),
        DispatchedNumber::U64(expected),
        "{raw}"
      );
    }

    for (raw, expected) in [
      ("-1", -1i64),
      ("-0x1", -1),
      ("-9223372036854775808", i64::MIN),
      ("-0x8000000000000000", i64::MIN),
    ] {
      assert_eq!(
        parse_to_serde_value::<DispatchedNumber>(raw, &options).unwrap(),
        DispatchedNumber::I64(expected),
        "{raw}"
      );
      let err = parse_to_serde_value::<ViaU64>(raw, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(0, raw.len()), "{raw}");
      assert!(err.to_string().contains("invalid type"), "raw: {raw}, got: {err}");
    }

    let neg_zero = parse_to_serde_value::<DispatchedNumber>("-0", &options).unwrap();
    assert!(matches!(neg_zero, DispatchedNumber::F64(v) if v == 0.0 && v.is_sign_negative()));

    assert_eq!(parse_to_serde_value::<i8>("42", &options).unwrap(), 42);
    assert_eq!(parse_to_serde_value::<i8>("-42", &options).unwrap(), -42);
    assert_eq!(parse_to_serde_value::<i16>("42", &options).unwrap(), 42);
    assert_eq!(parse_to_serde_value::<i32>("42", &options).unwrap(), 42);
    assert_eq!(
      parse_to_serde_value::<i64>("9223372036854775807", &options).unwrap(),
      i64::MAX
    );
    assert_eq!(
      parse_to_serde_value::<i64>("-9223372036854775808", &options).unwrap(),
      i64::MIN
    );
    assert_eq!(parse_to_serde_value::<u8>("255", &options).unwrap(), u8::MAX);
    assert_eq!(
      parse_to_serde_value::<u64>("18446744073709551615", &options).unwrap(),
      u64::MAX
    );
  }

  #[test]
  fn it_should_deserialize_f32_directly() {
    let options = ParseOptions::default();

    // midpoints just above halfway round directly to f32 without intermediate f64 rounding
    let midpoint_above: f32 = parse_to_serde_value("16777217.000000001", &options).unwrap();
    assert_eq!(midpoint_above, 16777218.0_f32);
    let neg_midpoint_above: f32 = parse_to_serde_value("-16777217.000000001", &options).unwrap();
    assert_eq!(neg_midpoint_above, -16777218.0_f32);
    let exact_midpoint: f32 = parse_to_serde_value("16777217.0", &options).unwrap();
    assert_eq!(exact_midpoint, 16777216.0_f32);
    let hex_midpoint_above: f32 = parse_to_serde_value("0x1000001000000001", &options).unwrap();
    assert_eq!(hex_midpoint_above, 0x1000001000000001u64 as f32);
    assert_ne!(hex_midpoint_above, (0x1000001000000001u64 as f64) as f32);

    for (raw, expected) in [
      ("3.40282347e38", f32::MAX),
      ("-3.40282347e38", -f32::MAX),
      (".5", 0.5_f32),
      ("-.5", -0.5_f32),
      ("+.5", 0.5_f32),
      ("5.", 5.0_f32),
      ("-5.", -5.0_f32),
      ("5.e3", 5000.0_f32),
      ("+1.5", 1.5_f32),
      ("0x10", 16.0_f32),
      ("+0x10", 16.0_f32),
      ("-0x10", -16.0_f32),
      ("0x8000000000000000", 9223372036854775808.0_f32),
      ("-0x8000000000000000", i64::MIN as f32),
      ("0xffffffffffffffff", u64::MAX as f32),
    ] {
      assert_eq!(parse_to_serde_value::<f32>(raw, &options).unwrap(), expected, "{raw}");
    }

    for raw in ["-0", "-0.0", "-0.", "-.0", "-0e0", "-1e-50", "-1e-400"] {
      let val: f32 = parse_to_serde_value(raw, &options).unwrap();
      assert_eq!(val, 0.0_f32, "{raw}");
      assert!(val.is_sign_negative(), "expected -0.0f32 for {raw}");
    }

    for raw in [
      "0", "+0", "0.0", "1e-50", "1e-400", "0x0", "+0x0", "-0x0", "-0X0", "-0x00",
    ] {
      let val: f32 = parse_to_serde_value(raw, &options).unwrap();
      assert_eq!(val, 0.0_f32, "{raw}");
      assert!(val.is_sign_positive(), "expected +0.0f32 for {raw}");
    }

    for raw in [
      "1e40",
      "-1e40",
      "+1e40",
      "3.5e38",
      "-3.5e38",
      "3.4028236e38",
      "-3.4028236e38",
      "1e400",
      "-1e400",
      "Infinity",
      "-Infinity",
      "+Infinity",
      "NaN",
      "-NaN",
      "+NaN",
      "0x10000000000000000",
      "-0x8000000000000001",
    ] {
      let err = parse_to_serde_value::<f32>(raw, &options).unwrap_err();
      assert_eq!(err.to_string(), "Number is out of range on line 1 column 1", "{raw}");
      assert_eq!(err.range(), Range::new(0, raw.len()), "{raw}");
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct FloatField {
      v: f32,
    }

    let err = parse_to_serde_value::<FloatField>("{\n  \"v\": 1e40\n}", &options).unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 8");
    assert_eq!(err.range(), Range::new(9, 13));

    let err = parse_to_serde_value::<FloatField>(r#"{"v":"#, &options).unwrap_err();
    assert_eq!(err.to_string(), "unexpected end of input on line 1 column 6");

    let err = parse_to_serde_value::<Vec<f32>>("[\n  1.0,\n  -3.5e38\n]", &options).unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 3 column 3");

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct OptFloatField {
      v: Option<f32>,
    }

    let err = parse_to_serde_value::<OptFloatField>("{\n  \"v\": 3.5e38\n}", &options).unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 8");
    assert_eq!(err.range(), Range::new(9, 15));

    assert_eq!(parse_to_serde_value::<Option<f32>>("", &options).unwrap(), None);
    assert_eq!(parse_to_serde_value::<Option<f32>>("null", &options).unwrap(), None);

    for raw in [r#""str""#, "true", "null", "{}", "[]", ""] {
      let err = parse_to_serde_value::<f32>(raw, &options).unwrap_err();
      assert_eq!(err.line_display(), 1, "{raw}");
      assert_eq!(err.column_display(), 1, "{raw}");
      assert!(err.to_string().contains("invalid type"), "raw: {raw}, got: {err}");
    }

    assert!(matches!(
      parse_to_serde_value_strict::<f32>("0x10").unwrap_err().kind(),
      ParseErrorKind::HexadecimalNumbersNotAllowed
    ));
    assert!(matches!(
      parse_to_serde_value_strict::<f32>("+1.5").unwrap_err().kind(),
      ParseErrorKind::UnaryPlusNumbersNotAllowed
    ));
    assert!(matches!(
      parse_to_serde_value_strict::<f32>(".5").unwrap_err().kind(),
      ParseErrorKind::BareDecimalPointNumbersNotAllowed
    ));
    let err = parse_to_serde_value_strict::<f32>("1e40").unwrap_err();
    assert_eq!(err.to_string(), "Number is out of range on line 1 column 1");

    struct F32Only(f32);
    impl<'de> ::serde::Deserialize<'de> for F32Only {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
          type Value = f32;
          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an f32")
          }
          fn visit_f32<E: ::serde::de::Error>(self, value: f32) -> Result<Self::Value, E> {
            Ok(value)
          }
        }
        deserializer.deserialize_f32(V).map(F32Only)
      }
    }

    struct F64OnlyViaF32(f64);
    impl<'de> ::serde::Deserialize<'de> for F64OnlyViaF32 {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
          type Value = f64;
          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an f64")
          }
          fn visit_f64<E: ::serde::de::Error>(self, value: f64) -> Result<Self::Value, E> {
            Ok(value)
          }
        }
        deserializer.deserialize_f32(V).map(F64OnlyViaF32)
      }
    }

    for (raw, expected) in [
      ("1.5", 1.5_f32),
      ("42", 42.0_f32),
      ("0x10", 16.0_f32),
      ("-0x10", -16.0_f32),
      ("-0x0", 0.0_f32),
      ("16777217.000000001", 16777218.0_f32),
    ] {
      assert_eq!(
        parse_to_serde_value::<F32Only>(raw, &options).unwrap().0,
        expected,
        "{raw}"
      );
      assert_eq!(
        parse_to_serde_value::<F64OnlyViaF32>(raw, &options).unwrap().0,
        f64::from(expected),
        "{raw}"
      );
    }
  }

  #[test]
  fn it_should_deserialize_to_struct() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Config {
      name: String,
      value: u32,
      enabled: bool,
    }

    let result: Config = parse_to_serde_value(
      r#"{ "name": "test", "value": 42, "enabled": true }"#,
      &Default::default(),
    )
    .unwrap();

    assert_eq!(
      result,
      Config {
        name: "test".to_string(),
        value: 42,
        enabled: true,
      }
    );
  }

  #[test]
  fn it_should_report_position_on_type_error() {
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct Config {
      name: String,
    }

    let text = r#"{
  "name": true
}"#;
    let err = parse_to_serde_value::<Config>(text, &Default::default()).unwrap_err();
    // the error should point at `true` (line 2, column 11)
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 11);
    assert!(err.to_string().contains("invalid type"), "got: {}", err);
  }

  #[test]
  fn it_should_deserialize_option_fields() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Config {
      a: Option<u32>,
      b: Option<u32>,
    }

    let result: Config = parse_to_serde_value(r#"{ "a": 5, "b": null }"#, &Default::default()).unwrap();

    assert_eq!(result, Config { a: Some(5), b: None });
  }

  #[test]
  fn it_should_deserialize_enum() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum Color {
      Red,
      Green,
      Blue,
    }

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Config {
      color: Color,
    }

    let result: Config = parse_to_serde_value(r#"{ "color": "Red" }"#, &Default::default()).unwrap();

    assert_eq!(result, Config { color: Color::Red });
  }

  #[test]
  fn it_should_deserialize_complex_enum() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum Shape {
      Circle(f64),
      Rectangle { width: f64, height: f64 },
    }

    let result: Shape = parse_to_serde_value(r#"{ "Circle": 5.0 }"#, &Default::default()).unwrap();
    assert_eq!(result, Shape::Circle(5.0));

    let result: Shape = parse_to_serde_value(
      r#"{ "Rectangle": { "width": 3.0, "height": 4.0 } }"#,
      &Default::default(),
    )
    .unwrap();
    assert_eq!(
      result,
      Shape::Rectangle {
        width: 3.0,
        height: 4.0
      }
    );
  }

  #[test]
  fn it_should_return_null_for_empty_input() {
    let result = parse_to_serde_value::<SerdeValue>("", &Default::default()).unwrap();
    assert_eq!(result, SerdeValue::Null);
  }

  #[test]
  fn it_should_return_none_for_empty_input_with_option() {
    let result: Option<SerdeValue> = parse_to_serde_value("", &Default::default()).unwrap();
    assert_eq!(result, None);
  }

  #[test]
  fn it_should_return_some_for_non_empty_input_with_option() {
    let result: Option<SerdeValue> = parse_to_serde_value(r#"{ "a": 1 }"#, &Default::default()).unwrap();
    assert!(result.is_some());
  }

  #[test]
  fn it_should_return_none_for_empty_input_with_option_struct() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Config {
      value: u32,
    }

    let result: Option<Config> = parse_to_serde_value("", &Default::default()).unwrap();
    assert_eq!(result, None);

    let result: Option<Config> = parse_to_serde_value("  \n  ", &Default::default()).unwrap();
    assert_eq!(result, None);

    let result: Option<Config> = parse_to_serde_value("\u{FEFF}", &Default::default()).unwrap();
    assert_eq!(result, None);

    let result: SerdeValue = parse_to_serde_value("\u{FEFF}{\"a\": 1}", &Default::default()).unwrap();
    assert_eq!(result, serde_json::json!({ "a": 1 }));
  }

  #[test]
  fn it_should_return_none_for_empty_whitespace_or_comment_input_with_option_u32() {
    for input in ["", "  ", "  \n\t ", "// comment", "/* comment */", "  // comment\n"] {
      let result: Option<u32> = parse_to_serde_value(input, &Default::default()).unwrap();
      assert_eq!(result, None, "input: {input:?}");
    }
  }

  #[test]
  fn it_should_error_on_unexpected_eof_for_option_value() {
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct S {
      a: Option<u32>,
    }

    let err = parse_to_serde_value::<S>(r#"{"a":"#, &Default::default()).unwrap_err();
    assert_eq!(err.range(), Range::new(5, 5));
    assert_eq!(err.to_string(), "unexpected end of input on line 1 column 6");

    let err = parse_to_serde_value::<S>(r#"{"a": // comment"#, &Default::default()).unwrap_err();
    assert_eq!(err.range(), Range::new(16, 16));
    assert_eq!(err.to_string(), "unexpected end of input on line 1 column 17");

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    enum E {
      Opt(Option<u32>),
    }

    let err = parse_to_serde_value::<E>(r#"{"Opt":"#, &Default::default()).unwrap_err();
    assert_eq!(err.range(), Range::new(7, 7));
    assert_eq!(err.to_string(), "unexpected end of input on line 1 column 8");
    assert_depth_zero_after_enum_err::<E>(r#"{"Opt":"#, &Default::default());
  }

  #[test]
  fn it_should_attach_position_on_deserialize_option_visitor_errors() {
    #[derive(Debug)]
    struct RejectNull;

    impl<'de> ::serde::Deserialize<'de> for RejectNull {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RejectNullVisitor;

        impl<'de> Visitor<'de> for RejectNullVisitor {
          type Value = RejectNull;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a non-null value")
          }

          fn visit_none<E: ::serde::de::Error>(self) -> Result<Self::Value, E> {
            Err(E::custom("null not allowed"))
          }

          fn visit_some<D: ::serde::Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
            let _: ::serde::de::IgnoredAny = ::serde::Deserialize::deserialize(deserializer)?;
            Ok(RejectNull)
          }
        }

        deserializer.deserialize_option(RejectNullVisitor)
      }
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct Wrapper {
      a: RejectNull,
    }

    let err = parse_to_serde_value::<Wrapper>("{\n  \"a\": null\n}", &Default::default()).unwrap_err();
    assert_eq!(err.range(), Range::new(9, 13));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 8);
    assert_eq!(err.to_string(), "null not allowed on line 2 column 8");

    assert!(parse_to_serde_value::<Wrapper>("{\n  \"a\": 123\n}", &Default::default()).is_ok());

    #[derive(Debug)]
    struct RejectSome;

    impl<'de> ::serde::Deserialize<'de> for RejectSome {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RejectSomeVisitor;

        impl<'de> Visitor<'de> for RejectSomeVisitor {
          type Value = RejectSome;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("null")
          }

          fn visit_none<E: ::serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(RejectSome)
          }

          fn visit_some<D: ::serde::Deserializer<'de>>(self, _deserializer: D) -> Result<Self::Value, D::Error> {
            Err(::serde::de::Error::custom("value not allowed"))
          }
        }

        deserializer.deserialize_option(RejectSomeVisitor)
      }
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct NullOnlyWrapper {
      a: RejectSome,
    }

    let err = parse_to_serde_value::<NullOnlyWrapper>("{\n  \"a\": 42\n}", &Default::default()).unwrap_err();
    assert_eq!(err.range(), Range::new(9, 11));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 8);
    assert_eq!(err.to_string(), "value not allowed on line 2 column 8");

    // direct deserialization verifies `deserialize_option` itself attaches positions
    let mut parser = JsoncParser::new("\n  null", &Default::default());
    let err = <RejectNull as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
    assert_eq!(err.range(), Range::new(3, 7));
    assert_eq!(err.to_string(), "null not allowed on line 2 column 3");

    let mut parser = JsoncParser::new("\n  42", &Default::default());
    let err = <RejectSome as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
    assert_eq!(err.range(), Range::new(3, 5));
    assert_eq!(err.to_string(), "value not allowed on line 2 column 3");

    // post-token container errors inside `Option<T>` keep the full container range
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde", untagged)]
    #[allow(dead_code)]
    enum Untagged {
      Int(u32),
      Obj { x: u32 },
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct WithOptUntagged {
      a: u32,
      v: Option<Untagged>,
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    enum OptWrapper {
      Wrap(Option<Untagged>),
    }

    let text = "// comment\n{\n  \"x\": \"bad\"\n}";
    let err = parse_to_serde_value::<Option<Untagged>>(text, &Default::default()).unwrap_err();
    assert_eq!(err.range(), Range::new(11, text.len()));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 1);

    let text = "{\n  \"a\": 1,\n  \"v\": {\n    \"x\": \"bad\"\n  }\n}";
    let err = parse_to_serde_value::<WithOptUntagged>(text, &Default::default()).unwrap_err();
    assert_eq!(err.range(), Range::new(19, 39));
    assert_eq!(&text[err.range().start..err.range().end], "{\n    \"x\": \"bad\"\n  }");
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 8);

    let text = "[\n  {\n    \"x\": \"bad\"\n  }\n]";
    let err = parse_to_serde_value::<Vec<Option<Untagged>>>(text, &Default::default()).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 24));
    assert_eq!(&text[err.range().start..err.range().end], "{\n    \"x\": \"bad\"\n  }");

    let text = "{\n  \"Wrap\": {\n    \"x\": \"bad\"\n  }\n}";
    let err = parse_to_serde_value::<OptWrapper>(text, &Default::default()).unwrap_err();
    assert_eq!(err.range(), Range::new(12, 32));
    assert_eq!(&text[err.range().start..err.range().end], "{\n    \"x\": \"bad\"\n  }");
  }

  #[test]
  fn it_should_deserialize_tuples() {
    // 1-element
    let result: (u8,) = parse_to_serde_value("[1]", &Default::default()).unwrap();
    assert_eq!(result, (1,));

    // 2-element with mixed types
    let result: (u8, String) = parse_to_serde_value(r#"[1, "hello"]"#, &Default::default()).unwrap();
    assert_eq!(result, (1, "hello".to_string()));

    // 3-element in an object
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Config {
      version: (u8, u8, u8),
    }
    let result: Config = parse_to_serde_value(r#"{ "version": [0, 3, 0] }"#, &Default::default()).unwrap();
    assert_eq!(result, Config { version: (0, 3, 0) });

    // 6-element
    let result: (u8, u8, u8, u8, u8, u8) = parse_to_serde_value("[1, 2, 3, 4, 5, 6]", &Default::default()).unwrap();
    assert_eq!(result, (1, 2, 3, 4, 5, 6));

    // 9-element
    let result: (u8, u8, u8, u8, u8, u8, u8, u8, u8) =
      parse_to_serde_value("[1, 2, 3, 4, 5, 6, 7, 8, 9]", &Default::default()).unwrap();
    assert_eq!(result, (1, 2, 3, 4, 5, 6, 7, 8, 9));

    // 12-element
    let result: (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8) =
      parse_to_serde_value("[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]", &Default::default()).unwrap();
    assert_eq!(result, (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12));
  }

  #[test]
  fn it_should_handle_comments_in_jsonc() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Config {
      value: u32,
    }

    let result: Config = parse_to_serde_value(
      r#"{
        // this is a comment
        "value": 42 /* inline comment */
      }"#,
      &Default::default(),
    )
    .unwrap();

    assert_eq!(result, Config { value: 42 });
  }

  #[test]
  fn missing_comma_between_array_elements() {
    let result = parse_to_serde_value::<SerdeValue>("[1 2]", &Default::default()).unwrap();
    assert_eq!(result, serde_json::json!([1, 2]));

    // but is strict when strict
    assert_has_strict_error("[1 2]", "Expected comma on line 1 column 3");
    assert_has_strict_error("[01]", "Expected comma on line 1 column 3");
    assert_has_strict_error(r#"["a" "b"]"#, "Expected comma on line 1 column 5");
    assert_has_strict_error("[true false]", "Expected comma on line 1 column 6");
    assert_has_strict_error("[null null]", "Expected comma on line 1 column 6");
    assert_has_strict_error("[[1] [2]]", "Expected comma on line 1 column 5");
    assert_has_strict_error(r#"[{"a":1} {"b":2}]"#, "Expected comma on line 1 column 9");

    for text in ["[]", "[1,2]", "[1 , 2]", "[[1],[2]]", r#"[{"a":1},{"b":2}]"#] {
      parse_to_serde_value_strict::<SerdeValue>(text).unwrap();
    }
  }

  #[test]
  fn missing_comma_between_array_elements_when_draining() {
    // a tuple stops reading before the end of the array, so the
    // remaining elements are drained and should still be strict
    assert_has_strict_drain_error::<(u32,)>("[1 2]", "Expected comma on line 1 column 3");
    // the drained element here ends with a `}`
    assert_has_strict_drain_error::<(u32, SerdeValue)>(r#"[1, {"a":2} 3]"#, "Expected comma on line 1 column 12");
  }

  #[test]
  fn draining_array_after_zero_element_sequence_visitor() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Empty();

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum E {
      Empty(),
    }

    #[track_caller]
    fn assert_cases<T: ::serde::de::DeserializeOwned + std::fmt::Debug + PartialEq>(
      expected: T,
      wrap: impl Fn(&str) -> String,
      col_offset: usize,
    ) {
      let default_opts = ParseOptions::default();
      let strict_opts = strict_options();

      let input = wrap("[]");
      assert_eq!(parse_to_serde_value::<T>(&input, &default_opts).unwrap(), expected);
      assert_eq!(parse_to_serde_value::<T>(&input, &strict_opts).unwrap(), expected);

      for arr in ["[,]", "[, 1]"] {
        let input = wrap(arr);
        let expected_msg = format!("Unexpected comma on line 1 column {}", 2 + col_offset);
        for opts in [&default_opts, &strict_opts] {
          let err = parse_to_serde_value::<T>(&input, opts).unwrap_err();
          assert!(
            matches!(err.kind(), ParseErrorKind::UnexpectedComma),
            "input: {input}, got: {err}"
          );
          assert_eq!(err.to_string(), expected_msg, "input: {input}");
        }
      }

      let input = wrap("[1]");
      assert_eq!(parse_to_serde_value::<T>(&input, &default_opts).unwrap(), expected);
      assert_eq!(parse_to_serde_value::<T>(&input, &strict_opts).unwrap(), expected);

      let input = wrap("[1 2]");
      assert_eq!(parse_to_serde_value::<T>(&input, &default_opts).unwrap(), expected);
      let err = parse_to_serde_value::<T>(&input, &strict_opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");
      assert_eq!(
        err.to_string(),
        format!("Expected comma on line 1 column {}", 3 + col_offset)
      );

      let input = wrap("[1,]");
      assert_eq!(parse_to_serde_value::<T>(&input, &default_opts).unwrap(), expected);
      let err = parse_to_serde_value::<T>(&input, &strict_opts).unwrap_err();
      assert!(
        matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
        "got: {err}"
      );
      assert_eq!(
        err.to_string(),
        format!("Trailing commas are not allowed on line 1 column {}", 3 + col_offset)
      );

      let input = wrap("[");
      let expected_msg = format!("Unterminated array on line 1 column {}", 2 + col_offset);
      for opts in [&default_opts, &strict_opts] {
        let err = parse_to_serde_value::<T>(&input, opts).unwrap_err();
        assert!(
          matches!(err.kind(), ParseErrorKind::UnterminatedArray),
          "input: {input}, got: {err}"
        );
        assert_eq!(err.to_string(), expected_msg, "input: {input}");
      }
    }

    assert_cases::<[u8; 0]>([], |s| s.to_string(), 0);
    assert_cases(Empty(), |s| s.to_string(), 0);
    assert_cases(
      E::Empty(),
      |s| {
        if s == "[" {
          r#"{"Empty": ["#.to_string()
        } else {
          format!(r#"{{"Empty": {s}}}"#)
        }
      },
      10,
    );

    assert_depth_zero_after_enum_err::<[u8; 0]>("[,]", &strict_options());
    assert_depth_zero_after_enum_err::<E>(r#"{"Empty": [,]}"#, &strict_options());
  }

  #[test]
  fn draining_object_after_early_returning_map_visitor() {
    #[derive(Debug, PartialEq)]
    struct ZeroEntryObject;

    impl<'de> ::serde::Deserialize<'de> for ZeroEntryObject {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ZeroEntryVisitor;

        impl<'de> Visitor<'de> for ZeroEntryVisitor {
          type Value = ZeroEntryObject;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an object")
          }

          fn visit_map<A: MapAccess<'de>>(self, _map: A) -> Result<Self::Value, A::Error> {
            Ok(ZeroEntryObject)
          }
        }

        deserializer.deserialize_map(ZeroEntryVisitor)
      }
    }

    #[derive(Debug, PartialEq)]
    struct FirstEntryValue(u32);

    impl<'de> ::serde::Deserialize<'de> for FirstEntryValue {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FirstEntryVisitor;

        impl<'de> Visitor<'de> for FirstEntryVisitor {
          type Value = FirstEntryValue;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an object with at least one entry")
          }

          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let (_, value) = map
              .next_entry::<String, u32>()?
              .ok_or_else(|| ::serde::de::Error::custom("expected at least one entry"))?;
            Ok(FirstEntryValue(value))
          }
        }

        deserializer.deserialize_map(FirstEntryVisitor)
      }
    }

    #[derive(Debug, PartialEq)]
    struct KeyOnlyObject(Option<String>);

    impl<'de> ::serde::Deserialize<'de> for KeyOnlyObject {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeyOnlyVisitor;

        impl<'de> Visitor<'de> for KeyOnlyVisitor {
          type Value = KeyOnlyObject;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an object")
          }

          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let key = map.next_key::<String>()?;
            Ok(KeyOnlyObject(key))
          }
        }

        deserializer.deserialize_map(KeyOnlyVisitor)
      }
    }

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum Wrapper {
      Wrap(FirstEntryValue),
    }

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Nested {
      first: FirstEntryValue,
      second: FirstEntryValue,
    }

    let default_opts = ParseOptions::default();
    let strict_opts = strict_options();

    // 1-entry early-returning visitor
    for opts in [&default_opts, &strict_opts] {
      let err = parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1"#, opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnterminatedObject), "got: {err}");
      assert_eq!(err.to_string(), "Unterminated object on line 1 column 8");

      assert_eq!(
        parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1}"#, opts).unwrap(),
        FirstEntryValue(1)
      );
      assert_eq!(
        parse_to_serde_value::<Vec<FirstEntryValue>>(r#"[{"a": 1}, {"a": 2}]"#, opts).unwrap(),
        vec![FirstEntryValue(1), FirstEntryValue(2)]
      );
      assert_eq!(
        parse_to_serde_value::<Nested>(r#"{"first": {"a": 1}, "second": {"a": 2}}"#, opts).unwrap(),
        Nested {
          first: FirstEntryValue(1),
          second: FirstEntryValue(2),
        }
      );
      assert_eq!(
        parse_to_serde_value::<Wrapper>(r#"{"Wrap": {"a": 1}}"#, opts).unwrap(),
        Wrapper::Wrap(FirstEntryValue(1))
      );

      let err = parse_to_serde_value::<Wrapper>(r#"{"Wrap": {"a": 1}"#, opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnterminatedObject), "got: {err}");
      assert_eq!(err.to_string(), "Unterminated object on line 1 column 18");

      assert_eq!(
        parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1, "b": 2}"#, opts).unwrap(),
        FirstEntryValue(1)
      );
      assert_eq!(
        parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1, "b": {"nested": [1, 2, 3]}}"#, opts).unwrap(),
        FirstEntryValue(1)
      );

      let err = parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1, "b": 1e400}"#, opts).unwrap_err();
      assert_eq!(err.to_string(), "Number is out of range on line 1 column 15");
    }

    // visitor errors attach the opening brace position
    let err = parse_to_serde_value::<FirstEntryValue>("  {}", &default_opts).unwrap_err();
    assert_eq!(err.range(), Range::new(2, 3));
    assert_eq!(err.to_string(), "expected at least one entry on line 1 column 3");

    // strict vs default comma and property validation when draining extra entries
    assert_eq!(
      parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1 "b": 2}"#, &default_opts).unwrap(),
      FirstEntryValue(1)
    );
    let err = parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1 "b": 2}"#, &strict_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");
    assert_eq!(err.to_string(), "Expected comma on line 1 column 8");

    assert_eq!(
      parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1,}"#, &default_opts).unwrap(),
      FirstEntryValue(1)
    );
    let err = parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1,}"#, &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
      "got: {err}"
    );
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 8");

    assert_eq!(
      parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1, b: 2}"#, &default_opts).unwrap(),
      FirstEntryValue(1)
    );
    let err = parse_to_serde_value::<FirstEntryValue>(r#"{"a": 1, b: 2}"#, &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::ExpectedStringObjectProperty),
      "got: {err}"
    );
    assert_eq!(
      err.to_string(),
      "Expected string for object property on line 1 column 10"
    );

    // 0-entry early-returning visitor
    for opts in [&default_opts, &strict_opts] {
      assert_eq!(
        parse_to_serde_value::<ZeroEntryObject>("{}", opts).unwrap(),
        ZeroEntryObject
      );
      assert_eq!(
        parse_to_serde_value::<ZeroEntryObject>(r#"{"a": 1}"#, opts).unwrap(),
        ZeroEntryObject
      );
      assert_eq!(
        parse_to_serde_value::<Vec<ZeroEntryObject>>(r#"[{}, {"a": 1}]"#, opts).unwrap(),
        vec![ZeroEntryObject, ZeroEntryObject]
      );

      for input in ["{,}", r#"{, "a": 1}"#] {
        let err = parse_to_serde_value::<ZeroEntryObject>(input, opts).unwrap_err();
        assert!(
          matches!(err.kind(), ParseErrorKind::UnexpectedTokenInObject),
          "input: {input}, got: {err}"
        );
        assert_eq!(err.to_string(), "Unexpected token in object on line 1 column 2");
      }

      let err = parse_to_serde_value::<ZeroEntryObject>("{", opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnterminatedObject), "got: {err}");
      assert_eq!(err.to_string(), "Unterminated object on line 1 column 2");
    }

    assert_eq!(
      parse_to_serde_value::<ZeroEntryObject>(r#"{"a": 1 "b": 2}"#, &default_opts).unwrap(),
      ZeroEntryObject
    );
    let err = parse_to_serde_value::<ZeroEntryObject>(r#"{"a": 1 "b": 2}"#, &strict_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");
    assert_eq!(err.to_string(), "Expected comma on line 1 column 8");

    assert_eq!(
      parse_to_serde_value::<ZeroEntryObject>(r#"{"a": 1,}"#, &default_opts).unwrap(),
      ZeroEntryObject
    );
    let err = parse_to_serde_value::<ZeroEntryObject>(r#"{"a": 1,}"#, &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
      "got: {err}"
    );
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 8");

    // key-only early-returning visitor (calls next_key without next_value)
    for opts in [&default_opts, &strict_opts] {
      assert_eq!(
        parse_to_serde_value::<KeyOnlyObject>(r#"{"a": 1}"#, opts).unwrap(),
        KeyOnlyObject(Some("a".to_string()))
      );
      assert_eq!(
        parse_to_serde_value::<KeyOnlyObject>(r#"{"a": {"nested": [1, 2]}, "b": 3}"#, opts).unwrap(),
        KeyOnlyObject(Some("a".to_string()))
      );
      assert_eq!(
        parse_to_serde_value::<KeyOnlyObject>("{}", opts).unwrap(),
        KeyOnlyObject(None)
      );
      assert_eq!(
        parse_to_serde_value::<Vec<KeyOnlyObject>>(r#"[{"a": 1}, {"b": 2}]"#, opts).unwrap(),
        vec![
          KeyOnlyObject(Some("a".to_string())),
          KeyOnlyObject(Some("b".to_string())),
        ]
      );

      let err = parse_to_serde_value::<KeyOnlyObject>(r#"{"a""#, opts).unwrap_err();
      assert!(
        matches!(err.kind(), ParseErrorKind::ExpectedColonAfterObjectKey),
        "got: {err}"
      );
      assert_eq!(
        err.to_string(),
        "Expected colon after the string or word in object property on line 1 column 5"
      );

      let err = parse_to_serde_value::<KeyOnlyObject>(r#"{"a": }"#, opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnexpectedCloseBrace), "got: {err}");
      assert_eq!(err.to_string(), "Unexpected close brace on line 1 column 7");

      let err = parse_to_serde_value::<KeyOnlyObject>(r#"{"a": 1"#, opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnterminatedObject), "got: {err}");
      assert_eq!(err.to_string(), "Unterminated object on line 1 column 8");
    }

    assert_eq!(
      parse_to_serde_value::<KeyOnlyObject>(r#"{"a": 1 "b": 2}"#, &default_opts).unwrap(),
      KeyOnlyObject(Some("a".to_string()))
    );
    let err = parse_to_serde_value::<KeyOnlyObject>(r#"{"a": 1 "b": 2}"#, &strict_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");
    assert_eq!(err.to_string(), "Expected comma on line 1 column 8");

    assert_eq!(
      parse_to_serde_value::<KeyOnlyObject>(r#"{"a": 1,}"#, &default_opts).unwrap(),
      KeyOnlyObject(Some("a".to_string()))
    );
    let err = parse_to_serde_value::<KeyOnlyObject>(r#"{"a": 1,}"#, &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
      "got: {err}"
    );
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 8");

    // calling next_key again after None stays fused at Finished without scanning past `}`
    #[derive(Debug, PartialEq)]
    struct FusedEmptyObject;

    impl<'de> ::serde::Deserialize<'de> for FusedEmptyObject {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FusedVisitor;

        impl<'de> Visitor<'de> for FusedVisitor {
          type Value = FusedEmptyObject;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an empty object")
          }

          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            assert_eq!(map.next_key::<String>()?, None);
            assert_eq!(map.next_key::<String>()?, None);
            Ok(FusedEmptyObject)
          }
        }

        deserializer.deserialize_map(FusedVisitor)
      }
    }

    assert_eq!(
      parse_to_serde_value::<Vec<FusedEmptyObject>>("[{}, {}]", &strict_opts).unwrap(),
      vec![FusedEmptyObject, FusedEmptyObject]
    );

    // a visitor calling next_key repeatedly without next_value drains each unread value
    #[derive(Debug, PartialEq)]
    struct KeysOnly(Vec<String>);

    impl<'de> ::serde::Deserialize<'de> for KeysOnly {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeysOnlyVisitor;

        impl<'de> Visitor<'de> for KeysOnlyVisitor {
          type Value = KeysOnly;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an object")
          }

          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut keys = Vec::new();
            while let Some(key) = map.next_key::<String>()? {
              keys.push(key);
            }
            Ok(KeysOnly(keys))
          }
        }

        deserializer.deserialize_map(KeysOnlyVisitor)
      }
    }

    for opts in [&default_opts, &strict_opts] {
      assert_eq!(
        parse_to_serde_value::<KeysOnly>(r#"{"a": 1, "b": {"c": [2, 3]}}"#, opts).unwrap(),
        KeysOnly(vec!["a".to_string(), "b".to_string()])
      );

      let err = parse_to_serde_value::<KeysOnly>(r#"{"a"}"#, opts).unwrap_err();
      assert!(
        matches!(err.kind(), ParseErrorKind::ExpectedColonAfterObjectKey),
        "got: {err}"
      );
      assert_eq!(
        err.to_string(),
        "Expected colon after the string or word in object property on line 1 column 5"
      );

      let err = parse_to_serde_value::<KeysOnly>(r#"{"a", "b"}"#, opts).unwrap_err();
      assert!(
        matches!(err.kind(), ParseErrorKind::ExpectedColonAfterObjectKey),
        "got: {err}"
      );
      assert_eq!(
        err.to_string(),
        "Expected colon after the string or word in object property on line 1 column 5"
      );
    }

    let err = parse_to_serde_value::<KeysOnly>(r#"{"a": 1 "b": 2}"#, &strict_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");
    assert_eq!(err.to_string(), "Expected comma on line 1 column 8");

    let err = parse_to_serde_value::<KeysOnly>(r#"{"a": 1,}"#, &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
      "got: {err}"
    );
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 8");

    // container depth is tracked and unwound on every drain path
    let mut seq_json = String::from("[");
    for i in 0..600 {
      if i > 0 {
        seq_json += ",";
      }
      seq_json += r#"{"a":1,"b":2}"#;
    }
    seq_json += "]";
    let values = parse_to_serde_value::<Vec<FirstEntryValue>>(&seq_json, &default_opts).unwrap();
    assert_eq!(values.len(), 600);

    let deep_drained = format!(r#"{{"a":1,"b":{}{}}}"#, "[".repeat(512), "]".repeat(512));
    let err = parse_to_serde_value::<FirstEntryValue>(&deep_drained, &default_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded), "got: {err}");
    assert_depth_zero_after_enum_err::<FirstEntryValue>(&deep_drained, &default_opts);

    assert_depth_zero_after_enum_err::<FirstEntryValue>(r#"{"a": 1"#, &default_opts);
    assert_depth_zero_after_enum_err::<FirstEntryValue>(r#"{"a": 1,}"#, &strict_opts);
    assert_depth_zero_after_enum_err::<Wrapper>(r#"{"Wrap": {"a": 1}"#, &default_opts);
    assert_depth_zero_after_enum_err::<ZeroEntryObject>("{,}", &strict_opts);
    assert_depth_zero_after_enum_err::<KeyOnlyObject>(r#"{"a""#, &default_opts);
  }

  #[test]
  fn missing_comma_with_comment_between_array_elements() {
    // when comments are allowed but missing commas are not,
    // should still detect the missing comma after the comment is skipped
    let result = parse_to_serde_value::<SerdeValue>(
      r#"[
  1 // comment here
  2
]"#,
      &ParseOptions {
        allow_comments: true,
        allow_missing_commas: false,
        ..Default::default()
      },
    );
    match result {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), "Expected comma on line 2 column 4"),
    }
  }

  #[test]
  fn it_should_error_when_enums_are_deeply_nested() {
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    enum Nested {
      Wrap(Box<Nested>),
      End,
    }

    let make_nested = |depth: usize| {
      let mut json = String::with_capacity(depth * 9 + 5);
      for _ in 0..depth {
        json += r#"{"Wrap":"#;
      }
      json += r#""End""#;
      for _ in 0..depth {
        json += "}";
      }
      json
    };

    // depth 512 is within the limit
    assert!(parse_to_serde_value::<Nested>(&make_nested(512), &Default::default()).is_ok());

    // depth 513 exceeds the limit at the 513th `{`
    let err = parse_to_serde_value::<Nested>(&make_nested(513), &Default::default()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded));
    assert_eq!(err.to_string(), "Maximum nesting depth exceeded on line 1 column 4097");

    // 30,000 deep fails cleanly without stack overflowing and unwinds container depth to 0
    let deep_json = make_nested(30_000);
    let err = parse_to_serde_value::<Nested>(&deep_json, &Default::default()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded));
    assert_eq!(err.to_string(), "Maximum nesting depth exceeded on line 1 column 4097");
    assert_depth_zero_after_enum_err::<Nested>(&deep_json, &Default::default());

    // tuple variant nesting should also hit the 512 limit
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    enum NestedTuple {
      Pair(Box<NestedTuple>, u32),
      End,
    }

    let mut tuple_json = String::new();
    for _ in 0..1_000 {
      tuple_json += r#"{"Pair":["#;
    }
    tuple_json += r#""End""#;
    for _ in 0..1_000 {
      tuple_json += ",0]}";
    }
    let err = parse_to_serde_value::<NestedTuple>(&tuple_json, &Default::default()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded));

    // struct variant nesting should also hit the 512 limit
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    enum NestedStruct {
      Node { child: Box<NestedStruct> },
      End,
    }

    let mut struct_json = String::new();
    for _ in 0..1_000 {
      struct_json += r#"{"Node":{"child":"#;
    }
    struct_json += r#""End""#;
    for _ in 0..1_000 {
      struct_json += "}}";
    }
    let err = parse_to_serde_value::<NestedStruct>(&struct_json, &Default::default()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded));
  }

  #[test]
  fn it_should_exit_container_for_enum_objects() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum Shape {
      Unit,
      Circle(f64),
      Pair(u32, u32),
      Rectangle { width: f64, height: f64 },
    }

    // 600 sequential enum objects must not accumulate nesting depth past 512
    let mut json = String::from("[");
    for i in 0..600 {
      if i > 0 {
        json += ",";
      }
      json += r#"{"Circle":1.0}"#;
    }
    json += "]";
    let values = parse_to_serde_value::<Vec<Shape>>(&json, &Default::default()).unwrap();
    assert_eq!(values.len(), 600);

    // verify depth returns to 0 on every error exit path from an enum object
    let default_opts = ParseOptions::default();
    let strict_opts = strict_options();
    for (input, opts) in [
      ("{}", &default_opts),
      ("{", &default_opts),
      ("{ []: 1 }", &default_opts),
      ("{ Circle: 5.0 }", &strict_opts),
      (r#"{ "Circle" 5.0 }"#, &default_opts),
      (r#"{ "Unknown": 5.0 }"#, &default_opts),
      (r#"{ "Circle": "bad" }"#, &default_opts),
      (r#"{ "Circle": 5.0, }"#, &strict_opts),
      (r#"{ "Circle": 5.0, "Other": 1 }"#, &default_opts),
      (r#"{ "Circle": 5.0 "Other": 1 }"#, &strict_opts),
      (r#"{ "Circle": 5.0"#, &default_opts),
      (r#"{ "Unit": 123 }"#, &default_opts),
      (r#"{ "Pair": 123 }"#, &default_opts),
      (r#"{ "Pair": [1] }"#, &default_opts),
      (r#"{ "Pair": [1, 2 3] }"#, &strict_opts),
      (r#"{ "Rectangle": 123 }"#, &default_opts),
      (r#"{ "Rectangle": { "width": 3.0 } }"#, &default_opts),
    ] {
      assert_depth_zero_after_enum_err::<Shape>(input, opts);
    }
  }

  #[test]
  fn it_should_deserialize_enum_with_jsonc_features() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum Shape {
      Unit,
      Circle(f64),
      Pair(u32, u32),
      Rectangle {
        width: f64,
        height: f64,
      },
      #[serde(rename = "true")]
      True(u32),
    }

    // loose property names and trailing commas
    assert_eq!(
      parse_to_serde_value::<Shape>(r#"{ Circle: 5.0 }"#, &Default::default()).unwrap(),
      Shape::Circle(5.0)
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(r#"{ "Circle": 5.0, }"#, &Default::default()).unwrap(),
      Shape::Circle(5.0)
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(r#"{ Circle: 5.0, }"#, &Default::default()).unwrap(),
      Shape::Circle(5.0)
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(r#"{ 'Circle': 5.0, }"#, &Default::default()).unwrap(),
      Shape::Circle(5.0)
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(r#"'Unit'"#, &Default::default()).unwrap(),
      Shape::Unit
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(r#""\u0055nit""#, &Default::default()).unwrap(),
      Shape::Unit
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(r#"{ "\u0043ircle": 5.0 }"#, &Default::default()).unwrap(),
      Shape::Circle(5.0)
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(r#"{ Unit: null, }"#, &Default::default()).unwrap(),
      Shape::Unit
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(r#"{ true: 1, }"#, &Default::default()).unwrap(),
      Shape::True(1)
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(r#"{ Pair: [1, 2,], }"#, &Default::default()).unwrap(),
      Shape::Pair(1, 2)
    );
    assert_eq!(
      parse_to_serde_value::<Shape>(
        r#"{
          // comment before key
          Rectangle /* after key */ : /* before value */ {
            width: 3.0,
            height: 4.0,
          } /* after value */ , /* after comma */
        }"#,
        &Default::default(),
      )
      .unwrap(),
      Shape::Rectangle {
        width: 3.0,
        height: 4.0,
      }
    );
  }

  #[test]
  fn it_should_enforce_strict_mode_and_error_positions_for_enum() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum Shape {
      Unit,
      Circle(f64),
      Pair(u32, u32),
      Rectangle { width: f64, height: f64 },
    }

    // strict: loose property name points at `Circle`, not `{`
    let err = parse_to_serde_value::<Shape>(
      r#"{ Circle: 5.0 }"#,
      &ParseOptions {
        allow_loose_object_property_names: false,
        ..Default::default()
      },
    )
    .unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedStringObjectProperty));
    assert_eq!(
      err.to_string(),
      "Expected string for object property on line 1 column 3"
    );

    // strict: trailing comma points at the comma
    let err = parse_to_serde_value::<Shape>(
      r#"{ "Circle": 5.0, }"#,
      &ParseOptions {
        allow_trailing_commas: false,
        ..Default::default()
      },
    )
    .unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed));
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 16");

    // strict: trailing comma with comment still points at the comma
    let err = parse_to_serde_value::<Shape>(
      r#"{ "Circle": 5.0, /* comment */ }"#,
      &ParseOptions {
        allow_trailing_commas: false,
        allow_comments: true,
        ..Default::default()
      },
    )
    .unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed));
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 16");

    // empty `{}` errors at `}`
    let err = parse_to_serde_value::<Shape>("{}", &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "expected a key for enum variant on line 1 column 2");
    let err = parse_to_serde_value_strict::<Shape>("{   }").unwrap_err();
    assert_eq!(err.to_string(), "expected a key for enum variant on line 1 column 5");

    // multi-property errors at the second key (both default and strict)
    let err = parse_to_serde_value::<Shape>(r#"{ "Circle": 5.0, "Other": 1 }"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "unexpected extra property in enum on line 1 column 18");
    let err = parse_to_serde_value_strict::<Shape>(r#"{ "Circle": 5.0, "Other": 1 }"#).unwrap_err();
    assert_eq!(err.to_string(), "unexpected extra property in enum on line 1 column 18");

    // missing-comma multi-property: ExpectedComma in strict mode, extra property in loose mode
    let err = parse_to_serde_value_strict::<Shape>(r#"{ "Circle": 5.0 "Other": 1 }"#).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma));
    assert_eq!(err.to_string(), "Expected comma on line 1 column 16");
    let err = parse_to_serde_value::<Shape>(r#"{ "Circle": 5.0 "Other": 1 }"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "unexpected extra property in enum on line 1 column 17");

    // unexpected key tokens point at the unexpected token, not `{`
    let err = parse_to_serde_value::<Shape>("{ []: 1 }", &Default::default()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedTokenInObject));
    assert_eq!(err.to_string(), "Unexpected token in object on line 1 column 3");
    let err = parse_to_serde_value_strict::<Shape>("{ , }").unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedTokenInObject));
    assert_eq!(err.to_string(), "Unexpected token in object on line 1 column 3");

    // missing colon and unterminated object
    let err = parse_to_serde_value::<Shape>(r#"{ "Circle" 5.0 }"#, &Default::default()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedColonAfterObjectKey));
    assert_eq!(
      err.to_string(),
      "Expected colon after the string or word in object property on line 1 column 12"
    );
    let err = parse_to_serde_value::<Shape>("{", &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "Unterminated object on line 1 column 2");
    let err = parse_to_serde_value::<Shape>(r#"{ "Circle": 5.0"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "Unterminated object on line 1 column 16");

    // unknown variant points at the variant key, not `{`
    let err = parse_to_serde_value::<Shape>("{\n  \"Unknown\": 5.0\n}", &Default::default()).unwrap_err();
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("unknown variant"), "got: {}", err);

    // non-enum tokens
    let err = parse_to_serde_value::<Shape>("123", &Default::default()).unwrap_err();
    assert_eq!(
      err.to_string(),
      "expected a string or object for enum on line 1 column 1"
    );
    let err = parse_to_serde_value::<Shape>("asdf", &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "Unexpected word on line 1 column 1");
  }

  #[test]
  fn it_should_report_accurate_positions_for_object_variant_access() {
    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum Shape {
      Unit,
      Pair(u32, u32),
      Rectangle { width: f64, height: f64 },
    }

    // unit_variant errors point at the value token, not `{`
    let err = parse_to_serde_value::<Shape>(r#"{ "Unit": 123 }"#, &Default::default()).unwrap_err();
    assert_eq!(err.line_display(), 1);
    assert_eq!(err.column_display(), 11);
    assert!(err.to_string().contains("invalid type"), "got: {}", err);
    let err = parse_to_serde_value::<Shape>(r#"{ "Unit": }"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "Unexpected close brace on line 1 column 11");
    let err = parse_to_serde_value::<Shape>(r#"{ "Unit":"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "unexpected end of input on line 1 column 10");

    // tuple_variant errors point at the value / `[` token, not `{`
    let err = parse_to_serde_value::<Shape>(r#"{ "Pair": 123 }"#, &Default::default()).unwrap_err();
    assert_eq!(
      err.to_string(),
      "expected an array for tuple variant on line 1 column 11"
    );
    let err = parse_to_serde_value::<Shape>(r#"{ "Pair": {} }"#, &Default::default()).unwrap_err();
    assert_eq!(
      err.to_string(),
      "expected an array for tuple variant on line 1 column 11"
    );
    let err = parse_to_serde_value::<Shape>(r#"{ "Pair": [1] }"#, &Default::default()).unwrap_err();
    assert_eq!(err.line_display(), 1);
    assert_eq!(err.column_display(), 11);
    assert!(err.to_string().contains("invalid length"), "got: {}", err);
    let err = parse_to_serde_value::<Shape>(r#"{ "Pair": }"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "Unexpected close brace on line 1 column 11");
    let err = parse_to_serde_value::<Shape>(r#"{ "Pair":"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "unexpected end of input on line 1 column 10");
    let err = parse_to_serde_value_strict::<Shape>(r#"{ "Pair": [1, 2,] }"#).unwrap_err();
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 16");
    let err = parse_to_serde_value_strict::<Shape>(r#"{ "Pair": [1, 2 3] }"#).unwrap_err();
    assert_eq!(err.to_string(), "Expected comma on line 1 column 16");

    // struct_variant errors point at the value / inner `{` token, not outer `{`
    let err = parse_to_serde_value::<Shape>(r#"{ "Rectangle": 123 }"#, &Default::default()).unwrap_err();
    assert_eq!(
      err.to_string(),
      "expected an object for struct variant on line 1 column 16"
    );
    let err = parse_to_serde_value::<Shape>(r#"{ "Rectangle": [3.0, 4.0] }"#, &Default::default()).unwrap_err();
    assert_eq!(
      err.to_string(),
      "expected an object for struct variant on line 1 column 16"
    );
    let err = parse_to_serde_value::<Shape>(r#"{ "Rectangle": { "width": 3.0 } }"#, &Default::default()).unwrap_err();
    assert_eq!(err.line_display(), 1);
    assert_eq!(err.column_display(), 16);
    assert!(err.to_string().contains("missing field `height`"), "got: {}", err);
    let err = parse_to_serde_value::<Shape>(r#"{ "Rectangle": }"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "Unexpected close brace on line 1 column 16");
    let err = parse_to_serde_value::<Shape>(r#"{ "Rectangle":"#, &Default::default()).unwrap_err();
    assert_eq!(err.to_string(), "unexpected end of input on line 1 column 15");
    let err = parse_to_serde_value_strict::<Shape>(r#"{ "Rectangle": { "width": 3.0, "height": 4.0, } }"#).unwrap_err();
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 45");
  }

  #[track_caller]
  fn assert_depth_zero_after_enum_err<T: ::serde::de::DeserializeOwned>(text: &str, options: &ParseOptions) {
    let mut parser = JsoncParser::new(text, options);
    assert!(T::deserialize(&mut parser).is_err(), "expected error for: {}", text);
    for _ in 0..512 {
      parser
        .enter_container()
        .unwrap_or_else(|e| panic!("container depth leaked for `{}`: {}", text, e));
    }
    assert!(matches!(
      parser.enter_container().unwrap_err().kind(),
      ParseErrorKind::NestingDepthExceeded
    ));
  }

  #[test]
  fn it_should_parse_loose_property_name_followed_by_comment() {
    let result = parse_to_serde_value::<SerdeValue>(
      "{ foo/*comment*/: 1, bar//comment\n: 2, café/*comment*/: 3 }",
      &Default::default(),
    )
    .unwrap();
    assert_eq!(result, serde_json::json!({ "foo": 1, "bar": 2, "café": 3 }));

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct Config {
      foo: u32,
      bar: u32,
    }
    let config: Config = parse_to_serde_value("{ foo/*comment*/: 1, bar//comment\n: 2 }", &Default::default()).unwrap();
    assert_eq!(config, Config { foo: 1, bar: 2 });

    assert_has_error("{ foo/bar: 1 }", "Unexpected token on line 1 column 3");
    assert_has_error("{ a&b: 1 }", "Unexpected token on line 1 column 3");
  }

  #[test]
  fn it_should_report_unexpected_word_before_structural_punctuation() {
    for (text, expected_range, expected_msg) in [
      ("[foo]", Range::new(1, 4), "Unexpected word on line 1 column 2"),
      (r#"{"a": foo}"#, Range::new(6, 9), "Unexpected word on line 1 column 7"),
      (
        r#"{"a": foo, "b": 1}"#,
        Range::new(6, 9),
        "Unexpected word on line 1 column 7",
      ),
    ] {
      let err = parse_to_serde_value::<SerdeValue>(text, &Default::default()).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnexpectedWord), "input: {text}");
      assert_eq!(err.range(), expected_range, "input: {text}");
      assert_eq!(err.to_string(), expected_msg, "input: {text}");
    }

    assert_has_strict_error(r#"{"a": NaN}"#, "Unexpected word on line 1 column 7");
    assert_has_error(
      "{ foo{} }",
      "Expected colon after the string or word in object property on line 1 column 6",
    );
  }

  #[test]
  fn it_should_deserialize_typed_map_keys() {
    let options = ParseOptions::default();

    // newtype string key (clean, escaped, and loose JSONC)
    #[derive(::serde::Deserialize, Debug, PartialEq, Eq, Hash)]
    #[serde(crate = "::serde")]
    struct StrKey(String);

    let map: HashMap<StrKey, u32> = parse_to_serde_value(r#"{ "a": 1, "b\nc": 2, d: 3 }"#, &options).unwrap();
    assert_eq!(
      map,
      HashMap::from([
        (StrKey("a".to_string()), 1),
        (StrKey("b\nc".to_string()), 2),
        (StrKey("d".to_string()), 3),
      ])
    );

    // newtype integer key
    #[derive(::serde::Deserialize, Debug, PartialEq, Eq, Hash)]
    #[serde(crate = "::serde")]
    struct IntKey(u32);

    let map: HashMap<IntKey, u32> = parse_to_serde_value(r#"{ "1": 10, 2: 20 }"#, &options).unwrap();
    assert_eq!(map, HashMap::from([(IntKey(1), 10), (IntKey(2), 20)]));

    // integer keys (quoted JSON and unquoted JSONC)
    let u32_map: HashMap<u32, String> = parse_to_serde_value(r#"{ "1": "a", 2: "b" }"#, &options).unwrap();
    assert_eq!(u32_map, HashMap::from([(1, "a".to_string()), (2, "b".to_string())]));

    let i8_map: HashMap<i8, u32> = parse_to_serde_value(r#"{ "-128": 1, 127: 2 }"#, &options).unwrap();
    assert_eq!(i8_map, HashMap::from([(-128, 1), (127, 2)]));

    let i16_map: HashMap<i16, u32> = parse_to_serde_value(r#"{ "-32768": 1, 32767: 2 }"#, &options).unwrap();
    assert_eq!(i16_map, HashMap::from([(-32768, 1), (32767, 2)]));

    let i32_map: HashMap<i32, u32> = parse_to_serde_value(r#"{ "-5": 1, -10: 2 }"#, &options).unwrap();
    assert_eq!(i32_map, HashMap::from([(-5, 1), (-10, 2)]));

    let i64_map: HashMap<i64, u32> =
      parse_to_serde_value(r#"{ "-9223372036854775808": 1, "9223372036854775807": 2 }"#, &options).unwrap();
    assert_eq!(i64_map, HashMap::from([(i64::MIN, 1), (i64::MAX, 2)]));

    let i128_map: HashMap<i128, u32> = parse_to_serde_value(
      r#"{ "-170141183460469231731687303715884105728": 1, "170141183460469231731687303715884105727": 2 }"#,
      &options,
    )
    .unwrap();
    assert_eq!(i128_map, HashMap::from([(i128::MIN, 1), (i128::MAX, 2)]));

    let u8_map: HashMap<u8, u32> = parse_to_serde_value(r#"{ "0": 1, "255": 2 }"#, &options).unwrap();
    assert_eq!(u8_map, HashMap::from([(0, 1), (255, 2)]));

    let u16_map: HashMap<u16, u32> = parse_to_serde_value(r#"{ "0": 1, "65535": 2 }"#, &options).unwrap();
    assert_eq!(u16_map, HashMap::from([(0, 1), (65535, 2)]));

    let u64_map: HashMap<u64, u32> = parse_to_serde_value(r#"{ "18446744073709551615": 1 }"#, &options).unwrap();
    assert_eq!(u64_map, HashMap::from([(u64::MAX, 1)]));

    let u128_map: HashMap<u128, u32> =
      parse_to_serde_value(r#"{ "340282366920938463463374607431768211455": 1 }"#, &options).unwrap();
    assert_eq!(u128_map, HashMap::from([(u128::MAX, 1)]));

    // boolean keys (quoted JSON and unquoted JSONC)
    let bool_map: HashMap<bool, u32> = parse_to_serde_value(r#"{ "true": 1, "false": 2 }"#, &options).unwrap();
    assert_eq!(bool_map, HashMap::from([(true, 1), (false, 2)]));
    let bool_map_loose: HashMap<bool, u32> = parse_to_serde_value("{ true: 1, false: 2 }", &options).unwrap();
    assert_eq!(bool_map_loose, HashMap::from([(true, 1), (false, 2)]));

    // Option<K> keys always visit Some (matching serde_json)
    let opt_str_map: HashMap<Option<String>, u32> = parse_to_serde_value(r#"{ "a": 1, "null": 2 }"#, &options).unwrap();
    assert_eq!(
      opt_str_map,
      HashMap::from([(Some("a".to_string()), 1), (Some("null".to_string()), 2)])
    );
    let sj_opt: HashMap<Option<String>, u32> = serde_json::from_str(r#"{ "a": 1, "null": 2 }"#).unwrap();
    assert_eq!(opt_str_map, sj_opt);

    let opt_int_map: HashMap<Option<u32>, u32> = parse_to_serde_value(r#"{ "7": 1 }"#, &options).unwrap();
    assert_eq!(opt_int_map, HashMap::from([(Some(7), 1)]));

    // char keys (clean and escaped)
    let char_map: HashMap<char, u32> = parse_to_serde_value(r#"{ "x": 1, "\u0061": 2 }"#, &options).unwrap();
    assert_eq!(char_map, HashMap::from([('x', 1), ('a', 2)]));

    // unit enum keys (quoted, escaped, and loose JSONC)
    #[derive(::serde::Deserialize, Debug, PartialEq, Eq, Hash)]
    #[serde(crate = "::serde")]
    enum Color {
      Red,
      Green,
      Blue,
    }

    let color_map: HashMap<Color, u32> =
      parse_to_serde_value(r#"{ "Red": 1, "\u0047reen": 2, Blue: 3 }"#, &options).unwrap();
    assert_eq!(
      color_map,
      HashMap::from([(Color::Red, 1), (Color::Green, 2), (Color::Blue, 3)])
    );

    // float keys via custom visitors calling deserialize_f32 / deserialize_f64
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct F32Key(u32);

    impl<'de> ::serde::Deserialize<'de> for F32Key {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct F32Visitor;
        impl Visitor<'_> for F32Visitor {
          type Value = F32Key;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an f32")
          }
          fn visit_f32<E: ::serde::de::Error>(self, v: f32) -> Result<Self::Value, E> {
            Ok(F32Key(v.to_bits()))
          }
        }
        deserializer.deserialize_f32(F32Visitor)
      }
    }

    #[derive(Debug, PartialEq, Eq, Hash)]
    struct F64Key(u64);

    impl<'de> ::serde::Deserialize<'de> for F64Key {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct F64Visitor;
        impl Visitor<'_> for F64Visitor {
          type Value = F64Key;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an f64")
          }
          fn visit_f64<E: ::serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Ok(F64Key(v.to_bits()))
          }
        }
        deserializer.deserialize_f64(F64Visitor)
      }
    }

    let f32_map: HashMap<F32Key, u32> = parse_to_serde_value(r#"{ "1.5": 1, -0.0: 2 }"#, &options).unwrap();
    assert_eq!(
      f32_map,
      HashMap::from([(F32Key(1.5f32.to_bits()), 1), (F32Key((-0.0f32).to_bits()), 2)])
    );

    let f64_map: HashMap<F64Key, u32> = parse_to_serde_value(r#"{ "2.25": 1, 0.5: 2, "1e+2": 3 }"#, &options).unwrap();
    assert_eq!(
      f64_map,
      HashMap::from([
        (F64Key(2.25f64.to_bits()), 1),
        (F64Key(0.5f64.to_bits()), 2),
        (F64Key(100.0f64.to_bits()), 3),
      ])
    );

    // zero-copy borrowing for clean quoted and loose keys, owned for escaped keys
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct ZeroCopyKey<'a>(Cow<'a, str>);

    impl<'de> ::serde::Deserialize<'de> for ZeroCopyKey<'de> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ZeroCopyVisitor;
        impl<'de> Visitor<'de> for ZeroCopyVisitor {
          type Value = ZeroCopyKey<'de>;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a string")
          }
          fn visit_borrowed_str<E: ::serde::de::Error>(self, v: &'de str) -> Result<Self::Value, E> {
            Ok(ZeroCopyKey(Cow::Borrowed(v)))
          }
          fn visit_string<E: ::serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
            Ok(ZeroCopyKey(Cow::Owned(v)))
          }
          fn visit_str<E: ::serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(ZeroCopyKey(Cow::Owned(v.to_string())))
          }
        }
        deserializer.deserialize_str(ZeroCopyVisitor)
      }
    }

    let text = r#"{ "clean": 1, "esc\naped": 2, loose: 3 }"#;
    let mut parser = JsoncParser::new(text, &options);
    let borrowed_map = <HashMap<ZeroCopyKey<'_>, u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    let entries: Vec<(bool, &str, u32)> = [("clean", 1), ("esc\naped", 2), ("loose", 3)]
      .into_iter()
      .map(|(k, expected_v)| {
        let (key, &v) = borrowed_map.get_key_value(&ZeroCopyKey(Cow::Borrowed(k))).unwrap();
        assert_eq!(v, expected_v);
        (matches!(key.0, Cow::Borrowed(_)), key.0.as_ref(), v)
      })
      .collect();
    assert_eq!(
      entries,
      vec![(true, "clean", 1), (false, "esc\naped", 2), (true, "loose", 3)]
    );

    // &'de str keys also borrow directly from the source
    let text = r#"{ "clean": 1, loose: 2 }"#;
    let mut parser = JsoncParser::new(text, &options);
    let str_map = <HashMap<&str, u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    assert_eq!(str_map, HashMap::from([("clean", 1), ("loose", 2)]));
  }

  #[test]
  fn it_should_report_accurate_positions_for_invalid_map_keys() {
    let options = ParseOptions::default();

    // invalid integer key points at the offending key
    let text = "{\n  \"1\": \"a\",\n  \"bad\": \"b\"\n}";
    let err = parse_to_serde_value::<HashMap<u32, String>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(16, 21));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("invalid type"), "got: {err}");

    // negative and overflowing integer keys point at the offending key
    let text = "{\n  \"-1\": \"a\"\n}";
    let err = parse_to_serde_value::<HashMap<u32, String>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 8));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);

    let text = "{\n  \"99999999999999999999\": \"a\"\n}";
    let err = parse_to_serde_value::<HashMap<u32, String>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 26));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);

    // invalid boolean key
    let text = "{\n  \"true\": 1,\n  \"yes\": 2\n}";
    let err = parse_to_serde_value::<HashMap<bool, u32>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(17, 22));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("invalid type"), "got: {err}");

    // invalid char key (multi-char and empty)
    let text = "{\n  \"x\": 1,\n  \"ab\": 2\n}";
    let err = parse_to_serde_value::<HashMap<char, u32>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(14, 18));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);

    let text = "{\n  \"\": 1\n}";
    let err = parse_to_serde_value::<HashMap<char, u32>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 6));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);

    // invalid unit enum key
    #[derive(::serde::Deserialize, Debug, PartialEq, Eq, Hash)]
    #[serde(crate = "::serde")]
    enum Color {
      Red,
      Green,
    }
    let text = "{\n  \"Red\": 1,\n  \"Blue\": 2\n}";
    let err = parse_to_serde_value::<HashMap<Color, u32>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(16, 22));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("unknown variant"), "got: {err}");

    // invalid newtype key
    #[derive(::serde::Deserialize, Debug, PartialEq, Eq, Hash)]
    #[serde(crate = "::serde")]
    struct IntKey(u32);
    let text = "{\n  \"1\": 1,\n  \"nope\": 2\n}";
    let err = parse_to_serde_value::<HashMap<IntKey, u32>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(14, 20));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);

    // invalid and non-finite float keys
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct F32Key(u32);
    impl<'de> ::serde::Deserialize<'de> for F32Key {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct F32Visitor;
        impl Visitor<'_> for F32Visitor {
          type Value = F32Key;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an f32")
          }
          fn visit_f32<E: ::serde::de::Error>(self, v: f32) -> Result<Self::Value, E> {
            Ok(F32Key(v.to_bits()))
          }
        }
        deserializer.deserialize_f32(F32Visitor)
      }
    }

    #[derive(Debug, PartialEq, Eq, Hash)]
    struct F64Key(u64);
    impl<'de> ::serde::Deserialize<'de> for F64Key {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct F64Visitor;
        impl Visitor<'_> for F64Visitor {
          type Value = F64Key;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an f64")
          }
          fn visit_f64<E: ::serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Ok(F64Key(v.to_bits()))
          }
        }
        deserializer.deserialize_f64(F64Visitor)
      }
    }

    for bad in [
      "\"NaN\"",
      "\"Infinity\"",
      "\"-Infinity\"",
      "\"1e39\"",
      "\"+1.5\"",
      "\"01.5\"",
      "\"-00.5\"",
      "\".5\"",
      "\"5.\"",
      "\"bad\"",
    ] {
      let text = format!("{{\n  {bad}: 1\n}}");
      let err = parse_to_serde_value::<HashMap<F32Key, u32>>(&text, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(4, 4 + bad.len()), "key: {bad}");
      assert_eq!(err.line_display(), 2, "key: {bad}");
      assert_eq!(err.column_display(), 3, "key: {bad}");
    }

    for bad in [
      "\"NaN\"",
      "\"Infinity\"",
      "\"-Infinity\"",
      "\"1e400\"",
      "\"+1.5\"",
      "\"01.5\"",
      "\"-00.5\"",
      "\".5\"",
      "\"5.\"",
      "\"bad\"",
    ] {
      let text = format!("{{\n  {bad}: 1\n}}");
      let err = parse_to_serde_value::<HashMap<F64Key, u32>>(&text, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(4, 4 + bad.len()), "key: {bad}");
      assert_eq!(err.line_display(), 2, "key: {bad}");
      assert_eq!(err.column_display(), 3, "key: {bad}");
    }

    // non-JSON numeric formats (-0, leading +, leading zeros) are rejected for integer keys
    for bad in ["\"-0\"", "\"+1\"", "\"+0\"", "\"01\"", "\"00\"", "\"-01\"", "\"-00\""] {
      let text = format!("{{\n  {bad}: 1\n}}");
      let err = parse_to_serde_value::<HashMap<i64, u32>>(&text, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(4, 4 + bad.len()), "i64 key: {bad}");
      assert_eq!(err.line_display(), 2, "i64 key: {bad}");
      assert_eq!(err.column_display(), 3, "i64 key: {bad}");

      let err = parse_to_serde_value::<HashMap<u64, u32>>(&text, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(4, 4 + bad.len()), "u64 key: {bad}");
      assert_eq!(err.line_display(), 2, "u64 key: {bad}");
      assert_eq!(err.column_display(), 3, "u64 key: {bad}");
    }

    // non-unit enum variant as a map key reports the key range
    #[derive(::serde::Deserialize, Debug, PartialEq, Eq, Hash)]
    #[serde(crate = "::serde")]
    enum NonUnit {
      Tuple(u32),
    }
    let text = "{\n  \"Tuple\": 1\n}";
    let err = parse_to_serde_value::<HashMap<NonUnit, u32>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 11));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);

    // escaped key failing zero-copy &'de str deserialization reports the key range
    let text = "{\n  \"a\\nb\": 1\n}";
    let mut parser = JsoncParser::new(text, &options);
    let err = <HashMap<&str, u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 10));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);
  }

  #[test]
  fn it_should_report_accurate_positions_for_unknown_duplicate_and_missing_fields() {
    let options = ParseOptions::default();

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde", deny_unknown_fields)]
    #[allow(dead_code)]
    struct StrictConfig {
      a: u32,
    }

    // deny_unknown_fields points at the unknown key, not `{`
    let text = "{\n  \"a\": 1,\n  \"unknown\": 2\n}";
    let err = parse_to_serde_value::<StrictConfig>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(14, 23));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("unknown field"), "got: {err}");

    // loose JSONC unknown key points at the word
    let text = "{\n  a: 1,\n  unknown: 2\n}";
    let err = parse_to_serde_value::<StrictConfig>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(12, 19));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("unknown field"), "got: {err}");

    // duplicate_field points at the duplicate key, not `{`
    let text = "{\n  \"a\": 1,\n  \"a\": 2\n}";
    let err = parse_to_serde_value::<StrictConfig>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(14, 17));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("duplicate field"), "got: {err}");

    // escaped duplicate key points at the escaped key's source range
    let text = "{\n  \"a\": 1,\n  \"\\u0061\": 2\n}";
    let err = parse_to_serde_value::<StrictConfig>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(14, 22));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("duplicate field"), "got: {err}");

    // duplicate_field and unknown_field inside an enum struct variant point at the inner key
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde", deny_unknown_fields)]
    #[allow(dead_code)]
    enum Shape {
      Rect { width: f64, height: f64 },
    }
    let text = "{\n  \"Rect\": {\n    \"width\": 1.0,\n    \"width\": 2.0\n  }\n}";
    let err = parse_to_serde_value::<Shape>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(36, 43));
    assert_eq!(err.line_display(), 4);
    assert_eq!(err.column_display(), 5);
    assert!(err.to_string().contains("duplicate field"), "got: {err}");

    let text = "{\n  \"Rect\": {\n    \"width\": 1.0,\n    \"extra\": 2.0\n  }\n}";
    let err = parse_to_serde_value::<Shape>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(36, 43));
    assert_eq!(err.line_display(), 4);
    assert_eq!(err.column_display(), 5);
    assert!(err.to_string().contains("unknown field"), "got: {err}");

    // missing_field points at the enclosing `{`
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct TwoFields {
      a: u32,
      b: u32,
    }
    let text = "{\n  \"a\": 1\n}";
    let err = parse_to_serde_value::<TwoFields>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(0, 1));
    assert_eq!(err.line_display(), 1);
    assert_eq!(err.column_display(), 1);
    assert!(err.to_string().contains("missing field `b`"), "got: {err}");

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct Outer {
      inner: TwoFields,
    }
    let text = "{\n  \"inner\": {\n    \"a\": 1\n  }\n}";
    let err = parse_to_serde_value::<Outer>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(13, 14));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 12);
    assert!(err.to_string().contains("missing field `b`"), "got: {err}");
  }

  #[test]
  fn it_should_report_accurate_positions_for_post_token_deserialization_errors() {
    let options = ParseOptions::default();

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde", untagged)]
    #[allow(dead_code)]
    enum Untagged {
      Int(u32),
      Obj { x: u32 },
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde", tag = "t")]
    #[allow(dead_code)]
    enum Tagged {
      A { x: u32 },
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct WithUntagged {
      a: u32,
      v: Untagged,
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct WithTagged {
      item: Tagged,
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    enum Wrapper<T> {
      Wrap(T),
    }

    // untagged at root after leading comment
    let text = "// comment\n\"bad\"";
    let err = parse_to_serde_value::<Untagged>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(11, 16));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 1);
    assert!(err.to_string().contains("did not match any variant"), "got: {err}");

    // untagged container at root after leading comment
    let text = "// comment\n{\n  \"x\": \"bad\"\n}";
    let err = parse_to_serde_value::<Untagged>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(11, text.len()));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 1);

    // untagged inside object field (primitive value)
    let text = "{\n  \"a\": 1,\n  \"v\": \"bad\"\n}";
    let err = parse_to_serde_value::<WithUntagged>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(19, 24));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 8);

    // untagged inside object field (nested container value)
    let text = "{\n  \"a\": 1,\n  \"v\": {\n    \"x\": \"bad\"\n  }\n}";
    let err = parse_to_serde_value::<WithUntagged>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(19, 39));
    assert_eq!(&text[err.range().start..err.range().end], "{\n    \"x\": \"bad\"\n  }");
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 8);

    // untagged inside array
    let text = "[\n  1,\n  \"bad\"\n]";
    let err = parse_to_serde_value::<Vec<Untagged>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(9, 14));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);

    // untagged inside externally-tagged enum newtype variant
    let text = "{\n  \"Wrap\": \"bad\"\n}";
    let err = parse_to_serde_value::<Wrapper<Untagged>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(12, 17));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 11);

    // internally-tagged enum at root after comment, in object, in array, and in enum variant
    let text = "// comment\n{\n  \"t\": \"A\",\n  \"x\": \"bad\"\n}";
    let err = parse_to_serde_value::<Tagged>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(11, text.len()));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 1);

    let expected_tagged_obj = "{\n    \"t\": \"A\",\n    \"x\": \"bad\"\n  }";
    let text = "{\n  \"item\": {\n    \"t\": \"A\",\n    \"x\": \"bad\"\n  }\n}";
    let err = parse_to_serde_value::<WithTagged>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(12, 46));
    assert_eq!(&text[err.range().start..err.range().end], expected_tagged_obj);
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 11);

    let text = "[\n  {\n    \"t\": \"A\",\n    \"x\": \"bad\"\n  }\n]";
    let err = parse_to_serde_value::<Vec<Tagged>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 38));
    assert_eq!(&text[err.range().start..err.range().end], expected_tagged_obj);
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);

    let text = "{\n  \"Wrap\": {\n    \"t\": \"A\",\n    \"x\": \"bad\"\n  }\n}";
    let err = parse_to_serde_value::<Wrapper<Tagged>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(12, 46));
    assert_eq!(&text[err.range().start..err.range().end], expected_tagged_obj);
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 11);

    // deserialize_with rejecting a deserialized value (including null via Option)
    fn deserialize_positive<'de, D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
      let value = <u32 as ::serde::Deserialize>::deserialize(deserializer)?;
      if value == 0 {
        return Err(::serde::de::Error::custom("must be positive"));
      }
      Ok(value)
    }

    fn deserialize_non_null<'de, D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
      match <Option<u32> as ::serde::Deserialize>::deserialize(deserializer)? {
        Some(v) => Ok(v),
        None => Err(::serde::de::Error::custom("must not be null")),
      }
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct WithCustom {
      #[serde(deserialize_with = "deserialize_positive")]
      positive: u32,
      #[serde(deserialize_with = "deserialize_non_null")]
      required: u32,
    }

    let text = "{\n  \"positive\": 0,\n  \"required\": 1\n}";
    let err = parse_to_serde_value::<WithCustom>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(16, 17));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 15);
    assert_eq!(err.to_string(), "must be positive on line 2 column 15");

    let text = "{\n  \"positive\": 1,\n  \"required\": null\n}";
    let err = parse_to_serde_value::<WithCustom>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(33, 37));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 15);
    assert_eq!(err.to_string(), "must not be null on line 3 column 15");

    // try_from at root, in object, in array, and in enum variant
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde", try_from = "u32")]
    #[allow(dead_code)]
    struct NonZero(u32);

    impl TryFrom<u32> for NonZero {
      type Error = &'static str;
      fn try_from(value: u32) -> Result<Self, Self::Error> {
        if value == 0 {
          Err("must be non-zero")
        } else {
          Ok(Self(value))
        }
      }
    }

    let err = parse_to_serde_value::<NonZero>("// comment\n0", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(11, 12));
    assert_eq!(err.to_string(), "must be non-zero on line 2 column 1");

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct WithTryFrom {
      n: NonZero,
    }
    let err = parse_to_serde_value::<WithTryFrom>("{\n  \"n\": 0\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(9, 10));
    assert_eq!(err.to_string(), "must be non-zero on line 2 column 8");

    let err = parse_to_serde_value::<Vec<NonZero>>("[\n  1,\n  0\n]", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(9, 10));
    assert_eq!(err.to_string(), "must be non-zero on line 3 column 3");

    let err = parse_to_serde_value::<Wrapper<NonZero>>("{\n  \"Wrap\": 0\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(12, 13));
    assert_eq!(err.to_string(), "must be non-zero on line 2 column 11");

    // comments immediately preceding a value are skipped before recording value_start
    let text = "{\n  \"a\": 1,\n  \"v\": // comment\n  \"bad\"\n}";
    let err = parse_to_serde_value::<WithUntagged>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(32, 37));
    assert_eq!(err.line_display(), 4);
    assert_eq!(err.column_display(), 3);

    let text = "[\n  /* c */ \"bad\"\n]";
    let err = parse_to_serde_value::<Vec<Untagged>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(12, 17));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 11);

    let text = "[\n  1,\n  /* c */ \"bad\"\n]";
    let err = parse_to_serde_value::<Vec<Untagged>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(17, 22));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 11);

    let text = "{\n  \"Wrap\": // comment\n  \"bad\"\n}";
    let err = parse_to_serde_value::<Wrapper<Untagged>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(25, 30));
    assert_eq!(err.line_display(), 3);
    assert_eq!(err.column_display(), 3);

    // comment-only root input reports the EOF position for post-token errors
    let text = "// comment\n";
    let err = parse_to_serde_value::<Untagged>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(text.len(), text.len()));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 1);
  }

  #[test]
  fn it_should_drain_unconsumed_pending_tokens_for_non_consuming_deserializers() {
    #[derive(Debug, PartialEq, Eq)]
    struct NoRead;

    impl<'de> ::serde::Deserialize<'de> for NoRead {
      fn deserialize<D: ::serde::Deserializer<'de>>(_deserializer: D) -> Result<Self, D::Error> {
        Ok(NoRead)
      }
    }

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    enum Wrapper {
      Wrap(NoRead),
    }

    let default_opts = ParseOptions::default();
    let strict_opts = strict_options();

    // root value with empty/comment input, valid values, trailing values, and syntax errors
    assert_eq!(
      parse_to_serde_value::<NoRead>("// comment\n", &default_opts).unwrap(),
      NoRead
    );
    let err = parse_to_serde_value::<NoRead>("// comment\n", &strict_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::CommentsNotAllowed), "got: {err}");

    for opts in [&default_opts, &strict_opts] {
      assert_eq!(parse_to_serde_value::<NoRead>("", opts).unwrap(), NoRead);
      assert_eq!(parse_to_serde_value::<NoRead>("   ", opts).unwrap(), NoRead);
      assert_eq!(parse_to_serde_value::<NoRead>("1", opts).unwrap(), NoRead);
      assert_eq!(
        parse_to_serde_value::<NoRead>(r#"{"a": [1, 2]}"#, opts).unwrap(),
        NoRead
      );

      let err = parse_to_serde_value::<NoRead>("1 2", opts).unwrap_err();
      assert!(
        matches!(err.kind(), ParseErrorKind::MultipleRootJsonValues),
        "got: {err}"
      );
      assert_eq!(
        err.to_string(),
        "Text cannot contain more than one JSON value on line 1 column 3"
      );

      let err = parse_to_serde_value::<NoRead>("{bad}", opts).unwrap_err();
      assert!(
        matches!(
          err.kind(),
          ParseErrorKind::ExpectedColonAfterObjectKey | ParseErrorKind::ExpectedStringObjectProperty
        ),
        "got: {err}"
      );

      let err = parse_to_serde_value::<NoRead>("[1, 2", opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnterminatedArray), "got: {err}");

      for (bad, expected_kind) in [
        ("}", ParseErrorKind::UnexpectedCloseBrace),
        ("]", ParseErrorKind::UnexpectedCloseBracket),
        (",", ParseErrorKind::UnexpectedComma),
        (":", ParseErrorKind::UnexpectedColon),
        ("foo", ParseErrorKind::UnexpectedWord),
      ] {
        let err = parse_to_serde_value::<NoRead>(bad, opts).unwrap_err();
        assert_eq!(
          std::mem::discriminant(err.kind()),
          std::mem::discriminant(&expected_kind),
          "input: {bad}, got: {err}"
        );
      }
    }

    assert_eq!(parse_to_serde_value::<NoRead>("[1 2]", &default_opts).unwrap(), NoRead);
    let err = parse_to_serde_value::<NoRead>("[1 2]", &strict_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");

    assert_eq!(parse_to_serde_value::<NoRead>("[1,]", &default_opts).unwrap(), NoRead);
    let err = parse_to_serde_value::<NoRead>("[1,]", &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
      "got: {err}"
    );

    assert_eq!(
      parse_to_serde_value::<NoRead>("{ a: 1 }", &default_opts).unwrap(),
      NoRead
    );
    let err = parse_to_serde_value::<NoRead>("{ a: 1 }", &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::ExpectedStringObjectProperty),
      "got: {err}"
    );

    // sequences: Vec, tuple, and fixed-size array
    for opts in [&default_opts, &strict_opts] {
      assert_eq!(parse_to_serde_value::<Vec<NoRead>>("[1]", opts).unwrap(), vec![NoRead]);
      assert_eq!(
        parse_to_serde_value::<Vec<NoRead>>(r#"[1, {"a": [2, 3]}, "x"]"#, opts).unwrap(),
        vec![NoRead, NoRead, NoRead]
      );
      assert_eq!(
        parse_to_serde_value::<(NoRead, u32)>("[1, 2]", opts).unwrap(),
        (NoRead, 2)
      );
      assert_eq!(
        parse_to_serde_value::<(NoRead, u32)>(r#"[{"a": [1, 2]}, 42]"#, opts).unwrap(),
        (NoRead, 42)
      );
      assert_eq!(parse_to_serde_value::<[NoRead; 1]>("[1]", opts).unwrap(), [NoRead]);
      assert_eq!(parse_to_serde_value::<[NoRead; 1]>("[1, 2]", opts).unwrap(), [NoRead]);

      let err = parse_to_serde_value::<Vec<NoRead>>("[{bad}]", opts).unwrap_err();
      assert!(
        matches!(
          err.kind(),
          ParseErrorKind::ExpectedColonAfterObjectKey | ParseErrorKind::ExpectedStringObjectProperty
        ),
        "got: {err}"
      );

      for (bad, expected_kind) in [
        ("[,]", ParseErrorKind::UnexpectedComma),
        ("[}]", ParseErrorKind::UnexpectedCloseBrace),
        ("[:]", ParseErrorKind::UnexpectedColon),
        ("[foo]", ParseErrorKind::UnexpectedWord),
      ] {
        let err = parse_to_serde_value::<Vec<NoRead>>(bad, opts).unwrap_err();
        assert_eq!(
          std::mem::discriminant(err.kind()),
          std::mem::discriminant(&expected_kind),
          "input: {bad}, got: {err}"
        );
      }
    }

    assert_eq!(
      parse_to_serde_value::<Vec<NoRead>>("[1 2]", &default_opts).unwrap(),
      vec![NoRead, NoRead]
    );
    let err = parse_to_serde_value::<Vec<NoRead>>("[1 2]", &strict_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");
    assert_eq!(err.to_string(), "Expected comma on line 1 column 3");

    assert_eq!(
      parse_to_serde_value::<Vec<NoRead>>("[1,]", &default_opts).unwrap(),
      vec![NoRead]
    );
    let err = parse_to_serde_value::<Vec<NoRead>>("[1,]", &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
      "got: {err}"
    );
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 3");

    assert_eq!(
      parse_to_serde_value::<[NoRead; 1]>("[1 2]", &default_opts).unwrap(),
      [NoRead]
    );
    let err = parse_to_serde_value::<[NoRead; 1]>("[1 2]", &strict_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");

    assert_eq!(
      parse_to_serde_value::<[NoRead; 1]>("[1,]", &default_opts).unwrap(),
      [NoRead]
    );
    let err = parse_to_serde_value::<[NoRead; 1]>("[1,]", &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
      "got: {err}"
    );

    // map values and enum newtype variants (deserialize_value)
    for opts in [&default_opts, &strict_opts] {
      let map = parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a": 1, "b": {"c": [2, 3]}}"#, opts).unwrap();
      assert_eq!(
        map,
        HashMap::from([("a".to_string(), NoRead), ("b".to_string(), NoRead)])
      );

      let err = parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a": {bad}}"#, opts).unwrap_err();
      assert!(
        matches!(
          err.kind(),
          ParseErrorKind::ExpectedColonAfterObjectKey | ParseErrorKind::ExpectedStringObjectProperty
        ),
        "got: {err}"
      );

      let err = parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a":"#, opts).unwrap_err();
      assert_eq!(err.to_string(), "unexpected end of input on line 1 column 6");

      let err = parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a": }"#, opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnexpectedCloseBrace), "got: {err}");

      let err = parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a": ,}"#, opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnexpectedComma), "got: {err}");

      let err = parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a": foo}"#, opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnexpectedWord), "got: {err}");

      assert_eq!(
        parse_to_serde_value::<Wrapper>(r#"{"Wrap": {"k": [1, 2]}}"#, opts).unwrap(),
        Wrapper::Wrap(NoRead)
      );
      let err = parse_to_serde_value::<Wrapper>(r#"{"Wrap": {bad}}"#, opts).unwrap_err();
      assert!(
        matches!(
          err.kind(),
          ParseErrorKind::ExpectedColonAfterObjectKey | ParseErrorKind::ExpectedStringObjectProperty
        ),
        "got: {err}"
      );
      let err = parse_to_serde_value::<Wrapper>(r#"{"Wrap":"#, opts).unwrap_err();
      assert_eq!(err.to_string(), "unexpected end of input on line 1 column 9");
      let err = parse_to_serde_value::<Wrapper>(r#"{"Wrap": }"#, opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnexpectedCloseBrace), "got: {err}");
      let err = parse_to_serde_value::<Wrapper>(r#"{"Wrap": 1, "Extra": 2}"#, opts).unwrap_err();
      assert_eq!(err.to_string(), "unexpected extra property in enum on line 1 column 13");
    }

    assert!(parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a": 1 "b": 2}"#, &default_opts).is_ok());
    let err = parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a": 1 "b": 2}"#, &strict_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");
    assert_eq!(err.to_string(), "Expected comma on line 1 column 8");

    assert!(parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a": 1,}"#, &default_opts).is_ok());
    let err = parse_to_serde_value::<HashMap<String, NoRead>>(r#"{"a": 1,}"#, &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
      "got: {err}"
    );
    assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 8");

    // Option<NoRead> and nested Option<Option<NoRead>>
    for opts in [&default_opts, &strict_opts] {
      assert_eq!(parse_to_serde_value::<Option<NoRead>>("", opts).unwrap(), None);
      assert_eq!(parse_to_serde_value::<Option<NoRead>>("null", opts).unwrap(), None);
      assert_eq!(parse_to_serde_value::<Option<NoRead>>("1", opts).unwrap(), Some(NoRead));
      assert_eq!(
        parse_to_serde_value::<Option<NoRead>>(r#"{"a": [1, 2]}"#, opts).unwrap(),
        Some(NoRead)
      );
      assert_eq!(
        parse_to_serde_value::<Vec<Option<NoRead>>>(r#"[null, 1, {"a": 2}]"#, opts).unwrap(),
        vec![None, Some(NoRead), Some(NoRead)]
      );
      assert_eq!(
        parse_to_serde_value::<Option<Option<NoRead>>>("1", opts).unwrap(),
        Some(Some(NoRead))
      );

      let err = parse_to_serde_value::<Option<NoRead>>("1 2", opts).unwrap_err();
      assert!(
        matches!(err.kind(), ParseErrorKind::MultipleRootJsonValues),
        "got: {err}"
      );
      let err = parse_to_serde_value::<Option<NoRead>>("{bad}", opts).unwrap_err();
      assert!(
        matches!(
          err.kind(),
          ParseErrorKind::ExpectedColonAfterObjectKey | ParseErrorKind::ExpectedStringObjectProperty
        ),
        "got: {err}"
      );
      let err = parse_to_serde_value::<Option<Option<NoRead>>>("{bad}", opts).unwrap_err();
      assert!(
        matches!(
          err.kind(),
          ParseErrorKind::ExpectedColonAfterObjectKey | ParseErrorKind::ExpectedStringObjectProperty
        ),
        "got: {err}"
      );
    }

    // nesting depth enforcement and unwinding when draining unconsumed values
    let depth_512 = format!("{}{}", "[".repeat(512), "]".repeat(512));
    let depth_513 = format!("{}{}", "[".repeat(513), "]".repeat(513));
    assert_eq!(
      parse_to_serde_value::<NoRead>(&depth_512, &default_opts).unwrap(),
      NoRead
    );
    let err = parse_to_serde_value::<NoRead>(&depth_513, &default_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded), "got: {err}");
    assert_depth_zero_after_enum_err::<Option<NoRead>>(&depth_513, &default_opts);
    assert_depth_zero_after_enum_err::<Vec<NoRead>>(&depth_513, &default_opts);

    let map_deep = format!(r#"{{"a": {depth_512}}}"#);
    let err = parse_to_serde_value::<HashMap<String, NoRead>>(&map_deep, &default_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded), "got: {err}");
    assert_depth_zero_after_enum_err::<HashMap<String, NoRead>>(&map_deep, &default_opts);

    let wrap_deep = format!(r#"{{"Wrap": {depth_512}}}"#);
    let err = parse_to_serde_value::<Wrapper>(&wrap_deep, &default_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded), "got: {err}");
    assert_depth_zero_after_enum_err::<Wrapper>(&wrap_deep, &default_opts);
    assert_depth_zero_after_enum_err::<Wrapper>(r#"{"Wrap": {bad}}"#, &default_opts);
    assert_depth_zero_after_enum_err::<Wrapper>(r#"{"Wrap":"#, &default_opts);
  }

  #[test]
  fn it_should_clear_pending_tokens_when_deserializer_errors_without_reading() {
    #[derive(Debug)]
    struct AlwaysErr;

    impl<'de> ::serde::Deserialize<'de> for AlwaysErr {
      fn deserialize<D: ::serde::Deserializer<'de>>(_deserializer: D) -> Result<Self, D::Error> {
        Err(::serde::de::Error::custom("boom"))
      }
    }

    let default_opts = ParseOptions::default();
    let strict_opts = strict_options();

    // error position attaches before discarding the pending token
    let err = parse_to_serde_value::<AlwaysErr>("\n  42", &default_opts).unwrap_err();
    assert_eq!(err.range(), Range::new(3, 5));
    assert_eq!(err.to_string(), "boom on line 2 column 3");

    let err = parse_to_serde_value::<AlwaysErr>("", &default_opts).unwrap_err();
    assert_eq!(err.range(), Range::new(0, 0));
    assert_eq!(err.to_string(), "boom on line 1 column 1");

    let err = parse_to_serde_value::<AlwaysErr>("}", &default_opts).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedCloseBrace), "got: {err}");

    // malformed or disallowed tokens fail with the scanner error rather than the visitor's error
    let err = parse_to_serde_value::<AlwaysErr>("-", &default_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::ExpectedDigitFollowingNegativeSign),
      "got: {err}"
    );
    let err = parse_to_serde_value::<AlwaysErr>("1e", &default_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::ExpectedPlusMinusOrDigitInNumberLiteral),
      "got: {err}"
    );
    let err = parse_to_serde_value::<AlwaysErr>("\"unterminated", &default_opts).unwrap_err();
    assert!(
      matches!(
        err.kind(),
        ParseErrorKind::String(crate::ParseStringErrorKind::UnterminatedStringLiteral)
      ),
      "got: {err}"
    );
    let err = parse_to_serde_value::<AlwaysErr>("+1", &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::UnaryPlusNumbersNotAllowed),
      "got: {err}"
    );
    let err = parse_to_serde_value::<AlwaysErr>("0x1", &strict_opts).unwrap_err();
    assert!(
      matches!(err.kind(), ParseErrorKind::HexadecimalNumbersNotAllowed),
      "got: {err}"
    );

    // direct deserialize_option drains the unread value after an error
    let mut parser = JsoncParser::new("\n  {\"k\": [1, 2]}", &default_opts);
    let err = <Option<AlwaysErr> as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
    assert_eq!(err.range(), Range::new(3, 4));
    assert_eq!(err.to_string(), "boom on line 2 column 3");
    assert!(parser.scan().unwrap().is_none());

    // custom seq visitor catches Err from AlwaysErr / Option<AlwaysErr> and continues iteration
    #[derive(Debug, PartialEq)]
    struct CatchSeq {
      err_msg: String,
      next: Option<u32>,
    }

    impl<'de> ::serde::Deserialize<'de> for CatchSeq {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CatchSeqVisitor;

        impl<'de> Visitor<'de> for CatchSeqVisitor {
          type Value = CatchSeq;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an array")
          }

          fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let err_msg = seq.next_element::<AlwaysErr>().unwrap_err().to_string();
            let next = seq.next_element::<u32>()?;
            Ok(CatchSeq { err_msg, next })
          }
        }

        deserializer.deserialize_seq(CatchSeqVisitor)
      }
    }

    #[derive(Debug, PartialEq)]
    struct CatchOptionSeq {
      err_msg: String,
      next: Option<u32>,
    }

    impl<'de> ::serde::Deserialize<'de> for CatchOptionSeq {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CatchOptionSeqVisitor;

        impl<'de> Visitor<'de> for CatchOptionSeqVisitor {
          type Value = CatchOptionSeq;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an array")
          }

          fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let err_msg = seq.next_element::<Option<AlwaysErr>>().unwrap_err().to_string();
            let next = seq.next_element::<u32>()?;
            Ok(CatchOptionSeq { err_msg, next })
          }
        }

        deserializer.deserialize_seq(CatchOptionSeqVisitor)
      }
    }

    // custom map visitor catches Err from AlwaysErr and continues to the next entry
    #[derive(Debug, PartialEq)]
    struct CatchMap {
      err_msg: String,
      second: Option<(String, u32)>,
    }

    impl<'de> ::serde::Deserialize<'de> for CatchMap {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CatchMapVisitor;

        impl<'de> Visitor<'de> for CatchMapVisitor {
          type Value = CatchMap;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an object")
          }

          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            assert_eq!(map.next_key::<String>()?.as_deref(), Some("a"));
            let err_msg = map.next_value::<AlwaysErr>().unwrap_err().to_string();
            let second = map.next_entry::<String, u32>()?;
            Ok(CatchMap { err_msg, second })
          }
        }

        deserializer.deserialize_map(CatchMapVisitor)
      }
    }

    for opts in [&default_opts, &strict_opts] {
      assert_eq!(
        parse_to_serde_value::<CatchSeq>("[1, 2]", opts).unwrap(),
        CatchSeq {
          err_msg: "boom on line 1 column 2".to_string(),
          next: Some(2),
        }
      );
      assert_eq!(
        parse_to_serde_value::<CatchSeq>(r#"[{"k": [1, 2]}, 42]"#, opts).unwrap(),
        CatchSeq {
          err_msg: "boom on line 1 column 2".to_string(),
          next: Some(42),
        }
      );
      assert_eq!(
        parse_to_serde_value::<CatchOptionSeq>(r#"[{"k": [1, 2]}, 42]"#, opts).unwrap(),
        CatchOptionSeq {
          err_msg: "boom on line 1 column 2".to_string(),
          next: Some(42),
        }
      );
      assert_eq!(
        parse_to_serde_value::<CatchMap>(r#"{"a": {"k": [1, 2]}, "b": 42}"#, opts).unwrap(),
        CatchMap {
          err_msg: "boom on line 1 column 7".to_string(),
          second: Some(("b".to_string(), 42)),
        }
      );

      // malformed drained container after caught AlwaysErr does not panic or leak depth
      for malformed in ["[{bad}, 42]", "[{bad: 1"] {
        let mut parser = JsoncParser::new(malformed, opts);
        let _ = <CatchSeq as ::serde::Deserialize>::deserialize(&mut parser);
        for _ in 0..512 {
          parser
            .enter_container()
            .unwrap_or_else(|e| panic!("container depth leaked for `{malformed}`: {e}"));
        }
        assert!(matches!(
          parser.enter_container().unwrap_err().kind(),
          ParseErrorKind::NestingDepthExceeded
        ));
      }
      assert_depth_zero_after_enum_err::<CatchSeq>("[{bad: 1", opts);
      assert_depth_zero_after_enum_err::<CatchMap>(r#"{"a": {bad: 1"#, opts);
    }

    // discard-draining a container at nesting depth 512 unwinds depth cleanly
    #[derive(Debug)]
    enum DeepErr {
      #[allow(dead_code)]
      Leaf(AlwaysErr),
      #[allow(dead_code)]
      List(Vec<DeepErr>),
    }

    impl<'de> ::serde::Deserialize<'de> for DeepErr {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DeepErrVisitor;

        impl<'de> Visitor<'de> for DeepErrVisitor {
          type Value = DeepErr;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("nested array")
          }

          fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut items = Vec::new();
            while let Some(elem) = seq.next_element::<DeepErr>()? {
              items.push(elem);
            }
            Ok(DeepErr::List(items))
          }

          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            assert_eq!(map.next_key::<String>()?.as_deref(), Some("leaf"));
            Ok(DeepErr::Leaf(map.next_value::<AlwaysErr>()?))
          }
        }

        deserializer.deserialize_any(DeepErrVisitor)
      }
    }

    // 511 outer arrays + 1 object = depth 512; AlwaysErr fails on `{}` whose discard-drain hits depth 513
    let deep_err_json = format!(r#"{}{{"leaf": {{}}}}{}"#, "[".repeat(511), "]".repeat(511));
    let err = parse_to_serde_value::<DeepErr>(&deep_err_json, &default_opts).unwrap_err();
    assert!(err.to_string().starts_with("boom on line 1 column "), "got: {err}");
    assert_depth_zero_after_enum_err::<DeepErr>(&deep_err_json, &default_opts);
  }

  #[test]
  fn it_should_reject_non_value_start_tokens_before_option_visitor() {
    #[derive(Debug)]
    struct RejectSome;

    impl<'de> ::serde::Deserialize<'de> for RejectSome {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RejectSomeVisitor;

        impl<'de> Visitor<'de> for RejectSomeVisitor {
          type Value = RejectSome;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("null")
          }

          fn visit_none<E: ::serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(RejectSome)
          }

          fn visit_some<D: ::serde::Deserializer<'de>>(self, _deserializer: D) -> Result<Self::Value, D::Error> {
            Err(::serde::de::Error::custom("value not allowed"))
          }
        }

        deserializer.deserialize_option(RejectSomeVisitor)
      }
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    struct FieldHolder {
      a: RejectSome,
    }

    let default_opts = ParseOptions::default();
    let strict_opts = strict_options();

    for opts in [&default_opts, &strict_opts] {
      for (bad, expected_kind) in [
        ("}", ParseErrorKind::UnexpectedCloseBrace),
        ("]", ParseErrorKind::UnexpectedCloseBracket),
        (",", ParseErrorKind::UnexpectedComma),
        (":", ParseErrorKind::UnexpectedColon),
        ("foo", ParseErrorKind::UnexpectedWord),
      ] {
        // direct deserialize_option rejects structural and bare-word tokens before visit_some
        let mut parser = JsoncParser::new(bad, opts);
        let err = <RejectSome as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
        assert_eq!(
          std::mem::discriminant(err.kind()),
          std::mem::discriminant(&expected_kind),
          "direct input: {bad}, got: {err}"
        );

        let mut parser = JsoncParser::new(bad, opts);
        let err = <Option<u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
        assert_eq!(
          std::mem::discriminant(err.kind()),
          std::mem::discriminant(&expected_kind),
          "direct Option<u32> input: {bad}, got: {err}"
        );

        let obj_input = format!(r#"{{"a": {bad}}}"#);
        let err = parse_to_serde_value::<FieldHolder>(&obj_input, opts).unwrap_err();
        assert_eq!(
          std::mem::discriminant(err.kind()),
          std::mem::discriminant(&expected_kind),
          "object input: {obj_input}, got: {err}"
        );
      }

      for (bad_arr, expected_kind) in [
        ("[}]", ParseErrorKind::UnexpectedCloseBrace),
        ("[,]", ParseErrorKind::UnexpectedComma),
        ("[:]", ParseErrorKind::UnexpectedColon),
        ("[foo]", ParseErrorKind::UnexpectedWord),
      ] {
        let err = parse_to_serde_value::<Vec<RejectSome>>(bad_arr, opts).unwrap_err();
        assert_eq!(
          std::mem::discriminant(err.kind()),
          std::mem::discriminant(&expected_kind),
          "array input: {bad_arr}, got: {err}"
        );
      }

      // valid value-start tokens still reach visit_some and drain the unread value on error
      let mut parser = JsoncParser::new("\n  {\"x\": 1}", opts);
      let err = <RejectSome as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
      assert_eq!(err.range(), Range::new(3, 4));
      assert_eq!(err.to_string(), "value not allowed on line 2 column 3");
      assert!(parser.scan().unwrap().is_none());
    }
  }

  #[test]
  fn it_should_drain_unread_variant_values_in_enum_objects() {
    #[derive(Debug, PartialEq)]
    struct DropVariantAccess(String);

    impl<'de> ::serde::Deserialize<'de> for DropVariantAccess {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DropVariantVisitor;

        impl<'de> Visitor<'de> for DropVariantVisitor {
          type Value = DropVariantAccess;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an enum")
          }

          fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
            let (name, _variant) = data.variant::<String>()?;
            Ok(DropVariantAccess(name))
          }
        }

        deserializer.deserialize_enum("DropVariantAccess", &["A", "B"], DropVariantVisitor)
      }
    }

    #[derive(Debug, PartialEq)]
    struct SkipVariantSeed;

    impl<'de> ::serde::Deserialize<'de> for SkipVariantSeed {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct SkipVariantVisitor;

        impl<'de> Visitor<'de> for SkipVariantVisitor {
          type Value = SkipVariantSeed;

          fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an enum")
          }

          fn visit_enum<A: EnumAccess<'de>>(self, _data: A) -> Result<Self::Value, A::Error> {
            Ok(SkipVariantSeed)
          }
        }

        deserializer.deserialize_enum("SkipVariantSeed", &["A", "B"], SkipVariantVisitor)
      }
    }

    #[track_caller]
    fn assert_unread_enum_cases<T: ::serde::de::DeserializeOwned + std::fmt::Debug + PartialEq>(
      expected_a: T,
      expected_pair: Vec<T>,
    ) {
      let default_opts = ParseOptions::default();
      let strict_opts = strict_options();

      for opts in [&default_opts, &strict_opts] {
        assert_eq!(parse_to_serde_value::<T>(r#""A""#, opts).unwrap(), expected_a);
        assert_eq!(parse_to_serde_value::<T>(r#"{"A": 123}"#, opts).unwrap(), expected_a);
        assert_eq!(parse_to_serde_value::<T>(r#"{"A": [1, 2]}"#, opts).unwrap(), expected_a);
        assert_eq!(
          parse_to_serde_value::<T>(r#"{"A": {"nested": [true, null, "x"]}}"#, opts).unwrap(),
          expected_a
        );
        assert_eq!(
          parse_to_serde_value::<Vec<T>>(r#"[{"A": 123}, {"B": [1, 2]}]"#, opts).unwrap(),
          expected_pair
        );

        let err = parse_to_serde_value::<T>(r#"{"A": }"#, opts).unwrap_err();
        assert!(matches!(err.kind(), ParseErrorKind::UnexpectedCloseBrace), "got: {err}");
        assert_eq!(err.to_string(), "Unexpected close brace on line 1 column 7");

        let err = parse_to_serde_value::<T>(r#"{"A": ,}"#, opts).unwrap_err();
        assert!(matches!(err.kind(), ParseErrorKind::UnexpectedComma), "got: {err}");
        assert_eq!(err.to_string(), "Unexpected comma on line 1 column 7");

        let err = parse_to_serde_value::<T>(r#"{"A": ]}"#, opts).unwrap_err();
        assert!(
          matches!(err.kind(), ParseErrorKind::UnexpectedCloseBracket),
          "got: {err}"
        );

        let err = parse_to_serde_value::<T>(r#"{"A": foo}"#, opts).unwrap_err();
        assert!(matches!(err.kind(), ParseErrorKind::UnexpectedWord), "got: {err}");

        let err = parse_to_serde_value::<T>(r#"{"A":"#, opts).unwrap_err();
        assert_eq!(err.to_string(), "unexpected end of input on line 1 column 6");

        let err = parse_to_serde_value::<T>(r#"{"A": {bad}}"#, opts).unwrap_err();
        assert!(
          matches!(
            err.kind(),
            ParseErrorKind::ExpectedColonAfterObjectKey | ParseErrorKind::ExpectedStringObjectProperty
          ),
          "got: {err}"
        );

        let err = parse_to_serde_value::<T>(r#"{"A": [1, 2"#, opts).unwrap_err();
        assert!(matches!(err.kind(), ParseErrorKind::UnterminatedArray), "got: {err}");

        let err = parse_to_serde_value::<T>(r#"{"A": 123, "B": 456}"#, opts).unwrap_err();
        assert_eq!(err.to_string(), "unexpected extra property in enum on line 1 column 12");

        let err = parse_to_serde_value::<T>(r#"{"A": 123"#, opts).unwrap_err();
        assert!(matches!(err.kind(), ParseErrorKind::UnterminatedObject), "got: {err}");
      }

      // trailing and missing commas around and inside drained variant values
      assert_eq!(
        parse_to_serde_value::<T>(r#"{"A": 123,}"#, &default_opts).unwrap(),
        expected_a
      );
      let err = parse_to_serde_value::<T>(r#"{"A": 123,}"#, &strict_opts).unwrap_err();
      assert!(
        matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
        "got: {err}"
      );
      assert_eq!(err.to_string(), "Trailing commas are not allowed on line 1 column 10");

      let err = parse_to_serde_value::<T>(r#"{"A": 123 "B": 456}"#, &default_opts).unwrap_err();
      assert_eq!(err.to_string(), "unexpected extra property in enum on line 1 column 11");
      let err = parse_to_serde_value::<T>(r#"{"A": 123 "B": 456}"#, &strict_opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");
      assert_eq!(err.to_string(), "Expected comma on line 1 column 10");

      assert_eq!(
        parse_to_serde_value::<T>(r#"{"A": [1 2]}"#, &default_opts).unwrap(),
        expected_a
      );
      let err = parse_to_serde_value::<T>(r#"{"A": [1 2]}"#, &strict_opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::ExpectedComma), "got: {err}");

      assert_eq!(
        parse_to_serde_value::<T>(r#"{"A": [1,]}"#, &default_opts).unwrap(),
        expected_a
      );
      let err = parse_to_serde_value::<T>(r#"{"A": [1,]}"#, &strict_opts).unwrap_err();
      assert!(
        matches!(err.kind(), ParseErrorKind::TrailingCommasNotAllowed),
        "got: {err}"
      );

      // nesting depth limit and container unwinding
      let mut seq_json = String::from("[");
      for i in 0..600 {
        if i > 0 {
          seq_json += ",";
        }
        seq_json += r#"{"A":[1,2]}"#;
      }
      seq_json += "]";
      assert_eq!(
        parse_to_serde_value::<Vec<T>>(&seq_json, &default_opts).unwrap().len(),
        600
      );

      let depth_511 = format!(r#"{{"A": {}{}}}"#, "[".repeat(511), "]".repeat(511));
      assert_eq!(
        parse_to_serde_value::<T>(&depth_511, &default_opts).unwrap(),
        expected_a
      );

      let depth_512 = format!(r#"{{"A": {}{}}}"#, "[".repeat(512), "]".repeat(512));
      let err = parse_to_serde_value::<T>(&depth_512, &default_opts).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded), "got: {err}");
      assert_depth_zero_after_enum_err::<T>(&depth_512, &default_opts);

      for (input, opts) in [
        (r#"{"A": }"#, &default_opts),
        (r#"{"A": ,}"#, &default_opts),
        (r#"{"A":"#, &default_opts),
        (r#"{"A": {bad}}"#, &default_opts),
        (r#"{"A": 123, "B": 456}"#, &default_opts),
        (r#"{"A": 123,}"#, &strict_opts),
        (r#"{"A": 123 "B": 456}"#, &strict_opts),
      ] {
        assert_depth_zero_after_enum_err::<T>(input, opts);
      }
    }

    assert_unread_enum_cases(
      DropVariantAccess("A".to_string()),
      vec![DropVariantAccess("A".to_string()), DropVariantAccess("B".to_string())],
    );
    assert_unread_enum_cases(SkipVariantSeed, vec![SkipVariantSeed, SkipVariantSeed]);
  }

  #[test]
  fn it_should_reject_out_of_order_next_value_seed_in_map_access() {
    #[derive(Debug)]
    struct ValueBeforeKey;

    impl<'de> ::serde::Deserialize<'de> for ValueBeforeKey {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
          type Value = ValueBeforeKey;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an object")
          }
          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let _: SerdeValue = map.next_value()?;
            Ok(ValueBeforeKey)
          }
        }
        deserializer.deserialize_map(V)
      }
    }

    #[derive(Debug)]
    struct DoubleValue;

    impl<'de> ::serde::Deserialize<'de> for DoubleValue {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
          type Value = DoubleValue;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an object")
          }
          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let _ = map.next_key::<String>()?;
            let _ = map.next_value::<u32>()?;
            let _: SerdeValue = map.next_value()?;
            Ok(DoubleValue)
          }
        }
        deserializer.deserialize_map(V)
      }
    }

    #[derive(Debug)]
    struct ValueAfterFinished;

    impl<'de> ::serde::Deserialize<'de> for ValueAfterFinished {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
          type Value = ValueAfterFinished;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an object")
          }
          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            while map.next_entry::<String, SerdeValue>()?.is_some() {}
            let _: SerdeValue = map.next_value()?;
            Ok(ValueAfterFinished)
          }
        }
        deserializer.deserialize_map(V)
      }
    }

    #[derive(Debug, PartialEq)]
    struct RecoverOutOfOrder(Vec<(String, u32)>);

    impl<'de> ::serde::Deserialize<'de> for RecoverOutOfOrder {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
          type Value = RecoverOutOfOrder;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an object")
          }
          fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            // reject in BeforeFirst without mutating state or scanning
            assert!(
              map
                .next_value::<SerdeValue>()
                .unwrap_err()
                .to_string()
                .starts_with("next_value_seed called before next_key_seed")
            );

            let mut entries = Vec::new();
            while let Some((k, v)) = map.next_entry::<String, u32>()? {
              entries.push((k, v));
              // reject in AfterEntry without mutating state or scanning
              assert!(
                map
                  .next_value::<SerdeValue>()
                  .unwrap_err()
                  .to_string()
                  .starts_with("next_value_seed called before next_key_seed")
              );
            }

            // reject in Finished without scanning past `}`
            assert!(
              map
                .next_value::<SerdeValue>()
                .unwrap_err()
                .to_string()
                .starts_with("next_value_seed called before next_key_seed")
            );

            Ok(RecoverOutOfOrder(entries))
          }
        }
        deserializer.deserialize_map(V)
      }
    }

    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    enum EnumMap {
      Wrap(ValueBeforeKey),
    }

    let default_opts = ParseOptions::default();
    let strict_opts = strict_options();

    for opts in [&default_opts, &strict_opts] {
      // reject in BeforeFirst state
      for input in ["{}", r#"{"a": 1}"#] {
        let err = parse_to_serde_value::<ValueBeforeKey>(input, opts).unwrap_err();
        assert_eq!(
          err.to_string(),
          "next_value_seed called before next_key_seed on line 1 column 1"
        );
        assert_depth_zero_after_enum_err::<ValueBeforeKey>(input, opts);
      }

      let err = parse_to_serde_value::<EnumMap>(r#"{"Wrap": {"a": 1}}"#, opts).unwrap_err();
      assert_eq!(
        err.to_string(),
        "next_value_seed called before next_key_seed on line 1 column 10"
      );
      assert_depth_zero_after_enum_err::<EnumMap>(r#"{"Wrap": {"a": 1}}"#, opts);

      // reject in AfterEntry state (including malformed `: 2` right after the first value)
      for input in [r#"{"a": 1, "b": 2}"#, r#"{"a": 1 : 2}"#] {
        let err = parse_to_serde_value::<DoubleValue>(input, opts).unwrap_err();
        assert_eq!(
          err.to_string(),
          "next_value_seed called before next_key_seed on line 1 column 7"
        );
        assert_depth_zero_after_enum_err::<DoubleValue>(input, opts);
      }

      // reject in Finished state
      let err = parse_to_serde_value::<ValueAfterFinished>("{}", opts).unwrap_err();
      assert_eq!(
        err.to_string(),
        "next_value_seed called before next_key_seed on line 1 column 2"
      );
      assert_depth_zero_after_enum_err::<ValueAfterFinished>("{}", opts);

      let err = parse_to_serde_value::<ValueAfterFinished>(r#"{"a": 1}"#, opts).unwrap_err();
      assert_eq!(
        err.to_string(),
        "next_value_seed called before next_key_seed on line 1 column 8"
      );
      assert_depth_zero_after_enum_err::<ValueAfterFinished>(r#"{"a": 1}"#, opts);

      let err = parse_to_serde_value::<Vec<ValueAfterFinished>>(r#"[{"a": 1}, {"b": 2}]"#, opts).unwrap_err();
      assert_eq!(
        err.to_string(),
        "next_value_seed called before next_key_seed on line 1 column 9"
      );
      assert_depth_zero_after_enum_err::<Vec<ValueAfterFinished>>(r#"[{"a": 1}, {"b": 2}]"#, opts);

      // catching out-of-order errors leaves scanner and MapState intact
      assert_eq!(
        parse_to_serde_value::<Vec<RecoverOutOfOrder>>(r#"[{"a": 1, "b": 2}, {"c": 3}]"#, opts).unwrap(),
        vec![
          RecoverOutOfOrder(vec![("a".to_string(), 1), ("b".to_string(), 2)]),
          RecoverOutOfOrder(vec![("c".to_string(), 3)]),
        ]
      );
    }
  }

  #[test]
  fn it_should_dispatch_wide_integer_and_bytes_map_keys() {
    let options = ParseOptions::default();

    // saturating narrow and 128-bit integer keys receive wide integer values
    let sat_u8: HashMap<Saturating<u8>, u32> = parse_to_serde_value(r#"{ "300": 1, "-5": 2 }"#, &options).unwrap();
    assert_eq!(sat_u8, HashMap::from([(Saturating(255), 1), (Saturating(0), 2)]));
    let sj_sat_u8: HashMap<Saturating<u8>, u32> = serde_json::from_str(r#"{ "300": 1, "-5": 2 }"#).unwrap();
    assert_eq!(sat_u8, sj_sat_u8);

    let sat_i8: HashMap<Saturating<i8>, u32> =
      parse_to_serde_value(r#"{ "-200": 1, "200": 2, "18446744073709551615": 3 }"#, &options).unwrap();
    assert_eq!(
      sat_i8,
      HashMap::from([(Saturating(i8::MIN), 1), (Saturating(i8::MAX), 3)])
    );
    let sj_sat_i8: HashMap<Saturating<i8>, u32> =
      serde_json::from_str(r#"{ "-200": 1, "200": 2, "18446744073709551615": 3 }"#).unwrap();
    assert_eq!(sat_i8, sj_sat_i8);

    // custom visit_i128-only and visit_u128-only key visitors receive direct 128-bit calls
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct I128OnlyKey(i128);

    impl<'de> ::serde::Deserialize<'de> for I128OnlyKey {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
          type Value = I128OnlyKey;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an i128")
          }
          fn visit_i128<E: ::serde::de::Error>(self, v: i128) -> Result<Self::Value, E> {
            Ok(I128OnlyKey(v))
          }
        }
        deserializer.deserialize_i128(V)
      }
    }

    #[derive(Debug, PartialEq, Eq, Hash)]
    struct U128OnlyKey(u128);

    impl<'de> ::serde::Deserialize<'de> for U128OnlyKey {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
          type Value = U128OnlyKey;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a u128")
          }
          fn visit_u128<E: ::serde::de::Error>(self, v: u128) -> Result<Self::Value, E> {
            Ok(U128OnlyKey(v))
          }
        }
        deserializer.deserialize_u128(V)
      }
    }

    let i128_only: HashMap<I128OnlyKey, u32> = parse_to_serde_value(
      r#"{ "0": 1, "42": 2, "-5": 3, "170141183460469231731687303715884105727": 4, "-170141183460469231731687303715884105728": 5 }"#,
      &options,
    )
    .unwrap();
    assert_eq!(
      i128_only,
      HashMap::from([
        (I128OnlyKey(0), 1),
        (I128OnlyKey(42), 2),
        (I128OnlyKey(-5), 3),
        (I128OnlyKey(i128::MAX), 4),
        (I128OnlyKey(i128::MIN), 5),
      ])
    );

    let u128_only: HashMap<U128OnlyKey, u32> = parse_to_serde_value(
      r#"{ "0": 1, "42": 2, "340282366920938463463374607431768211455": 3 }"#,
      &options,
    )
    .unwrap();
    assert_eq!(
      u128_only,
      HashMap::from([(U128OnlyKey(0), 1), (U128OnlyKey(42), 2), (U128OnlyKey(u128::MAX), 3),])
    );

    let sat_u128: HashMap<Saturating<u128>, u32> =
      parse_to_serde_value(r#"{ "-5": 1, "340282366920938463463374607431768211455": 2 }"#, &options).unwrap();
    assert_eq!(
      sat_u128,
      HashMap::from([(Saturating(0), 1), (Saturating(u128::MAX), 2)])
    );

    let sat_u128_min: HashMap<Saturating<u128>, u32> =
      parse_to_serde_value(r#"{ "-170141183460469231731687303715884105728": 3 }"#, &options).unwrap();
    assert_eq!(sat_u128_min, HashMap::from([(Saturating(0), 3)]));

    let sat_i128: HashMap<Saturating<i128>, u32> = parse_to_serde_value(
      r#"{ "340282366920938463463374607431768211455": 1, "-170141183460469231731687303715884105728": 2 }"#,
      &options,
    )
    .unwrap();
    assert_eq!(
      sat_i128,
      HashMap::from([(Saturating(i128::MAX), 1), (Saturating(i128::MIN), 2)])
    );

    // wide-int visitor calling deserialize_u8 receives full i64/u64 values
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct ViaU8(i128);

    impl<'de> ::serde::Deserialize<'de> for ViaU8 {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct WideVisitor;
        impl Visitor<'_> for WideVisitor {
          type Value = ViaU8;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an integer")
          }
          fn visit_i64<E: ::serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(ViaU8(i128::from(v)))
          }
          fn visit_u64<E: ::serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(ViaU8(i128::from(v)))
          }
        }
        deserializer.deserialize_u8(WideVisitor)
      }
    }

    let wide_map: HashMap<ViaU8, u32> = parse_to_serde_value(
      r#"{ "300": 1, "-5": 2, "18446744073709551615": 3, "-9223372036854775808": 4 }"#,
      &options,
    )
    .unwrap();
    assert_eq!(
      wide_map,
      HashMap::from([
        (ViaU8(300), 1),
        (ViaU8(-5), 2),
        (ViaU8(i128::from(u64::MAX)), 3),
        (ViaU8(i128::from(i64::MIN)), 4),
      ])
    );

    // bytes-only visitor using deserialize_bytes and deserialize_byte_buf
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct BytesOnlyKey<'a>(Cow<'a, [u8]>);

    struct BytesOnlyVisitor;
    impl<'de> Visitor<'de> for BytesOnlyVisitor {
      type Value = BytesOnlyKey<'de>;
      fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("bytes")
      }
      fn visit_borrowed_bytes<E: ::serde::de::Error>(self, v: &'de [u8]) -> Result<Self::Value, E> {
        Ok(BytesOnlyKey(Cow::Borrowed(v)))
      }
      fn visit_byte_buf<E: ::serde::de::Error>(self, v: Vec<u8>) -> Result<Self::Value, E> {
        Ok(BytesOnlyKey(Cow::Owned(v)))
      }
    }

    impl<'de> ::serde::Deserialize<'de> for BytesOnlyKey<'de> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_bytes(BytesOnlyVisitor)
      }
    }

    #[derive(Debug, PartialEq, Eq, Hash)]
    struct ByteBufOnlyKey<'a>(Cow<'a, [u8]>);

    impl<'de> ::serde::Deserialize<'de> for ByteBufOnlyKey<'de> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer
          .deserialize_byte_buf(BytesOnlyVisitor)
          .map(|k| ByteBufOnlyKey(k.0))
      }
    }

    let text = r#"{ "clean": 1, "esc\naped": 2, loose: 3 }"#;
    let mut parser = JsoncParser::new(text, &options);
    let bytes_map = <HashMap<BytesOnlyKey<'_>, u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    let entries: Vec<(bool, &[u8], u32)> = [
      (b"clean".as_slice(), 1),
      (b"esc\naped".as_slice(), 2),
      (b"loose".as_slice(), 3),
    ]
    .into_iter()
    .map(|(k, expected_v)| {
      let (key, &v) = bytes_map.get_key_value(&BytesOnlyKey(Cow::Borrowed(k))).unwrap();
      assert_eq!(v, expected_v);
      (matches!(key.0, Cow::Borrowed(_)), key.0.as_ref(), v)
    })
    .collect();
    assert_eq!(
      entries,
      vec![
        (true, b"clean".as_slice(), 1),
        (false, b"esc\naped".as_slice(), 2),
        (true, b"loose".as_slice(), 3),
      ]
    );

    let mut parser = JsoncParser::new(text, &options);
    let byte_buf_map = <HashMap<ByteBufOnlyKey<'_>, u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    assert!(matches!(
      byte_buf_map
        .get_key_value(&ByteBufOnlyKey(Cow::Borrowed(b"clean")))
        .unwrap()
        .0
        .0,
      Cow::Borrowed(_)
    ));
    assert!(matches!(
      byte_buf_map
        .get_key_value(&ByteBufOnlyKey(Cow::Borrowed(b"esc\naped")))
        .unwrap()
        .0
        .0,
      Cow::Owned(_)
    ));

    // borrowed &[u8] keys work zero-copy for clean/loose keys and fail at key range for escaped keys
    let text = r#"{ "clean": 1, loose: 2 }"#;
    let mut parser = JsoncParser::new(text, &options);
    let slice_map = <HashMap<&[u8], u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    assert_eq!(
      slice_map,
      HashMap::from([(b"clean".as_slice(), 1), (b"loose".as_slice(), 2)])
    );

    let text = "{\n  \"a\\nb\": 1\n}";
    let mut parser = JsoncParser::new(text, &options);
    let err = <HashMap<&[u8], u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 10));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);

    // CString map keys exercise visit_borrowed_bytes -> visit_bytes fallback and interior NUL error positions
    let cstring_map: HashMap<std::ffi::CString, u32> =
      parse_to_serde_value(r#"{ "clean": 1, "esc\naped": 2, loose: 3 }"#, &options).unwrap();
    assert_eq!(
      cstring_map,
      HashMap::from([
        (std::ffi::CString::new("clean").unwrap(), 1),
        (std::ffi::CString::new("esc\naped").unwrap(), 2),
        (std::ffi::CString::new("loose").unwrap(), 3),
      ])
    );
    let err =
      parse_to_serde_value::<HashMap<std::ffi::CString, u32>>("{\n  \"a\\u0000b\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 14));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);
  }

  #[test]
  fn it_should_report_out_of_range_and_invalid_value_for_numeric_map_keys() {
    let options = ParseOptions::default();

    // out-of-range narrow integer keys report invalid value instead of invalid type
    let err = parse_to_serde_value::<HashMap<u8, u32>>("{\n  \"256\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 9));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("invalid value"), "got: {err}");
    assert!(err.to_string().contains("256"), "got: {err}");

    let err = parse_to_serde_value::<HashMap<u8, u32>>("{\n  \"-1\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 8));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);
    assert!(err.to_string().contains("invalid value"), "got: {err}");
    assert!(err.to_string().contains("-1"), "got: {err}");

    let err = parse_to_serde_value::<HashMap<u128, u32>>("{\n  \"-1\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 8));
    assert!(err.to_string().contains("invalid value"), "got: {err}");

    let err =
      parse_to_serde_value::<HashMap<i128, u32>>("{\n  \"170141183460469231731687303715884105728\": 1\n}", &options)
        .unwrap_err();
    assert_eq!(err.range(), Range::new(4, 45));
    assert!(err.to_string().contains("invalid value"), "got: {err}");

    let err = parse_to_serde_value::<HashMap<i8, u32>>("{\n  \"128\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 9));
    assert!(err.to_string().contains("invalid value"), "got: {err}");

    let err = parse_to_serde_value::<HashMap<i64, u32>>("{\n  \"9223372036854775808\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 25));
    assert!(err.to_string().contains("invalid value"), "got: {err}");

    // non-JSON integer formats (hex, float) report invalid type for 64-bit and 128-bit integer keys
    for bad in ["\"0x10\"", "\"1.0\""] {
      let text = format!("{{\n  {bad}: 1\n}}");
      let err = parse_to_serde_value::<HashMap<u64, u32>>(&text, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(4, 4 + bad.len()), "u64 key: {bad}");
      assert!(err.to_string().contains("invalid type"), "u64 key {bad}: {err}");

      let err = parse_to_serde_value::<HashMap<i128, u32>>(&text, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(4, 4 + bad.len()), "i128 key: {bad}");
      assert!(err.to_string().contains("invalid type"), "i128 key {bad}: {err}");

      let err = parse_to_serde_value::<HashMap<u128, u32>>(&text, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(4, 4 + bad.len()), "u128 key: {bad}");
      assert!(err.to_string().contains("invalid type"), "u128 key {bad}: {err}");
    }

    // integer keys overflowing i64/u64 or i128/u128 report Number is out of range
    let text = "{\n  \"99999999999999999999999\": 1\n}";
    let err = parse_to_serde_value::<HashMap<u64, u32>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 29));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let err = parse_to_serde_value::<HashMap<u8, u32>>(text, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 29));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let err =
      parse_to_serde_value::<HashMap<i64, u32>>("{\n  \"-99999999999999999999999\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 30));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let huge_pos = "{\n  \"9999999999999999999999999999999999999999\": 1\n}";
    let err = parse_to_serde_value::<HashMap<u128, u32>>(huge_pos, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 46));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let err = parse_to_serde_value::<HashMap<i128, u32>>(huge_pos, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 46));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let huge_neg = "{\n  \"-9999999999999999999999999999999999999999\": 1\n}";
    let err = parse_to_serde_value::<HashMap<i128, u32>>(huge_neg, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 47));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let err = parse_to_serde_value::<HashMap<u128, u32>>(huge_neg, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 47));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    // float map key overflow reports Number is out of range; non-float strings report invalid type
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct F32Key(u32);
    impl<'de> ::serde::Deserialize<'de> for F32Key {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct F32Visitor;
        impl Visitor<'_> for F32Visitor {
          type Value = F32Key;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an f32")
          }
          fn visit_f32<E: ::serde::de::Error>(self, v: f32) -> Result<Self::Value, E> {
            Ok(F32Key(v.to_bits()))
          }
        }
        deserializer.deserialize_f32(F32Visitor)
      }
    }

    #[derive(Debug, PartialEq, Eq, Hash)]
    struct F64Key(u64);
    impl<'de> ::serde::Deserialize<'de> for F64Key {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct F64Visitor;
        impl Visitor<'_> for F64Visitor {
          type Value = F64Key;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an f64")
          }
          fn visit_f64<E: ::serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
            Ok(F64Key(v.to_bits()))
          }
        }
        deserializer.deserialize_f64(F64Visitor)
      }
    }

    let err = parse_to_serde_value::<HashMap<F32Key, u32>>("{\n  \"1e40\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 10));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let err = parse_to_serde_value::<HashMap<F32Key, u32>>("{\n  \"-1e40\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 11));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let err = parse_to_serde_value::<HashMap<F64Key, u32>>("{\n  \"1e400\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 11));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let err = parse_to_serde_value::<HashMap<F64Key, u32>>("{\n  \"-1e400\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 12));
    assert_eq!(err.to_string(), "Number is out of range on line 2 column 3");

    let err = parse_to_serde_value::<HashMap<F64Key, u32>>("{\n  \"NaN\": 1\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 9));
    assert!(err.to_string().contains("invalid type"), "got: {err}");
  }

  #[test]
  fn it_should_borrow_enum_variants_and_support_typed_variant_tags() {
    let options = ParseOptions::default();

    // zero-copy Cow<'de, str> variant identifier for inspecting borrowed vs owned
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct ZeroCopyStr<'a>(Cow<'a, str>);

    impl<'de> ::serde::Deserialize<'de> for ZeroCopyStr<'de> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ZeroCopyVisitor;
        impl<'de> Visitor<'de> for ZeroCopyVisitor {
          type Value = ZeroCopyStr<'de>;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a string")
          }
          fn visit_borrowed_str<E: ::serde::de::Error>(self, v: &'de str) -> Result<Self::Value, E> {
            Ok(ZeroCopyStr(Cow::Borrowed(v)))
          }
          fn visit_string<E: ::serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
            Ok(ZeroCopyStr(Cow::Owned(v)))
          }
          fn visit_str<E: ::serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(ZeroCopyStr(Cow::Owned(v.to_string())))
          }
        }
        deserializer.deserialize_str(ZeroCopyVisitor)
      }
    }

    // custom enum borrowing &'de str from data.variant() (unit variant)
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct BorrowedUnitEnum<'a>(&'a str);

    impl<'de> ::serde::Deserialize<'de> for BorrowedUnitEnum<'de> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EnumVisitor;
        impl<'de> Visitor<'de> for EnumVisitor {
          type Value = BorrowedUnitEnum<'de>;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a unit enum")
          }
          fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
            let (tag, variant): (&'de str, _) = data.variant()?;
            variant.unit_variant()?;
            Ok(BorrowedUnitEnum(tag))
          }
        }
        deserializer.deserialize_enum("BorrowedUnitEnum", &[], EnumVisitor)
      }
    }

    // custom enum distinguishing borrowed vs owned Cow<'de, str> variant tag (unit or newtype)
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct ZeroCopyUnitEnum<'a>(Cow<'a, str>);

    impl<'de> ::serde::Deserialize<'de> for ZeroCopyUnitEnum<'de> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EnumVisitor;
        impl<'de> Visitor<'de> for EnumVisitor {
          type Value = ZeroCopyUnitEnum<'de>;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a unit enum")
          }
          fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
            let (tag, variant): (ZeroCopyStr<'de>, _) = data.variant()?;
            variant.unit_variant()?;
            Ok(ZeroCopyUnitEnum(tag.0))
          }
        }
        deserializer.deserialize_enum("ZeroCopyUnitEnum", &[], EnumVisitor)
      }
    }

    #[derive(Debug, PartialEq)]
    struct BorrowedNewtypeEnum<'a>(&'a str, u32);

    impl<'de> ::serde::Deserialize<'de> for BorrowedNewtypeEnum<'de> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EnumVisitor;
        impl<'de> Visitor<'de> for EnumVisitor {
          type Value = BorrowedNewtypeEnum<'de>;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a newtype enum")
          }
          fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
            let (tag, variant): (&'de str, _) = data.variant()?;
            let value = variant.newtype_variant()?;
            Ok(BorrowedNewtypeEnum(tag, value))
          }
        }
        deserializer.deserialize_enum("BorrowedNewtypeEnum", &[], EnumVisitor)
      }
    }

    #[derive(Debug, PartialEq)]
    struct ZeroCopyNewtypeEnum<'a>(Cow<'a, str>, u32);

    impl<'de> ::serde::Deserialize<'de> for ZeroCopyNewtypeEnum<'de> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EnumVisitor;
        impl<'de> Visitor<'de> for EnumVisitor {
          type Value = ZeroCopyNewtypeEnum<'de>;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a newtype enum")
          }
          fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
            let (tag, variant): (ZeroCopyStr<'de>, _) = data.variant()?;
            let value = variant.newtype_variant()?;
            Ok(ZeroCopyNewtypeEnum(tag.0, value))
          }
        }
        deserializer.deserialize_enum("ZeroCopyNewtypeEnum", &[], EnumVisitor)
      }
    }

    // string-form enum: borrowed for clean strings, owned for escaped strings
    let text = r#""Alpha""#;
    let mut parser = JsoncParser::new(text, &options);
    assert_eq!(
      <BorrowedUnitEnum<'_> as ::serde::Deserialize>::deserialize(&mut parser).unwrap(),
      BorrowedUnitEnum("Alpha")
    );

    let mut parser = JsoncParser::new(text, &options);
    let clean = <ZeroCopyUnitEnum<'_> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    assert!(matches!(clean.0, Cow::Borrowed("Alpha")));

    let text = r#""Al\npha""#;
    let mut parser = JsoncParser::new(text, &options);
    let escaped = <ZeroCopyUnitEnum<'_> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    assert!(matches!(escaped.0, Cow::Owned(ref s) if s == "Al\npha"));

    let text = "  \"Al\\npha\"";
    let mut parser = JsoncParser::new(text, &options);
    let err = <BorrowedUnitEnum<'_> as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
    assert_eq!(err.range(), Range::new(2, 11));

    // object-form enum: borrowed for clean and loose keys, owned for escaped keys
    let text = r#"{ "Alpha": 42 }"#;
    let mut parser = JsoncParser::new(text, &options);
    assert_eq!(
      <BorrowedNewtypeEnum<'_> as ::serde::Deserialize>::deserialize(&mut parser).unwrap(),
      BorrowedNewtypeEnum("Alpha", 42)
    );

    let text = r#"{ Alpha: 42 }"#;
    let mut parser = JsoncParser::new(text, &options);
    let loose = <ZeroCopyNewtypeEnum<'_> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    assert!(matches!(loose.0, Cow::Borrowed("Alpha")));
    assert_eq!(loose.1, 42);

    let text = r#"{ "Al\npha": 42 }"#;
    let mut parser = JsoncParser::new(text, &options);
    let escaped = <ZeroCopyNewtypeEnum<'_> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    assert!(matches!(escaped.0, Cow::Owned(ref s) if s == "Al\npha"));
    assert_eq!(escaped.1, 42);

    let text = "{\n  \"Al\\npha\": 42\n}";
    let mut parser = JsoncParser::new(text, &options);
    let err = <BorrowedNewtypeEnum<'_> as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 13));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);

    // map-key enum: borrowed for clean/loose keys, owned for escaped keys
    let text = r#"{ "Alpha": 1, Beta: 2 }"#;
    let mut parser = JsoncParser::new(text, &options);
    let borrowed_map = <HashMap<BorrowedUnitEnum<'_>, u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    assert_eq!(
      borrowed_map,
      HashMap::from([(BorrowedUnitEnum("Alpha"), 1), (BorrowedUnitEnum("Beta"), 2)])
    );

    let text = r#"{ "Alpha": 1, "Be\nta": 2, Gamma: 3 }"#;
    let mut parser = JsoncParser::new(text, &options);
    let cow_map = <HashMap<ZeroCopyUnitEnum<'_>, u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap();
    assert!(matches!(
      cow_map
        .get_key_value(&ZeroCopyUnitEnum(Cow::Borrowed("Alpha")))
        .unwrap()
        .0
        .0,
      Cow::Borrowed(_)
    ));
    assert!(matches!(
      cow_map
        .get_key_value(&ZeroCopyUnitEnum(Cow::Borrowed("Be\nta")))
        .unwrap()
        .0
        .0,
      Cow::Owned(_)
    ));
    assert!(matches!(
      cow_map
        .get_key_value(&ZeroCopyUnitEnum(Cow::Borrowed("Gamma")))
        .unwrap()
        .0
        .0,
      Cow::Borrowed(_)
    ));

    let text = "{\n  \"Al\\npha\": 1\n}";
    let mut parser = JsoncParser::new(text, &options);
    let err = <HashMap<BorrowedUnitEnum<'_>, u32> as ::serde::Deserialize>::deserialize(&mut parser).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 13));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);

    // string-form enum rejects non-unit variants with unit-variant type mismatch
    #[derive(::serde::Deserialize, Debug)]
    #[serde(crate = "::serde")]
    #[allow(dead_code)]
    enum NonUnitVariants {
      Newtype(u32),
      Tuple(u32, u32),
      Struct { x: u32 },
    }
    for (input, expected) in [
      ("\"Newtype\"", "newtype variant"),
      ("\"Tuple\"", "tuple variant"),
      ("\"Struct\"", "struct variant"),
    ] {
      let err = parse_to_serde_value::<NonUnitVariants>(input, &options).unwrap_err();
      assert_eq!(err.range(), Range::new(0, input.len()));
      assert!(err.to_string().contains("invalid type: unit variant"), "got: {err}");
      assert!(err.to_string().contains(expected), "got: {err}");
    }

    // typed variant tags in object-form enums (u32, newtype, Option<String>)
    #[derive(Debug, PartialEq)]
    struct TypedEnum<K>(K, String);

    impl<'de, K: ::serde::Deserialize<'de>> ::serde::Deserialize<'de> for TypedEnum<K> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TypedVisitor<K>(std::marker::PhantomData<K>);
        impl<'de, K: ::serde::Deserialize<'de>> Visitor<'de> for TypedVisitor<K> {
          type Value = TypedEnum<K>;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a typed enum")
          }
          fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
            let (tag, variant): (K, _) = data.variant()?;
            let value = variant.newtype_variant()?;
            Ok(TypedEnum(tag, value))
          }
        }
        deserializer.deserialize_enum("TypedEnum", &[], TypedVisitor(std::marker::PhantomData))
      }
    }

    assert_eq!(
      parse_to_serde_value::<TypedEnum<u32>>(r#"{ "1": "a" }"#, &options).unwrap(),
      TypedEnum(1, "a".to_string())
    );
    assert_eq!(
      parse_to_serde_value::<TypedEnum<u32>>(r#"{ 2: "b" }"#, &options).unwrap(),
      TypedEnum(2, "b".to_string())
    );

    let err = parse_to_serde_value::<TypedEnum<u32>>("{\n  \"bad\": \"a\"\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 9));
    assert_eq!(err.line_display(), 2);
    assert_eq!(err.column_display(), 3);

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct VariantId(u32);
    assert_eq!(
      parse_to_serde_value::<TypedEnum<VariantId>>(r#"{ "7": "a" }"#, &options).unwrap(),
      TypedEnum(VariantId(7), "a".to_string())
    );

    #[derive(::serde::Deserialize, Debug, PartialEq)]
    #[serde(crate = "::serde")]
    struct VariantName(String);
    assert_eq!(
      parse_to_serde_value::<TypedEnum<VariantName>>(r#"{ "tag": "a" }"#, &options).unwrap(),
      TypedEnum(VariantName("tag".to_string()), "a".to_string())
    );

    assert_eq!(
      parse_to_serde_value::<TypedEnum<Option<String>>>(r#"{ "tag": "a" }"#, &options).unwrap(),
      TypedEnum(Some("tag".to_string()), "a".to_string())
    );
    assert_eq!(
      parse_to_serde_value::<TypedEnum<Option<String>>>(r#"{ "null": "b" }"#, &options).unwrap(),
      TypedEnum(Some("null".to_string()), "b".to_string())
    );

    // renamed numeric and boolean unit variants deserialize via identifier
    #[derive(::serde::Deserialize, Debug, PartialEq, Eq, Hash)]
    #[serde(crate = "::serde")]
    enum RenamedUnit {
      #[serde(rename = "1")]
      One,
      #[serde(rename = "true")]
      True,
    }
    assert_eq!(
      parse_to_serde_value::<RenamedUnit>(r#""1""#, &options).unwrap(),
      RenamedUnit::One
    );
    assert_eq!(
      parse_to_serde_value::<RenamedUnit>(r#""true""#, &options).unwrap(),
      RenamedUnit::True
    );
    assert_eq!(
      parse_to_serde_value::<HashMap<RenamedUnit, u32>>(r#"{ "1": 10, "true": 20 }"#, &options).unwrap(),
      HashMap::from([(RenamedUnit::One, 10), (RenamedUnit::True, 20)])
    );

    // string-form and map-key enums do not coerce strings into primitive tags (matching serde_json)
    #[derive(Debug, PartialEq, Eq, Hash)]
    struct TypedUnitEnum<K>(K);

    impl<'de, K: ::serde::Deserialize<'de>> ::serde::Deserialize<'de> for TypedUnitEnum<K> {
      fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TypedUnitVisitor<K>(std::marker::PhantomData<K>);
        impl<'de, K: ::serde::Deserialize<'de>> Visitor<'de> for TypedUnitVisitor<K> {
          type Value = TypedUnitEnum<K>;
          fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a typed unit enum")
          }
          fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
            let (tag, variant): (K, _) = data.variant()?;
            variant.unit_variant()?;
            Ok(TypedUnitEnum(tag))
          }
        }
        deserializer.deserialize_enum("TypedUnitEnum", &[], TypedUnitVisitor(std::marker::PhantomData))
      }
    }

    let err = parse_to_serde_value::<TypedUnitEnum<u32>>(r#""1""#, &options).unwrap_err();
    assert_eq!(err.range(), Range::new(0, 3));
    assert!(err.to_string().contains("invalid type: string \"1\""), "got: {err}");
    assert!(serde_json::from_str::<TypedUnitEnum<u32>>(r#""1""#).is_err());

    let err = parse_to_serde_value::<HashMap<TypedUnitEnum<u32>, u32>>("{\n  \"1\": 10\n}", &options).unwrap_err();
    assert_eq!(err.range(), Range::new(4, 7));
    assert!(err.to_string().contains("invalid type: string \"1\""), "got: {err}");
    assert!(serde_json::from_str::<HashMap<TypedUnitEnum<u32>, u32>>(r#"{ "1": 10 }"#).is_err());

    assert_eq!(
      parse_to_serde_value::<TypedUnitEnum<Option<String>>>(r#""null""#, &options).unwrap(),
      TypedUnitEnum(Some("null".to_string()))
    );
  }

  #[track_caller]
  fn assert_has_strict_error(text: &str, message: &str) {
    match parse_to_serde_value_strict::<SerdeValue>(text) {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), message),
    }
  }

  #[track_caller]
  fn assert_has_strict_drain_error<T: ::serde::de::DeserializeOwned>(text: &str, message: &str) {
    match parse_to_serde_value_strict::<T>(text) {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), message),
    }
  }

  fn parse_to_serde_value_strict<T: ::serde::de::DeserializeOwned>(text: &str) -> Result<T, ParseError> {
    parse_to_serde_value(text, &strict_options())
  }

  fn strict_options() -> ParseOptions {
    ParseOptions {
      allow_comments: false,
      allow_loose_object_property_names: false,
      allow_trailing_commas: false,
      allow_missing_commas: false,
      allow_single_quoted_strings: false,
      allow_hexadecimal_numbers: false,
      allow_unary_plus_numbers: false,
      allow_bare_decimal_point_numbers: false,
      allow_non_finite_numbers: false,
      allow_extended_string_escapes: false,
    }
  }
}
