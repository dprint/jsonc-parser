use core::slice::Iter;
use std::borrow::Cow;

use crate::map::IntoIter as MapIntoIter;
use crate::map::Map;

/// A JSON value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum JsonValue<'a> {
  String(Cow<'a, str>),
  Number(&'a str),
  Boolean(bool),
  Object(JsonObject<'a>),
  Array(JsonArray<'a>),
  Null,
}

/// A JSON object.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JsonObject<'a>(Map<Cow<'a, str>, JsonValue<'a>>);

impl<'a> IntoIterator for JsonObject<'a> {
  type Item = (Cow<'a, str>, JsonValue<'a>);
  type IntoIter = MapIntoIter<Cow<'a, str>, JsonValue<'a>>;

  fn into_iter(self) -> Self::IntoIter {
    self.0.into_iter()
  }
}

impl<'a> From<Map<Cow<'a, str>, JsonValue<'a>>> for JsonObject<'a> {
  fn from(properties: Map<Cow<'a, str>, JsonValue<'a>>) -> JsonObject<'a> {
    JsonObject::new(properties)
  }
}

macro_rules! generate_take {
  ($self:ident, $name:ident, $value_type:ident) => {
    // check before removing so mismatched lookups don't disturb entry order under preserve_order
    if matches!($self.0.get($name), Some(JsonValue::$value_type(_))) {
      match $self.0.remove($name) {
        Some(JsonValue::$value_type(value)) => Some(value),
        _ => None,
      }
    } else {
      None
    }
  };
}

macro_rules! generate_get {
  ($self:ident, $name:ident, $value_type:ident) => {
    match $self.0.get($name) {
      Some(JsonValue::$value_type(value)) => Some(value),
      _ => None,
    }
  };
}

impl<'a> JsonObject<'a> {
  /// Creates a new JsonObject.
  pub fn new(inner: Map<Cow<'a, str>, JsonValue<'a>>) -> JsonObject<'a> {
    JsonObject(inner)
  }

  /// Creates a new JsonObject with the specified capacity.
  pub fn with_capacity(capacity: usize) -> JsonObject<'a> {
    JsonObject(Map::with_capacity(capacity))
  }

  /// Drops the object returning the inner map.
  pub fn take_inner(self) -> Map<Cow<'a, str>, JsonValue<'a>> {
    self.0
  }

  /// Gets the number of properties.
  pub fn len(&self) -> usize {
    self.0.len()
  }

  /// Gets if there are no properties.
  pub fn is_empty(&self) -> bool {
    self.0.is_empty()
  }

  /// Gets a value in the object by its name.
  pub fn get(&self, name: &str) -> Option<&JsonValue<'a>> {
    self.0.get(name)
  }

  /// Gets a string property value from the object by name.
  /// Returns `None` when not a string or it doesn't exist.
  pub fn get_string(&self, name: &str) -> Option<&Cow<'a, str>> {
    generate_get!(self, name, String)
  }

  /// Gets a number property value from the object by name.
  /// Returns `None` when not a number or it doesn't exist.
  pub fn get_number(&self, name: &str) -> Option<&'a str> {
    generate_get!(self, name, Number)
  }

  /// Gets a boolean property value from the object by name.
  /// Returns `None` when not a boolean or it doesn't exist.
  pub fn get_boolean(&self, name: &str) -> Option<bool> {
    let result = generate_get!(self, name, Boolean);
    result.cloned()
  }

  /// Gets an object property value from the object by name.
  /// Returns `None` when not an object or it doesn't exist.
  pub fn get_object(&self, name: &str) -> Option<&JsonObject<'a>> {
    generate_get!(self, name, Object)
  }

  /// Gets an array property value from the object by name.
  /// Returns `None` when not an array or it doesn't exist.
  pub fn get_array(&self, name: &str) -> Option<&JsonArray<'a>> {
    generate_get!(self, name, Array)
  }

  /// Takes a value from the object by name.
  /// Returns `None` when it doesn't exist.
  pub fn take(&mut self, name: &str) -> Option<JsonValue<'a>> {
    self.0.remove_entry(name).map(|(_, value)| value)
  }

  /// Takes a string property value from the object by name.
  /// Returns `None` when not a string or it doesn't exist.
  pub fn take_string(&mut self, name: &str) -> Option<Cow<'a, str>> {
    generate_take!(self, name, String)
  }

  /// Takes a number property value from the object by name.
  /// Returns `None` when not a number or it doesn't exist.
  pub fn take_number(&mut self, name: &str) -> Option<&'a str> {
    generate_take!(self, name, Number)
  }

  /// Takes a boolean property value from the object by name.
  /// Returns `None` when not a boolean or it doesn't exist.
  pub fn take_boolean(&mut self, name: &str) -> Option<bool> {
    generate_take!(self, name, Boolean)
  }

  /// Takes an object property value from the object by name.
  /// Returns `None` when not an object or it doesn't exist.
  pub fn take_object(&mut self, name: &str) -> Option<JsonObject<'a>> {
    generate_take!(self, name, Object)
  }

  /// Takes an array property value from the object by name.
  /// Returns `None` when not an array or it doesn't exist.
  pub fn take_array(&mut self, name: &str) -> Option<JsonArray<'a>> {
    generate_take!(self, name, Array)
  }
}

