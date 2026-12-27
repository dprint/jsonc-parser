use std::borrow::Cow;
use std::fmt;
use std::iter::FusedIterator;
use std::ops::Index;

use super::ast::*;
use super::common::Range;
use super::errors::*;
use super::scanner::Scanner;
use super::scanner::ScannerOptions;
use super::tokens::Token;
use super::tokens::TokenAndRange;

const MAX_NESTING_DEPTH: usize = 512;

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
  if collect_options.comments != CommentCollectionStrategy::Separate && !collect_options.tokens {
    return parse_to_ast_fast(text, parse_options);
  }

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
      CommentCollectionStrategy::Separate => Some(CommentMap::new()),
      CommentCollectionStrategy::Off | CommentCollectionStrategy::AsTokens => None,
    },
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
    maximum_nesting_depth: MAX_NESTING_DEPTH,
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

/// Map where comments are stored in collections where
/// the key is the previous token end or start of file, or
/// next token start or end of the file.
#[derive(Default, Clone, PartialEq, Eq)]
pub struct CommentMap<'a> {
  comments: Vec<Comment<'a>>,
  // sorted by strictly ascending `pos`
  entries: Vec<CommentEntry>,
}

impl<'a> CommentMap<'a> {
  /// Creates an empty comment map.
  pub const fn new() -> Self {
    Self {
      comments: Vec::new(),
      entries: Vec::new(),
    }
  }

  /// Gets the comments at the specified byte position.
  #[inline]
  pub fn get(&self, pos: usize) -> Option<&[Comment<'a>]> {
    let idx = self.entries.binary_search_by_key(&pos, |e| e.pos).ok()?;
    let entry = self.entries[idx];
    Some(&self.comments[entry.start..entry.end])
  }

  /// Gets whether any comments are indexed at the specified byte position.
  #[inline]
  pub fn contains_key(&self, pos: usize) -> bool {
    self.entries.binary_search_by_key(&pos, |e| e.pos).is_ok()
  }

  /// Gets the number of indexed byte positions in the map.
  ///
  /// Each contiguous group of comments is indexed at both the previous token
  /// end (or start of file) and the next token start (or end of file).
  #[inline]
  pub fn len(&self) -> usize {
    self.entries.len()
  }

  /// Gets whether there are no entries in the map.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.entries.is_empty()
  }

  /// Gets all comments in the file in source order.
  #[inline]
  pub fn all_comments(&self) -> &[Comment<'a>] {
    &self.comments
  }

  /// Iterates over all `(pos, comments)` entries in ascending byte-position order.
  pub fn iter(&self) -> CommentMapIter<'_, 'a> {
    CommentMapIter {
      comments: &self.comments,
      inner: self.entries.iter(),
    }
  }

  /// Iterates over all indexed byte positions in ascending order.
  pub fn keys(&self) -> CommentMapKeys<'_> {
    CommentMapKeys {
      inner: self.entries.iter(),
    }
  }

  /// Iterates over all comment slices in ascending byte-position order.
  pub fn values(&self) -> CommentMapValues<'_, 'a> {
    CommentMapValues {
      comments: &self.comments,
      inner: self.entries.iter(),
    }
  }

  #[inline]
  fn push_entry(&mut self, pos: usize, start: usize, end: usize) {
    debug_assert!(start < end && end <= self.comments.len());
    debug_assert!(self.entries.last().is_none_or(|e| e.pos < pos));
    self.entries.push(CommentEntry { pos, start, end });
  }
}

impl fmt::Debug for CommentMap<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_map().entries(self.iter()).finish()
  }
}

impl<'a> Index<usize> for CommentMap<'a> {
  type Output = [Comment<'a>];

  #[inline]
  fn index(&self, pos: usize) -> &Self::Output {
    self.get(pos).expect("no comments at position")
  }
}

impl<'b, 'a> IntoIterator for &'b CommentMap<'a> {
  type Item = (usize, &'b [Comment<'a>]);
  type IntoIter = CommentMapIter<'b, 'a>;

  fn into_iter(self) -> Self::IntoIter {
    self.iter()
  }
}

/// An iterator over the `(pos, comments)` entries of a [`CommentMap`].
#[derive(Clone, Default)]
pub struct CommentMapIter<'b, 'a> {
  comments: &'b [Comment<'a>],
  inner: std::slice::Iter<'b, CommentEntry>,
}

impl<'b, 'a> Iterator for CommentMapIter<'b, 'a> {
  type Item = (usize, &'b [Comment<'a>]);

  #[inline]
  fn next(&mut self) -> Option<Self::Item> {
    let &entry = self.inner.next()?;
    Some((entry.pos, &self.comments[entry.start..entry.end]))
  }

  #[inline]
  fn size_hint(&self) -> (usize, Option<usize>) {
    self.inner.size_hint()
  }

  #[inline]
  fn count(self) -> usize {
    self.inner.count()
  }

  #[inline]
  fn last(mut self) -> Option<Self::Item> {
    self.next_back()
  }

  #[inline]
  fn nth(&mut self, n: usize) -> Option<Self::Item> {
    let &entry = self.inner.nth(n)?;
    Some((entry.pos, &self.comments[entry.start..entry.end]))
  }

  fn fold<B, F>(self, init: B, mut f: F) -> B
  where
    F: FnMut(B, Self::Item) -> B,
  {
    let comments = self.comments;
    self.inner.fold(init, |acc, &entry| {
      f(acc, (entry.pos, &comments[entry.start..entry.end]))
    })
  }
}

impl DoubleEndedIterator for CommentMapIter<'_, '_> {
  #[inline]
  fn next_back(&mut self) -> Option<Self::Item> {
    let &entry = self.inner.next_back()?;
    Some((entry.pos, &self.comments[entry.start..entry.end]))
  }

  #[inline]
  fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
    let &entry = self.inner.nth_back(n)?;
    Some((entry.pos, &self.comments[entry.start..entry.end]))
  }

  fn rfold<B, F>(self, init: B, mut f: F) -> B
  where
    F: FnMut(B, Self::Item) -> B,
  {
    let comments = self.comments;
    self.inner.rfold(init, |acc, &entry| {
      f(acc, (entry.pos, &comments[entry.start..entry.end]))
    })
  }
}

