use std::borrow::Cow;

use super::ParseOptions;
use super::errors::*;
use super::tokens::Token;
use super::value::*;
use crate::map::Map;
use crate::parser::JsoncParser;

/// Parses a string containing JSONC to a `JsonValue`.
///
/// Returns `None` when the provided string is empty, whitespace-only, or comment-only.
///
/// # Example
///
/// ```
/// use jsonc_parser::parse_to_value;
///
/// let json_value = parse_to_value(r#"{ "test": 5 } // test"#, &Default::default()).expect("Should parse.");
/// ```
pub fn parse_to_value<'a>(text: &'a str, options: &ParseOptions) -> Result<Option<JsonValue<'a>>, ParseError> {
  let mut vp = ValueParser {
    parser: JsoncParser::new(text, options),
    entries_scratch: Vec::new(),
    elements_scratch: Vec::new(),
  };

  let Some(b) = vp.parser.skip_trivia()? else {
    return Ok(None);
  };
  let value = parse_value_from_byte(&mut vp, b)?;

  if vp.parser.scan()?.is_some() {
    return Err(
      vp.parser
        .scanner
        .create_error_for_current_token(ParseErrorKind::MultipleRootJsonValues),
    );
  }

  Ok(Some(value))
}

struct ValueParser<'a> {
  parser: JsoncParser<'a>,
  entries_scratch: Vec<(Cow<'a, str>, JsonValue<'a>)>,
  elements_scratch: Vec<JsonValue<'a>>,
}

// keep non-recursive work in helpers so debug stack frames stay small at depth 512
fn parse_value_from_byte<'a>(vp: &mut ValueParser<'a>, b: u8) -> Result<JsonValue<'a>, ParseError> {
  match b {
    b'"' => vp.parser.scanner.scan_double_quoted_string().map(JsonValue::String),
    b'{' => {
      vp.parser.scanner.consume_byte();
      parse_object(vp)
    }
    b'[' => {
      vp.parser.scanner.consume_byte();
      parse_array(vp)
    }
    b'0'..=b'9' | b'-' | b'+' => vp.parser.scanner.scan_number_str().map(JsonValue::Number),
    b't' if vp.parser.scanner.try_scan_keyword("true") => Ok(JsonValue::Boolean(true)),
    b'f' if vp.parser.scanner.try_scan_keyword("false") => Ok(JsonValue::Boolean(false)),
    b'n' if vp.parser.scanner.try_scan_keyword("null") => Ok(JsonValue::Null),
    _ => parse_non_fast_value(vp, b),
  }
}

#[cold]
#[inline(never)]
fn parse_non_fast_value<'a>(vp: &mut ValueParser<'a>, b: u8) -> Result<JsonValue<'a>, ParseError> {
  match vp.parser.scanner.scan_token_from_byte(b)? {
    Token::String(s) => Ok(JsonValue::String(s)),
    Token::Number(n) => Ok(JsonValue::Number(n)),
    Token::Boolean(b) => Ok(JsonValue::Boolean(b)),
    Token::Null => Ok(JsonValue::Null),
    other => Err(vp.parser.unexpected_token_error(&other)),
  }
}

fn parse_object<'a>(vp: &mut ValueParser<'a>) -> Result<JsonValue<'a>, ParseError> {
  let Some((mut key, mut value_byte)) = start_object_or_empty(vp)? else {
    return Ok(JsonValue::Object(JsonObject::new(Map::new())));
  };
  let scratch_start = vp.entries_scratch.len();

  loop {
    let value = parse_value_from_byte(vp, value_byte)?;
    push_object_prop(vp, key, value);
    match scan_next_object_entry_and_value_byte(&mut vp.parser)? {
      Some((next_key, next_value_byte)) => {
        key = next_key;
        value_byte = next_value_byte;
      }
      None => return Ok(finish_object(vp, scratch_start)),
    }
  }
}

fn start_object_or_empty<'a>(vp: &mut ValueParser<'a>) -> Result<Option<(Cow<'a, str>, u8)>, ParseError> {
  vp.parser.enter_container()?;
  let Some(key) = vp.parser.scan_object_entry(true)? else {
    vp.parser.exit_container();
    return Ok(None);
  };
  let key_string = key.into_cow();
  vp.parser.scan_object_colon()?;
  match vp.parser.skip_trivia()? {
    Some(value_byte) => Ok(Some((key_string, value_byte))),
    None => Err(
      vp.parser
        .scanner
        .create_error_for_current_token(ParseErrorKind::ExpectedObjectValue),
    ),
  }
}

