#![feature(test)]

extern crate test;

use jsonc_parser::CollectOptions;
use jsonc_parser::CommentCollectionStrategy;
use jsonc_parser::parse_to_ast;
use jsonc_parser::parse_to_value;
use std::fs::read_to_string;
use test::Bencher;

#[bench]
fn citm_catalog_json_large_ast(b: &mut Bencher) {
  bench_ast(b, &get_citm_catalog_json_large());
}

#[bench]
fn citm_catalog_json_large_value(b: &mut Bencher) {
  bench_value(b, &get_citm_catalog_json_large());
}

#[bench]
#[cfg(feature = "serde")]
fn citm_catalog_json_large_serde(b: &mut Bencher) {
  bench_serde(b, &get_citm_catalog_json_large());
}

#[bench]
#[cfg(feature = "serde")]
fn citm_catalog_json_large_serde_value(b: &mut Bencher) {
  bench_serde_value(b, &get_citm_catalog_json_large());
}

#[bench]
fn key_heavy_json_value(b: &mut Bencher) {
  bench_value(b, &get_key_heavy_json());
}

// struct deserialization matches keys against static field names, so borrowed
// keys avoid the per-property allocation entirely (unlike a serde_json::Value
// target, whose Map must own its keys regardless)
#[bench]
#[cfg(feature = "serde")]
fn key_heavy_json_serde_struct(b: &mut Bencher) {
  #[derive(serde::Deserialize)]
  #[allow(dead_code)]
  struct Item {
    id: u32,
    name: String,
    kind: String,
    enabled: bool,
    count: u32,
    tag: String,
  }
  let json = get_key_heavy_json();
  b.iter(|| jsonc_parser::parse_to_serde_value::<Vec<Item>>(&json, &Default::default()).unwrap());
}

#[bench]
fn tsconfig_json_ast(b: &mut Bencher) {
  bench_ast(b, &get_tsconfig_json());
}

#[bench]
fn tsconfig_json_ast_with_comments(b: &mut Bencher) {
  bench_ast_with_comments(b, &get_tsconfig_json());
}

#[bench]
fn comment_heavy_jsonc_ast_with_comments(b: &mut Bencher) {
  bench_ast_with_comments(b, &get_comment_heavy_jsonc());
}

#[bench]
fn comment_heavy_jsonc_ast_with_comments_and_lookups(b: &mut Bencher) {
  use jsonc_parser::common::Ranged;

  let json = get_comment_heavy_jsonc();
  let collect_options = CollectOptions {
    comments: CommentCollectionStrategy::Separate,
    tokens: true,
  };
  b.iter(|| {
    let result = parse_to_ast(&json, &collect_options, &Default::default()).unwrap();
    let comments = result.comments.as_ref().unwrap();
    let obj = result.value.as_ref().unwrap().as_object().unwrap();
    let mut count = 0usize;
    for prop in &obj.properties {
      // hits (`prop.start()`, `prop.end()`) and misses (`prop.name.end()`, `prop.value.start()`)
      for pos in [prop.start(), prop.name.end(), prop.value.start(), prop.end()] {
        if let Some(c) = comments.get(pos) {
          count += c.len();
        }
      }
    }
    test::black_box(count);
    result
  });
}

#[bench]
fn comment_heavy_jsonc_comment_map_lookups(b: &mut Bencher) {
  use jsonc_parser::common::Ranged;

  let json = get_comment_heavy_jsonc();
  let collect_options = CollectOptions {
    comments: CommentCollectionStrategy::Separate,
    tokens: true,
  };
  let result = parse_to_ast(&json, &collect_options, &Default::default()).unwrap();
  let comments = result.comments.as_ref().unwrap();
  let obj = result.value.as_ref().unwrap().as_object().unwrap();
  let positions: Vec<usize> = obj
    .properties
    .iter()
    .flat_map(|prop| [prop.start(), prop.name.end(), prop.value.start(), prop.end()])
    .collect();
  b.iter(|| {
    let mut count = 0usize;
    for &pos in &positions {
      if let Some(c) = comments.get(pos) {
        count += c.len();
      }
    }
    test::black_box(count)
  });
}

