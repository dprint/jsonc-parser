use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use super::ast::*;
use super::common::Range;
use super::common::Ranged;
use super::errors::*;
use super::scanner::Scanner;
use super::scanner::ScannerOptions;
use super::tokens::Token;
use super::tokens::TokenAndRange;

/// Map where the comments are stored in collections where
/// the key is the previous token end or start of file or
/// next token start or end of the file.
pub type CommentMap<'a> = HashMap<usize, Rc<Vec<Comment<'a>>>>;

/// Strategy for handling comments during parsing.
///
/// This enum determines how comments in the JSON/JSONC input are collected
/// and represented in the resulting abstract syntax tree (AST).
#[derive(Default, Debug, PartialEq, Clone)]
pub enum CommentCollectionStrategy {
  /// Comments are not collected and are effectively ignored during parsing.
  #[default]
  Off,
  /// Comments are collected and stored separately from the main AST structure.
  ///
  /// When this strategy is used, comments are placed in a [`CommentMap`] where
  /// the key is the previous token end or start of file, or the next token start
  /// or end of file.
  Separate,
  /// Comments are collected and treated as tokens within the AST.
  ///
  /// When this strategy is used, comments appear alongside other tokens in the
  /// token stream when `tokens: true` is set in [`CollectOptions`].
  AsTokens,
}

/// Options for collecting comments and tokens.
#[derive(Default, Clone)]
pub struct CollectOptions {
  /// Include comments in the result.
  pub comments: CommentCollectionStrategy,
  /// Include tokens in the result.
  pub tokens: bool,
}

/// Options for parsing.
#[derive(Clone)]
pub struct ParseOptions {
  /// Allow comments (defaults to `true`).
  pub allow_comments: bool,
  /// Allow words and numbers as object property names (defaults to `true`).
  pub allow_loose_object_property_names: bool,
  /// Allow trailing commas on object literal and array literal values (defaults to `true`).
  pub allow_trailing_commas: bool,
  /// Allow missing commas between object properties or array elements (defaults to `true`).
  pub allow_missing_commas: bool,
  /// Allow single-quoted strings (defaults to `true`).
  pub allow_single_quoted_strings: bool,
  /// Allow hexadecimal numbers like 0xFF (defaults to `true`).
  pub allow_hexadecimal_numbers: bool,
  /// Allow unary plus sign on numbers like +42 (defaults to `true`).
  pub allow_unary_plus_numbers: bool,
  /// Allow a leading or trailing decimal point on numbers like .5 or 5. (defaults to `true`).
  pub allow_bare_decimal_point_numbers: bool,
  /// Allow the numbers Infinity, -Infinity and NaN (defaults to `true`).
  ///
  /// Note: `parse_to_serde_value` rejects non-finite numbers as out of range.
  pub allow_non_finite_numbers: bool,
  /// Allow JSON5 string escapes like \x41, \v and line continuations (defaults to `true`).
  pub allow_extended_string_escapes: bool,
}

impl Default for ParseOptions {
  fn default() -> Self {
    Self {
      allow_comments: true,
      allow_loose_object_property_names: true,
      allow_trailing_commas: true,
      allow_missing_commas: true,
      allow_single_quoted_strings: true,
      allow_hexadecimal_numbers: true,
      allow_unary_plus_numbers: true,
      allow_bare_decimal_point_numbers: true,
      allow_non_finite_numbers: true,
      allow_extended_string_escapes: true,
    }
  }
}

/// Result of parsing the text.
pub struct ParseResult<'a> {
  /// Collection of comments in the text.
  ///
  /// Provide `comments: CommentCollectionStrategy::Separate` in [`CollectOptions`] for this to have a value.
  ///
  /// Remarks: The key is the start and end position of the tokens.
  pub comments: Option<CommentMap<'a>>,
  /// The JSON value the text contained.
  pub value: Option<Value<'a>>,
  /// Collection of tokens in the text.
  ///
  /// Provide `tokens: true` in [`CollectOptions`] for this to have a value.
  /// Comments are also included when `comments: CommentCollectionStrategy::AsTokens` is set.
  pub tokens: Option<Vec<TokenAndRange<'a>>>,
}

struct Context<'a> {
  scanner: Scanner<'a>,
  comments: Option<CommentMap<'a>>,
  current_comments: Option<Vec<Comment<'a>>>,
  last_token_end: usize,
  tokens: Option<Vec<TokenAndRange<'a>>>,
  properties_scratch: Vec<ObjectProp<'a>>,
  elements_scratch: Vec<Value<'a>>,
  collect_comments_as_tokens: bool,
  allow_comments: bool,
  allow_trailing_commas: bool,
  allow_missing_commas: bool,
  allow_loose_object_property_names: bool,
  nesting_depth: usize,
  maximum_nesting_depth: usize,
}

impl<'a> Context<'a> {
  pub fn scan(&mut self) -> Result<Option<Token<'a>>, ParseError> {
    let previous_end = self.last_token_end;
    let token = self.scan_handling_comments()?;
    self.last_token_end = self.scanner.token_end();

