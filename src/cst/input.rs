/// API user provided value for inserts and replaces.
#[derive(Debug, Clone)]
pub enum CstInputValue {
  Null,
  Bool(bool),
  Number(String),
  String(String),
  Array(Vec<CstInputValue>),
  Object(Vec<(String, CstInputValue)>),
}

impl CstInputValue {
  pub(crate) fn force_multiline(&self) -> bool {
    match self {
      CstInputValue::Null | CstInputValue::Bool(_) | CstInputValue::Number(_) | CstInputValue::String(_) => false,
      CstInputValue::Array(v) => v.iter().any(|v| v.is_object_or_array_with_elements()),
      CstInputValue::Object(v) => !v.is_empty(),
    }
  }

  fn is_object_or_array_with_elements(&self) -> bool {
    match self {
      CstInputValue::Null | CstInputValue::Bool(_) | CstInputValue::Number(_) | CstInputValue::String(_) => false,
      CstInputValue::Array(v) => !v.is_empty(),
      CstInputValue::Object(v) => !v.is_empty(),
    }
  }
}

impl From<bool> for CstInputValue {
  fn from(b: bool) -> Self {
    CstInputValue::Bool(b)
  }
}

impl From<&str> for CstInputValue {
  fn from(s: &str) -> Self {
    CstInputValue::String(s.to_string())
  }
}

impl From<String> for CstInputValue {
  fn from(s: String) -> Self {
    CstInputValue::String(s)
  }
}

impl From<f64> for CstInputValue {
  fn from(n: f64) -> Self {
    // format infinities as JSON5 "Infinity"/"-Infinity" instead of Rust's "inf"/"-inf"
    let text = if n.is_infinite() {
      if n.is_sign_negative() {
        "-Infinity".to_string()
      } else {
        "Infinity".to_string()
      }
    } else {
      n.to_string()
    };
    CstInputValue::Number(text)
  }
}