impl ExactSizeIterator for CommentMapIter<'_, '_> {
  #[inline]
  fn len(&self) -> usize {
    self.inner.len()
  }
}

impl FusedIterator for CommentMapIter<'_, '_> {}

impl fmt::Debug for CommentMapIter<'_, '_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_list().entries(self.clone()).finish()
  }
}

/// An iterator over the indexed byte positions of a [`CommentMap`].
#[derive(Clone, Default)]
pub struct CommentMapKeys<'b> {
  inner: std::slice::Iter<'b, CommentEntry>,
}

impl Iterator for CommentMapKeys<'_> {
  type Item = usize;

  #[inline]
  fn next(&mut self) -> Option<Self::Item> {
    self.inner.next().map(|entry| entry.pos)
  }

  #[inline]
  fn size_hint(&self) -> (usize, Option<usize>) {
    self.inner.size_hint()
  }

  #[inline]
  fn count(self) -> usize {
    self.inner.count()
  }

  #[inline]
  fn last(mut self) -> Option<Self::Item> {
    self.next_back()
  }

  #[inline]
  fn nth(&mut self, n: usize) -> Option<Self::Item> {
    self.inner.nth(n).map(|entry| entry.pos)
  }

  fn fold<B, F>(self, init: B, mut f: F) -> B
  where
    F: FnMut(B, Self::Item) -> B,
  {
    self.inner.fold(init, |acc, entry| f(acc, entry.pos))
  }
}

impl DoubleEndedIterator for CommentMapKeys<'_> {
  #[inline]
  fn next_back(&mut self) -> Option<Self::Item> {
    self.inner.next_back().map(|entry| entry.pos)
  }

  #[inline]
  fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
    self.inner.nth_back(n).map(|entry| entry.pos)
  }

  fn rfold<B, F>(self, init: B, mut f: F) -> B
  where
    F: FnMut(B, Self::Item) -> B,
  {
    self.inner.rfold(init, |acc, entry| f(acc, entry.pos))
  }
}

impl ExactSizeIterator for CommentMapKeys<'_> {
  #[inline]
  fn len(&self) -> usize {
    self.inner.len()
  }
}

impl FusedIterator for CommentMapKeys<'_> {}

impl fmt::Debug for CommentMapKeys<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_list().entries(self.clone()).finish()
  }
}

/// An iterator over the comment slices of a [`CommentMap`].
#[derive(Clone, Default)]
pub struct CommentMapValues<'b, 'a> {
  comments: &'b [Comment<'a>],
  inner: std::slice::Iter<'b, CommentEntry>,
}

impl<'b, 'a> Iterator for CommentMapValues<'b, 'a> {
  type Item = &'b [Comment<'a>];

  #[inline]
  fn next(&mut self) -> Option<Self::Item> {
    let &entry = self.inner.next()?;
    Some(&self.comments[entry.start..entry.end])
  }

  #[inline]
  fn size_hint(&self) -> (usize, Option<usize>) {
    self.inner.size_hint()
  }

  #[inline]
  fn count(self) -> usize {
    self.inner.count()
  }

  #[inline]
  fn last(mut self) -> Option<Self::Item> {
    self.next_back()
  }

  #[inline]
  fn nth(&mut self, n: usize) -> Option<Self::Item> {
    let &entry = self.inner.nth(n)?;
    Some(&self.comments[entry.start..entry.end])
  }

  fn fold<B, F>(self, init: B, mut f: F) -> B
  where
    F: FnMut(B, Self::Item) -> B,
  {
    let comments = self.comments;
    self
      .inner
      .fold(init, |acc, &entry| f(acc, &comments[entry.start..entry.end]))
  }
}

impl DoubleEndedIterator for CommentMapValues<'_, '_> {
  #[inline]
  fn next_back(&mut self) -> Option<Self::Item> {
    let &entry = self.inner.next_back()?;
    Some(&self.comments[entry.start..entry.end])
  }

  #[inline]
  fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
    let &entry = self.inner.nth_back(n)?;
    Some(&self.comments[entry.start..entry.end])
  }

  fn rfold<B, F>(self, init: B, mut f: F) -> B
  where
    F: FnMut(B, Self::Item) -> B,
  {
    let comments = self.comments;
    self
      .inner
      .rfold(init, |acc, &entry| f(acc, &comments[entry.start..entry.end]))
  }
}

impl ExactSizeIterator for CommentMapValues<'_, '_> {
  #[inline]
  fn len(&self) -> usize {
    self.inner.len()
  }
}

impl FusedIterator for CommentMapValues<'_, '_> {}

impl fmt::Debug for CommentMapValues<'_, '_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_list().entries(self.clone()).finish()
  }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CommentEntry {
  pos: usize,
  start: usize,
  end: usize,
}

