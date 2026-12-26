//! Checks the CST sorting against randomly generated JSONC.
//!
//! Reordering has to move each element's comments and commas with it without ever changing what
//! the document holds, and the ways to get that wrong are mostly odd trivia placements rather than
//! odd values. So the generator varies the trivia in every slot it can appear in and the values
//! barely at all, then asserts the invariants that must hold however the pieces land.

#![cfg(feature = "cst")]

use std::cmp::Reverse;

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::CstArray;
use jsonc_parser::cst::CstObject;
use jsonc_parser::cst::CstRootNode;

#[test]
fn sorting_generated_documents_preserves_them() {
  let mut random = Random::new(0x5eed_1234_9abc_def0);
  for _ in 0..20_000 {
    // the options only change which trivia travels and how far an element may move, so every
    // combination has to hold the same invariants
    let options = Options {
      header_pin: match random.below(4) {
        0 => HeaderPin::None,
        1 => HeaderPin::BlankLine,
        2 => HeaderPin::FirstComment,
        _ => HeaderPin::AlwaysFirst,
      },
      within_groups: random.chance(2),
    };
    check(&mut random, Shape::Object, options);
    check(&mut random, Shape::Array, options);
  }
}

fn check(random: &mut Random, shape: Shape, options: Options) {
  let text = generate(random, shape);
  let Ok(root) = CstRootNode::parse(&text, &ParseOptions::default()) else {
    // the generator is allowed to produce something the parser rejects; nothing to sort then
    return;
  };
  let before = contents(&root);
  let groups_before = grouped_contents(&root);
  let comments_before = comments(&text);

  if !sort_root(&root, shape, options, Direction::Ascending) {
    return;
  }
  let sorted = root.to_string();
  let reparsed = verify_sorted(
    &text,
    &sorted,
    &before,
    &groups_before,
    &comments_before,
    options,
    Direction::Ascending,
  );

  // sorting what is already sorted leaves it alone (both in place and after re-parsing)
  sort_root(&root, shape, options, Direction::Ascending);
  assert_eq!(
    root.to_string(),
    sorted,
    "in-place sort not idempotent\n--- input ---\n{text}\n--- output ---\n{sorted}"
  );
  sort_root(&reparsed, shape, options, Direction::Ascending);
  assert_eq!(
    reparsed.to_string(),
    sorted,
    "not idempotent\n--- input ---\n{text}\n--- output ---\n{sorted}"
  );

  // reverse-sorting in place exercises both live CST integrity and moving elements that started sorted
  sort_root(&root, shape, options, Direction::Descending);
  let reversed = root.to_string();
  let reparsed_rev = verify_sorted(
    &sorted,
    &reversed,
    &before,
    &groups_before,
    &comments_before,
    options,
    Direction::Descending,
  );
  sort_root(&reparsed_rev, shape, options, Direction::Descending);
  assert_eq!(
    reparsed_rev.to_string(),
    reversed,
    "reverse sort not idempotent\n--- input ---\n{sorted}\n--- output ---\n{reversed}"
  );

  // sorting back to ascending in place must preserve all invariants as well
  sort_root(&root, shape, options, Direction::Ascending);
  let resorted = root.to_string();
  let reparsed_resorted = verify_sorted(
    &reversed,
    &resorted,
    &before,
    &groups_before,
    &comments_before,
    options,
    Direction::Ascending,
  );
  sort_root(&reparsed_resorted, shape, options, Direction::Ascending);
  assert_eq!(
    reparsed_resorted.to_string(),
    resorted,
    "re-sort not idempotent\n--- input ---\n{reversed}\n--- output ---\n{resorted}"
  );
}

