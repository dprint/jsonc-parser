use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseStringError {
  pub byte_index: usize,
  pub end_byte_index: usize,
  pub kind: ParseStringErrorKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ParseStringErrorKind {
  InvalidEscapeInSingleQuoteString,
  InvalidEscapeInDoubleQuoteString,
  ExpectedFourHexDigits,
  ExpectedTwoHexDigits,
  InvalidUnicodeEscapeSequence(String),
  InvalidEscape,
  UnexpectedControlCharacter,
  UnterminatedStringLiteral,
}

impl std::error::Error for ParseStringErrorKind {}

impl std::fmt::Display for ParseStringErrorKind {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      ParseStringErrorKind::InvalidEscapeInSingleQuoteString => {
        write!(f, "Invalid escape in single quote string")
      }
      ParseStringErrorKind::InvalidEscapeInDoubleQuoteString => {
        write!(f, "Invalid escape in double quote string")
      }
      ParseStringErrorKind::ExpectedFourHexDigits => {
        write!(f, "Expected four hex digits")
      }
      ParseStringErrorKind::ExpectedTwoHexDigits => {
        write!(f, "Expected two hex digits")
      }
      ParseStringErrorKind::InvalidUnicodeEscapeSequence(value) => {
        write!(
          f,
          "Invalid unicode escape sequence. '{}' is not a valid UTF8 character",
          value
        )
      }
      ParseStringErrorKind::InvalidEscape => {
        write!(f, "Invalid escape")
      }
      ParseStringErrorKind::UnexpectedControlCharacter => {
        write!(f, "Unexpected control character in string literal")
      }
      ParseStringErrorKind::UnterminatedStringLiteral => {
        write!(f, "Unterminated string literal")
      }
    }
  }
}

pub trait CharProvider<'a> {
  fn current_char(&mut self) -> Option<char>;
  fn byte_index(&self) -> usize;
  fn move_next_char(&mut self) -> Option<char>;
  fn text(&self) -> &'a str;
  /// Moves to the character at the byte index, which is the start of a character.
  fn move_to(&mut self, byte_index: usize);
}

pub(crate) const DOUBLE_QUOTE_TABLE: [u8; 256] = make_string_table(b'"');
pub(crate) const SINGLE_QUOTE_TABLE: [u8; 256] = make_string_table(b'\'');

#[cfg(feature = "cst")]
pub fn parse_string(text: &str) -> Result<Cow<'_, str>, ParseStringError> {
  let bytes = text.as_bytes();
  let Some(&quote @ (b'"' | b'\'')) = bytes.first() else {
    return Err(ParseStringError {
      byte_index: 0,
      end_byte_index: bytes.len(),
      kind: ParseStringErrorKind::UnterminatedStringLiteral,
    });
  };

  match find_string_special_byte(&bytes[1..], quote) {
    Some(offset) => {
      let idx = 1 + offset;
      let b = bytes[idx];
      if b == quote {
        if idx + 1 == bytes.len() {
          Ok(Cow::Borrowed(&text[1..idx]))
        } else {
          Err(ParseStringError {
            byte_index: idx + 1,
            end_byte_index: bytes.len(),
            kind: ParseStringErrorKind::UnterminatedStringLiteral,
          })
        }
      } else if b == b'\\' {
        parse_string_escaped_str(text, quote, idx)
      } else {
        Err(ParseStringError {
          byte_index: idx,
          end_byte_index: idx + 1,
          kind: ParseStringErrorKind::UnexpectedControlCharacter,
        })
      }
    }
    None => Err(ParseStringError {
      byte_index: 0,
      end_byte_index: bytes.len(),
      kind: ParseStringErrorKind::UnterminatedStringLiteral,
    }),
  }
}

/// Parses a string literal starting from an already-located backslash escape at `escape_index`.
///
/// The opening quote must be at `token_start`, and `token_start + 1..escape_index` must contain
/// no quotes, backslashes, or ASCII control characters.
#[cold]
#[inline(never)]
pub(crate) fn parse_string_from_escape<'a, T: CharProvider<'a>>(
  chars: &mut T,
  token_start: usize,
  quote: u8,
  escape_index: usize,
  allow_extended_escapes: bool,
) -> Result<Cow<'a, str>, ParseStringError> {
  chars.move_to(escape_index);
  parse_string_loop(chars, token_start, quote, token_start + 1, true, allow_extended_escapes)
}