struct Context<'a> {
  scanner: Scanner<'a>,
  comments: Option<CommentMap<'a>>,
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
    let comment_start = self.comments.as_ref().map_or(0, |c| c.comments.len());
    let token = self.scan_handling_comments()?;
    self.last_token_end = self.scanner.token_end();

    // store the comment for the previous token end, and current token start
    if let Some(comments) = self.comments.as_mut() {
      let comment_end = comments.comments.len();
      if comment_start < comment_end {
        comments.push_entry(previous_end, comment_start, comment_end);
        comments.push_entry(self.scanner.token_start(), comment_start, comment_end);
      }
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
          if let Some(comments) = self.comments.as_mut() {
            comments.comments.push(Comment::Line(CommentLine {
              range: Range {
                start: self.scanner.token_start(),
                end: self.scanner.token_end(),
              },
              text,
            }));
          }
        }
        Some(Token::CommentBlock(text)) => {
          if let Some(comments) = self.comments.as_mut() {
            comments.comments.push(Comment::Block(CommentBlock {
              range: Range {
                start: self.scanner.token_start(),
                end: self.scanner.token_end(),
              },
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
}

fn parse_to_ast_fast<'a>(text: &'a str, parse_options: &ParseOptions) -> Result<ParseResult<'a>, ParseError> {
  let mut ctx = FastAstContext {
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
    properties_scratch: Vec::new(),
    elements_scratch: Vec::new(),
    allow_comments: parse_options.allow_comments,
    allow_trailing_commas: parse_options.allow_trailing_commas,
    allow_missing_commas: parse_options.allow_missing_commas,
    allow_loose_object_property_names: parse_options.allow_loose_object_property_names,
    nesting_depth: 0,
  };

  let value = match ctx.skip_trivia()? {
    Some(b) => {
      let value = parse_fast_value_from_byte(&mut ctx, b)?;
      if let Some(trailing_byte) = ctx.skip_trivia()? {
        let _ = ctx.scanner.scan_token_from_byte(trailing_byte)?;
        return Err(
          ctx
            .scanner
            .create_error_for_current_token(ParseErrorKind::MultipleRootJsonValues),
        );
      }
      Some(value)
    }
    None => None,
  };

  debug_assert!(ctx.properties_scratch.is_empty());
  debug_assert!(ctx.elements_scratch.is_empty());
  debug_assert_eq!(ctx.nesting_depth, 0);

  Ok(ParseResult {
    comments: None,
    tokens: None,
    value,
  })
}

// keep non-recursive work in helpers so debug stack frames stay small at depth 512
fn parse_fast_value_from_byte<'a>(ctx: &mut FastAstContext<'a>, b: u8) -> Result<Value<'a>, ParseError> {
  match b {
    b'{' => {
      ctx.scanner.consume_byte();
      parse_fast_object(ctx)
    }
    b'[' => {
      ctx.scanner.consume_byte();
      parse_fast_array(ctx)
    }
    b => parse_fast_non_container_value(ctx, b),
  }
}

#[inline]
fn parse_fast_non_container_value<'a>(ctx: &mut FastAstContext<'a>, b: u8) -> Result<Value<'a>, ParseError> {
  match b {
    b'"' => {
      let value = ctx.scanner.scan_double_quoted_string()?;
      Ok(Value::StringLit(StringLit {
        range: ctx.token_range(),
        value,
      }))
    }
    b'0'..=b'9' | b'-' | b'+' => {
      let value = ctx.scanner.scan_number_str()?;
      Ok(Value::NumberLit(NumberLit {
        range: ctx.token_range(),
        value,
      }))
    }
    b't' if ctx.scanner.try_scan_keyword("true") => Ok(Value::BooleanLit(BooleanLit {
      range: ctx.token_range(),
      value: true,
    })),
    b'f' if ctx.scanner.try_scan_keyword("false") => Ok(Value::BooleanLit(BooleanLit {
      range: ctx.token_range(),
      value: false,
    })),
    b'n' if ctx.scanner.try_scan_keyword("null") => Ok(Value::NullKeyword(NullKeyword {
      range: ctx.token_range(),
    })),
    _ => parse_fast_non_fast_value(ctx, b),
  }
}

#[cold]
#[inline(never)]
fn parse_fast_non_fast_value<'a>(ctx: &mut FastAstContext<'a>, b: u8) -> Result<Value<'a>, ParseError> {
  let token = ctx.scanner.scan_token_from_byte(b)?;
  let range = ctx.token_range();
  match token {
    Token::String(value) => Ok(Value::StringLit(StringLit { range, value })),
    Token::Boolean(value) => Ok(Value::BooleanLit(BooleanLit { range, value })),
    Token::Number(value) => Ok(Value::NumberLit(NumberLit { range, value })),
    Token::Null => Ok(Value::NullKeyword(NullKeyword { range })),
    Token::CloseBracket => Err(
      ctx
        .scanner
        .create_error_for_current_token(ParseErrorKind::UnexpectedCloseBracket),
    ),
    Token::CloseBrace => Err(
      ctx
        .scanner
        .create_error_for_current_token(ParseErrorKind::UnexpectedCloseBrace),
    ),
    Token::Comma => Err(
      ctx
        .scanner
        .create_error_for_current_token(ParseErrorKind::UnexpectedComma),
    ),
    Token::Colon => Err(
      ctx
        .scanner
        .create_error_for_current_token(ParseErrorKind::UnexpectedColon),
    ),
    Token::Word(_) => Err(
      ctx
        .scanner
        .create_error_for_current_token(ParseErrorKind::UnexpectedWord),
    ),
    Token::OpenBrace | Token::OpenBracket | Token::CommentLine(_) | Token::CommentBlock(_) => unreachable!(),
  }
}

fn parse_fast_object<'a>(ctx: &mut FastAstContext<'a>) -> Result<Value<'a>, ParseError> {
  let (object_start, scratch_start) = start_fast_object(ctx)?;
  let mut first = true;

  while let Some((name, value_byte)) = scan_fast_object_entry_and_value_byte(ctx, object_start, first)? {
    first = false;
    let value = parse_fast_value_from_byte(ctx, value_byte)?;
    push_fast_object_prop(ctx, name, value);
  }

  Ok(finish_fast_object(ctx, object_start, scratch_start))
}

fn start_fast_object(ctx: &mut FastAstContext<'_>) -> Result<(usize, usize), ParseError> {
  ctx.enter_container()?;
  Ok((ctx.scanner.token_start(), ctx.properties_scratch.len()))
}

