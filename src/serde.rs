use std::borrow::Cow;
use std::cell::Cell;

use ::serde::de::DeserializeSeed;
use ::serde::de::EnumAccess;
use ::serde::de::IntoDeserializer;
use ::serde::de::MapAccess;
use ::serde::de::SeqAccess;
use ::serde::de::VariantAccess;
use ::serde::de::Visitor;
use ::serde::forward_to_deserialize_any;

use super::ParseOptions;
use super::common::Range;
use super::errors::ParseError;
use super::errors::ParseErrorKind;
use super::tokens::Token;
use crate::parser::JsoncParser;

/// Parses a string containing JSONC to a `serde_json::Value` or any
/// type that implements `serde::Deserialize`.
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
/// ```rs
/// use jsonc_parser::parse_to_serde_value;
///
/// let json_value: serde_json::Value = parse_to_serde_value(
///   r#"{ "test": 5 } // test"#,
///   &Default::default(),
/// ).unwrap();
/// ```
///
/// Or to a concrete type:
///
/// ```rs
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
/// ```
///
/// Empty or whitespace-only input deserializes as `null`, which means
/// `Option<T>` will produce `None` while other types will return a
/// type-mismatch error.
pub fn parse_to_serde_value<T: ::serde::de::DeserializeOwned>(
  text: &str,
  parse_options: &ParseOptions,
) -> Result<T, ParseError> {
  let mut parser = JsoncParser::new(text, parse_options);

  let token = parser.scan()?;
  match token {
    Some(token) => parser.put_back(token),
    None => parser.put_back(Token::Null),
  }

  let value = T::deserialize(&mut parser)?;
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

impl<'de> ::serde::Deserializer<'de> for &mut JsoncParser<'de> {
  type Error = ParseError;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.scan()? {
      None => Err(
        self
          .scanner
          .create_error_for_current_token(ParseErrorKind::Custom("unexpected end of input".to_string())),
      ),
      Some(token) => deserialize_token(self, token, visitor),
    }
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.scan()? {
      Some(Token::Null) => visitor.visit_none(),
      Some(token) => {
        self.put_back(token);
        visitor.visit_some(self)
      }
      None => visitor.visit_none(),
    }
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    let token = self.scan()?;
    let token_range = Range::new(self.scanner.token_start(), self.scanner.token_end());
    let text = self.text;
    let result = match token {
      Some(Token::String(s)) => {
        visitor.visit_enum(<Cow<'de, str> as IntoDeserializer<Self::Error>>::into_deserializer(s))
      }
      Some(Token::OpenBrace) => {
        self.enter_container()?;
        let result = deserialize_enum_object(self, visitor);
        self.exit_container();
        result
      }
      other => {
        return Err(unexpected_or_expected_error(
          self,
          other,
          "expected a string or object for enum",
        ));
      }
    };
    result.map_err(|e| e.with_position(token_range, text))
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_newtype_struct(self)
  }

  forward_to_deserialize_any! {
    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64
    char str string bytes byte_buf unit unit_struct
    seq tuple tuple_struct map struct identifier ignored_any
  }
}

fn deserialize_token<'de, V: Visitor<'de>>(
  parser: &mut JsoncParser<'de>,
  token: Token<'de>,
  visitor: V,
) -> Result<V::Value, ParseError> {
  let token_range = Range::new(parser.scanner.token_start(), parser.scanner.token_end());
  let text = parser.text;
  let result = match token {
    Token::Null => visitor.visit_unit(),
    Token::Boolean(b) => visitor.visit_bool(b),
    Token::Number(n) => visit_number(n, visitor),
    Token::String(s) => match s {
      Cow::Borrowed(b) => visitor.visit_borrowed_str(b),
      Cow::Owned(o) => visitor.visit_string(o),
    },
    Token::OpenBracket => {
      parser.enter_container()?;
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
      result
    }
    Token::OpenBrace => {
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
      result
    }
    other => return Err(parser.unexpected_token_error(&other)),
  };
  result.map_err(|e| e.with_position(token_range, text))
}

// number handling