#[cfg(feature = "cst")]
#[cold]
#[inline(never)]
fn parse_string_escaped_str(text: &str, quote: u8, escape_index: usize) -> Result<Cow<'_, str>, ParseStringError> {
  struct StringCharProvider<'a> {
    text: &'a str,
    byte_index: usize,
    current_char: Option<char>,
    chars: std::str::Chars<'a>,
  }

  impl<'a> CharProvider<'a> for StringCharProvider<'a> {
    fn current_char(&mut self) -> Option<char> {
      self.current_char
    }

    fn byte_index(&self) -> usize {
      self.byte_index
    }

    fn move_next_char(&mut self) -> Option<char> {
      if let Some(current_char) = self.current_char {
        self.byte_index += current_char.len_utf8();
      }
      self.current_char = self.chars.next();
      self.current_char
    }

    fn text(&self) -> &'a str {
      self.text
    }

    fn move_to(&mut self, byte_index: usize) {
      self.byte_index = byte_index;
      self.chars = self.text[byte_index..].chars();
      self.current_char = self.chars.next();
    }
  }

  let mut provider = StringCharProvider {
    text,
    byte_index: 0,
    current_char: None,
    chars: "".chars(),
  };

  // the scanner already validated this text, or the caller set it raw, so decode it leniently
  let value = parse_string_from_escape(&mut provider, 0, quote, escape_index, true)?;
  if provider.byte_index() != text.len() {
    return Err(ParseStringError {
      byte_index: provider.byte_index(),
      end_byte_index: text.len(),
      kind: ParseStringErrorKind::UnterminatedStringLiteral,
    });
  }
  Ok(value)
}

const fn make_string_table(quote: u8) -> [u8; 256] {
  let mut table = [0u8; 256];
  let mut i = 0;
  while i < 0x20 {
    table[i] = 3;
    i += 1;
  }
  table[quote as usize] = 1;
  table[b'\\' as usize] = 2;
  table
}

/// Finds the first byte matching `quote`, `'\\'`, or an ASCII control character (`< 0x20`).
///
/// Safe to scan raw UTF-8 bytes because all target bytes are `< 0x80` and never occur as UTF-8
/// continuation bytes.
#[inline]
fn find_string_special_byte(bytes: &[u8], quote: u8) -> Option<usize> {
  let table = if quote == b'"' {
    &DOUBLE_QUOTE_TABLE
  } else {
    &SINGLE_QUOTE_TABLE
  };
  let mut i = 0;
  while i < bytes.len() {
    if table[bytes[i] as usize] != 0 {
      return Some(i);
    }
    i += 1;
  }
  None
}

fn parse_string_loop<'a, T: CharProvider<'a>>(
  chars: &mut T,
  token_start: usize,
  quote: u8,
  mut last_start_byte_index: usize,
  mut last_was_backslash: bool,
  allow_extended_escapes: bool,
) -> Result<Cow<'a, str>, ParseStringError> {
  let is_double_quote = quote == b'"';
  let mut text: Option<String> = None;
  let mut found_end_string = false;

  while let Some(current_char) = chars.move_next_char() {
    if last_was_backslash {
      let escape_start = chars.byte_index() - 1; // -1 for backslash
      if allow_extended_escapes && let Some(decoded) = parse_extended_escape(chars, current_char, escape_start)? {
        let previous_text = &chars.text()[last_start_byte_index..escape_start];
        let text = text.get_or_insert_with(|| String::with_capacity(previous_text.len() + 16));
        text.push_str(previous_text);
        if let Some(decoded) = decoded {
          text.push(decoded);
        }
        last_start_byte_index = chars.byte_index() + chars.current_char().map(|c| c.len_utf8()).unwrap_or(0);
        last_was_backslash = false;
        continue;
      }
      match current_char {
        '"' | '\'' | '\\' | '/' | 'b' | 'f' | 'u' | 'r' | 'n' | 't' => {
          if current_char == '"' {
            if !is_double_quote {
              return Err(ParseStringError {
                byte_index: escape_start,
                end_byte_index: chars.byte_index() + current_char.len_utf8(),
                kind: ParseStringErrorKind::InvalidEscapeInSingleQuoteString,
              });
            }
          } else if current_char == '\'' && is_double_quote {
            return Err(ParseStringError {
              byte_index: escape_start,
              end_byte_index: chars.byte_index() + current_char.len_utf8(),
              kind: ParseStringErrorKind::InvalidEscapeInDoubleQuoteString,
            });
          }

          let previous_text = &chars.text()[last_start_byte_index..escape_start];
          let text = text.get_or_insert_with(|| String::with_capacity(previous_text.len() + 16));
          text.push_str(previous_text);
          if current_char == 'u' {
            let hex_char = parse_hex_char(chars, escape_start)?;
            text.push(hex_char);
            last_start_byte_index = chars.byte_index() + chars.current_char().map(|c| c.len_utf8()).unwrap_or(0);
          } else {
            text.push(match current_char {
              'b' => '\u{08}',
              'f' => '\u{0C}',
              't' => '\t',
              'r' => '\r',
              'n' => '\n',
              _ => current_char,
            });
            last_start_byte_index = chars.byte_index() + current_char.len_utf8();
          }
        }
        _ => {
          return Err(ParseStringError {
            byte_index: escape_start,
            end_byte_index: chars.byte_index() + current_char.len_utf8(),
            kind: ParseStringErrorKind::InvalidEscape,
          });
        }
      }
      last_was_backslash = false;
    } else if current_char == quote as char {
      found_end_string = true;
      break;
    } else if current_char == '\\' {
      last_was_backslash = true;
    } else if current_char < ' ' {
      let byte_index = chars.byte_index();
      return Err(ParseStringError {
        byte_index,
        end_byte_index: byte_index + current_char.len_utf8(),
        kind: ParseStringErrorKind::UnexpectedControlCharacter,
      });
    } else {
      // the text up to the next quote, backslash, or control character needs no handling,
      // so skip to the last character before it, which is most of a string that has escapes in it
      let text = chars.text();
      let next = chars.byte_index() + current_char.len_utf8();
      let end = match find_string_special_byte(&text.as_bytes()[next..], quote) {
        Some(offset) => next + offset,
        // unterminated, which is reported once the text runs out
        None => text.len(),
      };
      if end > next {
        chars.move_to(last_char_start(text, end));
      }
    }
  }

  if found_end_string {
    chars.move_next_char();
    let final_segment = &chars.text()[last_start_byte_index..chars.byte_index() - 1];
    Ok(match text {
      Some(mut text) => {
        text.push_str(final_segment);
        Cow::Owned(text)
      }
      None => Cow::Borrowed(final_segment),
    })
  } else {
    Err(ParseStringError {
      byte_index: token_start,
      end_byte_index: chars.text().len(),
      kind: ParseStringErrorKind::UnterminatedStringLiteral,
    })
  }
}