    // store the comment for the previous token end, and current token start
    if let Some(current_comments) = self.current_comments.take()
      && let Some(comments) = self.comments.as_mut()
    {
      let current_comments = Rc::new(current_comments);
      comments.insert(previous_end, current_comments.clone());
      comments.insert(self.scanner.token_start(), current_comments);
    }

    if let Some(token) = &token
      && self.tokens.is_some()
    {
      self.capture_token(token.clone());
    }

    Ok(token)
  }

  #[inline]
  pub fn enter_container(&mut self) -> Result<(), ParseError> {
    if self.nesting_depth >= self.maximum_nesting_depth {
      return Err(self.create_error(ParseErrorKind::NestingDepthExceeded));
    }
    self.nesting_depth += 1;
    Ok(())
  }

  #[inline]
  pub fn exit_container(&mut self) {
    self.nesting_depth -= 1;
  }

  #[inline]
  pub fn create_range_from_last_token(&self) -> Range {
    Range {
      start: self.scanner.token_start(),
      end: self.scanner.token_end(),
    }
  }

  #[cold]
  #[inline(never)]
  pub fn create_error(&self, kind: ParseErrorKind) -> ParseError {
    self.scanner.create_error_for_current_token(kind)
  }

  #[cold]
  #[inline(never)]
  pub fn create_error_for_start(&self, start: usize, kind: ParseErrorKind) -> ParseError {
    self.create_error_for_range(
      Range {
        start,
        end: self.scanner.token_end(),
      },
      kind,
    )
  }

  #[cold]
  #[inline(never)]
  pub fn create_error_for_range(&self, range: Range, kind: ParseErrorKind) -> ParseError {
    self.scanner.create_error_for_range(range, kind)
  }

  fn scan_handling_comments(&mut self) -> Result<Option<Token<'a>>, ParseError> {
    loop {
      let token = self.scanner.scan_next()?;
      match token {
        Some(Token::CommentLine(_) | Token::CommentBlock(_)) if !self.allow_comments => {
          return Err(self.create_error(ParseErrorKind::CommentsNotAllowed));
        }
        Some(token @ Token::CommentLine(_) | token @ Token::CommentBlock(_)) if self.collect_comments_as_tokens => {
          self.capture_token(token);
        }
        Some(Token::CommentLine(text)) => {
          if self.comments.is_some() {
            self.handle_comment(Comment::Line(CommentLine {
              range: self.create_range_from_last_token(),
              text,
            }));
          }
        }
        Some(Token::CommentBlock(text)) => {
          if self.comments.is_some() {
            self.handle_comment(Comment::Block(CommentBlock {
              range: self.create_range_from_last_token(),
              text,
            }));
          }
        }
        _ => return Ok(token),
      }
    }
  }

  fn capture_token(&mut self, token: Token<'a>) {
    let range = self.create_range_from_last_token();
    if let Some(tokens) = self.tokens.as_mut() {
      tokens.push(TokenAndRange { token, range });
    }
  }

  fn handle_comment(&mut self, comment: Comment<'a>) {
    if let Some(comments) = self.current_comments.as_mut() {
      comments.push(comment);
    } else {
      self.current_comments = Some(vec![comment]);
    }
  }
}

/// Parses a string containing JSONC to an AST with comments and tokens.
///
/// # Example
///
/// ```
/// use jsonc_parser::CollectOptions;
/// use jsonc_parser::CommentCollectionStrategy;
/// use jsonc_parser::parse_to_ast;
/// use jsonc_parser::ParseOptions;
///
/// let parse_result = parse_to_ast(r#"{ "test": 5 } // test"#, &CollectOptions {
///     comments: CommentCollectionStrategy::Separate, // include comments in result
///     tokens: true, // include tokens in result
/// }, &Default::default()).expect("Should parse.");
/// // ...inspect parse_result for value, tokens, and comments here...
/// ```
pub fn parse_to_ast<'a>(
  text: &'a str,
  collect_options: &CollectOptions,
  parse_options: &ParseOptions,
) -> Result<ParseResult<'a>, ParseError> {
  let mut context = Context {
    scanner: Scanner::new(
      text,
      &ScannerOptions {
        allow_single_quoted_strings: parse_options.allow_single_quoted_strings,
        allow_hexadecimal_numbers: parse_options.allow_hexadecimal_numbers,
        allow_unary_plus_numbers: parse_options.allow_unary_plus_numbers,
        allow_bare_decimal_point_numbers: parse_options.allow_bare_decimal_point_numbers,
        allow_non_finite_numbers: parse_options.allow_non_finite_numbers,
        allow_extended_string_escapes: parse_options.allow_extended_string_escapes,
      },
    ),
    comments: match collect_options.comments {
      CommentCollectionStrategy::Separate => Some(Default::default()),
      CommentCollectionStrategy::Off | CommentCollectionStrategy::AsTokens => None,
    },
    current_comments: None,
    last_token_end: 0,
    tokens: if collect_options.tokens {
      Some(Vec::with_capacity((text.len() / 16).min(4096)))
    } else {
      None
    },
    properties_scratch: Vec::new(),
    elements_scratch: Vec::new(),
    collect_comments_as_tokens: collect_options.comments == CommentCollectionStrategy::AsTokens,
    allow_comments: parse_options.allow_comments,
    allow_trailing_commas: parse_options.allow_trailing_commas,
    allow_missing_commas: parse_options.allow_missing_commas,
    allow_loose_object_property_names: parse_options.allow_loose_object_property_names,
    nesting_depth: 0,
    maximum_nesting_depth: 512,
  };
  let value = match context.scan()? {
    Some(token) => {
      let value = parse_value(&mut context, token)?;
      if context.scan()?.is_some() {
        return Err(context.create_error(ParseErrorKind::MultipleRootJsonValues));
      }
      Some(value)
    }
    None => None,
  };

  debug_assert!(context.properties_scratch.is_empty());
  debug_assert!(context.elements_scratch.is_empty());
  debug_assert_eq!(context.nesting_depth, 0);

  Ok(ParseResult {
    comments: context.comments,
    tokens: context.tokens,
    value,
  })
}