#[bench]
fn tsconfig_json_value(b: &mut Bencher) {
  bench_value(b, &get_tsconfig_json());
}

#[bench]
#[cfg(feature = "serde")]
fn tsconfig_json_serde_value(b: &mut Bencher) {
  bench_serde_value(b, &get_tsconfig_json());
}

#[bench]
fn package_json_ast(b: &mut Bencher) {
  bench_ast(b, &get_package_json());
}

#[bench]
fn package_json_value(b: &mut Bencher) {
  bench_value(b, &get_package_json());
}

#[bench]
#[cfg(feature = "serde")]
fn package_json_serde_value(b: &mut Bencher) {
  bench_serde_value(b, &get_package_json());
}

#[bench]
#[cfg(feature = "cst")]
fn cst_parse_package_json(b: &mut Bencher) {
  let json = get_package_json();
  b.iter(|| jsonc_parser::cst::CstRootNode::parse(&json, &Default::default()).unwrap());
}

#[bench]
#[cfg(feature = "cst")]
fn cst_parse_citm_catalog(b: &mut Bencher) {
  let json = get_citm_catalog_json();
  b.iter(|| jsonc_parser::cst::CstRootNode::parse(&json, &Default::default()).unwrap());
}

#[bench]
#[cfg(feature = "cst")]
fn cst_object_get_package_json(b: &mut Bencher) {
  let json = get_package_json();
  let root = jsonc_parser::cst::CstRootNode::parse(&json, &Default::default()).unwrap();
  let obj = root.object_value().unwrap();
  let deps = obj.object_value("devDependencies").unwrap();
  b.iter(|| {
    test::black_box(deps.get("typescript"));
    test::black_box(deps.get("missing-key"));
    test::black_box(deps.get("eslint"));
  });
}

#[bench]
#[cfg(feature = "cst")]
fn cst_append_200_props(b: &mut Bencher) {
  let keys: Vec<String> = (0..200).map(|i| format!("key_{i}")).collect();
  b.iter(|| {
    let root = jsonc_parser::cst::CstRootNode::parse("{\n  \"init\": 0\n}", &Default::default()).unwrap();
    let obj = root.object_value().unwrap();
    for (i, k) in keys.iter().enumerate() {
      obj.append(k, (i as i64).into());
    }
    root
  });
}

#[bench]
#[cfg(feature = "cst")]
fn cst_append_200_props_minified(b: &mut Bencher) {
  let keys: Vec<String> = (0..200).map(|i| format!("key_{i}")).collect();
  b.iter(|| {
    let root = jsonc_parser::cst::CstRootNode::parse("{}", &Default::default()).unwrap();
    let obj = root.object_value().unwrap();
    for (i, k) in keys.iter().enumerate() {
      obj.append(k, (i as i64).into());
    }
    root
  });
}

#[bench]
#[cfg(feature = "cst")]
fn cst_remove_50_props(b: &mut Bencher) {
  let mut json = String::from("{\n");
  for i in 0..100 {
    if i > 0 {
      json.push_str(",\n");
    }
    json.push_str(&format!("  \"key_{i}\": {i}"));
  }
  json.push_str("\n}");
  let keys: Vec<String> = (0..50).map(|i| format!("key_{}", i * 2)).collect();
  b.iter(|| {
    let root = jsonc_parser::cst::CstRootNode::parse(&json, &Default::default()).unwrap();
    let obj = root.object_value().unwrap();
    for k in &keys {
      obj.get(k).unwrap().remove();
    }
    root
  });
}

#[bench]
#[cfg(feature = "cst")]
fn cst_sort_package_json_deps(b: &mut Bencher) {
  let json = get_package_json();
  b.iter(|| {
    let root = jsonc_parser::cst::CstRootNode::parse(&json, &Default::default()).unwrap();
    let deps = root.object_value().unwrap().object_value("devDependencies").unwrap();
    deps.sort_properties().by_key(|p| p.decoded_name());
    root
  });
}