// `Ok(None)` leaves the escape to the JSON path; `Ok(Some(None))` is a line continuation, which decodes to nothing
fn parse_extended_escape<'a, T: CharProvider<'a>>(
  chars: &mut T,
  current_char: char,
  escape_start: usize,
) -> Result<Option<Option<char>>, ParseStringError> {
  let invalid_escape = |end_byte_index| ParseStringError {
    byte_index: escape_start,
    end_byte_index,
    kind: ParseStringErrorKind::InvalidEscape,
  };
  let decoded = match current_char {
    'v' => Some('\u{0B}'),
    '0' => {
      // `\0` must not be followed by a digit, which would make it an octal escape
      let next_index = chars.byte_index() + 1;
      if chars.text()[next_index..].starts_with(|c: char| c.is_ascii_digit()) {
        return Err(invalid_escape(next_index + 1));
      }
      Some('\0')
    }
    'x' => {
      let mut value = 0;
      let mut end_byte_index = chars.byte_index() + 1;
      for _ in 0..2 {
        match chars.move_next_char().and_then(|c| c.to_digit(16)) {
          Some(digit) => {
            value = value * 16 + digit;
            end_byte_index = chars.byte_index() + 1;
          }
          None => {
            return Err(ParseStringError {
              byte_index: escape_start,
              end_byte_index,
              kind: ParseStringErrorKind::ExpectedTwoHexDigits,
            });
          }
        }
      }
      // two hex digits are at most 0xFF, which is always a valid char
      Some(char::from_u32(value).unwrap())
    }
    '\n' | '\u{2028}' | '\u{2029}' => None,
    '\r' => {
      if chars.text()[chars.byte_index() + 1..].starts_with('\n') {
        chars.move_next_char();
      }
      None
    }
    c if c < ' ' => {
      return Err(ParseStringError {
        byte_index: chars.byte_index(),
        end_byte_index: chars.byte_index() + c.len_utf8(),
        kind: ParseStringErrorKind::UnexpectedControlCharacter,
      });
    }
    '1'..='9' => return Err(invalid_escape(chars.byte_index() + 1)),
    '\\' | '/' | 'b' | 'f' | 'u' | 'r' | 'n' | 't' => return Ok(None),
    _ => Some(current_char),
  };
  Ok(Some(decoded))
}