// keep non-recursive work in helpers so debug stack frames stay small at depth 512
fn parse_value<'a>(context: &mut Context<'a>, token: Token<'a>) -> Result<Value<'a>, ParseError> {
  match token {
    Token::OpenBrace => parse_object(context),
    Token::OpenBracket => parse_array(context),
    token => parse_non_container_value(context, token),
  }
}

fn parse_object<'a>(context: &mut Context<'a>) -> Result<Value<'a>, ParseError> {
  let (object_start, scratch_start) = start_object(context)?;
  let mut first = true;

  while let Some((name, value_token)) = parse_object_property_name_and_value_token(context, object_start, first)? {
    first = false;
    let value = parse_value(context, value_token)?;
    finish_object_property(context, name, value);
  }

  Ok(finish_object(context, object_start, scratch_start))
}

fn start_object(context: &mut Context) -> Result<(usize, usize), ParseError> {
  context.enter_container()?;
  Ok((context.scanner.token_start(), context.properties_scratch.len()))
}

fn parse_object_property_name_and_value_token<'a>(
  context: &mut Context<'a>,
  object_start: usize,
  first: bool,
) -> Result<Option<(ObjectPropName<'a>, Token<'a>)>, ParseError> {
  let token = if first {
    context.scan()?
  } else {
    scan_object_comma(context)?
  };
  let name = match token {
    Some(Token::CloseBrace) => return Ok(None),
    Some(Token::String(prop_name)) => ObjectPropName::String(create_string_lit(context, prop_name)),
    None => return Err(context.create_error_for_start(object_start, ParseErrorKind::UnterminatedObject)),
    Some(token) => match token.as_loose_property_name() {
      Some(prop_name) if context.allow_loose_object_property_names => {
        ObjectPropName::Word(create_word(context, prop_name))
      }
      Some(_) => return Err(context.create_error(ParseErrorKind::ExpectedStringObjectProperty)),
      None => return Err(context.create_error(ParseErrorKind::UnexpectedTokenInObject)),
    },
  };

  match context.scan()? {
    Some(Token::Colon) => {}
    _ => return Err(context.create_error(ParseErrorKind::ExpectedColonAfterObjectKey)),
  }

  match context.scan()? {
    Some(value_token) => Ok(Some((name, value_token))),
    None => Err(context.create_error(ParseErrorKind::ExpectedObjectValue)),
  }
}

fn finish_object_property<'a>(context: &mut Context<'a>, name: ObjectPropName<'a>, value: Value<'a>) {
  let range = Range {
    start: name.start(),
    end: context.scanner.token_end(),
  };
  context.properties_scratch.push(ObjectProp { range, name, value });
}

fn scan_object_comma<'a>(context: &mut Context<'a>) -> Result<Option<Token<'a>>, ParseError> {
  let after_value_end = context.last_token_end;
  match context.scan()? {
    Some(Token::Comma) => {
      let comma_range = context.create_range_from_last_token();
      let next = context.scan()?;
      if matches!(next, Some(Token::CloseBrace)) && !context.allow_trailing_commas {
        return Err(context.create_error_for_range(comma_range, ParseErrorKind::TrailingCommasNotAllowed));
      }
      Ok(next)
    }
    Some(Token::String(_) | Token::Word(_) | Token::Number(_) | Token::Boolean(_) | Token::Null)
      if !context.allow_missing_commas =>
    {
      let range = Range {
        start: after_value_end,
        end: after_value_end,
      };
      Err(context.create_error_for_range(range, ParseErrorKind::ExpectedComma))
    }
    token => Ok(token),
  }
}

