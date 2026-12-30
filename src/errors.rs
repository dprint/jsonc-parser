use std::fmt;

use crate::ParseStringErrorKind;

use super::common::Range;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ParseErrorKind {
  BareDecimalPointNumbersNotAllowed,
  CommentsNotAllowed,
  ExpectedColonAfterObjectKey,
  ExpectedObjectValue,
  ExpectedDigit,
  ExpectedDigitFollowingNegativeSign,
  ExpectedPlusMinusOrDigitInNumberLiteral,
  ExpectedStringObjectProperty,
  HexadecimalNumbersNotAllowed,
  ExpectedComma,
  MultipleRootJsonValues,
  NonFiniteNumbersNotAllowed,
  SingleQuotedStringsNotAllowed,
  String(ParseStringErrorKind),
  TrailingCommasNotAllowed,
  UnaryPlusNumbersNotAllowed,
  UnexpectedCloseBrace,
  UnexpectedCloseBracket,
  UnexpectedColon,
  UnexpectedComma,
  UnexpectedToken,
  UnexpectedTokenInObject,
  UnexpectedWord,
  UnterminatedArray,
  UnterminatedCommentBlock,
  UnterminatedObject,
  NestingDepthExceeded,
  /// Custom error message, used by the serde deserializer.
  Custom(String),
}