fn scan_next_object_entry_and_value_byte<'a>(
  parser: &mut JsoncParser<'a>,
) -> Result<Option<(Cow<'a, str>, u8)>, ParseError> {
  let Some(key) = parser.scan_object_entry(false)? else {
    return Ok(None);
  };
  let key_string = key.into_cow();
  parser.scan_object_colon()?;
  match parser.skip_trivia()? {
    Some(value_byte) => Ok(Some((key_string, value_byte))),
    None => Err(
      parser
        .scanner
        .create_error_for_current_token(ParseErrorKind::ExpectedObjectValue),
    ),
  }
}

fn push_object_prop<'a>(vp: &mut ValueParser<'a>, key: Cow<'a, str>, value: JsonValue<'a>) {
  vp.entries_scratch.push((key, value));
}

fn finish_object<'a>(vp: &mut ValueParser<'a>, scratch_start: usize) -> JsonValue<'a> {
  vp.parser.exit_container();
  let count = vp.entries_scratch.len() - scratch_start;
  let mut props = Map::with_capacity(count);
  for (key, value) in vp.entries_scratch.drain(scratch_start..) {
    props.insert(key, value);
  }
  JsonValue::Object(JsonObject::new(props))
}

fn parse_array<'a>(vp: &mut ValueParser<'a>) -> Result<JsonValue<'a>, ParseError> {
  let Some(mut value_byte) = start_array_or_empty(vp)? else {
    return Ok(JsonValue::Array(JsonArray::new(Vec::new())));
  };
  let scratch_start = vp.elements_scratch.len();

  loop {
    let value = parse_value_from_byte(vp, value_byte)?;
    push_array_element(vp, value);
    match vp.parser.scan_array_next_byte_after_element()? {
      Some(next) => value_byte = next,
      None => return Ok(finish_array(vp, scratch_start)),
    }
  }
}

fn start_array_or_empty(vp: &mut ValueParser) -> Result<Option<u8>, ParseError> {
  vp.parser.enter_container()?;
  match vp.parser.skip_trivia()? {
    Some(b']') => {
      vp.parser.scanner.consume_byte();
      vp.parser.exit_container();
      Ok(None)
    }
    Some(b) => Ok(Some(b)),
    None => Err(
      vp.parser
        .scanner
        .create_error_for_current_token(ParseErrorKind::UnterminatedArray),
    ),
  }
}

fn push_array_element<'a>(vp: &mut ValueParser<'a>, value: JsonValue<'a>) {
  vp.elements_scratch.push(value);
}

fn finish_array<'a>(vp: &mut ValueParser<'a>, scratch_start: usize) -> JsonValue<'a> {
  vp.parser.exit_container();
  let count = vp.elements_scratch.len() - scratch_start;
  let mut elements = Vec::with_capacity(count);
  elements.extend(vp.elements_scratch.drain(scratch_start..));
  JsonValue::Array(JsonArray::new(elements))
}

#[cfg(test)]
mod tests {
  use crate::errors::ParseErrorKind;

  use super::*;
  use std::borrow::Cow;

  #[test]
  fn it_should_parse_object() {
    let value = parse_to_value(
      r#"{
    "a": null,
    "b": [null, "text"],
    "c": true,
    d: 25.55
}"#,
      &Default::default(),
    )
    .unwrap()
    .unwrap();