/// A JSON array.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JsonArray<'a>(Vec<JsonValue<'a>>);

impl<'a> IntoIterator for JsonArray<'a> {
  type Item = JsonValue<'a>;
  type IntoIter = std::vec::IntoIter<Self::Item>;

  fn into_iter(self) -> Self::IntoIter {
    self.0.into_iter()
  }
}

impl<'a> From<Vec<JsonValue<'a>>> for JsonArray<'a> {
  fn from(elements: Vec<JsonValue<'a>>) -> JsonArray<'a> {
    JsonArray::new(elements)
  }
}

impl<'a> JsonArray<'a> {
  /// Creates a new JsonArray.
  pub fn new(inner: Vec<JsonValue<'a>>) -> JsonArray<'a> {
    JsonArray(inner)
  }

  /// Drops the object returning the inner vector.
  pub fn take_inner(self) -> Vec<JsonValue<'a>> {
    self.0
  }

  /// Iterates over the array elements.
  pub fn iter(&self) -> Iter<'_, JsonValue<'a>> {
    self.0.iter()
  }

  /// Gets a value from the array by index.
  pub fn get(&self, index: usize) -> Option<&JsonValue<'a>> {
    self.0.get(index)
  }

  /// Gets the number of elements.
  pub fn len(&self) -> usize {
    self.0.len()
  }

  /// Gets if the array is empty.
  pub fn is_empty(&self) -> bool {
    self.0.is_empty()
  }
}

#[cfg(test)]
mod test {
  use super::*;

  #[test]
  fn it_should_take() {
    let mut inner = Map::default();
    inner.insert(Cow::Borrowed("prop"), JsonValue::String(Cow::Borrowed("asdf")));
    inner.insert(Cow::Borrowed("other"), JsonValue::String(Cow::Borrowed("text")));
    let mut obj = JsonObject::new(inner);

    assert_eq!(obj.len(), 2);
    assert_eq!(obj.take_string("asdf"), None);
    assert_eq!(obj.len(), 2);
    assert_eq!(obj.take_number("prop"), None);
    assert_eq!(obj.len(), 2);
    assert_eq!(obj.take_string("prop"), Some(Cow::Borrowed("asdf")));
    assert_eq!(obj.len(), 1);
    assert_eq!(obj.take("something"), None);
    assert_eq!(obj.len(), 1);
    assert_eq!(obj.take("other"), Some(JsonValue::String(Cow::Borrowed("text"))));
    assert_eq!(obj.len(), 0);
  }

  #[test]
  fn it_should_get() {
    let mut inner = Map::default();
    inner.insert(Cow::Borrowed("prop"), JsonValue::String(Cow::Borrowed("asdf")));
    let obj = JsonObject::new(inner);

    assert_eq!(obj.len(), 1);
    assert_eq!(obj.get_string("asdf"), None);
    assert_eq!(obj.get_string("prop"), Some(&Cow::Borrowed("asdf")));
    assert_eq!(obj.get("prop"), Some(&JsonValue::String(Cow::Borrowed("asdf"))));
    assert_eq!(obj.get("asdf"), None);
    assert_eq!(obj.len(), 1);
  }