fn scan_fast_object_entry_and_value_byte<'a>(
  ctx: &mut FastAstContext<'a>,
  object_start: usize,
  first: bool,
) -> Result<Option<(ObjectPropName<'a>, u8)>, ParseError> {
  let name = if first {
    match ctx.skip_trivia()? {
      Some(b'"') => {
        let value = ctx.scanner.scan_double_quoted_string()?;
        ObjectPropName::String(StringLit {
          range: ctx.token_range(),
          value,
        })
      }
      Some(b'}') => {
        ctx.scanner.consume_byte();
        return Ok(None);
      }
      other => scan_fast_object_key_slow(ctx, object_start, other)?,
    }
  } else {
    let after_value_end = ctx.scanner.token_end();
    match ctx.skip_trivia()? {
      Some(b',') => {
        let comma_start = ctx.scanner.token_start();
        ctx.scanner.consume_byte();
        match ctx.skip_trivia()? {
          Some(b'"') => {
            let value = ctx.scanner.scan_double_quoted_string()?;
            ObjectPropName::String(StringLit {
              range: ctx.token_range(),
              value,
            })
          }
          Some(b'}') => {
            ctx.scanner.consume_byte();
            if !ctx.allow_trailing_commas {
              return Err(ctx.scanner.create_error_for_range(
                Range::new(comma_start, comma_start + 1),
                ParseErrorKind::TrailingCommasNotAllowed,
              ));
            }
            return Ok(None);
          }
          other => scan_fast_object_key_slow(ctx, object_start, other)?,
        }
      }
      Some(b'}') => {
        ctx.scanner.consume_byte();
        return Ok(None);
      }
      other => scan_fast_object_no_comma_slow(ctx, object_start, other, after_value_end)?,
    }
  };

  match ctx.skip_trivia()? {
    Some(b':') => ctx.scanner.consume_byte(),
    other => return scan_fast_colon_slow(ctx, other),
  }

  match ctx.skip_trivia()? {
    Some(value_byte) => Ok(Some((name, value_byte))),
    None => Err(
      ctx
        .scanner
        .create_error_for_current_token(ParseErrorKind::ExpectedObjectValue),
    ),
  }
}

#[cold]
#[inline(never)]
fn scan_fast_object_key_slow<'a>(
  ctx: &mut FastAstContext<'a>,
  object_start: usize,
  byte: Option<u8>,
) -> Result<ObjectPropName<'a>, ParseError> {
  let token = match byte {
    Some(b) => Some(ctx.scanner.scan_token_from_byte(b)?),
    None => None,
  };
  fast_object_key_from_token(ctx, object_start, token)
}

#[cold]
#[inline(never)]
fn scan_fast_object_no_comma_slow<'a>(
  ctx: &mut FastAstContext<'a>,
  object_start: usize,
  byte: Option<u8>,
  after_value_end: usize,
) -> Result<ObjectPropName<'a>, ParseError> {
  let token = match byte {
    Some(b) => Some(ctx.scanner.scan_token_from_byte(b)?),
    None => None,
  };
  if let Some(ref token) = token
    && !ctx.allow_missing_commas
    && (matches!(token, Token::String(_)) || token.as_loose_property_name().is_some())
  {
    return Err(ctx.scanner.create_error_for_range(
      Range::new(after_value_end, after_value_end),
      ParseErrorKind::ExpectedComma,
    ));
  }
  fast_object_key_from_token(ctx, object_start, token)
}

fn fast_object_key_from_token<'a>(
  ctx: &FastAstContext<'a>,
  object_start: usize,
  token: Option<Token<'a>>,
) -> Result<ObjectPropName<'a>, ParseError> {
  match token {
    Some(Token::String(value)) => Ok(ObjectPropName::String(StringLit {
      range: ctx.token_range(),
      value,
    })),
    None => Err(ctx.scanner.create_error_for_range(
      Range::new(object_start, ctx.scanner.token_end()),
      ParseErrorKind::UnterminatedObject,
    )),
    Some(token) => match token.as_loose_property_name() {
      Some(value) if ctx.allow_loose_object_property_names => Ok(ObjectPropName::Word(WordLit {
        range: ctx.token_range(),
        value,
      })),
      Some(_) => Err(
        ctx
          .scanner
          .create_error_for_current_token(ParseErrorKind::ExpectedStringObjectProperty),
      ),
      None => Err(
        ctx
          .scanner
          .create_error_for_current_token(ParseErrorKind::UnexpectedTokenInObject),
      ),
    },
  }
}

#[cold]
#[inline(never)]
fn scan_fast_colon_slow<T>(ctx: &mut FastAstContext<'_>, byte: Option<u8>) -> Result<T, ParseError> {
  if let Some(b) = byte {
    let _ = ctx.scanner.scan_token_from_byte(b)?;
  }
  Err(
    ctx
      .scanner
      .create_error_for_current_token(ParseErrorKind::ExpectedColonAfterObjectKey),
  )
}

fn push_fast_object_prop<'a>(ctx: &mut FastAstContext<'a>, name: ObjectPropName<'a>, value: Value<'a>) {
  ctx.properties_scratch.push(ObjectProp { name, value });
}

fn finish_fast_object<'a>(ctx: &mut FastAstContext<'a>, object_start: usize, scratch_start: usize) -> Value<'a> {
  ctx.exit_container();
  let count = ctx.properties_scratch.len() - scratch_start;
  let properties = if count == 0 {
    Vec::new()
  } else {
    let mut properties = Vec::with_capacity(count);
    properties.extend(ctx.properties_scratch.drain(scratch_start..));
    properties
  };
  Value::Object(Object {
    range: Range::new(object_start, ctx.scanner.token_end()),
    properties,
  })
}

fn parse_fast_array<'a>(ctx: &mut FastAstContext<'a>) -> Result<Value<'a>, ParseError> {
  let (array_start, scratch_start) = start_fast_array(ctx)?;
  let mut first = true;

  while let Some(value_byte) = scan_fast_array_element_byte(ctx, array_start, first)? {
    first = false;
    let value = parse_fast_value_from_byte(ctx, value_byte)?;
    push_fast_array_element(ctx, value);
  }

  Ok(finish_fast_array(ctx, array_start, scratch_start))
}

fn start_fast_array(ctx: &mut FastAstContext<'_>) -> Result<(usize, usize), ParseError> {
  ctx.enter_container()?;
  Ok((ctx.scanner.token_start(), ctx.elements_scratch.len()))
}