    let mut object_map = Map::default();
    object_map.insert(Cow::Borrowed("a"), JsonValue::Null);
    object_map.insert(
      Cow::Borrowed("b"),
      JsonValue::Array(vec![JsonValue::Null, JsonValue::String(Cow::Borrowed("text"))].into()),
    );
    object_map.insert(Cow::Borrowed("c"), JsonValue::Boolean(true));
    object_map.insert(Cow::Borrowed("d"), JsonValue::Number("25.55"));
    assert_eq!(value, JsonValue::Object(object_map.into()));
  }

  #[test]
  fn it_should_parse_boolean_false() {
    let value = parse_to_value("false", &Default::default()).unwrap().unwrap();
    assert_eq!(value, JsonValue::Boolean(false));
    let value = parse_to_value("true", &Default::default()).unwrap().unwrap();
    assert_eq!(value, JsonValue::Boolean(true));
  }

  #[test]
  fn it_should_parse_boolean_true() {
    let value = parse_to_value("true", &Default::default()).unwrap().unwrap();
    assert_eq!(value, JsonValue::Boolean(true));
  }

  #[test]
  fn it_should_parse_number() {
    let value = parse_to_value("50", &Default::default()).unwrap().unwrap();
    assert_eq!(value, JsonValue::Number("50"));
  }

  #[test]
  fn it_should_parse_string() {
    let value = parse_to_value(r#""test""#, &Default::default()).unwrap().unwrap();
    assert_eq!(value, JsonValue::String(Cow::Borrowed("test")));
  }

  #[test]
  fn it_should_parse_string_with_quotes() {
    let value = parse_to_value(r#""echo \"test\"""#, &Default::default())
      .unwrap()
      .unwrap();
    assert_eq!(value, JsonValue::String(Cow::Borrowed(r#"echo "test""#)));
  }

  #[test]
  fn it_should_parse_array() {
    let value = parse_to_value(r#"[false, true]"#, &Default::default())
      .unwrap()
      .unwrap();
    assert_eq!(
      value,
      JsonValue::Array(vec![JsonValue::Boolean(false), JsonValue::Boolean(true)].into())
    );
  }

  #[test]
  fn it_should_parse_null() {
    let value = parse_to_value("null", &Default::default()).unwrap().unwrap();
    assert_eq!(value, JsonValue::Null);
  }

  #[test]
  fn it_should_parse_empty() {
    let value = parse_to_value("", &Default::default()).unwrap();
    assert!(value.is_none());
  }

  #[test]
  fn error_unexpected_token() {
    let err = parse_to_value("{\n  \"a\":\u{200b}5 }", &Default::default())
      .err()
      .unwrap();
    assert_eq!(err.range().start, 8);
    assert_eq!(err.range().end, 11);
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedToken));
  }

  #[test]
  fn error_unexpected_word_should_have_full_range() {
    // https://github.com/dprint/jsonc-parser/issues/2
    // the error range should cover the entire word, not just the first character
    let err = parse_to_value(r#"{ "test": asdf }"#, &Default::default())
      .err()
      .unwrap();
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedWord));
    // "asdf" is at bytes 10..14
    assert_eq!(err.range().start, 10);
    assert_eq!(err.range().end, 14);
  }

  #[test]
  fn it_should_parse_surrogate_pair() {
    // RFC 8259 § 7: non-BMP character 𝄞 (U+1D11E) should be escaped as surrogate pair \uD834\uDD1E
    let src = r#""\uD834\uDD1E""#;
    let v = parse_to_value(src, &Default::default()).unwrap().unwrap();
    if let JsonValue::String(s) = v {
      assert_eq!("\u{1D11E}", s.as_ref());
    } else {
      panic!("Expected string value, got {:?}", v);
    }
  }

  #[test]
  fn it_should_parse_multiple_surrogate_pairs() {
    let src = r#""\uD834\uDD1E\uD834\uDD1E""#;
    let v = parse_to_value(src, &Default::default()).unwrap().unwrap();
    if let JsonValue::String(s) = v {
      assert_eq!("\u{1D11E}\u{1D11E}", s.as_ref());
    } else {
      panic!("Expected string value, got {:?}", v);
    }
  }

  #[test]
  fn it_should_parse_mixed_escapes_with_surrogate_pairs() {
    // "A𝄞B" where 𝄞 is encoded as surrogate pair
    let src = r#""\u0041\uD834\uDD1E\u0042""#;
    let v = parse_to_value(src, &Default::default()).unwrap().unwrap();
    if let JsonValue::String(s) = v {
      assert_eq!("A\u{1D11E}B", s.as_ref());
    } else {
      panic!("Expected string value, got {:?}", v);
    }
  }

  #[test]
  fn it_should_error_on_unpaired_high_surrogate_with_text() {
    let src = r#""\uD834x""#;
    let err = parse_to_value(src, &Default::default()).err().unwrap();
    assert!(err.to_string().contains("unpaired high surrogate"));
  }

  #[test]
  fn it_should_error_on_unpaired_high_surrogate_at_eof() {
    let src = r#""\uD834""#;
    let err = parse_to_value(src, &Default::default()).err().unwrap();
    assert!(err.to_string().contains("unpaired high surrogate"));
  }

  #[test]
  fn it_should_error_on_high_surrogate_followed_by_non_low_surrogate() {
    let src = r#""\uD834\u0041""#;
    let err = parse_to_value(src, &Default::default()).err().unwrap();
    assert!(err.to_string().contains("not followed by low surrogate"));
  }

  #[test]
  fn it_should_error_on_unpaired_low_surrogate() {
    // This test verifies existing behavior is maintained
    let src = r#""\uDC00""#;
    let err = parse_to_value(src, &Default::default()).err().unwrap();
    assert!(err.to_string().contains("unpaired low surrogate"));
  }

  #[test]
  fn it_should_error_when_arrays_are_deeply_nested() {
    // Deeply nested arrays cause a stack overflow when recursion depth is not limited
    let mut json = String::new();
    let depth = 30_000;

    for _ in 0..depth {
      json += "[";
    }

    for _ in 0..depth {
      json += "]";
    }

    let result = parse_to_value(&json, &ParseOptions::default());

    match result {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), "Maximum nesting depth exceeded on line 1 column 513"),
    }
  }

  #[test]
  fn it_should_error_when_objects_are_deeply_nested() {
    // Deeply nested objects cause a stack overflow when recursion depth is not limited
    let mut json = String::new();
    let depth = 30_000;

    for _ in 0..depth {
      json += "{\"q\":";
    }

    for _ in 0..depth {
      json += "}";
    }

    let result = parse_to_value(&json, &ParseOptions::default());

    match result {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), "Maximum nesting depth exceeded on line 1 column 2561"),
    }
  }

  // error cases

  #[track_caller]
  fn assert_has_error(text: &str, message: &str) {
    let result = parse_to_value(text, &Default::default());
    match result {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), message),
    }
  }

  #[track_caller]
  fn assert_has_strict_error(text: &str, message: &str) {
    let result = parse_to_value(text, &strict_options());
    match result {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), message),
    }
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

  #[test]
  fn it_should_error_when_has_multiple_values() {
    assert_has_error(
      "[][]",
      "Text cannot contain more than one JSON value on line 1 column 3",
    );
  }

  #[test]
  fn it_should_error_when_object_is_not_terminated() {
    assert_has_error("{", "Unterminated object on line 1 column 2");
  }

  #[test]
  fn it_should_error_when_object_has_unexpected_token() {
    assert_has_error("{ [] }", "Unexpected token in object on line 1 column 3");
  }

  #[test]
  fn it_should_error_when_object_has_two_non_string_tokens() {
    assert_has_error(
      "{ asdf asdf: 5 }",
      "Expected colon after the string or word in object property on line 1 column 8",
    );
  }

  #[test]
  fn it_should_error_when_array_is_not_terminated() {
    assert_has_error("[", "Unterminated array on line 1 column 2");
  }

  #[test]
  fn it_should_error_when_array_has_unexpected_token() {
    assert_has_error("[:]", "Unexpected colon on line 1 column 2");
  }

  #[test]
  fn it_should_error_when_comment_block_not_closed() {
    assert_has_error("/* test", "Unterminated comment block on line 1 column 1");
  }

  #[test]
  fn it_should_error_when_string_lit_not_closed() {
    assert_has_error("\" test", "Unterminated string literal on line 1 column 1");
  }

  #[test]
  fn strict_should_error_object_trailing_comma() {
    assert_has_strict_error(
      r#"{ "test": 5, }"#,
      "Trailing commas are not allowed on line 1 column 12",
    );
  }

  #[test]
  fn strict_should_error_array_trailing_comma() {
    assert_has_strict_error(r#"[ "test", ]"#, "Trailing commas are not allowed on line 1 column 9");
  }

  #[test]
  fn strict_should_error_comment_line() {
    assert_has_strict_error(r#"[ "test" ] // 1"#, "Comments are not allowed on line 1 column 12");
  }

  #[test]
  fn strict_should_error_comment_block() {
    assert_has_strict_error(r#"[ "test" /* 1 */]"#, "Comments are not allowed on line 1 column 10");
  }

  #[test]
  fn strict_should_error_word_property() {
    assert_has_strict_error(
      r#"{ word: 5 }"#,
      "Expected string for object property on line 1 column 3",
    );
  }

  #[test]
  fn strict_should_error_single_quoted_string() {
    assert_has_strict_error(
      r#"{ "key": 'value' }"#,
      "Single-quoted strings are not allowed on line 1 column 10",
    );
  }

  #[test]
  fn strict_should_error_hexadecimal_number() {
    assert_has_strict_error(
      r#"{ "key": 0xFF }"#,
      "Hexadecimal numbers are not allowed on line 1 column 10",
    );
  }

  #[test]
  fn strict_should_error_unary_plus_number() {
    assert_has_strict_error(
      r#"{ "key": +42 }"#,
      "Unary plus on numbers is not allowed on line 1 column 10",
    );
  }

  #[test]
  fn missing_comma_between_properties() {
    let text = r#"{
  "name": "alice"
  "age": 25
}"#;
    let value = parse_to_value(text, &Default::default()).unwrap().unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("age").unwrap(), "25");

    // but is strict when strict
    assert_has_strict_error(text, "Expected comma on line 2 column 18");
  }

  #[test]
  fn missing_comma_with_comment_between_properties() {
    // when comments are allowed but missing commas are not,
    // should still detect the missing comma after the comment is skipped
    let result = parse_to_value(
      r#"{
  "name": "alice" // comment here
  "age": 25
}"#,
      &ParseOptions {
        allow_comments: true,
        allow_missing_commas: false,
        ..Default::default()
      },
    );
    match result {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), "Expected comma on line 2 column 18"),
    }
  }

  #[test]
  fn missing_comma_between_array_elements() {
    let text = "[1 2]";
    let value = parse_to_value(text, &Default::default()).unwrap().unwrap();
    assert_eq!(
      value,
      JsonValue::Array(vec![JsonValue::Number("1"), JsonValue::Number("2")].into())
    );

    // but is strict when strict
    assert_has_strict_error(text, "Expected comma on line 1 column 3");
    assert_has_strict_error("[01]", "Expected comma on line 1 column 3");
    assert_has_strict_error(r#"["a" "b"]"#, "Expected comma on line 1 column 5");
    assert_has_strict_error("[true false]", "Expected comma on line 1 column 6");
    assert_has_strict_error("[null null]", "Expected comma on line 1 column 6");
    assert_has_strict_error("[[1] [2]]", "Expected comma on line 1 column 5");
    assert_has_strict_error(r#"[{"a":1} {"b":2}]"#, "Expected comma on line 1 column 9");
    assert_has_strict_error("[1 2", "Expected comma on line 1 column 3");

    // these are not missing commas
    assert_has_strict_error("[1", "Unterminated array on line 1 column 3");
    assert_has_strict_error("[1 a ]", "Unexpected word on line 1 column 4");

    for text in ["[]", "[ ]", "[1,2]", "[1 , 2]", "[[1],[2]]", r#"[{"a":1},{"b":2}]"#] {
      parse_to_value(text, &strict_options()).unwrap();
    }
  }

  #[test]
  fn missing_comma_not_allowed_with_trailing_commas_allowed_in_array() {
    let options = ParseOptions {
      allow_missing_commas: false,
      allow_trailing_commas: true,
      ..Default::default()
    };
    for text in ["[]", "[1,]", "[1, 2,]", "[[1,],[2,],]"] {
      parse_to_value(text, &options).unwrap();
    }
  }

  #[test]
  fn missing_comma_with_comment_between_array_elements() {
    // when comments are allowed but missing commas are not,
    // should still detect the missing comma after the comment is skipped
    let result = parse_to_value(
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
  fn it_should_parse_unquoted_keys_with_hex_and_trailing_comma() {
    let text = r#"{
      CP_CanFuncReqId: 0x7DF,  // 2015
  }"#;
    let value = parse_to_value(text, &Default::default()).unwrap().unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("CP_CanFuncReqId").unwrap(), "0x7DF");
  }

  #[test]
  fn it_should_parse_keywords_as_loose_property_names() {
    let value = parse_to_value(r#"{ true: 1, false: 2 null: 3 }"#, &Default::default())
      .unwrap()
      .unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("true").unwrap(), "1");
    assert_eq!(obj.get_number("false").unwrap(), "2");
    assert_eq!(obj.get_number("null").unwrap(), "3");
  }

  #[test]
  fn it_should_parse_loose_property_names_with_dollar_signs() {
    let value = parse_to_value(
      r#"{ $: 1, _$_: 2, $_$hello123: 3, NaN$: 4, true$: 5 }"#,
      &Default::default(),
    )
    .unwrap()
    .unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("$").unwrap(), "1");
    assert_eq!(obj.get_number("_$_").unwrap(), "2");
    assert_eq!(obj.get_number("$_$hello123").unwrap(), "3");
    assert_eq!(obj.get_number("NaN$").unwrap(), "4");
    assert_eq!(obj.get_number("true$").unwrap(), "5");
  }

  #[test]
  fn it_should_parse_loose_property_names_starting_with_infinity_or_nan() {
    let value = parse_to_value(r#"{ Infinity_count: 1, NaN-key: 2 }"#, &Default::default())
      .unwrap()
      .unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("Infinity_count").unwrap(), "1");
    assert_eq!(obj.get_number("NaN-key").unwrap(), "2");
  }

  #[test]
  fn it_should_parse_loose_property_names_starting_with_a_keyword_and_underscore() {
    let value = parse_to_value(
      r#"{ true_count: 1, false_flag: 2, null_value: 3, true_: 4 }"#,
      &Default::default(),
    )
    .unwrap()
    .unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("true_count").unwrap(), "1");
    assert_eq!(obj.get_number("false_flag").unwrap(), "2");
    assert_eq!(obj.get_number("null_value").unwrap(), "3");
    assert_eq!(obj.get_number("true_").unwrap(), "4");

    // as a value, a keyword followed by `_` is one unexpected word rather than a keyword plus a stray key
    let err = parse_to_value(r#"{ "a": true_count }"#, &Default::default()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedWord));
    assert_eq!(err.range(), crate::common::Range::new(7, 17));

    // in strict mode, the error covers the entire property name
    let err = parse_to_value(r#"{ true_count: 1 }"#, &strict_options()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedStringObjectProperty));
    assert_eq!(err.range(), crate::common::Range::new(2, 12));
  }

  #[test]
  fn it_should_parse_loose_property_names_starting_with_a_keyword_and_hyphen() {
    let value = parse_to_value(
      r#"{ true-key: 1, false-key: 2, null-key: 3, true-: 4, Infinity-count: 5, NaN-key: 6, true-Infinity-key: 7 }"#,
      &Default::default(),
    )
    .unwrap()
    .unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("true-key").unwrap(), "1");
    assert_eq!(obj.get_number("false-key").unwrap(), "2");
    assert_eq!(obj.get_number("null-key").unwrap(), "3");
    assert_eq!(obj.get_number("true-").unwrap(), "4");
    assert_eq!(obj.get_number("Infinity-count").unwrap(), "5");
    assert_eq!(obj.get_number("NaN-key").unwrap(), "6");
    assert_eq!(obj.get_number("true-Infinity-key").unwrap(), "7");

    // as a value, a hyphenated keyword word is one unexpected word
    let err = parse_to_value(r#"{ "a": true-key }"#, &Default::default()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedWord));
    assert_eq!(err.range(), crate::common::Range::new(7, 15));

    // in strict mode, errors cover the entire word including when non-finite numbers are disabled
    let err = parse_to_value(r#"{ true-key: 1 }"#, &strict_options()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedStringObjectProperty));
    assert_eq!(err.range(), crate::common::Range::new(2, 10));

    let err = parse_to_value(r#"{ true-Infinity: 1 }"#, &strict_options()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::ExpectedStringObjectProperty));
    assert_eq!(err.range(), crate::common::Range::new(2, 15));

    let err = parse_to_value(r#"{ "a": true-Infinity }"#, &strict_options()).unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::UnexpectedWord));
    assert_eq!(err.range(), crate::common::Range::new(7, 20));

    // signed non-finite numbers reject trailing identifier characters consistently
    for text in [r#"{ "a": -NaN_: 1 }"#, r#"{ "a": -NaN$: 1 }"#] {
      let err = parse_to_value(text, &Default::default()).unwrap_err();
      assert!(
        matches!(err.kind(), ParseErrorKind::ExpectedDigitFollowingNegativeSign),
        "input: {text}"
      );
    }
  }

  #[test]
  fn it_should_keep_keyword_boundaries_with_missing_commas() {
    let value = parse_to_value(
      "[true-1 false-1 null-1 true-.5 Infinity-1 NaN-1 Infinity-.5 true-Infinity Infinity-NaN]",
      &Default::default(),
    )
    .unwrap()
    .unwrap();
    let arr = match value {
      JsonValue::Array(a) => a,
      _ => panic!("Expected array"),
    };
    assert_eq!(
      arr.into_iter().collect::<Vec<_>>(),
      vec![
        JsonValue::Boolean(true),
        JsonValue::Number("-1"),
        JsonValue::Boolean(false),
        JsonValue::Number("-1"),
        JsonValue::Null,
        JsonValue::Number("-1"),
        JsonValue::Boolean(true),
        JsonValue::Number("-.5"),
        JsonValue::Number("Infinity"),
        JsonValue::Number("-1"),
        JsonValue::Number("NaN"),
        JsonValue::Number("-1"),
        JsonValue::Number("Infinity"),
        JsonValue::Number("-.5"),
        JsonValue::Boolean(true),
        JsonValue::Number("-Infinity"),
        JsonValue::Number("Infinity"),
        JsonValue::Number("-NaN"),
      ]
    );
  }

  #[test]
  fn it_should_parse_unary_plus_numbers() {
    let value = parse_to_value(r#"{ "test": +42 }"#, &Default::default())
      .unwrap()
      .unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("test").unwrap(), "+42");
  }

  #[test]
  fn it_should_parse_large_shallow_objects() {
    // makes sure that nesting depth limit does not affect shallow objects
    let mut json = "{\"q\":[".to_string();
    let size = 1_000;

    for _ in 0..size {
      json += "{\"q\":[{}]}, [\"hello\"], ";
    }

    json += "]}";

    let result = parse_to_value(&json, &ParseOptions::default());
    assert!(result.is_ok());
  }

  #[test]
  fn it_should_parse_with_byte_order_mark() {
    let value = parse_to_value("\u{FEFF}{\"a\": 1}", &strict_options())
      .unwrap()
      .unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("a").unwrap(), "1");

    let value = parse_to_value("[1,\u{FEFF}2]", &Default::default()).unwrap().unwrap();
    assert_eq!(
      value,
      JsonValue::Array(vec![JsonValue::Number("1"), JsonValue::Number("2")].into())
    );

    assert_eq!(parse_to_value("\u{FEFF}", &Default::default()).unwrap(), None);

    let value = parse_to_value("\u{FEFF}\"\u{FEFF}\"", &Default::default())
      .unwrap()
      .unwrap();
    assert_eq!(value, JsonValue::String(Cow::Borrowed("\u{FEFF}")));
  }

  #[test]
  fn it_should_parse_loose_property_name_followed_by_vertical_tab() {
    let value = parse_to_value("{a\x0B:\x0B1, b\x0C: 2}", &Default::default())
      .unwrap()
      .unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("a").unwrap(), "1");
    assert_eq!(obj.get_number("b").unwrap(), "2");
  }

  #[test]
  fn it_should_parse_loose_property_name_followed_by_comment() {
    let value = parse_to_value(
      "{ foo/*comment*/: 1, bar//comment\n: 2, café/*comment*/: 3 }",
      &Default::default(),
    )
    .unwrap()
    .unwrap();
    let obj = match &value {
      JsonValue::Object(o) => o,
      _ => panic!("Expected object"),
    };
    assert_eq!(obj.get_number("foo").unwrap(), "1");
    assert_eq!(obj.get_number("bar").unwrap(), "2");
    assert_eq!(obj.get_number("café").unwrap(), "3");

    let err = parse_to_value(
      "{ foo/*comment*/: 1 }",
      &ParseOptions {
        allow_comments: false,
        ..Default::default()
      },
    )
    .unwrap_err();
    assert!(matches!(err.kind(), ParseErrorKind::CommentsNotAllowed));
    assert_eq!(err.range(), crate::common::Range::new(5, 16));

    assert_has_error("{ foo/bar: 1 }", "Unexpected token on line 1 column 3");
    assert_has_error("{ a&b: 1 }", "Unexpected token on line 1 column 3");
  }

  #[test]
  fn it_should_report_unexpected_word_before_structural_punctuation() {
    for (text, expected_range, expected_msg) in [
      (
        "[foo]",
        crate::common::Range::new(1, 4),
        "Unexpected word on line 1 column 2",
      ),
      (
        r#"{"a": foo}"#,
        crate::common::Range::new(6, 9),
        "Unexpected word on line 1 column 7",
      ),
      (
        r#"{"a": foo, "b": 1}"#,
        crate::common::Range::new(6, 9),
        "Unexpected word on line 1 column 7",
      ),
      (
        "[café]",
        crate::common::Range::new(1, 6),
        "Unexpected word on line 1 column 2",
      ),
    ] {
      let err = parse_to_value(text, &Default::default()).unwrap_err();
      assert!(matches!(err.kind(), ParseErrorKind::UnexpectedWord), "input: {text}");
      assert_eq!(err.range(), expected_range, "input: {text}");
      assert_eq!(err.to_string(), expected_msg, "input: {text}");
    }

    assert_has_strict_error("[1 a]", "Unexpected word on line 1 column 4");
    assert_has_strict_error(r#"{"a": NaN}"#, "Unexpected word on line 1 column 7");
    assert_has_error(
      "{ foo{} }",
      "Expected colon after the string or word in object property on line 1 column 6",
    );
    assert_has_error(
      "{ foo[] }",
      "Expected colon after the string or word in object property on line 1 column 6",
    );
    assert_has_error(
      "{foo}",
      "Expected colon after the string or word in object property on line 1 column 5",
    );
  }

  #[test]
  fn it_should_error_on_unescaped_control_characters_in_strings() {
    use crate::ParseStringErrorKind;
    use crate::common::Range;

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
    ];

    for (input, expected_range, expected_msg) in cases {
      for options in [ParseOptions::default(), strict_options()] {
        let err = parse_to_value(input, &options).unwrap_err();
        assert!(
          matches!(
            err.kind(),
            ParseErrorKind::String(ParseStringErrorKind::UnexpectedControlCharacter)
          ),
          "input={input:?}",
        );
        assert_eq!(err.range(), expected_range, "input={input:?}");
        assert_eq!(err.to_string(), expected_msg, "input={input:?}");
      }
    }

    let err = parse_to_value("'a\\'b\t'", &Default::default()).unwrap_err();
    assert!(matches!(
      err.kind(),
      ParseErrorKind::String(ParseStringErrorKind::UnexpectedControlCharacter)
    ));
    assert_eq!(err.range(), Range::new(5, 6));
    assert_eq!(
      err.to_string(),
      "Unexpected control character in string literal on line 1 column 6"
    );
  }

  #[test]
  fn it_should_parse_string_control_character_boundaries() {
    for options in [ParseOptions::default(), strict_options()] {
      let value = parse_to_value(
        "[\" ~\u{007F}\", \"\\n ~\u{007F}\", \"\\t\\n\\r\\b\\f\\u0000\\u001f\"]",
        &options,
      )
      .unwrap()
      .unwrap();
      assert_eq!(
        value,
        JsonValue::Array(
          vec![
            JsonValue::String(Cow::Borrowed(" ~\u{007F}")),
            JsonValue::String(Cow::Borrowed("\n ~\u{007F}")),
            JsonValue::String(Cow::Borrowed("\t\n\r\u{08}\u{0C}\0\x1f")),
          ]
          .into()
        )
      );
    }

    let value = parse_to_value("[\"\\0\", \"a\\\nb\", \"a\\\rb\", \"a\\\r\nb\"]", &Default::default())
      .unwrap()
      .unwrap();
    assert_eq!(
      value,
      JsonValue::Array(
        vec![
          JsonValue::String(Cow::Borrowed("\0")),
          JsonValue::String(Cow::Borrowed("ab")),
          JsonValue::String(Cow::Borrowed("ab")),
          JsonValue::String(Cow::Borrowed("ab")),
        ]
        .into()
      )
    );
  }

  #[test]
  fn depth_512_parse_to_value_fits_in_1mb_stack() {
    let handle = std::thread::Builder::new()
      .stack_size(1024 * 1024)
      .spawn(|| {
        let obj_json = format!("{}1{}", "{\"q\":".repeat(512), "}".repeat(512));
        let obj_val = parse_to_value(&obj_json, &ParseOptions::default()).unwrap().unwrap();
        let mut cursor = &obj_val;
        for _ in 0..512 {
          cursor = match cursor {
            JsonValue::Object(obj) => obj.get("q").unwrap(),
            other => panic!("expected object, got {other:?}"),
          };
        }
        assert_eq!(*cursor, JsonValue::Number("1"));
        drop(obj_val);

        let arr_json = format!("{}1{}", "[".repeat(512), "]".repeat(512));
        let arr_val = parse_to_value(&arr_json, &ParseOptions::default()).unwrap().unwrap();
        let mut cursor = &arr_val;
        for _ in 0..512 {
          cursor = match cursor {
            JsonValue::Array(arr) => arr.get(0).unwrap(),
            other => panic!("expected array, got {other:?}"),
          };
        }
        assert_eq!(*cursor, JsonValue::Number("1"));

        // empty containers at depth 512 succeed, and at depth 513 error at the 513th delimiter
        let empty_arr_512 = format!("{}{}", "[".repeat(512), "]".repeat(512));
        assert!(parse_to_value(&empty_arr_512, &ParseOptions::default()).is_ok());
        let empty_arr_513 = format!("{}{}", "[".repeat(513), "]".repeat(513));
        let err = parse_to_value(&empty_arr_513, &ParseOptions::default()).unwrap_err();
        assert_eq!(*err.kind(), ParseErrorKind::NestingDepthExceeded);
        assert_eq!(err.range(), crate::common::Range::new(512, 513));

        let empty_obj_512 = format!("{}{{}}{}", "{\"q\":".repeat(511), "}".repeat(511));
        assert!(parse_to_value(&empty_obj_512, &ParseOptions::default()).is_ok());
        let empty_obj_513 = format!("{}{{}}{}", "{\"q\":".repeat(512), "}".repeat(512));
        let err = parse_to_value(&empty_obj_513, &ParseOptions::default()).unwrap_err();
        assert_eq!(*err.kind(), ParseErrorKind::NestingDepthExceeded);
        assert_eq!(err.range(), crate::common::Range::new(512 * 5, 512 * 5 + 1));
        drop(arr_val);

        for too_deep in [
          format!("{}1{}", "{\"q\":".repeat(513), "}".repeat(513)),
          format!("{}1{}", "[".repeat(513), "]".repeat(513)),
        ] {
          let err = parse_to_value(&too_deep, &ParseOptions::default()).unwrap_err();
          assert!(matches!(err.kind(), ParseErrorKind::NestingDepthExceeded));
        }
      })
      .unwrap();
    handle.join().unwrap();
  }
}