fn verify_sorted(
  input: &str,
  output: &str,
  before: &[(String, String)],
  groups_before: &[Vec<(String, String)>],
  comments_before: &[String],
  options: Options,
  direction: Direction,
) -> CstRootNode {
  let reparsed = CstRootNode::parse(output, &ParseOptions::default())
    .unwrap_or_else(|err| panic!("did not re-parse: {err}\n--- input ---\n{input}\n--- output ---\n{output}"));

  let after = contents(&reparsed);
  assert_eq!(
    sorted_lines(before),
    sorted_lines(&after),
    "contents changed\n--- input ---\n{input}\n--- output ---\n{output}"
  );
  if options.within_groups {
    let groups_after = grouped_contents(&reparsed);
    assert_eq!(
      groups_before.len(),
      groups_after.len(),
      "group count changed\n--- input ---\n{input}\n--- output ---\n{output}"
    );
    for (before_group, after_group) in groups_before.iter().zip(groups_after.iter()) {
      assert_eq!(
        sorted_lines(before_group),
        sorted_lines(after_group),
        "group boundary was crossed\n--- input ---\n{input}\n--- output ---\n{output}"
      );
      assert!(
        is_ordered(after_group, direction),
        "group not in order\n--- input ---\n{input}\n--- output ---\n{output}"
      );
      assert_eq!(
        keyed_order(before_group),
        keyed_order(after_group),
        "members sharing a key changed order within group\n--- input ---\n{input}\n--- output ---\n{output}"
      );
    }
  } else {
    assert!(
      is_ordered(&after, direction),
      "not in order\n--- input ---\n{input}\n--- output ---\n{output}"
    );
  }
  assert_eq!(
    keyed_order(before),
    keyed_order(&after),
    "members sharing a key changed order\n--- input ---\n{input}\n--- output ---\n{output}"
  );
  assert_eq!(
    comments_before,
    comments(output),
    "comments changed\n--- input ---\n{input}\n--- output ---\n{output}"
  );

  reparsed
}

#[derive(Clone, Copy)]
enum HeaderPin {
  None,
  BlankLine,
  FirstComment,
  AlwaysFirst,
}

#[derive(Clone, Copy)]
struct Options {
  header_pin: HeaderPin,
  within_groups: bool,
}

#[derive(Clone, Copy)]
enum Direction {
  Ascending,
  Descending,
}

#[derive(Clone, Copy)]
enum Shape {
  Object,
  Array,
}

#[derive(Clone, Copy)]
enum Layout {
  SingleLine,
  MultiLine,
  Mixed,
}

fn sort_root(root: &CstRootNode, shape: Shape, options: Options, direction: Direction) -> bool {
  match shape {
    Shape::Object => {
      let Some(object) = root.object_value() else {
        return false;
      };
      sort_properties(&object, options, direction);
    }
    Shape::Array => {
      let Some(array) = root.array_value() else {
        return false;
      };
      sort_elements(&array, options, direction);
    }
  }
  true
}

fn sort_properties(object: &CstObject, options: Options, direction: Direction) {
  let mut sort = object.sort_properties();
  sort = match options.header_pin {
    HeaderPin::None => sort,
    HeaderPin::BlankLine => sort.pin_comment_headers(),
    HeaderPin::FirstComment => {
      sort.pin_comment_headers_with(|prop, _| if prop.has_blank_line_before() { 1 } else { 0 })
    }
    HeaderPin::AlwaysFirst => sort.pin_comment_headers_with(|_, _| 1),
  };
  if options.within_groups {
    sort = sort.within_groups();
  }
  match direction {
    Direction::Ascending => sort.by_key(|prop| prop.decoded_name()),
    Direction::Descending => sort.by_key(|prop| Reverse(prop.decoded_name())),
  }
}

fn sort_elements(array: &CstArray, options: Options, direction: Direction) {
  let mut sort = array.sort_elements();
  sort = match options.header_pin {
    HeaderPin::None => sort,
    HeaderPin::BlankLine => sort.pin_comment_headers(),
    HeaderPin::FirstComment => {
      sort.pin_comment_headers_with(|element, _| if element.has_blank_line_before() { 1 } else { 0 })
    }
    HeaderPin::AlwaysFirst => sort.pin_comment_headers_with(|_, _| 1),
  };
  if options.within_groups {
    sort = sort.within_groups();
  }
  match direction {
    Direction::Ascending => sort.by_key(|element| element.to_string()),
    Direction::Descending => sort.by_key(|element| Reverse(element.to_string())),
  }
}

fn is_ordered(items: &[(String, String)], direction: Direction) -> bool {
  items.windows(2).all(|pair| match direction {
    Direction::Ascending => pair[0].0 <= pair[1].0,
    Direction::Descending => pair[0].0 >= pair[1].0,
  })
}

