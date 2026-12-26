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
}