fn scan_fast_array_element_byte(
  ctx: &mut FastAstContext<'_>,
  array_start: usize,
  first: bool,
) -> Result<Option<u8>, ParseError> {
  if first {
    return match ctx.skip_trivia()? {
      Some(b']') => {
        ctx.scanner.consume_byte();
        Ok(None)
      }
      Some(b) => Ok(Some(b)),
      None => Err(ctx.scanner.create_error_for_range(
        Range::new(array_start, ctx.scanner.token_end()),
        ParseErrorKind::UnterminatedArray,
      )),
    };
  }

  let after_value_end = ctx.scanner.token_end();
  match ctx.skip_trivia()? {
    Some(b',') => {
      let comma_start = ctx.scanner.token_start();
      ctx.scanner.consume_byte();
      match ctx.skip_trivia()? {
        Some(b']') => {
          ctx.scanner.consume_byte();
          if !ctx.allow_trailing_commas {
            return Err(ctx.scanner.create_error_for_range(
              Range::new(comma_start, comma_start + 1),
              ParseErrorKind::TrailingCommasNotAllowed,
            ));
          }
          Ok(None)
        }
        Some(b) => Ok(Some(b)),
        None => Err(ctx.scanner.create_error_for_range(
          Range::new(array_start, ctx.scanner.token_end()),
          ParseErrorKind::UnterminatedArray,
        )),
      }
    }
    Some(b']') => {
      ctx.scanner.consume_byte();
      Ok(None)
    }
    other => scan_fast_array_no_comma_slow(ctx, array_start, other, after_value_end),
  }
}

#[cold]
#[inline(never)]
fn scan_fast_array_no_comma_slow(
  ctx: &mut FastAstContext<'_>,
  array_start: usize,
  byte: Option<u8>,
  after_value_end: usize,
) -> Result<Option<u8>, ParseError> {
  let Some(b) = byte else {
    return Err(ctx.scanner.create_error_for_range(
      Range::new(array_start, ctx.scanner.token_end()),
      ParseErrorKind::UnterminatedArray,
    ));
  };
  let saved_byte_index = ctx.scanner.token_start();
  let token = ctx.scanner.scan_token_from_byte(b)?;
  if !ctx.allow_missing_commas && token.is_value_start() {
    return Err(ctx.scanner.create_error_for_range(
      Range::new(after_value_end, after_value_end),
      ParseErrorKind::ExpectedComma,
    ));
  }
  if !token.is_value_start() {
    let kind = match token {
      Token::CloseBrace => ParseErrorKind::UnexpectedCloseBrace,
      Token::Colon => ParseErrorKind::UnexpectedColon,
      Token::Word(_) => ParseErrorKind::UnexpectedWord,
      _ => ParseErrorKind::UnexpectedToken,
    };
    return Err(ctx.scanner.create_error_for_current_token(kind));
  }
  ctx.scanner.rewind_to(saved_byte_index);
  Ok(Some(b))
}

fn push_fast_array_element<'a>(ctx: &mut FastAstContext<'a>, value: Value<'a>) {
  ctx.elements_scratch.push(value);
}

fn finish_fast_array<'a>(ctx: &mut FastAstContext<'a>, array_start: usize, scratch_start: usize) -> Value<'a> {
  ctx.exit_container();
  let count = ctx.elements_scratch.len() - scratch_start;
  let elements = if count == 0 {
    Vec::new()
  } else {
    let mut elements = Vec::with_capacity(count);
    elements.extend(ctx.elements_scratch.drain(scratch_start..));
    elements
  };
  Value::Array(Array {
    range: Range::new(array_start, ctx.scanner.token_end()),
    elements,
  })
}

struct FastAstContext<'a> {
  scanner: Scanner<'a>,
  properties_scratch: Vec<ObjectProp<'a>>,
  elements_scratch: Vec<Value<'a>>,
  allow_comments: bool,
  allow_trailing_commas: bool,
  allow_missing_commas: bool,
  allow_loose_object_property_names: bool,
  nesting_depth: usize,
}

impl<'a> FastAstContext<'a> {
  #[inline]
  fn skip_trivia(&mut self) -> Result<Option<u8>, ParseError> {
    self.scanner.skip_trivia(self.allow_comments)
  }

  #[inline]
  fn token_range(&self) -> Range {
    Range {
      start: self.scanner.token_start(),
      end: self.scanner.token_end(),
    }
  }

  #[inline]
  fn enter_container(&mut self) -> Result<(), ParseError> {
    if self.nesting_depth >= MAX_NESTING_DEPTH {
      return Err(
        self
          .scanner
          .create_error_for_current_token(ParseErrorKind::NestingDepthExceeded),
      );
    }
    self.nesting_depth += 1;
    Ok(())
  }

  #[inline]
  fn exit_container(&mut self) {
    self.nesting_depth -= 1;
  }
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
  context.properties_scratch.push(ObjectProp { name, value });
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
    for collect_options in [
      CollectOptions::default(),
      CollectOptions {
        comments: CommentCollectionStrategy::Separate,
        tokens: true,
      },
    ] {
      let result = parse_to_ast(text, &collect_options, &Default::default());
      match result {
        Ok(_) => panic!("Expected error, but did not find one."),
        Err(err) => assert_eq!(err.to_string(), message),
      }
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
    assert_eq!(comments.get(0).unwrap().len(), 1);
    assert_eq!(comments.get(11).unwrap()[0].range(), Range::new(3, 10));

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
    assert_eq!(comments.get(5).unwrap()[0].range(), Range::new(5, 16));
    assert_eq!(comments.get(16).unwrap()[0].range(), Range::new(5, 16));
    assert_eq!(comments.get(24).unwrap()[0].range(), Range::new(24, 33));
    assert_eq!(comments.get(44).unwrap()[0].range(), Range::new(44, 49));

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
    let collecting = CollectOptions {
      comments: CommentCollectionStrategy::Separate,
      tokens: true,
    };
    std::thread::Builder::new()
      .stack_size(1024 * 1024)
      .spawn(move || {
        assert!(parse_to_ast(&arrays, &Default::default(), &Default::default()).is_ok());
        assert!(parse_to_ast(&objects, &Default::default(), &Default::default()).is_ok());
        assert!(parse_to_ast(&arrays, &collecting, &Default::default()).is_ok());
        assert!(parse_to_ast(&objects, &collecting, &Default::default()).is_ok());
      })
      .unwrap()
      .join()
      .unwrap();
  }