#[bench]
#[cfg(feature = "cst")]
fn cst_set_trailing_commas_package_json(b: &mut Bencher) {
  let json = get_package_json();
  b.iter(|| {
    let root = jsonc_parser::cst::CstRootNode::parse(&json, &Default::default()).unwrap();
    root.set_trailing_commas(jsonc_parser::cst::TrailingCommaMode::IfMultiline);
    root.set_trailing_commas(jsonc_parser::cst::TrailingCommaMode::Never);
    root
  });
}

#[bench]
#[cfg(feature = "cst")]
fn cst_to_string_citm(b: &mut Bencher) {
  let json = get_citm_catalog_json();
  let root = jsonc_parser::cst::CstRootNode::parse(&json, &Default::default()).unwrap();
  b.iter(|| root.to_string());
}

#[bench]
#[cfg(all(feature = "cst", feature = "serde_json"))]
fn cst_to_serde_value_citm(b: &mut Bencher) {
  let json = get_citm_catalog_json();
  let root = jsonc_parser::cst::CstRootNode::parse(&json, &Default::default()).unwrap();
  b.iter(|| root.to_serde_value().unwrap());
}

// bench helpers

fn bench_ast(b: &mut Bencher, json_text: &str) {
  b.iter(|| parse_to_ast(json_text, &Default::default(), &Default::default()).unwrap());
}

fn bench_ast_with_comments(b: &mut Bencher, json_text: &str) {
  let collect_options = CollectOptions {
    comments: CommentCollectionStrategy::Separate,
    tokens: true,
  };
  b.iter(|| parse_to_ast(json_text, &collect_options, &Default::default()).unwrap());
}

fn bench_value(b: &mut Bencher, json_text: &str) {
  b.iter(|| parse_to_value(json_text, &Default::default()).unwrap());
}

#[cfg(feature = "serde")]
fn bench_serde(b: &mut Bencher, json_text: &str) {
  b.iter(|| serde_json::from_str::<serde_json::Value>(json_text).unwrap());
}

#[cfg(feature = "serde")]
fn bench_serde_value(b: &mut Bencher, json_text: &str) {
  b.iter(|| jsonc_parser::parse_to_serde_value::<serde_json::Value>(json_text, &Default::default()).unwrap());
}

// data

fn get_citm_catalog_json_large() -> String {
  create_json_array_of_object(&get_citm_catalog_json(), 6)
}

fn get_citm_catalog_json() -> String {
  // from https://github.com/serde-rs/json-benchmark/blob/master/data/citm_catalog.json
  read_to_string("benches/data/citm_catalog.json").unwrap()
}

fn get_key_heavy_json() -> String {
  // array of many small objects with short distinct string keys, to stress
  // per-property object-key allocation on the value-building path
  let mut result = String::new();
  result.push('[');
  for i in 0..20_000 {
    if i > 0 {
      result.push(',');
    }
    result.push_str(r#"{"id":1,"name":"abc","kind":"widget","enabled":true,"count":42,"tag":"x"}"#);
  }
  result.push(']');
  result
}

fn get_tsconfig_json() -> String {
  read_to_string("benches/data/tsconfig.json").unwrap()
}

fn get_comment_heavy_jsonc() -> String {
  let mut result = String::from("{\n");
  for i in 0..2_000 {
    if i > 0 {
      result.push_str(",\n");
    }
    result.push_str(&format!(
      "  // leading comment {i}\n  \"key_{i}\": {i} /* inline comment {i} */"
    ));
  }
  result.push_str("\n}\n");
  result
}

fn get_package_json() -> String {
  read_to_string("benches/data/package.txt").unwrap()
}

fn create_json_array_of_object(text: &str, length: usize) -> String {
  let mut result = String::new();
  result.push_str("[");
  for i in 0..length {
    if i > 0 {
      result.push_str(",");
    }
    result.push_str(text);
  }
  result.push_str("]");
  result
}