fn read_four_hex_digits<'a, T: CharProvider<'a>>(
  chars: &mut T,
  escape_start: usize,
  buf: &mut [u8; 4],
) -> Result<u32, ParseStringError> {
  let mut value = 0u32;
  let mut end_byte_index = chars.byte_index() + 1;
  for slot in buf.iter_mut() {
    match chars
      .move_next_char()
      .and_then(|c| Some((c as u8, hex_digit_value(c)?)))
    {
      Some((byte, digit)) => {
        *slot = byte;
        value = (value << 4) | digit;
        end_byte_index = chars.byte_index() + 1;
      }
      None => {
        return Err(ParseStringError {
          byte_index: escape_start,
          end_byte_index,
          kind: ParseStringErrorKind::ExpectedFourHexDigits,
        });
      }
    }
  }
  Ok(value)
}

#[inline]
fn hex_digit_value(c: char) -> Option<u32> {
  match c {
    '0'..='9' => Some(c as u32 - '0' as u32),
    'a'..='f' => Some(c as u32 - 'a' as u32 + 10),
    'A'..='F' => Some(c as u32 - 'A' as u32 + 10),
    _ => None,
  }
}

fn hex_buf_to_str(buf: &[u8; 4]) -> String {
  std::str::from_utf8(buf).unwrap().to_string()
}

fn parse_hex_char<'a, T: CharProvider<'a>>(chars: &mut T, escape_start: usize) -> Result<char, ParseStringError> {
  let mut buf1 = [0u8; 4];
  let hex_value = read_four_hex_digits(chars, escape_start, &mut buf1)?;
  let first_escape_end = chars.byte_index() + 1;

  // check if this is a high surrogate (0xD800-0xDBFF)
  let hex_char = if (0xD800..=0xDBFF).contains(&hex_value) {
    // high surrogate - must be followed by low surrogate (\uXXXX)
    if chars.move_next_char() != Some('\\') {
      return Err(ParseStringError {
        byte_index: escape_start,
        end_byte_index: first_escape_end,
        kind: ParseStringErrorKind::InvalidUnicodeEscapeSequence(format!(
          "{} (unpaired high surrogate)",
          hex_buf_to_str(&buf1)
        )),
      });
    }

    let second_escape_start = chars.byte_index();
    if chars.move_next_char() != Some('u') {
      return Err(ParseStringError {
        byte_index: escape_start,
        end_byte_index: first_escape_end,
        kind: ParseStringErrorKind::InvalidUnicodeEscapeSequence(format!(
          "{} (unpaired high surrogate)",
          hex_buf_to_str(&buf1)
        )),
      });
    }

    // parse the second \uXXXX
    let mut buf2 = [0u8; 4];
    let hex_value2 = read_four_hex_digits(chars, second_escape_start, &mut buf2)?;
    let second_escape_end = chars.byte_index() + 1;

    // verify it's a low surrogate (0xDC00-0xDFFF)
    if !(0xDC00..=0xDFFF).contains(&hex_value2) {
      return Err(ParseStringError {
        byte_index: escape_start,
        end_byte_index: second_escape_end,
        kind: ParseStringErrorKind::InvalidUnicodeEscapeSequence(format!(
          "{} (high surrogate not followed by low surrogate)",
          hex_buf_to_str(&buf1)
        )),
      });
    }

    // combine surrogate pair using RFC 8259 formula
    let code_point = ((hex_value - 0xD800) * 0x400) + (hex_value2 - 0xDC00) + 0x10000;

    match std::char::from_u32(code_point) {
      Some(c) => c,
      None => {
        return Err(ParseStringError {
          byte_index: escape_start,
          end_byte_index: second_escape_end,
          kind: ParseStringErrorKind::InvalidUnicodeEscapeSequence(format!(
            "{}\\u{} (invalid surrogate pair)",
            hex_buf_to_str(&buf1),
            hex_buf_to_str(&buf2)
          )),
        });
      }
    }
  } else if (0xDC00..=0xDFFF).contains(&hex_value) {
    // low surrogate without high surrogate
    return Err(ParseStringError {
      byte_index: escape_start,
      end_byte_index: first_escape_end,
      kind: ParseStringErrorKind::InvalidUnicodeEscapeSequence(format!(
        "{} (unpaired low surrogate)",
        hex_buf_to_str(&buf1)
      )),
    });
  } else {
    // normal unicode escape
    match std::char::from_u32(hex_value) {
      Some(hex_char) => hex_char,
      None => {
        return Err(ParseStringError {
          byte_index: escape_start,
          end_byte_index: first_escape_end,
          kind: ParseStringErrorKind::InvalidUnicodeEscapeSequence(hex_buf_to_str(&buf1)),
        });
      }
    }
  };
  Ok(hex_char)
}

