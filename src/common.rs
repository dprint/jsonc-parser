/// Positional information about a start and end point in the text.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Range {
  /// Start position of the node in the text.
  pub start: usize,
  /// End position of the node in the text.
  pub end: usize,
}

impl Range {
  pub fn new(start: usize, end: usize) -> Self {
    Range { start, end }
  }

  pub fn from_byte_index(pos: usize) -> Self {
    Range::new(pos, pos)
  }
}

impl Ranged for Range {
  fn range(&self) -> Range {
    *self
  }
}

/// Represents an object that has a range in the text.
pub trait Ranged {
  /// Gets the range.
  fn range(&self) -> Range;

  /// Gets the byte index of the first character in the text.
  fn start(&self) -> usize {
    self.range().start
  }

  /// Gets the byte index after the last character in the text.
  fn end(&self) -> usize {
    self.range().end
  }

  /// Gets the text from the provided string.
  fn text<'a>(&self, text: &'a str) -> &'a str {
    let range = self.range();
    &text[range.start..range.end]
  }

  /// Gets the 1-based `(line, column)` of the range's start in the original
  /// file text, using the same rules as [parse errors](crate::errors::ParseError).
  ///
  /// LF, CRLF, and lone CR each count as one line break. A leading UTF-8 BOM
  /// is ignored. Columns count Unicode scalar values by default, or display
  /// width with the `error_unicode_width` feature.
  ///
  /// Each call scans the prefix before the start byte index in O(start) time.
  ///
  /// # Panics
  ///
  /// Panics if the start byte index exceeds `file_text.len()` or is not on a
  /// UTF-8 character boundary.
  ///
  /// # Example
  ///
  /// ```
  /// use jsonc_parser::common::{Range, Ranged};
  ///
  /// let text = "[\n  42]";
  /// assert_eq!(Range::new(4, 6).line_and_column_display(text), (2, 3));
  /// ```
  fn line_and_column_display(&self, file_text: &str) -> (usize, usize) {
    crate::errors::get_line_and_column_display(self.start(), file_text)
  }

  /// Gets the end byte index minus the start byte index of the range, saturating at `0` if `end < start`.
  fn width(&self) -> usize {
    let range = self.range();
    range.end.saturating_sub(range.start)
  }
}

/// Converts a number literal string to a `serde_json::Value`, falling back to a string when
/// `serde_json::Number` cannot represent it (ex. `Infinity`, `NaN`, or out-of-range hex).
#[cfg(feature = "serde_json")]
pub(crate) fn number_str_to_serde_value(raw: &str) -> serde_json::Value {
  if let Some(number) = try_parse_decimal_int_to_serde_number(raw) {
    return serde_json::Value::Number(number);
  }
  number_str_to_serde_value_slow(raw)
}

#[cfg(feature = "serde_json")]
#[inline]
fn try_parse_decimal_int_to_serde_number(raw: &str) -> Option<serde_json::Number> {
  let bytes = raw.as_bytes();
  let (negative, digits) = match bytes.first()? {
    b'-' => (true, &bytes[1..]),
    b'+' => (false, &bytes[1..]),
    _ => (false, bytes),
  };

  let &first = digits.first()?;
  if first == b'0' {
    // `-0` must go through `serde_json::Number::from_str` to preserve signed zero behavior
    return (!negative && digits.len() == 1).then(|| 0u64.into());
  }
  if !matches!(first, b'1'..=b'9') {
    return None;
  }
  // 19 digits always fits in u64; 18 digits always fits in i64 without overflow checks
  let max_len = if negative { 18 } else { 19 };
  if digits.len() > max_len {
    return None;
  }

  let mut value = (first - b'0') as u64;
  for &b in &digits[1..] {
    let d = b.wrapping_sub(b'0');
    if d > 9 {
      return None;
    }
    value = value * 10 + d as u64;
  }
  if negative {
    Some((-(value as i64)).into())
  } else {
    Some(value.into())
  }
}

#[cfg(feature = "serde_json")]
#[cold]
#[inline(never)]
fn number_str_to_serde_value_slow(raw: &str) -> serde_json::Value {
  use std::str::FromStr;

  let (negative, unsigned) = if let Some(rest) = raw.strip_prefix('-') {
    (true, rest)
  } else if let Some(rest) = raw.strip_prefix('+') {
    (false, rest)
  } else {
    (false, raw)
  };

  // reject double-signed inputs so stripping `+` from `+-1` does not parse as `-1`
  if unsigned.starts_with(['+', '-']) {
    return serde_json::Value::String(raw.to_string());
  }

  if let Some(hex_digits) = unsigned.strip_prefix("0x").or_else(|| unsigned.strip_prefix("0X")) {
    match hex_to_serde_number(hex_digits, negative) {
      Some(number) => serde_json::Value::Number(number),
      None => serde_json::Value::String(raw.to_string()),
    }
  } else {
    let num_str = if negative { raw } else { unsigned };
    let num_for_parsing = fill_bare_decimal_point(num_str);
    match serde_json::Number::from_str(&num_for_parsing) {
      Ok(number) => serde_json::Value::Number(number),
      Err(_) => serde_json::Value::String(raw.to_string()),
    }
  }
}

#[cfg(feature = "serde_json")]
fn hex_to_serde_number(hex_digits: &str, negative: bool) -> Option<serde_json::Number> {
  // `from_str_radix` accepts a leading `+`, which isn't valid after `0x`
  if hex_digits.starts_with('+') {
    return None;
  }
  let value = u64::from_str_radix(hex_digits, 16).ok()?;
  if negative {
    if value == 0 {
      Some(0u64.into())
    } else if value <= i64::MIN.unsigned_abs() {
      Some((value.wrapping_neg() as i64).into())
    } else {
      None
    }
  } else {
    Some(value.into())
  }
}