fn finish_object<'a>(context: &mut Context<'a>, object_start: usize, scratch_start: usize) -> Value<'a> {
  context.exit_container();
  let count = context.properties_scratch.len() - scratch_start;
  let properties = if count == 0 {
    Vec::new()
  } else {
    let mut properties = Vec::with_capacity(count);
    properties.extend(context.properties_scratch.drain(scratch_start..));
    properties
  };
  Value::Object(Object {
    range: Range {
      start: object_start,
      end: context.scanner.token_end(),
    },
    properties,
  })
}

fn parse_array<'a>(context: &mut Context<'a>) -> Result<Value<'a>, ParseError> {
  let (array_start, scratch_start) = start_array(context)?;
  let mut first = true;

  while let Some(value_token) = scan_array_element_token(context, array_start, first)? {
    first = false;
    let value = parse_value(context, value_token)?;
    finish_array_element(context, value);
  }

  Ok(finish_array(context, array_start, scratch_start))
}

fn start_array(context: &mut Context) -> Result<(usize, usize), ParseError> {
  context.enter_container()?;
  Ok((context.scanner.token_start(), context.elements_scratch.len()))
}

fn scan_array_element_token<'a>(
  context: &mut Context<'a>,
  array_start: usize,
  first: bool,
) -> Result<Option<Token<'a>>, ParseError> {
  let token = if first {
    context.scan()?
  } else {
    scan_array_comma(context)?
  };
  match token {
    Some(Token::CloseBracket) => Ok(None),
    None => Err(context.create_error_for_start(array_start, ParseErrorKind::UnterminatedArray)),
    Some(token) => Ok(Some(token)),
  }
}

fn finish_array_element<'a>(context: &mut Context<'a>, value: Value<'a>) {
  context.elements_scratch.push(value);
}

fn scan_array_comma<'a>(context: &mut Context<'a>) -> Result<Option<Token<'a>>, ParseError> {
  let after_value_end = context.last_token_end;
  match context.scan()? {
    Some(Token::Comma) => {
      let comma_range = context.create_range_from_last_token();
      let next = context.scan()?;
      if matches!(next, Some(Token::CloseBracket)) && !context.allow_trailing_commas {
        return Err(context.create_error_for_range(comma_range, ParseErrorKind::TrailingCommasNotAllowed));
      }
      Ok(next)
    }
    Some(token) if !context.allow_missing_commas && token.is_value_start() => {
      let range = Range {
        start: after_value_end,
        end: after_value_end,
      };
      Err(context.create_error_for_range(range, ParseErrorKind::ExpectedComma))
    }
    token => Ok(token),
  }
}

fn finish_array<'a>(context: &mut Context<'a>, array_start: usize, scratch_start: usize) -> Value<'a> {
  context.exit_container();
  let count = context.elements_scratch.len() - scratch_start;
  let elements = if count == 0 {
    Vec::new()
  } else {
    let mut elements = Vec::with_capacity(count);
    elements.extend(context.elements_scratch.drain(scratch_start..));
    elements
  };
  Value::Array(Array {
    range: Range {
      start: array_start,
      end: context.scanner.token_end(),
    },
    elements,
  })
}

fn parse_non_container_value<'a>(context: &Context<'a>, token: Token<'a>) -> Result<Value<'a>, ParseError> {
  match token {
    Token::String(value) => Ok(Value::StringLit(create_string_lit(context, value))),
    Token::Boolean(value) => Ok(Value::BooleanLit(create_boolean_lit(context, value))),
    Token::Number(value) => Ok(Value::NumberLit(create_number_lit(context, value))),
    Token::Null => Ok(Value::NullKeyword(create_null_keyword(context))),
    Token::CloseBracket => Err(context.create_error(ParseErrorKind::UnexpectedCloseBracket)),
    Token::CloseBrace => Err(context.create_error(ParseErrorKind::UnexpectedCloseBrace)),
    Token::Comma => Err(context.create_error(ParseErrorKind::UnexpectedComma)),
    Token::Colon => Err(context.create_error(ParseErrorKind::UnexpectedColon)),
    Token::Word(_) => Err(context.create_error(ParseErrorKind::UnexpectedWord)),
    Token::OpenBrace | Token::OpenBracket | Token::CommentLine(_) | Token::CommentBlock(_) => unreachable!(),
  }
}

// factory functions

fn create_string_lit<'a>(context: &Context<'a>, value: Cow<'a, str>) -> StringLit<'a> {
  StringLit {
    range: context.create_range_from_last_token(),
    value,
  }
}

fn create_word<'a>(context: &Context<'a>, value: &'a str) -> WordLit<'a> {
  WordLit {
    range: context.create_range_from_last_token(),
    value,
  }
}

fn create_boolean_lit(context: &Context, value: bool) -> BooleanLit {
  BooleanLit {
    range: context.create_range_from_last_token(),
    value,
  }
}

fn create_number_lit<'a>(context: &Context<'a>, value: &'a str) -> NumberLit<'a> {
  NumberLit {
    range: context.create_range_from_last_token(),
    value,
  }
}