impl From<usize> for CstInputValue {
  fn from(n: usize) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl From<isize> for CstInputValue {
  fn from(n: isize) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl From<u64> for CstInputValue {
  fn from(n: u64) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl From<i64> for CstInputValue {
  fn from(n: i64) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl From<u32> for CstInputValue {
  fn from(n: u32) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl From<i32> for CstInputValue {
  fn from(n: i32) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl<T> From<Vec<T>> for CstInputValue
where
  T: Into<CstInputValue>,
{
  fn from(vec: Vec<T>) -> Self {
    CstInputValue::Array(vec.into_iter().map(Into::into).collect())
  }
}

impl From<Vec<(String, CstInputValue)>> for CstInputValue {
  fn from(obj: Vec<(String, CstInputValue)>) -> Self {
    CstInputValue::Object(obj)
  }
}

#[macro_export]
macro_rules! json {
  (null) => {
    $crate::cst::CstInputValue::Null
  };

  ([]) => {
    $crate::cst::CstInputValue::Array(::std::vec::Vec::new())
  };

  ([ $($tt:tt)+ ]) => {
    $crate::json!(@array [] $($tt)+)
  };

  ({}) => {
    $crate::cst::CstInputValue::Object(::std::vec::Vec::new())
  };

  ({ $($tt:tt)+ }) => {
    $crate::json!(@object [] $($tt)+)
  };

  ($other:expr) => {
    <$crate::cst::CstInputValue as ::std::convert::From<_>>::from($other)
  };

  // internal tt-muncher arms to avoid exposing a second public macro
  (@array [$($elems:expr,)*]) => {
    $crate::cst::CstInputValue::Array(::std::vec![$($elems),*])
  };

  (@array [$($elems:expr,)*] null $(, $($rest:tt)*)?) => {
    $crate::json!(@array [$($elems,)* $crate::cst::CstInputValue::Null,] $($($rest)*)?)
  };

  (@array [$($elems:expr,)*] [ $($arr:tt)* ] $(, $($rest:tt)*)?) => {
    $crate::json!(@array [$($elems,)* $crate::json!([ $($arr)* ]),] $($($rest)*)?)
  };

  (@array [$($elems:expr,)*] { $($obj:tt)* } $(, $($rest:tt)*)?) => {
    $crate::json!(@array [$($elems,)* $crate::json!({ $($obj)* }),] $($($rest)*)?)
  };

  (@array [$($elems:expr,)*] $next:expr $(, $($rest:tt)*)?) => {
    $crate::json!(
      @array
      [$($elems,)* <$crate::cst::CstInputValue as ::std::convert::From<_>>::from($next),]
      $($($rest)*)?
    )
  };

  (@object [$($entries:expr,)*]) => {
    $crate::cst::CstInputValue::Object(::std::vec![$($entries),*])
  };

  (@object [$($entries:expr,)*] $key:tt : null $(, $($rest:tt)*)?) => {
    $crate::json!(
      @object
      [$($entries,)* (::std::string::ToString::to_string(&$crate::json!(@key $key)), $crate::cst::CstInputValue::Null),]
      $($($rest)*)?
    )
  };

  (@object [$($entries:expr,)*] $key:tt : [ $($arr:tt)* ] $(, $($rest:tt)*)?) => {
    $crate::json!(
      @object
      [$($entries,)* (::std::string::ToString::to_string(&$crate::json!(@key $key)), $crate::json!([ $($arr)* ])),]
      $($($rest)*)?
    )
  };

  (@object [$($entries:expr,)*] $key:tt : { $($obj:tt)* } $(, $($rest:tt)*)?) => {
    $crate::json!(
      @object
      [$($entries,)* (::std::string::ToString::to_string(&$crate::json!(@key $key)), $crate::json!({ $($obj)* })),]
      $($($rest)*)?
    )
  };

  (@object [$($entries:expr,)*] $key:tt : $value:expr $(, $($rest:tt)*)?) => {
    $crate::json!(
      @object
      [
        $($entries,)*
        (
          ::std::string::ToString::to_string(&$crate::json!(@key $key)),
          <$crate::cst::CstInputValue as ::std::convert::From<_>>::from($value)
        ),
      ]
      $($($rest)*)?
    )
  };

  (@key ($key:expr)) => {
    $key
  };

  (@key $key:ident) => {
    ::std::stringify!($key)
  };

  (@key $key:expr) => {
    $key
  };
}

#[cfg(test)]
mod test {
  use pretty_assertions::assert_eq;

  use crate::ParseOptions;
  use crate::cst::CstInputValue;
  use crate::cst::CstRootNode;

  #[test]
  fn from_f64_non_finite_and_signed_zero() {
    assert!(matches!(
      CstInputValue::from(f64::INFINITY),
      CstInputValue::Number(ref s) if s == "Infinity"
    ));
    assert!(matches!(
      CstInputValue::from(f64::NEG_INFINITY),
      CstInputValue::Number(ref s) if s == "-Infinity"
    ));
    assert!(matches!(
      CstInputValue::from(f64::NAN),
      CstInputValue::Number(ref s) if s == "NaN"
    ));
    assert!(matches!(
      CstInputValue::from(-f64::NAN),
      CstInputValue::Number(ref s) if s == "NaN"
    ));
    assert!(matches!(
      CstInputValue::from(-0.0_f64),
      CstInputValue::Number(ref s) if s == "-0"
    ));
    assert!(matches!(
      CstInputValue::from(0.0_f64),
      CstInputValue::Number(ref s) if s == "0"
    ));

    let rendered = render_input(crate::json!([
      f64::INFINITY,
      f64::NEG_INFINITY,
      f64::NAN,
      -0.0_f64,
      -2.5_f64,
    ]));
    assert_eq!(rendered, "[Infinity, -Infinity, NaN, -0, -2.5]\n");

    let reparsed = CstRootNode::parse(&rendered, &ParseOptions::default()).unwrap();
    assert_eq!(reparsed.to_string(), rendered);
    let elems: Vec<String> = reparsed
      .array_value()
      .unwrap()
      .elements()
      .into_iter()
      .map(|n| n.as_number_lit().unwrap().to_string())
      .collect();
    assert_eq!(elems, vec!["Infinity", "-Infinity", "NaN", "-0", "-2.5"]);
  }

  #[test]
  fn json_macro_negative_literals_and_expressions() {
    assert_eq!(render_input(crate::json!(null)), "null\n");
    assert_eq!(render_input(crate::json!([])), "[]\n");
    assert_eq!(render_input(crate::json!({})), "{}\n");
    assert_eq!(render_input(crate::json!(-1)), "-1\n");
    assert_eq!(render_input(crate::json!(-2.5)), "-2.5\n");
    assert_eq!(render_input(crate::json!([-1, -2.5])), "[-1, -2.5]\n");
    assert_eq!(render_input(crate::json!([1, 2,])), "[1, 2]\n");
    assert_eq!(render_input(crate::json!([null,])), "[null]\n");
    assert_eq!(render_input(crate::json!([[],])), "[[]]\n");
    assert_eq!(render_input(crate::json!([{},])), "[{}]\n");
    assert_eq!(render_input(crate::json!([1 + 2, -(3 + 4)])), "[3, -7]\n");
    assert_eq!(render_input(crate::json!({ a: -1 })), "{\n  \"a\": -1\n}\n");
    assert_eq!(render_input(crate::json!({ a: null })), "{\n  \"a\": null\n}\n");
    assert_eq!(render_input(crate::json!({ a: null, })), "{\n  \"a\": null\n}\n");
    assert_eq!(render_input(crate::json!({ a: [1, -2] })), "{\n  \"a\": [1, -2]\n}\n");
    assert_eq!(render_input(crate::json!({ a: [], })), "{\n  \"a\": []\n}\n");
    assert_eq!(render_input(crate::json!({ a: {}, })), "{\n  \"a\": {}\n}\n");
    assert_eq!(
      render_input(crate::json!({ null: null, true: false, false: true })),
      "{\n  \"null\": null,\n  \"true\": false,\n  \"false\": true\n}\n"
    );

    let rendered = render_input(crate::json!([-1, -2.5, null, [true], { a: -3 }]));
    assert_eq!(
      rendered,
      "[\n  -1,\n  -2.5,\n  null,\n  [true],\n  {\n    \"a\": -3\n  }\n]\n"
    );

    let rendered = render_input(crate::json!({
      a: -1,
      "b": -2.5,
      c: null,
      d: [1, -2],
      e: { f: 3 },
    }));
    assert_eq!(
      rendered,
      "{\n  \"a\": -1,\n  \"b\": -2.5,\n  \"c\": null,\n  \"d\": [1, -2],\n  \"e\": {\n    \"f\": 3\n  }\n}\n"
    );
  }

  #[test]
  fn json_macro_dynamic_keys_and_complex_expressions() {
    let key = String::from("dyn");
    let null = 10;
    let rendered = render_input(crate::json!({
      (key): [1, 2].len(),
      (format!("k_{}", 2)): null + 1,
      arr: [[10, 20][1], null + 2],
    }));
    // verify `key` is borrowed rather than moved
    assert_eq!(key, "dyn");
    assert_eq!(rendered, "{\n  \"dyn\": 2,\n  \"k_2\": 11,\n  \"arr\": [20, 12]\n}\n");
  }

  fn render_input(value: CstInputValue) -> String {
    let root = CstRootNode::parse("", &ParseOptions::default()).unwrap();
    root.set_value(value);
    root.to_string()
  }
}