/// The sort key and value of each member, which reordering must leave untouched as a set.
fn contents(root: &CstRootNode) -> Vec<(String, String)> {
  if let Some(object) = root.object_value() {
    object
      .properties()
      .iter()
      .map(|prop| {
        let value = prop.value().map(|v| v.to_string()).unwrap_or_default();
        (prop.decoded_name().unwrap_or_default(), value.trim().to_string())
      })
      .collect()
  } else if let Some(array) = root.array_value() {
    array
      .elements()
      .iter()
      .map(|e| (e.to_string(), e.to_string()))
      .collect()
  } else {
    Vec::new()
  }
}

/// The members split at blank-line boundaries, matching how `within_groups` partitions a container.
fn grouped_contents(root: &CstRootNode) -> Vec<Vec<(String, String)>> {
  let mut groups: Vec<Vec<(String, String)>> = Vec::new();
  if let Some(object) = root.object_value() {
    for prop in object.properties() {
      let value = prop.value().map(|v| v.to_string()).unwrap_or_default();
      let item = (prop.decoded_name().unwrap_or_default(), value.trim().to_string());
      if groups.is_empty() || prop.has_blank_line_before() {
        groups.push(vec![item]);
      } else {
        groups.last_mut().unwrap().push(item);
      }
    }
  } else if let Some(array) = root.array_value() {
    for element in array.elements() {
      let item = (element.to_string(), element.to_string());
      if groups.is_empty() || element.has_blank_line_before() {
        groups.push(vec![item]);
      } else {
        groups.last_mut().unwrap().push(item);
      }
    }
  }
  groups
}

fn sorted_lines(values: &[(String, String)]) -> Vec<(String, String)> {
  let mut values = values.to_vec();
  values.sort();
  values
}

/// The members grouped under their key, in the order they appear.
///
/// A stable sort never reorders members sharing a key, so this has to come out the same before and
/// after however they were interleaved to begin with.
fn keyed_order(values: &[(String, String)]) -> Vec<(String, Vec<String>)> {
  let mut grouped: Vec<(String, Vec<String>)> = Vec::new();
  for (key, value) in values {
    match grouped.iter_mut().find(|(existing, _)| existing == key) {
      Some((_, values)) => values.push(value.clone()),
      None => grouped.push((key.clone(), vec![value.clone()])),
    }
  }
  grouped.sort_by(|left, right| left.0.cmp(&right.0));
  grouped
}

/// Every comment in the text, which reordering may move but never drop, merge, or invent.
fn comments(text: &str) -> Vec<String> {
  let mut comments = Vec::new();
  let bytes = text.as_bytes();
  let mut index = 0;
  let mut string_quote: Option<u8> = None;
  while index < bytes.len() {
    match bytes[index] {
      b'\\' if string_quote.is_some() => index += 1,
      b @ (b'"' | b'\'') if string_quote.is_none() => string_quote = Some(b),
      b if string_quote == Some(b) => string_quote = None,
      b'/' if string_quote.is_none() && index + 1 < bytes.len() && bytes[index + 1] == b'/' => {
        let start = index;
        while index < bytes.len() && bytes[index] != b'\n' && bytes[index] != b'\r' {
          index += 1;
        }
        comments.push(text[start..index].trim_end().to_string());
        continue;
      }
      b'/' if string_quote.is_none() && index + 1 < bytes.len() && bytes[index + 1] == b'*' => {
        let start = index;
        index += 2;
        while index + 1 < bytes.len() && !(bytes[index] == b'*' && bytes[index + 1] == b'/') {
          index += 1;
        }
        index = (index + 2).min(bytes.len());
        comments.push(text[start..index].to_string());
        continue;
      }
      _ => {}
    }
    index += 1;
  }
  comments.sort();
  comments
}