fn create_null_keyword(context: &Context) -> NullKeyword {
  NullKeyword {
    range: context.create_range_from_last_token(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use pretty_assertions::assert_eq;

  #[test]
  fn it_should_error_when_has_multiple_values() {
    assert_has_error(
      "[][]",
      "Text cannot contain more than one JSON value on line 1 column 3",
    );
  }

  #[test]
  fn it_should_error_when_object_is_not_terminated() {
    assert_has_error("{", "Unterminated object on line 1 column 1");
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
    assert_has_error("[", "Unterminated array on line 1 column 1");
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

  fn assert_has_error(text: &str, message: &str) {
    let result = parse_to_ast(text, &Default::default(), &Default::default());
    match result {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), message),
    }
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
    assert_has_strict_error("// 1", "Comments are not allowed on line 1 column 1");
  }

  #[test]
  fn strict_should_error_comment_block() {
    assert_has_strict_error(r#"[ "test" /* 1 */]"#, "Comments are not allowed on line 1 column 10");
    assert_has_strict_error("/* 1 */", "Comments are not allowed on line 1 column 1");
  }

  #[test]
  fn strict_should_error_word_property() {
    assert_has_strict_error(
      r#"{ word: 5 }"#,
      "Expected string for object property on line 1 column 3",
    );
    assert_has_strict_error(
      r#"{ true: 5 }"#,
      "Expected string for object property on line 1 column 3",
    );
    assert_has_strict_error(r#"{ "a": 1 null: 2 }"#, "Expected comma on line 1 column 9");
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
  fn strict_should_error_bare_decimal_point_number() {
    assert_has_strict_error(
      r#"{ "key": .5 }"#,
      "Leading or trailing decimal points on numbers are not allowed on line 1 column 10",
    );
    assert_has_strict_error(
      r#"{ "key": 5. }"#,
      "Leading or trailing decimal points on numbers are not allowed on line 1 column 10",
    );
  }

  #[test]
  fn strict_should_error_non_finite_number() {
    assert_has_strict_error(
      r#"{ "key": -Infinity }"#,
      "Infinity and NaN are not allowed on line 1 column 10",
    );
    assert_has_strict_error(r#"{ "key": NaN }"#, "Unexpected word on line 1 column 10");
  }

  #[track_caller]
  fn assert_has_strict_error(text: &str, message: &str) {
    let options = strict_options();
    for collect_options in [
      CollectOptions::default(),
      CollectOptions {
        comments: CommentCollectionStrategy::Separate,
        tokens: false,
      },
      CollectOptions {
        comments: CommentCollectionStrategy::AsTokens,
        tokens: false,
      },
      CollectOptions {
        comments: CommentCollectionStrategy::AsTokens,
        tokens: true,
      },
    ] {
      let result = parse_to_ast(text, &collect_options, &options);
      match result {
        Ok(_) => panic!("Expected error, but did not find one."),
        Err(err) => assert_eq!(err.to_string(), message),
      }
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
  fn it_should_not_include_tokens_by_default() {
    let result = parse_to_ast("{}", &Default::default(), &Default::default()).unwrap();
    assert!(result.tokens.is_none());
  }

  #[test]
  fn it_should_include_tokens_when_specified() {
    let result = parse_to_ast(
      "{}",
      &CollectOptions {
        tokens: true,
        ..Default::default()
      },
      &Default::default(),
    )
    .unwrap();
    let tokens = result.tokens.unwrap();
    assert_eq!(tokens.len(), 2);
  }

  #[test]
  fn it_should_not_include_comments_by_default() {
    let result = parse_to_ast("{}", &Default::default(), &Default::default()).unwrap();
    assert!(result.comments.is_none());
  }

  #[test]
  fn it_should_include_comments_when_specified() {
    let result = parse_to_ast(
      "{} // 2",
      &CollectOptions {
        comments: CommentCollectionStrategy::Separate,
        ..Default::default()
      },
      &Default::default(),
    )
    .unwrap();
    let comments = result.comments.unwrap();
    assert_eq!(comments.len(), 2); // for both positions, but it's the same comment
  }

  #[cfg(not(feature = "error_unicode_width"))]
  #[test]
  fn error_correct_line_column_unicode_width() {
    assert_has_strict_error(r#"["🧑‍🦰", ["#, "Unterminated array on line 1 column 9");
  }

  #[cfg(feature = "error_unicode_width")]
  #[test]
  fn error_correct_line_column_unicode_width() {
    assert_has_strict_error(r#"["🧑‍🦰", ["#, "Unterminated array on line 1 column 8");
  }

  #[test]
  fn it_should_parse_unquoted_keys_with_hex_and_trailing_comma() {
    let text = r#"{
      CP_CanFuncReqId: 0x7DF,  // 2015
  }"#;
    {
      let parse_result = parse_to_ast(text, &Default::default(), &Default::default()).unwrap();

      let value = parse_result.value.unwrap();
      let obj = value.as_object().unwrap();
      assert_eq!(obj.properties.len(), 1);
      assert_eq!(obj.properties[0].name.as_str(), "CP_CanFuncReqId");

      let number_value = obj.properties[0].value.as_number_lit().unwrap();
      assert_eq!(number_value.value, "0x7DF");
    }
    #[cfg(feature = "serde")]
    {
      let value: serde_json::Value = crate::parse_to_serde_value(text, &Default::default()).unwrap();
      // hexadecimal numbers are converted to decimal in serde output
      assert_eq!(
        value,
        serde_json::json!({
          "CP_CanFuncReqId": 2015
        })
      );
    }
  }

  #[test]
  fn it_should_parse_unary_plus_numbers() {
    let result = parse_to_ast(r#"{ "test": +42 }"#, &Default::default(), &Default::default()).unwrap();

    let value = result.value.unwrap();
    let obj = value.as_object().unwrap();
    assert_eq!(obj.properties.len(), 1);
    assert_eq!(obj.properties[0].name.as_str(), "test");

    let number_value = obj.properties[0].value.as_number_lit().unwrap();
    assert_eq!(number_value.value, "+42");
  }

  #[test]
  fn it_should_parse_keywords_as_loose_property_names() {
    let result = parse_to_ast(
      r#"{ true: 1, false: null null: true, true_count: 4, false_flag: 5, null_value: 6, true-key: 7, false-key: 8, null-key: 9, true-: 10, Infinity-count: 11, NaN-key: 12 }"#,
      &Default::default(),
      &Default::default(),
    )
    .unwrap();
    let value = result.value.unwrap();
    let names = value
      .as_object()
      .unwrap()
      .properties
      .iter()
      .map(|p| p.name.as_str())
      .collect::<Vec<_>>();
    assert_eq!(
      names,
      vec![
        "true",
        "false",
        "null",
        "true_count",
        "false_flag",
        "null_value",
        "true-key",
        "false-key",
        "null-key",
        "true-",
        "Infinity-count",
        "NaN-key",
      ]
    );
  }

  #[test]
  fn it_should_parse_json5_numbers_and_keep_non_finite_words_as_keys() {
    let result = parse_to_ast(
      r#"{ "a": .5, "b": 5., "c": -Infinity, Infinity: NaN }"#,
      &Default::default(),
      &Default::default(),
    )
    .unwrap();

    let value = result.value.unwrap();
    let obj = value.as_object().unwrap();
    let values = obj
      .properties
      .iter()
      .map(|p| (p.name.as_str(), p.value.as_number_lit().unwrap().value))
      .collect::<Vec<_>>();
    assert_eq!(
      values,
      vec![("a", ".5"), ("b", "5."), ("c", "-Infinity"), ("Infinity", "NaN")]
    );
  }

  #[test]
  fn missing_comma_between_properties() {
    let text = r#"{
  "name": "alice"
  "age": 25
}"#;
    let result = parse_to_ast(text, &Default::default(), &Default::default()).unwrap();
    assert_eq!(
      result
        .value
        .unwrap()
        .as_object()
        .unwrap()
        .get_number("age")
        .unwrap()
        .value,
      "25"
    );

    // but is strict when strict
    assert_has_strict_error(text, "Expected comma on line 2 column 18");
  }

  #[test]
  fn missing_comma_with_comment_between_properties() {
    // when comments are allowed but missing commas are not,
    // should still detect the missing comma after the comment is skipped
    let result = parse_to_ast(
      r#"{
  "name": "alice" // comment here
  "age": 25
}"#,
      &Default::default(),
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
    let result = parse_to_ast(text, &Default::default(), &Default::default()).unwrap();
    let value = result.value.unwrap();
    let elements = &value.as_array().unwrap().elements;
    assert_eq!(elements.len(), 2);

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
    assert_has_strict_error("[1", "Unterminated array on line 1 column 1");
    assert_has_strict_error("[1 a ]", "Unexpected word on line 1 column 4");

    for text in ["[]", "[ ]", "[1,2]", "[1 , 2]", "[[1],[2]]", r#"[{"a":1},{"b":2}]"#] {
      parse_to_ast(text, &Default::default(), &strict_options()).unwrap();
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
      parse_to_ast(text, &Default::default(), &options).unwrap();
    }
  }

  #[test]
  fn missing_comma_with_comment_between_array_elements() {
    // when comments are allowed but missing commas are not,
    // should still detect the missing comma after the comment is skipped
    let result = parse_to_ast(
      r#"[
  1 // comment here
  2
]"#,
      &Default::default(),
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

    let result = parse_to_ast(&json, &Default::default(), &ParseOptions::default());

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

    let result = parse_to_ast(&json, &Default::default(), &ParseOptions::default());

    match result {
      Ok(_) => panic!("Expected error, but did not find one."),
      Err(err) => assert_eq!(err.to_string(), "Maximum nesting depth exceeded on line 1 column 2561"),
    }
  }

  #[test]
  fn it_should_enforce_nesting_depth_boundary_for_arrays_and_objects() {
    let valid_cases = [
      format!("{}{}", "[".repeat(512), "]".repeat(512)),
      format!("{}1{}", "[".repeat(512), "]".repeat(512)),
      format!("{}{{}}{}", "{\"q\":".repeat(511), "}".repeat(511)),
      format!("{}1{}", "{\"q\":".repeat(512), "}".repeat(512)),
      format!("{}1{}", "{\"q\":[".repeat(256), "]}".repeat(256)),
      format!(
        "[{}{},{}{}]",
        "[".repeat(511),
        "]".repeat(511),
        "[".repeat(511),
        "]".repeat(511)
      ),
    ];

    for json in &valid_cases {
      assert!(parse_to_ast(json, &Default::default(), &ParseOptions::default()).is_ok());
      assert!(crate::parse_to_value(json, &ParseOptions::default()).is_ok());
      #[cfg(feature = "serde")]
      assert!(crate::parse_to_serde_value::<serde_json::Value>(json, &ParseOptions::default()).is_ok());
    }

    let error_cases = [
      (
        format!("{}{}", "[".repeat(513), "]".repeat(513)),
        Range::new(512, 513),
        "Maximum nesting depth exceeded on line 1 column 513",
      ),
      (
        format!("{}1{}", "[".repeat(513), "]".repeat(513)),
        Range::new(512, 513),
        "Maximum nesting depth exceeded on line 1 column 513",
      ),
      (
        format!("{}{{}}{}", "{\"q\":".repeat(512), "}".repeat(512)),
        Range::new(2560, 2561),
        "Maximum nesting depth exceeded on line 1 column 2561",
      ),
      (
        format!("{}1{}", "{\"q\":".repeat(513), "}".repeat(513)),
        Range::new(2560, 2561),
        "Maximum nesting depth exceeded on line 1 column 2561",
      ),
      (
        format!("{}{{}}{}", "{\"q\":[".repeat(256), "]}".repeat(256)),
        Range::new(1536, 1537),
        "Maximum nesting depth exceeded on line 1 column 1537",
      ),
      (
        format!("{}[]{}", "{\"q\":[".repeat(256), "]}".repeat(256)),
        Range::new(1536, 1537),
        "Maximum nesting depth exceeded on line 1 column 1537",
      ),
    ];

    for (json, expected_range, expected_msg) in &error_cases {
      let ast_err = parse_to_ast(json, &Default::default(), &ParseOptions::default())
        .err()
        .unwrap();
      assert!(matches!(ast_err.kind(), ParseErrorKind::NestingDepthExceeded));
      assert_eq!(ast_err.range(), *expected_range);
      assert_eq!(ast_err.to_string(), *expected_msg);

      let value_err = crate::parse_to_value(json, &ParseOptions::default()).err().unwrap();
      assert!(matches!(value_err.kind(), ParseErrorKind::NestingDepthExceeded));
      assert_eq!(value_err.range(), *expected_range);
      assert_eq!(value_err.to_string(), *expected_msg);

      #[cfg(feature = "serde")]
      {
        let serde_err = crate::parse_to_serde_value::<serde_json::Value>(json, &ParseOptions::default())
          .err()
          .unwrap();
        assert!(matches!(serde_err.kind(), ParseErrorKind::NestingDepthExceeded));
        assert_eq!(serde_err.range(), *expected_range);
        assert_eq!(serde_err.to_string(), *expected_msg);
      }
    }
  }

  #[test]
  fn it_should_parse_large_shallow_objects() {
    // Makes sure that nesting depth limit does not affect shallow objects
    let mut json = "{\"q\":[".to_string();
    let size = 1_000;

    for _ in 0..size {
      json += "{\"q\":[{}]}, [\"hello\"], ";
    }

    json += "]}";

    let result = parse_to_ast(&json, &Default::default(), &ParseOptions::default());

    match result {
      Ok(_) => {}
      Err(_) => panic!("Expected Ok, but did not find one."),
    }
  }

  #[test]
  fn it_should_parse_with_byte_order_mark() {
    use crate::common::Ranged;

    let result = parse_to_ast(
      "\u{FEFF}// note\n{\"a\": 1}",
      &CollectOptions {
        comments: CommentCollectionStrategy::Separate,
        tokens: true,
      },
      &Default::default(),
    )
    .unwrap();
    let obj = result.value.unwrap();
    assert_eq!(obj.range(), Range::new(11, 19));
    let comments = result.comments.unwrap();
    assert_eq!(comments.get(&0).unwrap().len(), 1);
    assert_eq!(comments.get(&11).unwrap()[0].range(), Range::new(3, 10));

    let empty = parse_to_ast("\u{FEFF}", &Default::default(), &Default::default()).unwrap();
    assert!(empty.value.is_none());
  }

  #[test]
  fn it_should_parse_loose_property_name_followed_by_comment() {
    use crate::common::Ranged;

    let text = "{ foo/*comment*/: 1, bar//comment\n: 2, café/*c*/: 3 }";
    let result = parse_to_ast(
      text,
      &CollectOptions {
        comments: CommentCollectionStrategy::Separate,
        tokens: true,
      },
      &Default::default(),
    )
    .unwrap();
    let value = result.value.unwrap();
    let obj = value.as_object().unwrap();
    let props: Vec<_> = obj
      .properties
      .iter()
      .map(|p| (p.name.as_str(), p.name.range(), p.value.as_number_lit().unwrap().value))
      .collect();
    assert_eq!(
      props,
      vec![
        ("foo", Range::new(2, 5), "1"),
        ("bar", Range::new(21, 24), "2"),
        ("café", Range::new(39, 44), "3"),
      ]
    );
    let comments = result.comments.unwrap();
    assert_eq!(comments.get(&5).unwrap()[0].range(), Range::new(5, 16));
    assert_eq!(comments.get(&16).unwrap()[0].range(), Range::new(5, 16));
    assert_eq!(comments.get(&24).unwrap()[0].range(), Range::new(24, 33));
    assert_eq!(comments.get(&44).unwrap()[0].range(), Range::new(44, 49));

    let no_comments = ParseOptions {
      allow_comments: false,
      ..Default::default()
    };
    for collect_options in [
      CollectOptions::default(),
      CollectOptions {
        comments: CommentCollectionStrategy::Separate,
        tokens: false,
      },
      CollectOptions {
        comments: CommentCollectionStrategy::AsTokens,
        tokens: false,
      },
      CollectOptions {
        comments: CommentCollectionStrategy::AsTokens,
        tokens: true,
      },
    ] {
      let err = parse_to_ast("{ foo/*comment*/: 1 }", &collect_options, &no_comments)
        .err()
        .unwrap();
      assert!(matches!(err.kind(), ParseErrorKind::CommentsNotAllowed));
      assert_eq!(err.range(), Range::new(5, 16));

      let err = parse_to_ast("{ foo//comment\r\n: 1 }", &collect_options, &no_comments)
        .err()
        .unwrap();
      assert!(matches!(err.kind(), ParseErrorKind::CommentsNotAllowed));
      assert_eq!(err.range(), Range::new(5, 14));
    }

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
      ("[café]", Range::new(1, 6), "Unexpected word on line 1 column 2"),
    ] {
      let err = parse_to_ast(text, &Default::default(), &Default::default())
        .err()
        .unwrap();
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
  }

  #[test]
  fn it_should_error_on_unescaped_control_characters_in_strings() {
    use crate::ParseStringErrorKind;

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
        "{ \"k\": \"line1\nline2\" }",
        Range::new(13, 14),
        "Unexpected control character in string literal on line 1 column 14",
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
        let err = parse_to_ast(input, &Default::default(), &options).err().unwrap();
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
      assert_has_strict_error(input, expected_msg);
    }

    let err = parse_to_ast("'a\\'b\t'", &Default::default(), &Default::default())
      .err()
      .unwrap();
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
      let result = parse_to_ast(
        "[\" ~\u{007F}\", \"\\n ~\u{007F}\", \"\\t\\n\\r\\b\\f\\u0000\\u001f\"]",
        &Default::default(),
        &options,
      )
      .unwrap();
      let value = result.value.unwrap();
      let elements = &value.as_array().unwrap().elements;
      let values: Vec<_> = elements
        .iter()
        .map(|el| el.as_string_lit().unwrap().value.as_ref())
        .collect();
      assert_eq!(values, vec![" ~\u{007F}", "\n ~\u{007F}", "\t\n\r\u{08}\u{0C}\0\x1f"]);
    }

    let result = parse_to_ast(
      "[\"\\0\", \"a\\\nb\", \"a\\\rb\", \"a\\\r\nb\"]",
      &Default::default(),
      &Default::default(),
    )
    .unwrap();
    let value = result.value.unwrap();
    let elements = &value.as_array().unwrap().elements;
    let values: Vec<_> = elements
      .iter()
      .map(|el| el.as_string_lit().unwrap().value.as_ref())
      .collect();
    assert_eq!(values, vec!["\0", "ab", "ab", "ab"]);
  }

  #[test]
  fn depth_512_parse_to_ast_fits_in_1mb_stack() {
    let arrays = format!("{}1{}", "[".repeat(512), "]".repeat(512));
    let objects = format!("{}1{}", "{\"a\":".repeat(512), "}".repeat(512));
    std::thread::Builder::new()
      .stack_size(1024 * 1024)
      .spawn(move || {
        assert!(parse_to_ast(&arrays, &Default::default(), &Default::default()).is_ok());
        assert!(parse_to_ast(&objects, &Default::default(), &Default::default()).is_ok());
      })
      .unwrap()
      .join()
      .unwrap();
  }
}