/// Adds the digit serde_json needs beside a leading or trailing decimal point (ex. `.5` to `0.5`).
#[cfg(feature = "serde_json")]
fn fill_bare_decimal_point(num: &str) -> std::borrow::Cow<'_, str> {
  let Some(dot) = num.find('.') else {
    return std::borrow::Cow::Borrowed(num);
  };
  let before = num[..dot].ends_with(|c: char| c.is_ascii_digit());
  let after = num[dot + 1..].starts_with(|c: char| c.is_ascii_digit());
  if before && after {
    return std::borrow::Cow::Borrowed(num);
  }
  let mut filled = String::with_capacity(num.len() + 1);
  filled.push_str(&num[..dot]);
  filled.push_str(if before { ".0" } else { "0." });
  filled.push_str(&num[dot + 1..]);
  std::borrow::Cow::Owned(filled)
}

#[cfg(test)]
mod tests {
  use super::Range;
  use super::Ranged;

  #[test]
  fn range_line_and_column_display() {
    for (text, start, expected) in [
      ("", 0, (1, 1)),
      ("\u{FEFF}x", 0, (1, 1)),
      ("\u{FEFF}x", 3, (1, 1)),
      ("é\nx", 3, (2, 1)),
      ("a\r\nb", 2, (1, 3)),
      ("a\r\nb", 3, (2, 1)),
      ("a\rb", 2, (2, 1)),
      ("a\n", 2, (2, 1)),
    ] {
      let range = Range::new(start, text.len());
      assert_eq!(range.line_and_column_display(text), expected, "{text:?} at {start}");
    }

    let text = "éあ";
    let eof = Range::from_byte_index(text.len());
    let column = if cfg!(feature = "error_unicode_width") { 4 } else { 3 };
    assert_eq!(eof.line_and_column_display(text), (1, column));
  }

  #[test]
  fn range_line_and_column_matches_parse_error() {
    let text = "[\r\n  \"あ\", @]";
    let err = crate::parse_to_value(text, &Default::default()).unwrap_err();
    assert_eq!(
      err.range().line_and_column_display(text),
      (err.line_display(), err.column_display())
    );
  }

  #[test]
  fn range_width_and_eq() {
    fn assert_eq_trait<T: Eq>() {}
    assert_eq_trait::<Range>();

    assert_eq!(Range::new(0, 0).width(), 0);
    assert_eq!(Range::new(5, 5).width(), 0);
    assert_eq!(Range::new(2, 10).width(), 8);
    assert_eq!(Range::new(10, 5).width(), 0);
    assert_eq!(Range::new(usize::MAX, 0).width(), 0);
    assert_eq!(Range::new(0, usize::MAX).width(), usize::MAX);
    assert_eq!(Range::from_byte_index(4).width(), 0);

    struct CustomRanged(Range);
    impl Ranged for CustomRanged {
      fn range(&self) -> Range {
        self.0
      }
    }

    assert_eq!(CustomRanged(Range::new(3, 9)).width(), 6);
    assert_eq!(CustomRanged(Range::new(9, 3)).width(), 0);
  }

  #[cfg(feature = "serde_json")]
  #[test]
  fn number_str_to_serde_value_edge_cases() {
    use super::number_str_to_serde_value;

    assert_eq!(number_str_to_serde_value("0"), serde_json::json!(0u64));
    assert_eq!(number_str_to_serde_value("+0"), serde_json::json!(0u64));
    let neg_zero = number_str_to_serde_value("-0");
    assert_eq!(neg_zero.as_f64().map(f64::to_bits), Some((-0.0f64).to_bits()));

    for invalid in ["", "00", "01", "-01", "+-1", "-+1", "++1", "--1", "é", "1a"] {
      assert_eq!(
        number_str_to_serde_value(invalid),
        serde_json::Value::String(invalid.to_string()),
        "input={invalid:?}"
      );
    }

    assert_eq!(
      number_str_to_serde_value("999999999999999999"),
      serde_json::json!(999_999_999_999_999_999u64)
    );
    assert_eq!(
      number_str_to_serde_value("9999999999999999999"),
      serde_json::json!(9_999_999_999_999_999_999u64)
    );
    assert_eq!(
      number_str_to_serde_value("10000000000000000000"),
      serde_json::json!(10_000_000_000_000_000_000u64)
    );
    assert_eq!(
      number_str_to_serde_value("-999999999999999999"),
      serde_json::json!(-999_999_999_999_999_999i64)
    );
    assert_eq!(
      number_str_to_serde_value("-1000000000000000000"),
      serde_json::json!(-1_000_000_000_000_000_000i64)
    );
    assert_eq!(
      number_str_to_serde_value(&i64::MAX.to_string()),
      serde_json::json!(i64::MAX)
    );
    assert_eq!(
      number_str_to_serde_value(&i64::MIN.to_string()),
      serde_json::json!(i64::MIN)
    );
    assert_eq!(
      number_str_to_serde_value(&u64::MAX.to_string()),
      serde_json::json!(u64::MAX)
    );
    assert_eq!(
      number_str_to_serde_value("18446744073709551616"),
      serde_json::json!(18446744073709551616.0f64)
    );
    assert_eq!(number_str_to_serde_value("1e0"), serde_json::json!(1.0f64));
  }
}
