use std::borrow::Cow;

/// API user provided value for inserts and replaces.
#[derive(Debug, Clone, PartialEq, Eq)]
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

impl From<&String> for CstInputValue {
  fn from(s: &String) -> Self {
    CstInputValue::String(s.clone())
  }
}

impl From<Cow<'_, str>> for CstInputValue {
  fn from(s: Cow<'_, str>) -> Self {
    CstInputValue::String(s.into_owned())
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

impl From<f32> for CstInputValue {
  fn from(n: f32) -> Self {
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

impl From<u128> for CstInputValue {
  fn from(n: u128) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl From<i128> for CstInputValue {
  fn from(n: i128) -> Self {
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

impl From<u16> for CstInputValue {
  fn from(n: u16) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl From<i16> for CstInputValue {
  fn from(n: i16) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl From<u8> for CstInputValue {
  fn from(n: u8) -> Self {
    CstInputValue::Number(n.to_string())
  }
}

impl From<i8> for CstInputValue {
  fn from(n: i8) -> Self {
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

/// Constructs a [`CstInputValue`](crate::cst::CstInputValue) for inserting or replacing values in a CST.
///
/// Supports JSON-like literals (`null`, booleans, numbers, strings, arrays, and objects) as well
/// as arbitrary Rust expressions whose types implement `Into<CstInputValue>`. Object keys can be
/// string literals (`"key"`), bare identifiers (`key`), raw identifiers (`r#type`, with the `r#`
/// prefix stripped), bare `_`, or dynamic expressions wrapped in parentheses (`(expr)`).
///
/// Requires the `cst` cargo feature.
///
/// # Example
///
/// ```
/// use jsonc_parser::ParseOptions;
/// use jsonc_parser::cst::CstRootNode;
/// use jsonc_parser::json;
///
/// let json_text = r#"{
///   "a": 1
/// }"#;
/// let root = CstRootNode::parse(json_text, &ParseOptions::default()).unwrap();
/// let obj = root.object_value().unwrap();
/// let dynamic_key = "extra";
/// obj.append(
///   "b",
///   json!({
///     r#type: "module",
///     "items": [1, 2.5, true, null],
///     (dynamic_key): "value",
///   }),
/// );
///
/// assert_eq!(
///   root.to_string(),
///   r#"{
///   "a": 1,
///   "b": {
///     "type": "module",
///     "items": [1, 2.5, true, null],
///     "extra": "value"
///   }
/// }"#,
/// );
/// ```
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
    ::std::convert::Into::<$crate::cst::CstInputValue>::into($other)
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
      [$($elems,)* ::std::convert::Into::<$crate::cst::CstInputValue>::into($next),]
      $($($rest)*)?
    )
  };

  (@object [$($entries:expr,)*]) => {
    $crate::cst::CstInputValue::Object(::std::vec![$($entries),*])
  };

  (@object [$($entries:expr,)*] $key:tt : null $(, $($rest:tt)*)?) => {
    $crate::json!(
      @object
      [$($entries,)* ($crate::json!(@key_string $key), $crate::cst::CstInputValue::Null),]
      $($($rest)*)?
    )
  };

  (@object [$($entries:expr,)*] $key:tt : [ $($arr:tt)* ] $(, $($rest:tt)*)?) => {
    $crate::json!(
      @object
      [$($entries,)* ($crate::json!(@key_string $key), $crate::json!([ $($arr)* ])),]
      $($($rest)*)?
    )
  };

  (@object [$($entries:expr,)*] $key:tt : { $($obj:tt)* } $(, $($rest:tt)*)?) => {
    $crate::json!(
      @object
      [$($entries,)* ($crate::json!(@key_string $key), $crate::json!({ $($obj)* })),]
      $($($rest)*)?
    )
  };

  (@object [$($entries:expr,)*] $key:tt : $value:expr $(, $($rest:tt)*)?) => {
    $crate::json!(
      @object
      [
        $($entries,)*
        (
          $crate::json!(@key_string $key),
          ::std::convert::Into::<$crate::cst::CstInputValue>::into($value)
        ),
      ]
      $($($rest)*)?
    )
  };

  (@key_string ($key:expr)) => {
    ::std::string::ToString::to_string(&($key))
  };

  (@key_string $key:ident) => {{
    let key = ::std::stringify!($key);
    ::std::string::String::from(key.strip_prefix("r#").unwrap_or(key))
  }};

  // match bare `_` before `$key:expr` so it produces `"_"` instead of a placeholder expression
  (@key_string _) => {
    ::std::string::String::from("_")
  };

  (@key_string $key:expr) => {
    ::std::string::ToString::to_string(&($key))
  };
}

#[cfg(test)]
mod test {
  use std::borrow::Cow;

  use pretty_assertions::assert_eq;

  use crate::ParseOptions;
  use crate::cst::CstInputValue;
  use crate::cst::CstRootNode;

  #[test]
  fn cst_input_value_partial_eq_and_eq() {
    fn assert_eq_trait<T: PartialEq + Eq>() {}
    assert_eq_trait::<CstInputValue>();

    assert_eq!(CstInputValue::Null, CstInputValue::Null);
    assert_ne!(CstInputValue::Null, CstInputValue::Bool(false));
    assert_eq!(CstInputValue::Bool(true), CstInputValue::Bool(true));
    assert_ne!(CstInputValue::Bool(true), CstInputValue::Bool(false));
    assert_eq!(
      CstInputValue::Number("1".to_string()),
      CstInputValue::Number("1".to_string())
    );
    assert_ne!(
      CstInputValue::Number("1".to_string()),
      CstInputValue::String("1".to_string())
    );
    assert_eq!(CstInputValue::from(f64::NAN), CstInputValue::from(f32::NAN));

    let nested = crate::json!({
      a: [1, true, null, "hi"],
      b: { c: 2.5 },
    });
    let expected = CstInputValue::Object(vec![
      (
        "a".to_string(),
        CstInputValue::Array(vec![
          CstInputValue::Number("1".to_string()),
          CstInputValue::Bool(true),
          CstInputValue::Null,
          CstInputValue::String("hi".to_string()),
        ]),
      ),
      (
        "b".to_string(),
        CstInputValue::Object(vec![("c".to_string(), CstInputValue::Number("2.5".to_string()))]),
      ),
    ]);
    assert_eq!(nested, expected);
    assert_ne!(crate::json!({ a: 1, b: 2 }), crate::json!({ b: 2, a: 1 }));
    assert_ne!(crate::json!([1, 2]), crate::json!([2, 1]));
  }

  #[test]
  fn from_f32_non_finite_and_signed_zero() {
    assert_eq!(
      CstInputValue::from(f32::INFINITY),
      CstInputValue::Number("Infinity".to_string())
    );
    assert_eq!(
      CstInputValue::from(f32::NEG_INFINITY),
      CstInputValue::Number("-Infinity".to_string())
    );
    assert_eq!(CstInputValue::from(f32::NAN), CstInputValue::Number("NaN".to_string()));
    assert_eq!(CstInputValue::from(-f32::NAN), CstInputValue::Number("NaN".to_string()));
    assert_eq!(CstInputValue::from(-0.0_f32), CstInputValue::Number("-0".to_string()));
    assert_eq!(CstInputValue::from(0.0_f32), CstInputValue::Number("0".to_string()));
    assert_eq!(CstInputValue::from(0.1_f32), CstInputValue::Number("0.1".to_string()));
    assert_eq!(CstInputValue::from(-2.5_f32), CstInputValue::Number("-2.5".to_string()));

    let rendered = render_input(crate::json!([
      f32::INFINITY,
      f32::NEG_INFINITY,
      f32::NAN,
      -0.0_f32,
      0.1_f32,
      -2.5_f32,
    ]));
    assert_eq!(rendered, "[Infinity, -Infinity, NaN, -0, 0.1, -2.5]\n");

    let reparsed = CstRootNode::parse(&rendered, &ParseOptions::default()).unwrap();
    assert_eq!(reparsed.to_string(), rendered);
    let elems: Vec<String> = reparsed
      .array_value()
      .unwrap()
      .elements()
      .into_iter()
      .map(|n| n.as_number_lit().unwrap().to_string())
      .collect();
    assert_eq!(elems, vec!["Infinity", "-Infinity", "NaN", "-0", "0.1", "-2.5"]);
  }

  #[test]
  fn from_integer_and_string_impls() {
    assert_eq!(CstInputValue::from(i8::MIN), CstInputValue::Number("-128".to_string()));
    assert_eq!(CstInputValue::from(i8::MAX), CstInputValue::Number("127".to_string()));
    assert_eq!(CstInputValue::from(u8::MIN), CstInputValue::Number("0".to_string()));
    assert_eq!(CstInputValue::from(u8::MAX), CstInputValue::Number("255".to_string()));
    assert_eq!(
      CstInputValue::from(i16::MIN),
      CstInputValue::Number("-32768".to_string())
    );
    assert_eq!(
      CstInputValue::from(i16::MAX),
      CstInputValue::Number("32767".to_string())
    );
    assert_eq!(CstInputValue::from(u16::MIN), CstInputValue::Number("0".to_string()));
    assert_eq!(
      CstInputValue::from(u16::MAX),
      CstInputValue::Number("65535".to_string())
    );
    assert_eq!(
      CstInputValue::from(i128::MIN),
      CstInputValue::Number("-170141183460469231731687303715884105728".to_string())
    );
    assert_eq!(
      CstInputValue::from(i128::MAX),
      CstInputValue::Number("170141183460469231731687303715884105727".to_string())
    );
    assert_eq!(CstInputValue::from(u128::MIN), CstInputValue::Number("0".to_string()));
    assert_eq!(
      CstInputValue::from(u128::MAX),
      CstInputValue::Number("340282366920938463463374607431768211455".to_string())
    );

    let owned = String::from("hello");
    assert_eq!(CstInputValue::from(&owned), CstInputValue::String("hello".to_string()));
    assert_eq!(crate::json!(&owned), CstInputValue::String("hello".to_string()));
    assert_eq!(owned, "hello");

    assert_eq!(
      CstInputValue::from(Cow::Borrowed("borrowed")),
      CstInputValue::String("borrowed".to_string())
    );
    assert_eq!(
      CstInputValue::from(Cow::Owned(String::from("owned"))),
      CstInputValue::String("owned".to_string())
    );
    assert_eq!(
      crate::json!([Cow::Borrowed("a"), Cow::Owned(String::from("b")), &owned]),
      CstInputValue::Array(vec![
        CstInputValue::String("a".to_string()),
        CstInputValue::String("b".to_string()),
        CstInputValue::String("hello".to_string()),
      ])
    );

    let rendered = render_input(crate::json!({
      min128: i128::MIN,
      max128: u128::MAX,
      str_ref: &owned,
      cow_b: Cow::Borrowed("borrowed"),
      cow_o: Cow::Owned(String::from("owned")),
    }));
    assert_eq!(
      rendered,
      "{\n  \"min128\": -170141183460469231731687303715884105728,\n  \"max128\": 340282366920938463463374607431768211455,\n  \"str_ref\": \"hello\",\n  \"cow_b\": \"borrowed\",\n  \"cow_o\": \"owned\"\n}\n"
    );
  }

  #[test]
  fn unsuffixed_literals_have_no_inference_ambiguity() {
    assert_eq!(crate::json!(1), CstInputValue::Number("1".to_string()));
    assert_eq!(crate::json!(-1), CstInputValue::Number("-1".to_string()));
    assert_eq!(crate::json!(1.5), CstInputValue::Number("1.5".to_string()));
    assert_eq!(crate::json!(-1.5), CstInputValue::Number("-1.5".to_string()));
    assert_eq!(CstInputValue::from(1), CstInputValue::Number("1".to_string()));
    assert_eq!(CstInputValue::from(1.5), CstInputValue::Number("1.5".to_string()));

    let int_into: CstInputValue = 1.into();
    let float_into: CstInputValue = 1.5.into();
    assert_eq!(int_into, CstInputValue::Number("1".to_string()));
    assert_eq!(float_into, CstInputValue::Number("1.5".to_string()));

    assert_eq!(
      CstInputValue::from(vec![1, 2]),
      CstInputValue::Array(vec![
        CstInputValue::Number("1".to_string()),
        CstInputValue::Number("2".to_string()),
      ])
    );
    assert_eq!(
      CstInputValue::from(vec![1.5, 2.5]),
      CstInputValue::Array(vec![
        CstInputValue::Number("1.5".to_string()),
        CstInputValue::Number("2.5".to_string()),
      ])
    );
    assert_eq!(
      render_input(crate::json!([1, 1.5, { a: 1, b: 1.5 }])),
      "[\n  1,\n  1.5,\n  {\n    \"a\": 1,\n    \"b\": 1.5\n  }\n]\n"
    );
  }

  #[test]
  fn json_macro_raw_identifier_keys() {
    let literal_raw = "r#type";
    let value = crate::json!({
      r#type: "module",
      r#match: 1,
      r#fn: null,
      r#let: [1, 2],
      r#struct: { r#async: true },
      r#plain: "ok",
      "r#type": "literal",
      (literal_raw): "dynamic",
    });
    assert_eq!(
      value,
      CstInputValue::Object(vec![
        ("type".to_string(), CstInputValue::String("module".to_string())),
        ("match".to_string(), CstInputValue::Number("1".to_string())),
        ("fn".to_string(), CstInputValue::Null),
        (
          "let".to_string(),
          CstInputValue::Array(vec![
            CstInputValue::Number("1".to_string()),
            CstInputValue::Number("2".to_string()),
          ])
        ),
        (
          "struct".to_string(),
          CstInputValue::Object(vec![("async".to_string(), CstInputValue::Bool(true))])
        ),
        ("plain".to_string(), CstInputValue::String("ok".to_string())),
        ("r#type".to_string(), CstInputValue::String("literal".to_string())),
        ("r#type".to_string(), CstInputValue::String("dynamic".to_string())),
      ])
    );
    assert_eq!(
      render_input(crate::json!({ r#type: "module", r#match: 1, r#fn: null })),
      "{\n  \"type\": \"module\",\n  \"match\": 1,\n  \"fn\": null\n}\n"
    );
  }

  #[test]
  fn json_macro_bare_underscore_key() {
    assert_eq!(
      crate::json!({ _: 1 }),
      CstInputValue::Object(vec![("_".to_string(), CstInputValue::Number("1".to_string()))])
    );
    assert_eq!(
      crate::json!({ _: null }),
      CstInputValue::Object(vec![("_".to_string(), CstInputValue::Null)])
    );
    assert_eq!(
      crate::json!({ _: [1, 2] }),
      CstInputValue::Object(vec![(
        "_".to_string(),
        CstInputValue::Array(vec![
          CstInputValue::Number("1".to_string()),
          CstInputValue::Number("2".to_string()),
        ])
      )])
    );
    assert_eq!(
      crate::json!({ _: { _: true }, _a: 2 }),
      CstInputValue::Object(vec![
        (
          "_".to_string(),
          CstInputValue::Object(vec![("_".to_string(), CstInputValue::Bool(true))])
        ),
        ("_a".to_string(), CstInputValue::Number("2".to_string())),
      ])
    );
    assert_eq!(render_input(crate::json!({ _: 1 })), "{\n  \"_\": 1\n}\n");
  }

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

  #[test]
  fn json_macro_accepts_into_cst_input_value() {
    fn wrap_all<T: Into<CstInputValue> + Clone>(val: T) -> (CstInputValue, CstInputValue, CstInputValue) {
      (
        crate::json!(val.clone()),
        crate::json!([val.clone()]),
        crate::json!({ item: val }),
      )
    }

    struct CustomInto(u32);
    impl From<CustomInto> for CstInputValue {
      fn from(v: CustomInto) -> Self {
        CstInputValue::Number(v.0.to_string())
      }
    }

    let (direct, arr, obj) = wrap_all(7u8);
    assert_eq!(direct, CstInputValue::Number("7".to_string()));
    assert_eq!(arr, CstInputValue::Array(vec![CstInputValue::Number("7".to_string())]));
    assert_eq!(
      obj,
      CstInputValue::Object(vec![("item".to_string(), CstInputValue::Number("7".to_string()))])
    );

    assert_eq!(
      crate::json!({ a: CustomInto(1), b: [CustomInto(2)] }),
      CstInputValue::Object(vec![
        ("a".to_string(), CstInputValue::Number("1".to_string())),
        (
          "b".to_string(),
          CstInputValue::Array(vec![CstInputValue::Number("2".to_string())])
        ),
      ])
    );
  }

  fn render_input(value: CstInputValue) -> String {
    let root = CstRootNode::parse("", &ParseOptions::default()).unwrap();
    root.set_value(value);
    root.to_string()
  }
}