fn generate(random: &mut Random, shape: Shape) -> String {
  let newline = match random.below(6) {
    0 => "\r\n",
    1 => "\r",
    _ => "\n",
  };
  let layout = match random.below(3) {
    0 => Layout::SingleLine,
    1 => Layout::MultiLine,
    _ => Layout::Mixed,
  };
  let indent = match random.below(4) {
    0 => "    ",
    1 => "",
    _ => "  ",
  };
  let member_count = 2 + random.below(4);
  let (open, close) = match shape {
    Shape::Object => ('{', '}'),
    Shape::Array => ('[', ']'),
  };

  let mut slot_multiline = Vec::with_capacity(member_count + 1);
  for _ in 0..=member_count {
    slot_multiline.push(match layout {
      Layout::SingleLine => false,
      Layout::MultiLine => true,
      Layout::Mixed => random.chance(2),
    });
  }

  let mut text = String::new();
  text.push(open);
  let mut line_broken_by_open = false;
  match random.below(8) {
    0 => {
      text.push_str(" // about the whole thing");
      text.push_str(newline);
      line_broken_by_open = true;
    }
    1 => {
      text.push_str(" /* about the whole thing */");
      if random.chance(2) {
        text.push_str(newline);
        line_broken_by_open = true;
      }
    }
    2 => {
      text.push_str(" /* open1");
      text.push_str(newline);
      text.push_str(indent);
      text.push_str("open2 */");
      if random.chance(2) {
        text.push_str(newline);
        line_broken_by_open = true;
      }
    }
    _ => {}
  }
  for index in 0..member_count {
    let multiline = slot_multiline[index] || (index == 0 && line_broken_by_open);
    if index == 0 && line_broken_by_open {
      if random.chance(4) {
        push_blank_line(random, &mut text, newline, indent);
      }
      push_above_comments(random, &mut text, newline, indent);
    } else {
      push_leading_trivia(random, &mut text, newline, indent, multiline, index == 0);
    }
    if multiline {
      text.push_str(indent);
      if random.chance(4) {
        push_inline_block_comment(random, &mut text, newline, indent, "inline");
      }
    }
    match shape {
      Shape::Object => {
        text.push_str(&property_name(random, index));
        text.push(':');
        text.push(' ');
      }
      Shape::Array => {}
    }
    text.push_str(&value(random, index));
    let last = index + 1 == member_count;
    let has_comma = if last { random.chance(3) } else { !random.chance(6) };
    let next_starts_with_newline = slot_multiline[index + 1];
    if has_comma {
      match random.below(8) {
        0 => {
          // comma after trailing trivia, including on a later line
          text.push_str(&trailing_trivia(random, newline, indent, false));
          text.push(',');
        }
        1 => {
          text.push_str(newline);
          text.push_str(indent);
          text.push(',');
          text.push_str(&trailing_trivia(random, newline, indent, next_starts_with_newline));
        }
        2 => {
          text.push_str(" ,");
          text.push_str(&trailing_trivia(random, newline, indent, next_starts_with_newline));
        }
        _ => {
          text.push(',');
          text.push_str(&trailing_trivia(random, newline, indent, next_starts_with_newline));
        }
      }
    } else {
      text.push_str(&trailing_trivia(random, newline, indent, next_starts_with_newline));
    }
  }
  push_leading_trivia(random, &mut text, newline, indent, slot_multiline[member_count], false);
  text.push(close);
  text
}

/// Trivia written before a member or closing token.
fn push_leading_trivia(
  random: &mut Random,
  text: &mut String,
  newline: &str,
  indent: &str,
  multiline: bool,
  after_open: bool,
) {
  if multiline {
    text.push_str(newline);
    if random.chance(4) {
      push_blank_line(random, text, newline, indent);
    }
    push_above_comments(random, text, newline, indent);
  } else {
    if !after_open || random.chance(2) {
      text.push(' ');
    }
    if random.chance(5) {
      push_inline_block_comment(random, text, newline, indent, "between");
    }
  }
}

fn push_blank_line(random: &mut Random, text: &mut String, newline: &str, indent: &str) {
  if random.chance(2) {
    text.push_str(if indent.is_empty() { "  " } else { indent });
  }
  text.push_str(newline);
}