fn visit_number<'de, V: Visitor<'de>>(raw: &str, visitor: V) -> Result<V::Value, ParseError> {
  // handle hexadecimal
  let trimmed = raw.trim_start_matches(['-', '+']);
  if trimmed.len() > 2 && (trimmed.starts_with("0x") || trimmed.starts_with("0X")) {
    let hex_part = &trimmed[2..];
    let negative = raw.starts_with('-');
    if let Ok(val) = i64::from_str_radix(hex_part, 16) {
      return visitor.visit_i64(if negative { -val } else { val });
    }
    // fall back to an i128 for the values that don't fit in an i64, which
    // are the ones that fit in a u64 and `i64::MIN`
    return match i128::from_str_radix(hex_part, 16) {
      Ok(val) => {
        let val = if negative { -val } else { val };
        if let Ok(val) = i64::try_from(val) {
          visitor.visit_i64(val)
        } else if let Ok(val) = u64::try_from(val) {
          visitor.visit_u64(val)
        } else {
          Err(number_out_of_range_error())
        }
      }
      Err(_) => Err(number_out_of_range_error()),
    };
  }

  // strip unary plus
  let num_str = raw.trim_start_matches('+');

  if let Ok(v) = num_str.parse::<i64>() {
    // `-0` parses as `0i64` and loses the sign; visit `-0.0` to match serde_json
    if v == 0 && num_str.starts_with('-') {
      return visitor.visit_f64(-0.0);
    }
    return visitor.visit_i64(v);
  }
  if let Ok(v) = num_str.parse::<u64>() {
    return visitor.visit_u64(v);
  }
  match num_str.parse::<f64>() {
    Ok(v) if v.is_finite() => visitor.visit_f64(v),
    // `parse` resolves to infinity instead of erroring for numbers that are
    // too large and the scanner only ever provides numbers an f64 can parse
    _ => Err(number_out_of_range_error()),
  }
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
fn drain_array(parser: &mut JsoncParser, mut first: bool) -> Result<(), ParseError> {
  loop {
    let token = if first {
      first = false;
      parser.scan()?
    } else {
      parser.scan_array_comma()?
    };
    match token {
      Some(Token::CloseBracket) => return Ok(()),
      Some(token) => {
        parser.put_back(token);
        <::serde::de::IgnoredAny as ::serde::Deserialize>::deserialize(&mut *parser)?;
      }
      None => {
        return Err(
          parser
            .scanner
            .create_error_for_current_token(ParseErrorKind::UnterminatedArray),
        );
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
    let token = match self.state.get() {
      SeqState::BeforeFirst => self.parser.scan()?,
      SeqState::AfterElement => self.parser.scan_array_comma()?,
      SeqState::Finished => return Ok(None),
    };

    match token {
      Some(Token::CloseBracket) => {
        self.state.set(SeqState::Finished);
        Ok(None)
      }
      Some(token) => {
        self.state.set(SeqState::AfterElement);
        self.parser.put_back(token);
        seed.deserialize(&mut *self.parser).map(Some)
      }
      None => Err(
        self
          .parser
          .scanner
          .create_error_for_current_token(ParseErrorKind::UnterminatedArray),
      ),
    }
  }
}

// object handling

/// Consumes remaining object entries and the closing `}` when a visitor
/// stops reading before the end of the object.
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
          .deserialize(<Cow<'de, str> as IntoDeserializer<Self::Error>>::into_deserializer(
            key.into_cow(),
          ))
          .map(Some)
      }
    }
  }

  fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Self::Error> {
    self.parser.scan_object_colon()?;
    self.state.set(MapState::AfterEntry);
    seed.deserialize(&mut *self.parser)
  }
}

// enum handling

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

  let value = visitor.visit_enum(ObjectEnumAccess {
    parser,
    variant: key.into_cow(),
    variant_range,
  })?;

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
}

impl<'de, 'b> EnumAccess<'de> for ObjectEnumAccess<'de, 'b> {
  type Error = ParseError;
  type Variant = ObjectVariantAccess<'de, 'b>;

  fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Self::Variant), Self::Error> {
    let text = self.parser.text;
    let variant = seed
      .deserialize(<Cow<'de, str> as IntoDeserializer<Self::Error>>::into_deserializer(
        self.variant,
      ))
      .map_err(|e| e.with_position(self.variant_range, text))?;
    Ok((variant, ObjectVariantAccess { parser: self.parser }))
  }
}

struct ObjectVariantAccess<'a, 'b> {
  parser: &'b mut JsoncParser<'a>,
}

impl<'de, 'b> VariantAccess<'de> for ObjectVariantAccess<'de, 'b> {
  type Error = ParseError;

  fn unit_variant(self) -> Result<(), Self::Error> {
    ::serde::Deserialize::deserialize(&mut *self.parser)
  }

  fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Self::Error> {
    seed.deserialize(&mut *self.parser)
  }

  fn tuple_variant<V: Visitor<'de>>(self, _len: usize, visitor: V) -> Result<V::Value, Self::Error> {
    match self.parser.scan()? {
      Some(Token::OpenBracket) => deserialize_token(self.parser, Token::OpenBracket, visitor),
      other => Err(unexpected_or_expected_error(
        self.parser,
        other,
        "expected an array for tuple variant",
      )),
    }
  }

  fn struct_variant<V: Visitor<'de>>(
    self,
    _fields: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    match self.parser.scan()? {
      Some(Token::OpenBrace) => deserialize_token(self.parser, Token::OpenBrace, visitor),
      other => Err(unexpected_or_expected_error(
        self.parser,
        other,
        "expected an object for struct variant",
      )),
    }
  }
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
  use pretty_assertions::assert_eq;
  use serde_json::Value as SerdeValue;
  use std::str::FromStr;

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
      let mut inner_array = Vec::new();
      inner_array.push(SerdeValue::Number(serde_json::Number::from_str("0.3e+025").unwrap()));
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