  #[test]
  fn fast_and_collecting_paths_have_identical_ast_and_errors() {
    use crate::common::Ranged;

    let collecting = CollectOptions {
      comments: CommentCollectionStrategy::Separate,
      tokens: true,
    };
    let loose = ParseOptions::default();
    let strict = strict_options();
    let comments_no_missing = ParseOptions {
      allow_comments: true,
      allow_missing_commas: false,
      ..strict.clone()
    };
    let comments_no_trailing = ParseOptions {
      allow_comments: true,
      allow_trailing_commas: false,
      ..strict.clone()
    };
    let missing_no_loose = ParseOptions {
      allow_missing_commas: true,
      allow_loose_object_property_names: false,
      ..strict.clone()
    };

    let valid_cases = [
      "",
      "   // comment only\n/* block */",
      "\u{FEFF}{}",
      "[]",
      "{ \"a\": 1, \"b\": \"hi\", \"c\": [true, false, null, -0.5, +2, 0x1F, .5, 5., NaN, Infinity, -Infinity] }",
      "{ word: 'single', true: 1, false: 2, null: 3, 123: 4, }",
      "{ \"a\": 1 \"b\": [1 2 { \"c\": 3 } [4]] }",
      "{ /* c1 */ \"k\": /* c2 */ { \"inner\": /* c3 */ [1, 2,] } // trailing\n}",
      "[true-1]",
      "[01]",
    ];
    for input in valid_cases {
      let slow = parse_to_ast(input, &collecting, &loose).unwrap();
      for collect_options in [
        CollectOptions {
          comments: CommentCollectionStrategy::Off,
          tokens: false,
        },
        CollectOptions {
          comments: CommentCollectionStrategy::Off,
          tokens: true,
        },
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
        let res = parse_to_ast(input, &collect_options, &loose).unwrap();
        assert_eq!(res.value, slow.value, "AST mismatch for input: {input:?}");
        assert_eq!(
          res.comments.is_some(),
          collect_options.comments == CommentCollectionStrategy::Separate
        );
        assert_eq!(res.tokens.is_some(), collect_options.tokens);
      }
    }

    // verify concrete ObjectProp::range/start/end spans across all name and value variants
    let span_input = "{ \"s\" /* c1 */ : /* c2 */ \"v\", w: 42, \"b\": true, \"n\": null, \"eo\": {}, \"ea\": [], \"o\": { inner: [1] } }";
    let span_ast = parse_to_ast(span_input, &Default::default(), &loose).unwrap();
    let root_obj = span_ast.value.as_ref().unwrap().as_object().unwrap();
    let prop_texts: Vec<_> = root_obj
      .properties
      .iter()
      .map(|p| (p.text(span_input), p.start(), p.end()))
      .collect();
    assert_eq!(
      prop_texts,
      vec![
        ("\"s\" /* c1 */ : /* c2 */ \"v\"", 2, 29),
        ("w: 42", 31, 36),
        ("\"b\": true", 38, 47),
        ("\"n\": null", 49, 58),
        ("\"eo\": {}", 60, 68),
        ("\"ea\": []", 70, 78),
        ("\"o\": { inner: [1] }", 80, 99),
      ]
    );
    let inner_prop = &root_obj.get_object("o").unwrap().properties[0];
    assert_eq!(inner_prop.text(span_input), "inner: [1]");
    assert_eq!(inner_prop.range(), Range::new(87, 97));

    let error_cases: &[(&str, &ParseOptions)] = &[
      ("{", &strict),
      ("{   ", &strict),
      ("[", &strict),
      ("[ /* c */", &loose),
      ("{ \"a\": 1", &strict),
      ("{ \"a\": 1,", &strict),
      ("{ \"a\": 1, ", &loose),
      ("[1, 2", &strict),
      ("[1, ", &loose),
      ("{,}", &loose),
      ("[,]", &loose),
      ("{ \"a\": 1,, }", &loose),
      ("[1,,2]", &loose),
      ("{ foo: 1 }", &strict),
      ("{ 1: 2 }", &strict),
      ("{ [] }", &strict),
      ("{ : 1 }", &strict),
      ("{ \"a\": 1 [2] }", &loose),
      ("{ \"a\" 1 }", &strict),
      ("{ \"a\" ", &strict),
      ("{ \"a\" \"unterminated }", &strict),
      ("{ \"a\": }", &strict),
      ("{ \"a\":", &strict),
      ("{ \"a\": 1, }", &strict),
      ("[1, ]", &strict),
      ("{ \"a\": 1, /* c */ }", &comments_no_trailing),
      ("[1, /* c */ ]", &comments_no_trailing),
      ("{ \"a\": 1 \"b\": 2 }", &strict),
      ("{ \"a\": 1 /* c */ \"b\": 2 }", &comments_no_missing),
      ("{ \"a\": 1 foo: 2 }", &strict),
      ("{ \"a\": 1 foo: 2 }", &missing_no_loose),
      ("{ \"a\": 1 \"unterminated }", &strict),
      ("[1 2]", &strict),
      ("[1 /* c */ 2]", &comments_no_missing),
      ("[1 \"unterminated]", &strict),
      ("[1 ] }", &strict),
      ("[1 }]", &strict),
      ("[1 :]", &strict),
      ("[1 foo]", &strict),
      ("[true-1]", &strict),
      ("[true-key]", &loose),
      ("[01]", &strict),
      ("// comment\n{}", &strict),
      ("/* comment */ {}", &strict),
      ("{} // c", &strict),
      ("{} /* c */", &strict),
      ("/* c", &loose),
      ("{ /* c", &loose),
      ("{} /* c", &loose),
      ("[1, /* c */ ]", &strict),
      ("{} {}", &strict),
      ("{} \"unterminated", &strict),
      ("{} /a", &loose),
      ("\u{200B}", &loose),
      ("]", &strict),
      ("}", &strict),
      (",", &strict),
      (":", &strict),
      ("foo", &strict),
      ("['single']", &strict),
      ("[0x10]", &strict),
      ("[+1]", &strict),
      ("[.5]", &strict),
      ("[NaN]", &strict),
      ("[\"\\x41\"]", &strict),
    ];
    for (input, opts) in error_cases {
      let fast_err = parse_to_ast(input, &Default::default(), opts)
        .err()
        .unwrap_or_else(|| panic!("expected fast error for {input:?}"));
      let slow_err = parse_to_ast(input, &collecting, opts)
        .err()
        .unwrap_or_else(|| panic!("expected collecting error for {input:?}"));
      assert_eq!(fast_err.kind(), slow_err.kind(), "kind mismatch for {input:?}");
      assert_eq!(fast_err.range(), slow_err.range(), "range mismatch for {input:?}");
    }

    // nesting depth boundary error parity
    let deep_arr = format!("{}{}", "[".repeat(513), "]".repeat(513));
    let deep_obj = format!("{}{}", "{\"a\":".repeat(513), "}".repeat(513));
    for deep in [&deep_arr, &deep_obj] {
      let fast_err = parse_to_ast(deep, &Default::default(), &strict).err().unwrap();
      let slow_err = parse_to_ast(deep, &collecting, &strict).err().unwrap();
      assert_eq!(fast_err.kind(), slow_err.kind());
      assert_eq!(fast_err.range(), slow_err.range());
    }
  }