  #[test]
  fn it_should_preserve_value_and_order_on_mismatched_take() {
    let mut inner = Map::default();
    inner.insert(Cow::Borrowed("a"), JsonValue::Null);
    inner.insert(Cow::Borrowed("b"), JsonValue::String(Cow::Borrowed("hello")));
    inner.insert(Cow::Borrowed("c"), JsonValue::Number("42"));
    let mut obj = JsonObject::new(inner);

    assert_eq!(obj.take_string("a"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_number("a"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_boolean("a"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_object("a"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_array("a"), None);
    assert_keys(&obj, &["a", "b", "c"]);

    assert_eq!(obj.take_number("b"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_boolean("b"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_object("b"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_array("b"), None);
    assert_keys(&obj, &["a", "b", "c"]);

    assert_eq!(obj.take_string("c"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_string("missing"), None);
    assert_keys(&obj, &["a", "b", "c"]);

    assert_eq!(obj.get("a"), Some(&JsonValue::Null));
    assert_eq!(obj.get("b"), Some(&JsonValue::String(Cow::Borrowed("hello"))));
    assert_eq!(obj.get("c"), Some(&JsonValue::Number("42")));

    let mut nested_inner = Map::default();
    nested_inner.insert(Cow::Borrowed("k"), JsonValue::Boolean(false));
    let nested_obj = JsonObject::new(nested_inner);
    let nested_arr = JsonArray::new(vec![JsonValue::Number("1")]);

    let mut inner = Map::default();
    inner.insert(Cow::Borrowed("a"), JsonValue::Boolean(true));
    inner.insert(Cow::Borrowed("b"), JsonValue::Object(nested_obj.clone()));
    inner.insert(Cow::Borrowed("c"), JsonValue::Array(nested_arr.clone()));
    let mut obj = JsonObject::new(inner);

    assert_eq!(obj.take_string("a"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_array("b"), None);
    assert_keys(&obj, &["a", "b", "c"]);
    assert_eq!(obj.take_object("c"), None);
    assert_keys(&obj, &["a", "b", "c"]);

    assert_eq!(obj.get("a"), Some(&JsonValue::Boolean(true)));
    assert_eq!(obj.get("b"), Some(&JsonValue::Object(nested_obj)));
    assert_eq!(obj.get("c"), Some(&JsonValue::Array(nested_arr)));
  }

  #[test]
  fn it_should_take_matching_types_and_preserve_remaining_order() {
    let mut nested_inner = Map::default();
    nested_inner.insert(Cow::Borrowed("nested"), JsonValue::String(Cow::Borrowed("val")));
    let nested_obj = JsonObject::new(nested_inner);
    let nested_arr = JsonArray::new(vec![JsonValue::Number("1"), JsonValue::Boolean(false)]);

    let mut inner = Map::default();
    inner.insert(Cow::Borrowed("a"), JsonValue::String(Cow::Borrowed("hello")));
    inner.insert(Cow::Borrowed("b"), JsonValue::Number("42"));
    inner.insert(Cow::Borrowed("c"), JsonValue::Boolean(true));
    inner.insert(Cow::Borrowed("d"), JsonValue::Object(nested_obj.clone()));
    inner.insert(Cow::Borrowed("e"), JsonValue::Array(nested_arr.clone()));
    inner.insert(Cow::Borrowed("f"), JsonValue::Null);
    let mut obj = JsonObject::new(inner);

    assert_eq!(obj.take_number("b"), Some("42"));
    assert_keys(&obj, &["a", "c", "d", "e", "f"]);
    assert_eq!(obj.take_number("b"), None);
    assert_keys(&obj, &["a", "c", "d", "e", "f"]);

    assert_eq!(obj.take_object("d"), Some(nested_obj));
    assert_keys(&obj, &["a", "c", "e", "f"]);

    assert_eq!(obj.take_string("a"), Some(Cow::Borrowed("hello")));
    assert_keys(&obj, &["c", "e", "f"]);

    assert_eq!(obj.take_array("e"), Some(nested_arr));
    assert_keys(&obj, &["c", "f"]);

    assert_eq!(obj.take_boolean("c"), Some(true));
    assert_keys(&obj, &["f"]);

    assert_eq!(obj.take("f"), Some(JsonValue::Null));
    assert_keys(&obj, &[]);
    assert!(obj.is_empty());
  }

  #[test]
  fn it_should_implement_eq() {
    fn assert_eq_trait<T: Eq>() {}
    assert_eq_trait::<JsonValue<'_>>();
    assert_eq_trait::<JsonObject<'_>>();
    assert_eq_trait::<JsonArray<'_>>();

    let arr_a = JsonArray::new(vec![
      JsonValue::String(Cow::Borrowed("hi")),
      JsonValue::Number("42"),
      JsonValue::Boolean(true),
      JsonValue::Null,
    ]);
    let arr_b = JsonArray::new(vec![
      JsonValue::String(Cow::Owned("hi".to_string())),
      JsonValue::Number("42"),
      JsonValue::Boolean(true),
      JsonValue::Null,
    ]);
    assert_eq!(arr_a, arr_b);
    assert_ne!(arr_a, JsonArray::new(vec![JsonValue::Null]));

    let mut inner_a = Map::default();
    inner_a.insert(Cow::Borrowed("arr"), JsonValue::Array(arr_a));
    let obj_a = JsonObject::new(inner_a);

    let mut inner_b = Map::default();
    inner_b.insert(Cow::Owned("arr".to_string()), JsonValue::Array(arr_b));
    let obj_b = JsonObject::new(inner_b);

    assert_eq!(obj_a, obj_b);
    assert_eq!(JsonValue::Object(obj_a), JsonValue::Object(obj_b));
    assert_ne!(JsonValue::Null, JsonValue::Boolean(false));
  }

  fn assert_keys(obj: &JsonObject<'_>, expected: &[&str]) {
    assert_eq!(obj.len(), expected.len());
    #[cfg(feature = "preserve_order")]
    {
      let keys: Vec<Cow<'_, str>> = obj.clone().into_iter().map(|(k, _)| k).collect();
      assert_eq!(keys, expected);
    }
    #[cfg(not(feature = "preserve_order"))]
    for key in expected {
      assert!(obj.get(key).is_some(), "expected key `{key}` to exist");
    }
  }
}