impl std::fmt::Display for ParseErrorKind {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    use ParseErrorKind::*;
    match self {
      BareDecimalPointNumbersNotAllowed => {
        write!(f, "Leading or trailing decimal points on numbers are not allowed")
      }
      CommentsNotAllowed => {
        write!(f, "Comments are not allowed")
      }
      ExpectedColonAfterObjectKey => {
        write!(f, "Expected colon after the string or word in object property")
      }
      ExpectedDigit => {
        write!(f, "Expected digit")
      }
      ExpectedDigitFollowingNegativeSign => {
        write!(f, "Expected digit following negative sign")
      }
      ExpectedPlusMinusOrDigitInNumberLiteral => {
        write!(f, "Expected plus, minus, or digit in number literal")
      }
      ExpectedObjectValue => {
        write!(f, "Expected value after colon in object property")
      }
      ExpectedStringObjectProperty => {
        write!(f, "Expected string for object property")
      }
      HexadecimalNumbersNotAllowed => {
        write!(f, "Hexadecimal numbers are not allowed")
      }
      ExpectedComma => {
        write!(f, "Expected comma")
      }
      MultipleRootJsonValues => {
        write!(f, "Text cannot contain more than one JSON value")
      }
      NonFiniteNumbersNotAllowed => {
        write!(f, "Infinity and NaN are not allowed")
      }
      SingleQuotedStringsNotAllowed => {
        write!(f, "Single-quoted strings are not allowed")
      }
      String(kind) => kind.fmt(f),
      TrailingCommasNotAllowed => {
        write!(f, "Trailing commas are not allowed")
      }
      UnaryPlusNumbersNotAllowed => {
        write!(f, "Unary plus on numbers is not allowed")
      }
      UnexpectedCloseBrace => {
        write!(f, "Unexpected close brace")
      }
      UnexpectedCloseBracket => {
        write!(f, "Unexpected close bracket")
      }
      UnexpectedColon => {
        write!(f, "Unexpected colon")
      }
      UnexpectedComma => {
        write!(f, "Unexpected comma")
      }
      UnexpectedWord => {
        write!(f, "Unexpected word")
      }
      UnexpectedToken => {
        write!(f, "Unexpected token")
      }
      UnexpectedTokenInObject => {
        write!(f, "Unexpected token in object")
      }
      UnterminatedArray => {
        write!(f, "Unterminated array")
      }
      UnterminatedCommentBlock => {
        write!(f, "Unterminated comment block")
      }
      UnterminatedObject => {
        write!(f, "Unterminated object")
      }
      NestingDepthExceeded => {
        write!(f, "Maximum nesting depth exceeded")
      }
      Custom(msg) => write!(f, "{}", msg),
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParseErrorInner {
  range: Range,
  line_display: usize,
  column_display: usize,
  kind: ParseErrorKind,
}

/// Error that could occur while parsing or tokenizing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(Box<ParseErrorInner>);

impl std::error::Error for ParseError {}

impl ParseError {
  #[cold]
  #[inline(never)]
  pub(crate) fn new(range: Range, kind: ParseErrorKind, file_text: &str) -> ParseError {
    let (line_display, column_display) = get_line_and_column_display(range.start, file_text);
    ParseError(Box::new(ParseErrorInner {
      range,
      line_display,
      column_display,
      kind,
    }))
  }

  /// Start and end position of the error.
  pub fn range(&self) -> Range {
    self.0.range
  }

  /// 1-indexed line number the error occurred on.
  pub fn line_display(&self) -> usize {
    self.0.line_display
  }

  /// 1-indexed column number the error occurred on.
  ///
  /// Note: Use the `error_unicode_width` feature to get the correct column
  /// number for Unicode characters on the line, otherwise this is just the
  /// number of characters by default.
  pub fn column_display(&self) -> usize {
    self.0.column_display
  }

  /// Error kind.
  pub fn kind(&self) -> &ParseErrorKind {
    &self.0.kind
  }

  /// Creates an error with a custom message and no position info.
  #[cfg(feature = "serde")]
  #[cold]
  #[inline(never)]
  pub(crate) fn custom_err(msg: String) -> ParseError {
    ParseError(Box::new(ParseErrorInner {
      range: Range { start: 0, end: 0 },
      line_display: 1,
      column_display: 1,
      kind: ParseErrorKind::Custom(msg),
    }))
  }

  /// Attaches position info to an error that doesn't have any yet.
  #[cfg(feature = "serde")]
  #[cold]
  #[inline(never)]
  pub(crate) fn with_position(mut self, range: Range, file_text: &str) -> ParseError {
    if self.0.range.start == 0 && self.0.range.end == 0 {
      let (line_display, column_display) = get_line_and_column_display(range.start, file_text);
      self.0.range = range;
      self.0.line_display = line_display;
      self.0.column_display = column_display;
    }
    self
  }
}

impl fmt::Display for ParseError {
  fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
    let inner = &*self.0;
    write!(
      f,
      "{} on line {} column {}",
      inner.kind, inner.line_display, inner.column_display
    )
  }
}

pub(crate) fn get_line_and_column_display(start: usize, file_text: &str) -> (usize, usize) {
  let bytes = file_text.as_bytes();
  let mut line_index = 0;
  let mut line_start = 0;
  for (i, &b) in bytes[..start].iter().enumerate() {
    // a lone \r ends a line comment, so it also counts as a line break here
    if b == b'\n' || b == b'\r' && bytes.get(i + 1) != Some(&b'\n') {
      line_index += 1;
      line_start = i + 1;
    }
  }

  let line_slice = &file_text[line_start..start];
  // strip a file-leading UTF-8 BOM so line 1 columns match display width without error_unicode_width
  let line_slice = if line_index == 0 {
    line_slice.strip_prefix('\u{FEFF}').unwrap_or(line_slice)
  } else {
    line_slice
  };

  #[cfg(feature = "error_unicode_width")]
  let column_index = unicode_width::UnicodeWidthStr::width(line_slice);
  #[cfg(not(feature = "error_unicode_width"))]
  let column_index = line_slice.chars().count();

  (line_index + 1, column_index + 1)
}

#[cfg(test)]
mod tests {
  use std::collections::HashSet;
  use std::hash::Hash;

  use pretty_assertions::assert_eq;

  use crate::CollectOptions;
  use crate::ParseOptions;
  use crate::ParseStringErrorKind;
  use crate::common::Range;
  use crate::parse_to_ast;

  use super::ParseError;
  use super::ParseErrorKind;