  #[test]
  fn comment_map_api_and_traits() {
    use crate::common::Ranged;

    fn assert_send_sync<T: Send + Sync>() {}
    fn assert_copy_eq<T: Copy + Eq>() {}
    fn assert_eq<T: Eq>() {}
    fn assert_fused<T: FusedIterator>() {}
    assert_send_sync::<CommentMap<'_>>();
    assert_send_sync::<ParseResult<'_>>();
    assert_send_sync::<CommentMapIter<'_, '_>>();
    assert_send_sync::<CommentMapKeys<'_>>();
    assert_send_sync::<CommentMapValues<'_, '_>>();
    assert_eq::<CommentMap<'_>>();
    assert_copy_eq::<Comment<'_>>();
    assert_copy_eq::<CommentLine<'_>>();
    assert_copy_eq::<CommentBlock<'_>>();
    assert_copy_eq::<CommentKind>();
    assert_fused::<CommentMapIter<'_, '_>>();
    assert_fused::<CommentMapKeys<'_>>();
    assert_fused::<CommentMapValues<'_, '_>>();

    let separate = CollectOptions {
      comments: CommentCollectionStrategy::Separate,
      tokens: false,
    };

    // empty map and const constructor
    const EMPTY_CONST: CommentMap<'static> = CommentMap::new();
    let empty = EMPTY_CONST;
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
    assert!(empty.all_comments().is_empty());
    assert_eq!(empty.get(0), None);
    assert!(!empty.contains_key(0));
    assert_eq!(empty, CommentMap::default());
    assert_eq!(format!("{empty:?}"), "{}");
    assert_eq!(CommentMapIter::default().count(), 0);
    assert_eq!(CommentMapKeys::default().count(), 0);
    assert_eq!(CommentMapValues::default().count(), 0);

    // empty, whitespace-only, and BOM-only inputs produce an empty CommentMap
    for input in ["", "   \n\t", "\u{FEFF}", "\u{FEFF}  "] {
      let map = parse_to_ast(input, &separate, &Default::default())
        .unwrap()
        .comments
        .unwrap();
      assert!(map.is_empty(), "expected empty comments for {input:?}");
      assert!(map.all_comments().is_empty());
    }

    // BOM + comment-only and empty comments (`//`, `/**/`)
    for (input, expected_text, expected_range) in [
      ("\u{FEFF}// a", " a", Range::new(3, 7)),
      ("//", "", Range::new(0, 2)),
      ("/**/", "", Range::new(0, 4)),
    ] {
      let map = parse_to_ast(input, &separate, &Default::default())
        .unwrap()
        .comments
        .unwrap();
      assert_eq!(map.len(), 2);
      assert_eq!(map.all_comments().len(), 1);
      assert_eq!(map.all_comments()[0].text(), expected_text);
      assert_eq!(map.all_comments()[0].range(), expected_range);
      assert_eq!(map.get(0), Some(map.all_comments()));
      assert_eq!(map.get(input.len()), Some(map.all_comments()));
    }

    // comment values and their text borrow the source lifetime `'a`, not `&CommentMap`
    fn extract_first_comment<'a>(text: &'a str) -> (Comment<'a>, &'a str) {
      let map = parse_to_ast(
        text,
        &CollectOptions {
          comments: CommentCollectionStrategy::Separate,
          tokens: false,
        },
        &Default::default(),
      )
      .unwrap()
      .comments
      .unwrap();
      let c = map.get(0).unwrap()[0];
      let t = map.all_comments()[0].text();
      (c, t)
    }
    let (detached_comment, detached_text) = extract_first_comment("// detached");
    assert_eq!(detached_comment.text(), " detached");
    assert_eq!(detached_text, " detached");

    // comment-only input with multiple comments
    let only_comments = "// a\n/* b */";
    let only_map = parse_to_ast(only_comments, &separate, &Default::default())
      .unwrap()
      .comments
      .unwrap();
    assert!(!only_map.is_empty());
    assert_eq!(only_map.len(), 2);
    assert_eq!(only_map.all_comments().len(), 2);
    assert_eq!(only_map.all_comments()[0].text(), " a");
    assert_eq!(only_map.all_comments()[1].text(), " b ");
    assert_eq!(only_map.get(0), Some(only_map.all_comments()));
    assert_eq!(only_map.get(only_comments.len()), Some(only_map.all_comments()));
    assert_eq!(&only_map[0], only_map.all_comments());
    assert!(only_map.contains_key(0));
    assert!(!only_map.contains_key(1));