fn push_inline_block_comment(random: &mut Random, text: &mut String, newline: &str, indent: &str, label: &str) {
  match random.below(4) {
    0 => {
      text.push_str("/* ");
      text.push_str(label);
      text.push('1');
      text.push_str(newline);
      text.push_str(indent);
      text.push_str(label);
      text.push_str("2 */");
    }
    1 => {
      text.push_str("/* ");
      text.push_str(label);
      text.push_str(" a */ /* ");
      text.push_str(label);
      text.push_str(" b */");
    }
    _ => {
      text.push_str("/* ");
      text.push_str(label);
      text.push_str(" */");
    }
  }
  if random.chance(2) {
    text.push(' ');
  }
}

fn push_above_comments(random: &mut Random, text: &mut String, newline: &str, indent: &str) {
  let count = match random.below(6) {
    0 => 2,
    1 | 2 => 1,
    _ => 0,
  };
  for i in 0..count {
    if i > 0 && random.chance(3) {
      push_blank_line(random, text, newline, indent);
    }
    text.push_str(indent);
    match random.below(5) {
      0 => text.push_str("// written above"),
      1 => text.push_str("/* written above */"),
      2 => {
        text.push_str("/* above1");
        text.push_str(newline);
        text.push_str(indent);
        text.push_str("above2 */");
      }
      3 => text.push_str("/* above a */ /* above b */"),
      _ => text.push_str("/* above a */ // above b"),
    }
    text.push_str(newline);
  }
  if count > 0 && random.chance(4) {
    push_blank_line(random, text, newline, indent);
  }
}

/// Trivia written after a member on the same line.
fn trailing_trivia(random: &mut Random, newline: &str, indent: &str, next_starts_with_newline: bool) -> String {
  let mut text = String::new();
  let ends_with_line_comment = match random.below(15) {
    0 | 1 => {
      text.push_str(" // trailing");
      true
    }
    2 => {
      text.push_str(" /* trailing */");
      false
    }
    3 => {
      text.push_str(" /* line1");
      text.push_str(newline);
      text.push_str(indent);
      text.push_str("line2 */");
      false
    }
    4 => {
      text.push_str(" /* a */ /* b */");
      false
    }
    5 => {
      text.push_str(" /* a */ // b");
      true
    }
    6 => {
      text.push_str(" /* a */ /* line1");
      text.push_str(newline);
      text.push_str(indent);
      text.push_str("line2 */");
      false
    }
    7 => {
      text.push_str(" /* line1");
      text.push_str(newline);
      text.push_str(indent);
      text.push_str("line2 */ // b");
      true
    }
    8 => {
      text.push_str(" /* line1");
      text.push_str(newline);
      text.push_str(indent);
      text.push_str("line2 */ /* b */");
      false
    }
    _ => return text,
  };
  if ends_with_line_comment && (!next_starts_with_newline || random.chance(3)) {
    text.push_str(newline);
  }
  text
}

fn property_name(random: &mut Random, index: usize) -> String {
  let raw = match random.below(5) {
    0 => format!("key{}", random.below(5)),
    1 => format!("Key{}", random.below(5)),
    2 => format!("\\u006bey{}", index),
    3 => format!("key//{}", random.below(4)),
    _ => format!("key{}", index),
  };
  match random.below(4) {
    0 if !raw.contains('\\') && !raw.contains('/') => raw,
    1 => format!("'{raw}'"),
    _ => format!("\"{raw}\""),
  }
}

fn value(random: &mut Random, index: usize) -> String {
  match random.below(7) {
    0 => format!("{}", index),
    1 => format!("\"value{}\"", index),
    2 => format!("'val//{}'", index),
    3 => format!("'v/*{}*/'", index),
    4 => String::from("{ \"nested\": true }"),
    5 => String::from("[1, 2]"),
    _ => String::from("null"),
  }
}

/// A tiny deterministic generator, so a failure can be reproduced from the seed alone.
struct Random(u64);

impl Random {
  fn new(seed: u64) -> Self {
    Self(seed)
  }

  fn next(&mut self) -> u64 {
    self.0 ^= self.0 << 13;
    self.0 ^= self.0 >> 7;
    self.0 ^= self.0 << 17;
    self.0
  }

  fn below(&mut self, bound: u64) -> usize {
    (self.next() % bound) as usize
  }

  fn chance(&mut self, one_in: u64) -> bool {
    self.next().is_multiple_of(one_in)
  }
}