  #[test]
  fn column_display_counts_tabs_and_control_chars() {
    let err = parse_err("\t@");
    assert_eq!((err.line_display(), err.column_display()), (1, 2));

    let err = parse_err("{\n\t\t\"a\": @\n}");
    assert_eq!((err.line_display(), err.column_display()), (2, 8));

    let err = parse_err("\x0b@");
    assert_eq!((err.line_display(), err.column_display()), (1, 2));

    let err = parse_err("\x0c@");
    assert_eq!((err.line_display(), err.column_display()), (1, 2));

    let err = ParseError::new(Range::new(2, 3), ParseErrorKind::UnexpectedToken, "\x00\x7f@");
    assert_eq!((err.line_display(), err.column_display()), (1, 3));
  }

  #[test]
  fn column_display_handles_emoji_and_wide_chars() {
    #[cfg(feature = "error_unicode_width")]
    let cases = [
      (r#"["🧑‍🦰", ["#, 8),
      (r#"["👨‍👩‍👧‍👦", ["#, 8),
      (r#"["👍🏽", ["#, 8),
      ("[\"#\u{FE0F}\", [", 8),
      (r#"["あ", ["#, 8),
      (r#"["…", ["#, 7),
      (r#"["“a”", ["#, 9),
      ("[\"e\u{0301}\", [", 7),
    ];

    #[cfg(not(feature = "error_unicode_width"))]
    let cases = [
      (r#"["🧑‍🦰", ["#, 9),
      (r#"["👨‍👩‍👧‍👦", ["#, 13),
      (r#"["👍🏽", ["#, 8),
      ("[\"#\u{FE0F}\", [", 8),
      (r#"["あ", ["#, 7),
      (r#"["…", ["#, 7),
      (r#"["“a”", ["#, 9),
      ("[\"e\u{0301}\", [", 8),
    ];

    for (text, expected_col) in cases {
      let err = parse_err(text);
      assert_eq!(
        (err.line_display(), err.column_display()),
        (1, expected_col),
        "input: {text:?}",
      );
    }
  }

  #[test]
  fn column_display_handles_utf8_bom() {
    let err = parse_err("\u{FEFF}@");
    assert_eq!(err.range(), Range::new(3, 4));
    assert_eq!((err.line_display(), err.column_display()), (1, 1));

    let err = parse_err("\u{FEFF} @");
    assert_eq!((err.line_display(), err.column_display()), (1, 2));

    let err = parse_err("\u{FEFF}\n@");
    assert_eq!((err.line_display(), err.column_display()), (2, 1));

    // a BOM not at byte 0 is not stripped
    let mid_line_bom = "[1,\u{FEFF}@";
    let err = parse_err(mid_line_bom);
    #[cfg(feature = "error_unicode_width")]
    assert_eq!((err.line_display(), err.column_display()), (1, 4));
    #[cfg(not(feature = "error_unicode_width"))]
    assert_eq!((err.line_display(), err.column_display()), (1, 5));

    let line2_bom = "\n\u{FEFF}@";
    let err = parse_err(line2_bom);
    #[cfg(feature = "error_unicode_width")]
    assert_eq!((err.line_display(), err.column_display()), (2, 1));
    #[cfg(not(feature = "error_unicode_width"))]
    assert_eq!((err.line_display(), err.column_display()), (2, 2));
  }

  #[test]
  fn line_and_column_display_handles_line_breaks() {
    let cases = [
      ("//a\n@", 2, 1),
      ("//a\r\n@", 2, 1),
      ("//a\r@", 2, 1),
      ("//a\r\r\n@", 3, 1),
      ("//a\r\n\r@", 3, 1),
      ("a\n\t@", 2, 2),
      ("a\r\n\t@", 2, 2),
      ("a\r\t@", 2, 2),
    ];

    for (text, expected_line, expected_col) in cases {
      let at = text.find('@').unwrap();
      let err = ParseError::new(Range::new(at, at + 1), ParseErrorKind::UnexpectedToken, text);
      assert_eq!(
        (err.line_display(), err.column_display()),
        (expected_line, expected_col),
        "input: {text:?}",
      );
    }

    // position pointing to \n inside \r\n stays on the same line
    let err = ParseError::new(Range::new(2, 3), ParseErrorKind::UnexpectedToken, "a\r\nb");
    assert_eq!((err.line_display(), err.column_display()), (1, 3));
  }

  #[test]
  fn parse_error_kind_custom_is_unconditional() {
    let err = ParseError::new(
      Range::new(0, 1),
      ParseErrorKind::Custom("custom failure".to_string()),
      "@",
    );
    match err.kind() {
      ParseErrorKind::Custom(msg) => assert_eq!(msg, "custom failure"),
      other => panic!("expected Custom, got {other:?}"),
    }
    assert_eq!(err.kind().to_string(), "custom failure");
    assert_eq!(err.to_string(), "custom failure on line 1 column 1");
  }

  #[cfg(feature = "error_unicode_width")]
  #[test]
  fn unicode_width_str_control_and_bom_assumptions() {
    use unicode_width::UnicodeWidthStr;

    assert_eq!("\t".width(), 1);
    assert_eq!("\x00".width(), 1);
    assert_eq!("\x7f".width(), 1);
    assert_eq!("\u{FEFF}".width(), 0);
    assert_eq!("🧑‍🦰".width(), 2);
    assert_eq!("👨‍👩‍👧‍👦".width(), 2);
    assert_eq!("👍🏽".width(), 2);
    assert_eq!("#\u{FE0F}".width(), 2);
    assert_eq!("あ".width(), 2);
  }

  #[test]
  fn parse_error_and_kind_derives() {
    fn assert_clone_eq<T: Clone + PartialEq + Eq>() {}
    fn assert_hash<T: Hash>() {}

    assert_clone_eq::<ParseError>();
    assert_clone_eq::<ParseErrorKind>();
    assert_hash::<ParseErrorKind>();

    let kind_a = ParseErrorKind::UnexpectedToken;
    let kind_b = ParseErrorKind::String(ParseStringErrorKind::InvalidEscape);
    let kind_c = ParseErrorKind::Custom("bad value".to_string());

    assert_eq!(kind_a.clone(), ParseErrorKind::UnexpectedToken);
    assert_eq!(
      kind_b.clone(),
      ParseErrorKind::String(ParseStringErrorKind::InvalidEscape)
    );
    assert_eq!(kind_c.clone(), ParseErrorKind::Custom("bad value".to_string()));
    assert_ne!(kind_a, kind_b);
    assert_ne!(kind_c, ParseErrorKind::Custom("other".to_string()));

    let mut kinds = HashSet::new();
    assert!(kinds.insert(kind_a.clone()));
    assert!(!kinds.insert(kind_a));
    assert!(kinds.insert(kind_b.clone()));
    assert!(!kinds.insert(kind_b));
    assert!(kinds.insert(kind_c.clone()));
    assert!(!kinds.insert(kind_c));
    assert_eq!(kinds.len(), 3);

    let err = ParseError::new(Range::new(1, 2), ParseErrorKind::UnexpectedToken, " @");
    let cloned = err.clone();
    assert_eq!(err, cloned);
    assert_eq!(
      err,
      ParseError::new(Range::new(1, 2), ParseErrorKind::UnexpectedToken, " @")
    );
    assert_ne!(
      err,
      ParseError::new(Range::new(1, 2), ParseErrorKind::UnexpectedComma, " @")
    );
    assert_ne!(
      err,
      ParseError::new(Range::new(0, 1), ParseErrorKind::UnexpectedToken, " @")
    );
    assert_ne!(
      err,
      ParseError::new(Range::new(1, 2), ParseErrorKind::UnexpectedToken, "\n@")
    );
  }

  fn parse_err(text: &str) -> ParseError {
    match parse_to_ast(text, &CollectOptions::default(), &ParseOptions::default()) {
      Ok(_) => panic!("expected parse error for {text:?}"),
      Err(err) => err,
    }
  }
}