    // multiple comment groups across tokens
    let text = "/*0*/{ /*1*/ \"a\": /*2*/ 1 } //3";
    let res = parse_to_ast(
      text,
      &CollectOptions {
        comments: CommentCollectionStrategy::Separate,
        tokens: true,
      },
      &Default::default(),
    )
    .unwrap();
    let comments = res.comments.unwrap();
    assert_eq!(comments.all_comments().len(), 4);
    assert_eq!(
      comments.all_comments().iter().map(|c| c.text()).collect::<Vec<_>>(),
      vec!["0", "1", "2", "3"]
    );
    assert_eq!(comments.len(), 8);

    // keys are strictly ascending and match iter, values, and get(pos)
    let pairs: Vec<(usize, &[Comment])> = (&comments).into_iter().collect();
    let keys: Vec<usize> = comments.keys().collect();
    let values: Vec<&[Comment]> = comments.values().collect();
    assert_eq!(pairs.len(), 8);
    assert!(keys.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(keys, pairs.iter().map(|(pos, _)| *pos).collect::<Vec<_>>());
    assert_eq!(values, pairs.iter().map(|(_, slice)| *slice).collect::<Vec<_>>());
    for &(pos, slice) in &pairs {
      assert_eq!(comments.get(pos), Some(slice));
      assert_eq!(&comments[pos], slice);
    }

    // iterator adapters: len, count, fold, rfold, rev, nth, nth_back, last, interleaved, fused
    assert_eq!(comments.keys().len(), 8);
    assert_eq!(comments.keys().count(), 8);
    assert_eq!(
      comments.keys().fold(Vec::new(), |mut acc, k| {
        acc.push(k);
        acc
      }),
      keys
    );
    assert_eq!(
      comments.keys().rev().collect::<Vec<_>>(),
      keys.iter().copied().rev().collect::<Vec<_>>()
    );
    assert_eq!(
      comments.keys().rfold(Vec::new(), |mut acc, k| {
        acc.push(k);
        acc
      }),
      keys.iter().copied().rev().collect::<Vec<_>>()
    );
    assert_eq!(comments.keys().nth(2), Some(keys[2]));
    assert_eq!(comments.keys().nth_back(2), Some(keys[5]));
    assert_eq!(comments.keys().last(), Some(keys[7]));

    assert_eq!(comments.iter().len(), 8);
    assert_eq!(comments.iter().count(), 8);
    assert_eq!(
      comments.iter().rev().collect::<Vec<_>>(),
      pairs.iter().copied().rev().collect::<Vec<_>>()
    );
    assert_eq!(comments.iter().fold(0usize, |acc, (_, slice)| acc + slice.len()), 8);
    assert_eq!(
      comments.iter().rfold(Vec::new(), |mut acc, (pos, _)| {
        acc.push(pos);
        acc
      }),
      keys.iter().copied().rev().collect::<Vec<_>>()
    );
    assert_eq!(comments.iter().nth(3), Some(pairs[3]));
    assert_eq!(comments.iter().nth_back(1), Some(pairs[6]));
    assert_eq!(comments.iter().last(), Some(pairs[7]));

    assert_eq!(comments.values().len(), 8);
    assert_eq!(comments.values().count(), 8);
    assert_eq!(comments.values().fold(0usize, |acc, slice| acc + slice.len()), 8);
    assert_eq!(
      comments.values().rev().collect::<Vec<_>>(),
      values.iter().copied().rev().collect::<Vec<_>>()
    );
    assert_eq!(comments.values().rfold(0usize, |acc, slice| acc + slice.len()), 8);
    assert_eq!(comments.values().nth(1), Some(values[1]));
    assert_eq!(comments.values().nth_back(2), Some(values[5]));
    assert_eq!(comments.values().last(), Some(values[7]));

    // interleaved next/next_back and FusedIterator behavior after exhaustion
    let mut iter = comments.iter();
    assert_eq!(iter.next(), Some(pairs[0]));
    assert_eq!(iter.next_back(), Some(pairs[7]));
    assert_eq!(iter.nth(2), Some(pairs[3]));
    assert_eq!(iter.nth_back(2), Some(pairs[4]));
    assert_eq!(iter.len(), 0);
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next_back(), None);

    let mut key_iter = comments.keys();
    assert_eq!(key_iter.next(), Some(keys[0]));
    assert_eq!(key_iter.next_back(), Some(keys[7]));
    assert_eq!(key_iter.nth(5), Some(keys[6]));
    assert_eq!(key_iter.next(), None);
    assert_eq!(key_iter.next_back(), None);

    let mut val_iter = comments.values();
    assert_eq!(val_iter.next(), Some(values[0]));
    assert_eq!(val_iter.next_back(), Some(values[7]));
    assert_eq!(val_iter.nth_back(5), Some(values[1]));
    assert_eq!(val_iter.next(), None);
    assert_eq!(val_iter.next_back(), None);

    // PartialEq distinguishes same-length maps differing by text, kind, or byte position
    let map_a = parse_to_ast("// a", &separate, &Default::default())
      .unwrap()
      .comments
      .unwrap();
    let map_b = parse_to_ast("// b", &separate, &Default::default())
      .unwrap()
      .comments
      .unwrap();
    let map_block = parse_to_ast("/* a */", &separate, &Default::default())
      .unwrap()
      .comments
      .unwrap();
    let map_shifted = parse_to_ast(" // a", &separate, &Default::default())
      .unwrap()
      .comments
      .unwrap();
    assert_eq!(map_a.len(), map_b.len());
    assert_ne!(map_a, map_b);
    assert_ne!(map_a, map_block);
    assert_ne!(map_a, map_shifted);

    // clone, eq, debug
    let cloned = comments.clone();
    assert_eq!(comments, cloned);
    assert_ne!(comments, empty);
    assert!(format!("{comments:?}").contains("\"0\""));
    assert!(format!("{:?}", comments.iter()).contains("\"0\""));
    assert!(format!("{:?}", comments.keys()).contains('0'));
    assert!(format!("{:?}", comments.values()).contains("\"0\""));
  }

  #[test]
  #[should_panic(expected = "no comments at position")]
  fn comment_map_index_panics_when_missing() {
    let empty = CommentMap::new();
    let _ = &empty[0];
  }
}