/// Gets the start of the character that ends before the byte index.
///
/// The text is searched for ascii bytes, which never appear within another character, so
/// the byte before one ends a character.
fn last_char_start(text: &str, end: usize) -> usize {
  let mut start = end - 1;
  while !text.is_char_boundary(start) {
    start -= 1;
  }
  start
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::scanner::Scanner;

  fn parse_string_with_char_provider<'a, T: CharProvider<'a>>(
    chars: &mut T,
    allow_extended_escapes: bool,
  ) -> Result<Cow<'a, str>, ParseStringError> {
    let token_start = chars.byte_index();
    let quote = match chars.current_char() {
      Some('"') => b'"',
      Some('\'') => b'\'',
      _ => {
        return Err(ParseStringError {
          byte_index: token_start,
          end_byte_index: chars.text().len(),
          kind: ParseStringErrorKind::UnterminatedStringLiteral,
        });
      }
    };
    parse_string_loop(
      chars,
      token_start,
      quote,
      token_start + 1,
      false,
      allow_extended_escapes,
    )
  }

  #[test]
  fn parse_string_with_char_provider_rejects_missing_opening_quote() {
    for input in ["", "a", "abc'", "é'", " \"a\""] {
      let mut scanner = Scanner::new(input, &Default::default());
      assert_eq!(
        parse_string_with_char_provider(&mut scanner, true),
        Err(ParseStringError {
          byte_index: 0,
          end_byte_index: input.len(),
          kind: ParseStringErrorKind::UnterminatedStringLiteral,
        }),
        "input={input:?}",
      );
    }
  }

  #[test]
  fn parse_string_with_char_provider_leaves_trailing_tokens_for_scanner() {
    let mut scanner = Scanner::new("\"a\\nb\", 1", &Default::default());
    let value = parse_string_with_char_provider(&mut scanner, true).unwrap();
    assert_eq!(value, "a\nb");
    assert_eq!(scanner.byte_index(), 6);
    assert_eq!(scanner.current_char(), Some(','));
  }

  #[cfg(feature = "cst")]
  #[test]
  fn parse_string_rejects_malformed_delimiters_and_trailing_text() {
    for (input, expected_byte_index) in [
      ("", 0),
      ("a", 0),
      ("abc'", 0),
      ("é'", 0),
      (" \"a\"", 0),
      ("'", 0),
      ("\"", 0),
      ("'a", 0),
      ("\"a", 0),
      ("\"a'", 0),
      ("'a\"", 0),
      ("\"a\\", 0),
      ("\"a\"extra", 3),
      ("'a'extra", 3),
      ("\"a\\n\"extra", 5),
      ("\"a\"\"b\"", 3),
      ("\"a\" ", 3),
      ("\"a\"é", 3),
    ] {
      assert_eq!(
        parse_string(input),
        Err(ParseStringError {
          byte_index: expected_byte_index,
          end_byte_index: input.len(),
          kind: ParseStringErrorKind::UnterminatedStringLiteral,
        }),
        "input={input:?}",
      );
    }
  }

  #[cfg(feature = "cst")]
  #[test]
  fn parse_string_decodes_valid_single_and_double_quoted_strings() {
    for (input, expected) in [
      (r#""""#, ""),
      ("''", ""),
      (r#""hello""#, "hello"),
      ("'hello'", "hello"),
      (r#""café € 😀""#, "café € 😀"),
      ("'café € 😀'", "café € 😀"),
      (r#""a\nb\tc\"d\\e\u0041\uD83D\uDE00""#, "a\nb\tc\"d\\eA😀"),
      (r#""\uD834\uDD1E""#, "𝄞"),
      (r#"'it\'s \"ok\" \x41\v\0'"#, "it's \"ok\" A\u{0B}\0"),
      ("'line\\\ncontinued'", "linecontinued"),
      ("'line\\\r\ncontinued'", "linecontinued"),
      (r#""it\'s""#, "it's"),
    ] {
      assert_eq!(parse_string(input).unwrap(), expected, "input={input:?}");
    }
  }

  #[test]
  fn parse_string_with_char_provider_reports_exact_escape_error_ranges() {
    let cases = [
      (
        r#""\uD834""#,
        true,
        1,
        7,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("D834 (unpaired high surrogate)".to_string()),
      ),
      (
        r#""\uD834😀""#,
        true,
        1,
        7,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("D834 (unpaired high surrogate)".to_string()),
      ),
      (
        r#""\uD834\n""#,
        true,
        1,
        7,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("D834 (unpaired high surrogate)".to_string()),
      ),
      (
        r#""\uD834\x41""#,
        true,
        1,
        7,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("D834 (unpaired high surrogate)".to_string()),
      ),
      (
        r#""\uDC00""#,
        true,
        1,
        7,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence("DC00 (unpaired low surrogate)".to_string()),
      ),
      (
        r#""\uD834\u0041""#,
        true,
        1,
        13,
        ParseStringErrorKind::InvalidUnicodeEscapeSequence(
          "D834 (high surrogate not followed by low surrogate)".to_string(),
        ),
      ),
      (
        r#""\uD834\u12""#,
        true,
        7,
        11,
        ParseStringErrorKind::ExpectedFourHexDigits,
      ),
      (r#""\uD834\u""#, true, 7, 9, ParseStringErrorKind::ExpectedFourHexDigits),
      (
        r#""\uD834\u12😀""#,
        true,
        7,
        11,
        ParseStringErrorKind::ExpectedFourHexDigits,
      ),
      (r#""\u12""#, true, 1, 5, ParseStringErrorKind::ExpectedFourHexDigits),
      (r#""\u12😀""#, true, 1, 5, ParseStringErrorKind::ExpectedFourHexDigits),
      (r#""\u""#, true, 1, 3, ParseStringErrorKind::ExpectedFourHexDigits),
      (r#""\u12"#, true, 1, 5, ParseStringErrorKind::ExpectedFourHexDigits),
      (r#""\u"#, true, 1, 3, ParseStringErrorKind::ExpectedFourHexDigits),
      (r#""\x4""#, true, 1, 4, ParseStringErrorKind::ExpectedTwoHexDigits),
      (r#""\x4😀""#, true, 1, 4, ParseStringErrorKind::ExpectedTwoHexDigits),
      (r#""\x""#, true, 1, 3, ParseStringErrorKind::ExpectedTwoHexDigits),
      (r#""\x4"#, true, 1, 4, ParseStringErrorKind::ExpectedTwoHexDigits),
      (r#""\x"#, true, 1, 3, ParseStringErrorKind::ExpectedTwoHexDigits),
      (r#""\01""#, true, 1, 4, ParseStringErrorKind::InvalidEscape),
      (r#""\09""#, true, 1, 4, ParseStringErrorKind::InvalidEscape),
      (r#""\1""#, true, 1, 3, ParseStringErrorKind::InvalidEscape),
      (
        r#""t\'est""#,
        false,
        2,
        4,
        ParseStringErrorKind::InvalidEscapeInDoubleQuoteString,
      ),
      (
        r#"'t\"est'"#,
        false,
        2,
        4,
        ParseStringErrorKind::InvalidEscapeInSingleQuoteString,
      ),
      (r#""\z""#, false, 1, 3, ParseStringErrorKind::InvalidEscape),
      (r#""\😀""#, false, 1, 6, ParseStringErrorKind::InvalidEscape),
      (r#""\01""#, false, 1, 3, ParseStringErrorKind::InvalidEscape),
    ];

    for (input, allow_extended_escapes, byte_index, end_byte_index, kind) in cases {
      let mut scanner = Scanner::new(input, &Default::default());
      assert_eq!(
        parse_string_with_char_provider(&mut scanner, allow_extended_escapes),
        Err(ParseStringError {
          byte_index,
          end_byte_index,
          kind,
        }),
        "input={input:?}, allow_extended_escapes={allow_extended_escapes}",
      );
    }

    let mut scanner = Scanner::new(r#""\uD834\uDD1E""#, &Default::default());
    assert_eq!(parse_string_with_char_provider(&mut scanner, true).unwrap(), "𝄞");
  }

  #[test]
  fn parse_string_with_char_provider_rejects_unescaped_control_characters() {
    for allow_extended_escapes in [true, false] {
      for (input, expected_byte_index) in [
        ("\"a\x00b\"", 2),
        ("\"a\tb\"", 2),
        ("\"line1\nline2\"", 6),
        ("\"line1\rline2\"", 6),
        ("\"a\x1fb\"", 2),
        ("\"\\n\x00\"", 3),
        ("\"\\t\n\"", 3),
        ("\"\\u0041\r\"", 7),
        ("\"\\nab\x1fc\"", 5),
        ("\"\\naé\x00b\"", 6),
      ] {
        let mut scanner = Scanner::new(input, &Default::default());
        assert_eq!(
          parse_string_with_char_provider(&mut scanner, allow_extended_escapes),
          Err(ParseStringError {
            byte_index: expected_byte_index,
            end_byte_index: expected_byte_index + 1,
            kind: ParseStringErrorKind::UnexpectedControlCharacter,
          }),
          "input={input:?}, allow_extended_escapes={allow_extended_escapes}",
        );
      }

      for byte in 0x00u8..=0x1Fu8 {
        let ctrl = byte as char;
        for (input, expected_byte_index) in [
          (format!("\"a{ctrl}b\""), 2),
          (format!("'a{ctrl}b'"), 2),
          (format!("\"\\n{ctrl}\""), 3),
          (format!("\"\\naé{ctrl}b\""), 6),
        ] {
          let mut scanner = Scanner::new(&input, &Default::default());
          assert_eq!(
            parse_string_with_char_provider(&mut scanner, allow_extended_escapes),
            Err(ParseStringError {
              byte_index: expected_byte_index,
              end_byte_index: expected_byte_index + 1,
              kind: ParseStringErrorKind::UnexpectedControlCharacter,
            }),
            "byte=0x{byte:02x}, input={input:?}, allow_extended_escapes={allow_extended_escapes}",
          );
        }
      }
    }

    for (input, expected_byte_index) in [("'a\\'b\t'", 5), ("\"a\\\n\tb\"", 4), ("\"a\\\r\n\nb\"", 5)] {
      let mut scanner = Scanner::new(input, &Default::default());
      assert_eq!(
        parse_string_with_char_provider(&mut scanner, true),
        Err(ParseStringError {
          byte_index: expected_byte_index,
          end_byte_index: expected_byte_index + 1,
          kind: ParseStringErrorKind::UnexpectedControlCharacter,
        }),
        "input={input:?}",
      );
    }
  }

  #[test]
  fn parse_string_with_char_provider_accepts_boundary_and_escaped_control_chars() {
    for allow_extended_escapes in [true, false] {
      for (input, expected) in [
        ("\" ~\u{007F}\"", " ~\u{007F}"),
        ("\"\\n ~\u{007F}\"", "\n ~\u{007F}"),
        (r#""\t\n\r\b\f\u0000\u001f""#, "\t\n\r\u{08}\u{0C}\0\x1f"),
      ] {
        let mut scanner = Scanner::new(input, &Default::default());
        assert_eq!(
          parse_string_with_char_provider(&mut scanner, allow_extended_escapes).unwrap(),
          expected,
          "input={input:?}, allow_extended_escapes={allow_extended_escapes}",
        );
      }
    }

    for (input, expected) in [
      (r#""\0\v\x00\x1f""#, "\0\u{0B}\0\x1f"),
      (
        r#""\0\v\x00\x1f\t\n\r\b\f\u0000\a\'\"\\""#,
        "\0\u{0B}\0\x1f\t\n\r\u{08}\u{0C}\0a'\"\\",
      ),
      (
        r#"'\0\v\x00\x1f\t\n\r\b\f\u0000\a\'\"\\'"#,
        "\0\u{0B}\0\x1f\t\n\r\u{08}\u{0C}\0a'\"\\",
      ),
      ("\"\\ \\\u{007F}\"", " \u{007F}"),
      ("'\\ \\\u{007F}'", " \u{007F}"),
      ("\"a\\\nb\"", "ab"),
      ("\"a\\\rb\"", "ab"),
      ("\"a\\\r\nb\"", "ab"),
      ("\"a\\\u{2028}b\"", "ab"),
      ("\"a\\\u{2029}b\"", "ab"),
      ("'a\\\nb'", "ab"),
      ("'a\\\rb'", "ab"),
      ("'a\\\r\nb'", "ab"),
      ("'a\\\u{2028}b'", "ab"),
      ("'a\\\u{2029}b'", "ab"),
    ] {
      let mut scanner = Scanner::new(input, &Default::default());
      assert_eq!(
        parse_string_with_char_provider(&mut scanner, true).unwrap(),
        expected,
        "input={input:?}",
      );
    }
  }

  #[test]
  fn parse_string_with_char_provider_rejects_backslash_escaped_control_characters() {
    let mut checked = 0;
    for byte in 0x00u8..=0x1Fu8 {
      if matches!(byte, b'\n' | b'\r') {
        continue;
      }
      checked += 1;
      let ctrl = byte as char;
      for (input, expected_byte_index) in [
        (format!("\"\\{ctrl}\""), 2),
        (format!("'\\{ctrl}'"), 2),
        (format!("\"a\\{ctrl}b\""), 3),
        (format!("'a\\{ctrl}b'"), 3),
        (format!("\"é\\{ctrl}b\""), 4),
        (format!("'é\\{ctrl}b'"), 4),
        (format!("\"\\\\\\{ctrl}\""), 4),
      ] {
        let mut scanner = Scanner::new(&input, &Default::default());
        assert_eq!(
          parse_string_with_char_provider(&mut scanner, true),
          Err(ParseStringError {
            byte_index: expected_byte_index,
            end_byte_index: expected_byte_index + 1,
            kind: ParseStringErrorKind::UnexpectedControlCharacter,
          }),
          "byte=0x{byte:02x}, input={input:?}",
        );
      }
    }
    assert_eq!(checked, 30);

    for (input, expected_byte_index) in [
      ("\"\\\x00", 2),
      ("'\\\t", 2),
      ("\"a\\\n\\\tb\"", 5),
      ("\"a\\\r\n\\\x00b\"", 6),
      ("\"a\\\r\\\x1fb\"", 5),
    ] {
      let mut scanner = Scanner::new(input, &Default::default());
      assert_eq!(
        parse_string_with_char_provider(&mut scanner, true),
        Err(ParseStringError {
          byte_index: expected_byte_index,
          end_byte_index: expected_byte_index + 1,
          kind: ParseStringErrorKind::UnexpectedControlCharacter,
        }),
        "input={input:?}",
      );
    }

    let mut scanner = Scanner::new("\"\\\x00\"", &Default::default());
    assert_eq!(
      parse_string_with_char_provider(&mut scanner, false),
      Err(ParseStringError {
        byte_index: 1,
        end_byte_index: 3,
        kind: ParseStringErrorKind::InvalidEscape,
      }),
    );
  }

  #[cfg(feature = "cst")]
  #[test]
  fn parse_string_rejects_backslash_escaped_control_characters() {
    let mut checked = 0;
    for byte in 0x00u8..=0x1Fu8 {
      if matches!(byte, b'\n' | b'\r') {
        continue;
      }
      checked += 1;
      let ctrl = byte as char;
      for (input, expected_byte_index) in [
        (format!("\"\\{ctrl}\""), 2),
        (format!("'\\{ctrl}'"), 2),
        (format!("\"a\\{ctrl}b\""), 3),
        (format!("'a\\{ctrl}b'"), 3),
        (format!("\"é\\{ctrl}b\""), 4),
        (format!("'é\\{ctrl}b'"), 4),
        (format!("\"\\\\\\{ctrl}\""), 4),
      ] {
        assert_eq!(
          parse_string(&input),
          Err(ParseStringError {
            byte_index: expected_byte_index,
            end_byte_index: expected_byte_index + 1,
            kind: ParseStringErrorKind::UnexpectedControlCharacter,
          }),
          "byte=0x{byte:02x}, input={input:?}",
        );
      }
    }
    assert_eq!(checked, 30);

    for (input, expected) in [
      (
        r#""\0\v\x00\x1f\t\n\r\b\f\u0000\a\'\"\\""#,
        "\0\u{0B}\0\x1f\t\n\r\u{08}\u{0C}\0a'\"\\",
      ),
      (
        r#"'\0\v\x00\x1f\t\n\r\b\f\u0000\a\'\"\\'"#,
        "\0\u{0B}\0\x1f\t\n\r\u{08}\u{0C}\0a'\"\\",
      ),
      ("\"\\ \\\u{007F}\"", " \u{007F}"),
      ("\"a\\\nb\"", "ab"),
      ("\"a\\\rb\"", "ab"),
      ("\"a\\\r\nb\"", "ab"),
      ("\"a\\\u{2028}b\"", "ab"),
      ("\"a\\\u{2029}b\"", "ab"),
    ] {
      assert_eq!(parse_string(input).unwrap(), expected, "input={input:?}");
    }
  }

  #[cfg(feature = "cst")]
  #[test]
  fn parse_string_rejects_unescaped_control_characters() {
    for (input, expected_byte_index) in [
      ("\"a\nb\"", 2),
      ("\"a\x00b\"", 2),
      ("\"a\tb\"", 2),
      ("\"a\rb\"", 2),
      ("\"a\x1fb\"", 2),
      ("\"\\n\x00\"", 3),
      ("\"\\t\n\"", 3),
      ("\"\\u0041\r\"", 7),
      ("'a\\'b\t'", 5),
      ("\"\\naé\x00b\"", 6),
    ] {
      assert_eq!(
        parse_string(input),
        Err(ParseStringError {
          byte_index: expected_byte_index,
          end_byte_index: expected_byte_index + 1,
          kind: ParseStringErrorKind::UnexpectedControlCharacter,
        }),
        "input={input:?}",
      );
    }

    assert_eq!(parse_string("\" ~\u{007F}\"").unwrap(), " ~\u{007F}");
    assert_eq!(parse_string("\"\\n ~\u{007F}\"").unwrap(), "\n ~\u{007F}");
  }
}
