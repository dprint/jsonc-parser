//! CST for manipulating JSONC.
//!
//! Requires the `cst` cargo feature.
//!
//! Unlike the AST, this keeps every comment and every piece of whitespace, so a document can be
//! edited and written back out with everything the author wrote still in place.
//!
//! # Example
//!
//! ```
//! use jsonc_parser::cst::CstRootNode;
//! use jsonc_parser::ParseOptions;
//! use jsonc_parser::json;
//!
//! let json_text = r#"{
//!   // comment
//!   "data": 123
//! }"#;
//!
//! let root = CstRootNode::parse(json_text, &ParseOptions::default()).unwrap();
//! let root_obj = root.object_value_or_set();
//!
//! root_obj.get("data").unwrap().set_value(json!({
//!   "nested": true
//! }));
//! root_obj.append("new_key", json!([456, 789, false]));
//!
//! assert_eq!(root.to_string(), r#"{
//!   // comment
//!   "data": {
//!     "nested": true
//!   },
//!   "new_key": [456, 789, false]
//! }"#);
//! ```
//!

use std::borrow::Cow;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::fmt::Debug;
use std::fmt::Display;
use std::fmt::Write;
use std::ops::Range;
use std::rc::Rc;

use crate::ParseOptions;
use crate::errors::ParseError;
use crate::errors::ParseErrorKind;
use crate::scanner::Scanner;
use crate::scanner::ScannerOptions;
use crate::string::ParseStringErrorKind;
use crate::tokens::Token;

mod input;

pub use input::*;

macro_rules! add_root_node_method {
  () => {
    /// Gets the root node.
    ///
    /// Returns `None` if this node has become disconnected from
    /// the tree by being removed.
    pub fn root_node(&self) -> Option<CstRootNode> {
      let arena_ref = self.arena();
      let arena = arena_ref.borrow();
      if arena.is_connected_to_root(self.id()) {
        Some(CstRootNode(Rc::clone(arena_ref)))
      } else {
        None
      }
    }
  };
}

macro_rules! add_parent_info_methods {
  () => {
    /// Parent of the node.
    ///
    /// Returns `None` if this node has become disconnected from
    /// the tree by being removed.
    pub fn parent(&self) -> Option<CstContainerNode> {
      let arena_ref = self.arena();
      let arena = arena_ref.borrow();
      let parent_info = arena.parent_info(self.id())?;
      Some(arena.container_node(arena_ref, parent_info.parent))
    }

    /// An iterator of ancestors of this node.
    pub fn ancestors(&self) -> impl Iterator<Item = CstContainerNode> {
      AncestorIterator::new(self.clone().into())
    }

    /// Current child index of the node within the children of the
    /// parent node.
    pub fn child_index(&self) -> usize {
      self
        .arena()
        .borrow()
        .parent_info(self.id())
        .map(|p| p.child_index)
        .unwrap_or(0)
    }

    /// Node that comes before this one that shares the same parent.
    pub fn previous_sibling(&self) -> Option<CstNode> {
      let arena_ref = self.arena();
      let arena = arena_ref.borrow();
      let parent_info = arena.parent_info(self.id())?;
      if parent_info.child_index == 0 {
        return None;
      }
      let prev_id = *arena.children(parent_info.parent).get(parent_info.child_index - 1)?;
      Some(arena.node(arena_ref, prev_id))
    }

    /// Siblings coming before this node. This does not
    /// include cousins.
    pub fn previous_siblings(&self) -> impl Iterator<Item = CstNode> {
      PreviousSiblingIterator::new(self.clone().into())
    }

    /// Node that comes after this one that shares the same parent.
    pub fn next_sibling(&self) -> Option<CstNode> {
      let arena_ref = self.arena();
      let arena = arena_ref.borrow();
      let parent_info = arena.parent_info(self.id())?;
      let next_id = *arena.children(parent_info.parent).get(parent_info.child_index + 1)?;
      Some(arena.node(arena_ref, next_id))
    }

    /// Siblings coming after this node. This does not
    /// include cousins.
    pub fn next_siblings(&self) -> impl Iterator<Item = CstNode> {
      NextSiblingIterator::new(self.clone().into())
    }

    /// Returns the indentation text if it can be determined.
    pub fn indent_text(&self) -> Option<String> {
      self.arena().borrow().indent_text_cow(self.id()).map(Cow::into_owned)
    }

    /// Whether a blank line separates this node, and the comments written above it, from
    /// whatever came before them.
    pub fn has_blank_line_before(&self) -> bool {
      self.arena().borrow().has_blank_line_before(self.id())
    }

    /// Gets the trailing comma token of the node, if it exists.
    pub fn trailing_comma(&self) -> Option<CstToken> {
      let arena_ref = self.arena();
      let arena = arena_ref.borrow();
      let comma_id = arena.find_trailing_comma_id(self.id())?;
      Some(CstToken(NodeHandle::new(arena_ref, comma_id)))
    }

    /// Infers if the node or appropriate ancestor uses trailing commas.
    pub fn uses_trailing_commas(&self) -> bool {
      self.arena().borrow().uses_trailing_commas(self.id())
    }
  };
}

macro_rules! impl_node_handle_traits {
  ($node_name:ident) => {
    impl $node_name {
      fn arena(&self) -> &ArenaRef {
        &self.0.arena
      }

      fn id(&self) -> NodeId {
        self.0.id
      }
    }

    impl Debug for $node_name {
      fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt_handle_debug(&self.0.arena, self.0.id, stringify!($node_name), f)
      }
    }

    impl Display for $node_name {
      fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.arena.borrow().fmt_node(self.0.id, f)
      }
    }
  };
}

macro_rules! impl_from_leaf_or_container {
  ($node_name:ident, $variant:ident, $leaf_or_container:ident, $leaf_or_container_variant:ident) => {
    impl From<$node_name> for CstNode {
      fn from(value: $node_name) -> Self {
        CstNode::$leaf_or_container_variant($leaf_or_container::$variant(value))
      }
    }

    impl From<$node_name> for $leaf_or_container {
      fn from(value: $node_name) -> Self {
        $leaf_or_container::$variant(value)
      }
    }
  };
}

macro_rules! impl_container_methods {
  ($node_name:ident, $variant:ident) => {
    impl_from_leaf_or_container!($node_name, $variant, CstContainerNode, Container);

    impl $node_name {
      add_parent_info_methods!();

      /// Children of the current node.
      pub fn children(&self) -> Vec<CstNode> {
        let arena_ref = self.arena();
        let arena = arena_ref.borrow();
        arena
          .children(self.id())
          .iter()
          .map(|&id| arena.node(arena_ref, id))
          .collect()
      }

      /// Children of the current node excluding comments, whitespace, newlines, and tokens.
      pub fn children_exclude_trivia_and_tokens(&self) -> Vec<CstNode> {
        let arena_ref = self.arena();
        let arena = arena_ref.borrow();
        arena
          .children(self.id())
          .iter()
          .copied()
          .filter(|&id| !arena.is_trivia(id) && !arena.is_token(id))
          .map(|id| arena.node(arena_ref, id))
          .collect()
      }

      /// Gets the child at the specified index.
      pub fn child_at_index(&self, index: usize) -> Option<CstNode> {
        let arena_ref = self.arena();
        let arena = arena_ref.borrow();
        arena
          .children(self.id())
          .get(index)
          .map(|&id| arena.node(arena_ref, id))
      }
    }
  };
}

macro_rules! impl_leaf_methods {
  ($node_name:ident, $variant:ident) => {
    impl_from_leaf_or_container!($node_name, $variant, CstLeafNode, Leaf);
    impl_node_handle_traits!($node_name);

    impl $node_name {
      add_parent_info_methods!();
      add_root_node_method!();
    }
  };
}

/// All the different kinds of nodes that can appear in the CST.
#[derive(Debug, Clone)]
pub enum CstNode {
  Container(CstContainerNode),
  Leaf(CstLeafNode),
}

impl CstNode {
  add_parent_info_methods!();

  /// Gets the root node.
  ///
  /// Returns `None` if this node has become disconnected from
  /// the tree by being removed.
  pub fn root_node(&self) -> Option<CstRootNode> {
    match self {
      CstNode::Container(node) => node.root_node(),
      CstNode::Leaf(node) => node.root_node(),
    }
  }

  /// Gets if this node is comments, whitespace, or newlines.
  pub fn is_trivia(&self) -> bool {
    match self {
      CstNode::Leaf(leaf) => match leaf {
        CstLeafNode::BooleanLit(_)
        | CstLeafNode::NullKeyword(_)
        | CstLeafNode::NumberLit(_)
        | CstLeafNode::StringLit(_)
        | CstLeafNode::Token(_)
        | CstLeafNode::WordLit(_) => false,
        CstLeafNode::Whitespace(_) | CstLeafNode::Newline(_) | CstLeafNode::Comment(_) => true,
      },
      CstNode::Container(_) => false,
    }
  }

  /// Comments that come before this one on the same line.
  pub fn leading_comments_same_line(&self) -> impl Iterator<Item = CstComment> {
    let arena_ref = self.arena();
    let arena = arena_ref.borrow();
    let mut comments = Vec::new();
    if let Some(parent_info) = arena.parent_info(self.id()) {
      let children = arena.children(parent_info.parent);
      for &prev_id in children[..parent_info.child_index].iter().rev() {
        match arena.nodes[prev_id.idx()].data {
          NodeData::Whitespace(_) => {}
          NodeData::Comment(_) if !arena.is_multiline_comment(prev_id) => {
            comments.push(CstComment(NodeHandle::new(arena_ref, prev_id)));
          }
          _ => break,
        }
      }
    }
    comments.into_iter()
  }

  /// Comments that come after this one on the same line.
  ///
  /// Only returns owned trailing comments on the same line and not if owned by the next node.
  pub fn trailing_comments_same_line(&self) -> impl Iterator<Item = CstComment> {
    let arena_ref = self.arena();
    let arena = arena_ref.borrow();
    let mut comments = Vec::new();
    if let Some(parent_info) = arena.parent_info(self.id()) {
      let children = arena.children(parent_info.parent);
      let mut idx = parent_info.child_index + 1;
      while idx < children.len() {
        let sibling_id = children[idx];
        match arena.nodes[sibling_id.idx()].data {
          NodeData::Whitespace(_) => {
            idx += 1;
          }
          NodeData::Newline(_) => break,
          NodeData::Comment(_) => {
            if arena.is_multiline_comment(sibling_id) {
              // earlier single-line comments precede the embedded newline, while this comment is
              // owned only if nothing non-trivia shares its closing line
              let mut has_following_non_trivia = false;
              for &rest_id in &children[idx + 1..] {
                match arena.nodes[rest_id.idx()].data {
                  NodeData::Whitespace(_) => {}
                  NodeData::Newline(_) => break,
                  NodeData::Comment(_) => {
                    if arena.is_multiline_comment(rest_id) {
                      break;
                    }
                  }
                  _ => {
                    has_following_non_trivia = true;
                    break;
                  }
                }
              }
              if !has_following_non_trivia {
                comments.push(CstComment(NodeHandle::new(arena_ref, sibling_id)));
              }
              break;
            }
            comments.push(CstComment(NodeHandle::new(arena_ref, sibling_id)));
            idx += 1;
          }
          _ => {
            comments.clear();
            break;
          }
        }
      }
    }

    comments.into_iter()
  }

  /// If this node is a newline.
  pub fn is_newline(&self) -> bool {
    matches!(self, CstNode::Leaf(CstLeafNode::Newline(_)))
  }

  /// If this node is a comma.
  pub fn is_comma(&self) -> bool {
    match self {
      CstNode::Leaf(CstLeafNode::Token(t)) => t.value() == ',',
      _ => false,
    }
  }

  /// If this node is a comment.
  pub fn is_comment(&self) -> bool {
    matches!(self, CstNode::Leaf(CstLeafNode::Comment(_)))
  }

  /// If this node is a token.
  pub fn is_token(&self) -> bool {
    matches!(self, CstNode::Leaf(CstLeafNode::Token(_)))
  }

  /// If this node is whitespace.
  pub fn is_whitespace(&self) -> bool {
    matches!(self, CstNode::Leaf(CstLeafNode::Whitespace(_)))
  }

  /// Token char of the node if it's a token.
  pub fn token_char(&self) -> Option<char> {
    match self {
      CstNode::Leaf(CstLeafNode::Token(token)) => Some(token.value()),
      _ => None,
    }
  }

  /// Children of this node.
  pub fn children(&self) -> Vec<CstNode> {
    match self {
      CstNode::Container(n) => n.children(),
      CstNode::Leaf(_) => Vec::new(),
    }
  }

  /// Children of the current node excluding comments, whitespace, newlines, and tokens.
  pub fn children_exclude_trivia_and_tokens(&self) -> Vec<CstNode> {
    match self {
      CstNode::Container(n) => n.children_exclude_trivia_and_tokens(),
      CstNode::Leaf(_) => Vec::new(),
    }
  }

  /// Child at the specified index.
  pub fn child_at_index(&self, index: usize) -> Option<CstNode> {
    match self {
      CstNode::Container(n) => n.child_at_index(index),
      CstNode::Leaf(_) => None,
    }
  }

  /// Gets the array element index of this node if its parent is an array.
  ///
  /// Returns `None` when the parent is not an array.
  pub fn element_index(&self) -> Option<usize> {
    let arena = self.arena().borrow();
    let parent_info = arena.parent_info(self.id())?;
    if !matches!(arena.nodes[parent_info.parent.idx()].data, NodeData::Array(_)) {
      return None;
    }
    arena
      .children(parent_info.parent)
      .iter()
      .filter(|&&child_id| arena.is_element(child_id))
      .position(|&child_id| child_id == self.id())
  }

  /// Node if it's the root node.
  pub fn as_root_node(&self) -> Option<CstRootNode> {
    match self {
      CstNode::Container(CstContainerNode::Root(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's an object.
  pub fn as_object(&self) -> Option<CstObject> {
    match self {
      // doesn't return a reference so this is easier to use
      CstNode::Container(CstContainerNode::Object(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's an array.
  pub fn as_array(&self) -> Option<CstArray> {
    match self {
      CstNode::Container(CstContainerNode::Array(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's an object property.
  pub fn as_object_prop(&self) -> Option<CstObjectProp> {
    match self {
      CstNode::Container(CstContainerNode::ObjectProp(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's a boolean literal.
  pub fn as_boolean_lit(&self) -> Option<CstBooleanLit> {
    match self {
      CstNode::Leaf(CstLeafNode::BooleanLit(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's a null keyword.
  pub fn as_null_keyword(&self) -> Option<CstNullKeyword> {
    match self {
      CstNode::Leaf(CstLeafNode::NullKeyword(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's a number literal.
  pub fn as_number_lit(&self) -> Option<CstNumberLit> {
    match self {
      CstNode::Leaf(CstLeafNode::NumberLit(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's a string literal.
  pub fn as_string_lit(&self) -> Option<CstStringLit> {
    match self {
      CstNode::Leaf(CstLeafNode::StringLit(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's a word literal.
  pub fn as_word_lit(&self) -> Option<CstWordLit> {
    match self {
      CstNode::Leaf(CstLeafNode::WordLit(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's a token.
  pub fn as_token(&self) -> Option<CstToken> {
    match self {
      CstNode::Leaf(CstLeafNode::Token(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's a newline.
  pub fn as_newline(&self) -> Option<CstNewline> {
    match self {
      CstNode::Leaf(CstLeafNode::Newline(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's whitespace.
  pub fn as_whitespace(&self) -> Option<CstWhitespace> {
    match self {
      CstNode::Leaf(CstLeafNode::Whitespace(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's a comment.
  pub fn as_comment(&self) -> Option<CstComment> {
    match self {
      CstNode::Leaf(CstLeafNode::Comment(node)) => Some(node.clone()),
      _ => None,
    }
  }

  /// Removes the node from the JSON.
  ///
  /// Note: Removing certain nodes may cause syntax errors.
  pub fn remove(self) {
    match self {
      CstNode::Container(n) => n.remove(),
      CstNode::Leaf(n) => n.remove(),
    }
  }

  fn arena(&self) -> &ArenaRef {
    match self {
      CstNode::Container(node) => node.arena(),
      CstNode::Leaf(node) => node.arena(),
    }
  }

  fn id(&self) -> NodeId {
    match self {
      CstNode::Container(node) => node.id(),
      CstNode::Leaf(node) => node.id(),
    }
  }

  /// Removes the node from the tree without making adjustments to any siblings.
  fn remove_raw(self) {
    let mut arena = self.arena().borrow_mut();
    let Some(parent_info) = arena.parent_info(self.id()) else {
      return; // already removed
    };
    arena.remove_child_set_no_parent(parent_info.parent, parent_info.child_index);
  }

  /// Converts a CST node to a `serde_json::Value`.
  ///
  /// This method extracts the actual value from the CST node, ignoring
  /// trivia (comments, whitespace, etc.).
  ///
  /// Returns `None` if the node is trivia or cannot be converted to a value.
  ///
  /// Requires the `serde_json` feature.
  ///
  /// # Example
  ///
  /// ```
  /// use jsonc_parser::cst::CstRootNode;
  /// use jsonc_parser::ParseOptions;
  ///
  /// let json_text = r#"{ "test": 5 } // comment"#;
  /// let root = CstRootNode::parse(json_text, &ParseOptions::default()).unwrap();
  ///
  /// if let Some(value_node) = root.value() {
  ///   let json_value = value_node.to_serde_value().unwrap();
  ///   println!("{}", json_value);
  /// }
  /// ```
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    self.arena().borrow().to_serde_value(self.id())
  }
}

impl Display for CstNode {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.arena().borrow().fmt_node(self.id(), f)
  }
}

#[derive(Default, Debug, Clone)]
struct StyleInfo {
  pub uses_trailing_commas: bool,
  pub newline_kind: CstNewlineKind,
}

/// Enumeration of a node that has children.
#[derive(Debug, Clone)]
pub enum CstContainerNode {
  Root(CstRootNode),
  Array(CstArray),
  Object(CstObject),
  ObjectProp(CstObjectProp),
}

impl CstContainerNode {
  add_parent_info_methods!();

  /// Gets the root node.
  ///
  /// Returns `None` if this node has become disconnected from
  /// the tree by being removed.
  pub fn root_node(&self) -> Option<CstRootNode> {
    match self {
      CstContainerNode::Root(node) => Some(node.clone()),
      CstContainerNode::Array(node) => node.root_node(),
      CstContainerNode::Object(node) => node.root_node(),
      CstContainerNode::ObjectProp(node) => node.root_node(),
    }
  }

  /// If this is the root node.
  pub fn is_root(&self) -> bool {
    matches!(self, CstContainerNode::Root(_))
  }

  /// If this is an array node.
  pub fn is_array(&self) -> bool {
    matches!(self, CstContainerNode::Array(_))
  }

  /// If this is an object node.
  pub fn is_object(&self) -> bool {
    matches!(self, CstContainerNode::Object(_))
  }

  /// If this is an object property node.
  pub fn is_object_prop(&self) -> bool {
    matches!(self, CstContainerNode::ObjectProp(_))
  }

  /// Node if it's the root node.
  pub fn as_root(&self) -> Option<CstRootNode> {
    match self {
      CstContainerNode::Root(node) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's an array.
  pub fn as_array(&self) -> Option<CstArray> {
    match self {
      CstContainerNode::Array(node) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's an object.
  pub fn as_object(&self) -> Option<CstObject> {
    match self {
      CstContainerNode::Object(node) => Some(node.clone()),
      _ => None,
    }
  }

  /// Node if it's an object property.
  pub fn as_object_prop(&self) -> Option<CstObjectProp> {
    match self {
      CstContainerNode::ObjectProp(node) => Some(node.clone()),
      _ => None,
    }
  }

  /// Children of the node.
  pub fn children(&self) -> Vec<CstNode> {
    match self {
      CstContainerNode::Root(n) => n.children(),
      CstContainerNode::Object(n) => n.children(),
      CstContainerNode::ObjectProp(n) => n.children(),
      CstContainerNode::Array(n) => n.children(),
    }
  }

  /// Children of the current node excluding comments, whitespace, newlines, and tokens.
  pub fn children_exclude_trivia_and_tokens(&self) -> Vec<CstNode> {
    match self {
      CstContainerNode::Root(n) => n.children_exclude_trivia_and_tokens(),
      CstContainerNode::Object(n) => n.children_exclude_trivia_and_tokens(),
      CstContainerNode::ObjectProp(n) => n.children_exclude_trivia_and_tokens(),
      CstContainerNode::Array(n) => n.children_exclude_trivia_and_tokens(),
    }
  }

  /// Child at the specified index.
  pub fn child_at_index(&self, index: usize) -> Option<CstNode> {
    match self {
      CstContainerNode::Root(node) => node.child_at_index(index),
      CstContainerNode::Object(node) => node.child_at_index(index),
      CstContainerNode::ObjectProp(node) => node.child_at_index(index),
      CstContainerNode::Array(node) => node.child_at_index(index),
    }
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    match self {
      CstContainerNode::Root(n) => n.clear_children(),
      CstContainerNode::Object(n) => n.remove(),
      CstContainerNode::ObjectProp(n) => n.remove(),
      CstContainerNode::Array(n) => n.remove(),
    }
  }

  fn arena(&self) -> &ArenaRef {
    match self {
      CstContainerNode::Root(node) => node.arena(),
      CstContainerNode::Object(node) => node.arena(),
      CstContainerNode::ObjectProp(node) => node.arena(),
      CstContainerNode::Array(node) => node.arena(),
    }
  }

  fn id(&self) -> NodeId {
    match self {
      CstContainerNode::Root(node) => node.id(),
      CstContainerNode::Object(node) => node.id(),
      CstContainerNode::ObjectProp(node) => node.id(),
      CstContainerNode::Array(node) => node.id(),
    }
  }

  #[cfg(test)]
  fn raw_append_child(&self, child: CstNode) {
    self.raw_insert_child(None, child);
  }

  #[cfg(test)]
  fn raw_insert_child(&self, index: Option<&mut usize>, child: CstNode) {
    debug_assert!(Rc::ptr_eq(self.arena(), child.arena()));
    self.arena().borrow_mut().insert_child(self.id(), index, child.id());
  }

  /// Converts a CST container node to a `serde_json::Value`.
  ///
  /// Returns `None` if the node cannot be converted to a value.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    self.arena().borrow().to_serde_value(self.id())
  }
}

impl From<CstContainerNode> for CstNode {
  fn from(value: CstContainerNode) -> Self {
    CstNode::Container(value)
  }
}

impl Display for CstContainerNode {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.arena().borrow().fmt_node(self.id(), f)
  }
}

/// Enumeration of a node that has no children.
#[derive(Debug, Clone)]
pub enum CstLeafNode {
  BooleanLit(CstBooleanLit),
  NullKeyword(CstNullKeyword),
  NumberLit(CstNumberLit),
  StringLit(CstStringLit),
  WordLit(CstWordLit),
  Token(CstToken),
  Whitespace(CstWhitespace),
  Newline(CstNewline),
  Comment(CstComment),
}

impl CstLeafNode {
  add_parent_info_methods!();
  add_root_node_method!();

  /// Removes the node from the JSON.
  pub fn remove(self) {
    match self {
      CstLeafNode::BooleanLit(n) => n.remove(),
      CstLeafNode::NullKeyword(n) => n.remove(),
      CstLeafNode::NumberLit(n) => n.remove(),
      CstLeafNode::StringLit(n) => n.remove(),
      CstLeafNode::WordLit(n) => n.remove(),
      CstLeafNode::Token(n) => n.remove(),
      CstLeafNode::Whitespace(n) => n.remove(),
      CstLeafNode::Newline(n) => n.remove(),
      CstLeafNode::Comment(n) => n.remove(),
    }
  }

  fn arena(&self) -> &ArenaRef {
    match self {
      CstLeafNode::BooleanLit(node) => node.arena(),
      CstLeafNode::NullKeyword(node) => node.arena(),
      CstLeafNode::NumberLit(node) => node.arena(),
      CstLeafNode::StringLit(node) => node.arena(),
      CstLeafNode::WordLit(node) => node.arena(),
      CstLeafNode::Token(node) => node.arena(),
      CstLeafNode::Whitespace(node) => node.arena(),
      CstLeafNode::Newline(node) => node.arena(),
      CstLeafNode::Comment(node) => node.arena(),
    }
  }

  fn id(&self) -> NodeId {
    match self {
      CstLeafNode::BooleanLit(node) => node.id(),
      CstLeafNode::NullKeyword(node) => node.id(),
      CstLeafNode::NumberLit(node) => node.id(),
      CstLeafNode::StringLit(node) => node.id(),
      CstLeafNode::WordLit(node) => node.id(),
      CstLeafNode::Token(node) => node.id(),
      CstLeafNode::Whitespace(node) => node.id(),
      CstLeafNode::Newline(node) => node.id(),
      CstLeafNode::Comment(node) => node.id(),
    }
  }

  /// Converts a CST leaf node to a `serde_json::Value`.
  ///
  /// Returns `None` if the node is trivia or cannot be converted to a value.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    match self {
      CstLeafNode::BooleanLit(node) => node.to_serde_value(),
      CstLeafNode::NullKeyword(node) => node.to_serde_value(),
      CstLeafNode::NumberLit(node) => node.to_serde_value(),
      CstLeafNode::StringLit(node) => node.to_serde_value(),
      CstLeafNode::WordLit(_)
      | CstLeafNode::Token(_)
      | CstLeafNode::Whitespace(_)
      | CstLeafNode::Newline(_)
      | CstLeafNode::Comment(_) => None,
    }
  }
}

impl Display for CstLeafNode {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.arena().borrow().fmt_node(self.id(), f)
  }
}

impl From<CstLeafNode> for CstNode {
  fn from(value: CstLeafNode) -> Self {
    CstNode::Leaf(value)
  }
}

/// Mode to use for trailing commas.
#[derive(Default, Debug, Clone, Copy)]
pub enum TrailingCommaMode {
  /// Never use trailing commas.
  #[default]
  Never,
  /// Use trailing commas when the object is on multiple lines.
  IfMultiline,
}

/// Root node in the file.
///
/// The root node contains one value, whitespace, and comments.
#[derive(Clone)]
pub struct CstRootNode(ArenaRef);

impl_container_methods!(CstRootNode, Root);

impl CstRootNode {
  /// Parses the text into a CST.
  ///
  /// Every node handle keeps the underlying CST alive, so child nodes remain valid
  /// even after the root node is dropped.
  ///
  /// ```
  /// use jsonc_parser::cst::CstRootNode;
  /// use jsonc_parser::ParseOptions;
  /// use jsonc_parser::json;
  ///
  /// let json_text = r#"{
  ///   // comment
  ///   "data": 123
  /// }"#;
  ///
  /// let root = CstRootNode::parse(json_text, &ParseOptions::default()).unwrap();
  /// let root_obj = root.object_value_or_set();
  ///
  /// root_obj.get("data").unwrap().set_value(json!({
  ///   "nested": true
  /// }));
  /// root_obj.append("new_key", json!([456, 789, false]));
  ///
  /// assert_eq!(root.to_string(), r#"{
  ///   // comment
  ///   "data": {
  ///     "nested": true
  ///   },
  ///   "new_key": [456, 789, false]
  /// }"#);
  /// ```
  pub fn parse(text: &str, parse_options: &ParseOptions) -> Result<Self, ParseError> {
    CstParser::new(text, parse_options).parse()
  }

  /// Computes the single indentation text of the file.
  pub fn single_indent_text(&self) -> Option<String> {
    self.0.borrow().single_indent_text()
  }

  /// Newline kind used within the JSON text.
  pub fn newline_kind(&self) -> CstNewlineKind {
    self.0.borrow().newline_kind()
  }

  /// Gets the root value found in the file.
  pub fn value(&self) -> Option<CstNode> {
    let arena = self.0.borrow();
    arena.root_value_id().map(|id| arena.node(&self.0, id))
  }

  /// Sets potentially replacing the root value found in the JSON document.
  pub fn set_value(&self, root_value: CstInputValue) {
    self.0.borrow_mut().set_root_value(root_value);
  }

  /// Gets the root value if its an object.
  pub fn object_value(&self) -> Option<CstObject> {
    self.value()?.as_object()
  }

  /// Gets or creates the root value as an object, returns `Some` if successful
  /// or `None` if the root value already exists and is not an object.
  ///
  /// Note: Use `.object_value_or_set()` to overwrite the root value when
  /// it's not an object.
  pub fn object_value_or_create(&self) -> Option<CstObject> {
    match self.value() {
      Some(CstNode::Container(CstContainerNode::Object(node))) => Some(node),
      Some(_) => None,
      None => {
        self.set_value(CstInputValue::Object(Vec::new()));
        self.object_value()
      }
    }
  }

  /// Gets the root value if it's an object or sets the root value as an object.
  ///
  /// Note: Use `.object_value_or_create()` to not overwrite the root value
  /// when it's not an object.
  pub fn object_value_or_set(&self) -> CstObject {
    match self.value() {
      Some(CstNode::Container(CstContainerNode::Object(node))) => node,
      _ => {
        self.set_value(CstInputValue::Object(Vec::new()));
        self.object_value().unwrap()
      }
    }
  }

  /// Gets the value if its an array.
  pub fn array_value(&self) -> Option<CstArray> {
    self.value()?.as_array()
  }

  /// Gets or creates the root value as an array, returns `Some` if successful
  /// or `None` if the root value already exists and is not an array.
  ///
  /// Note: Use `.array_value_or_set()` to overwrite the root value when
  /// it's not an array.
  pub fn array_value_or_create(&self) -> Option<CstArray> {
    match self.value() {
      Some(CstNode::Container(CstContainerNode::Array(node))) => Some(node),
      Some(_) => None,
      None => {
        self.set_value(CstInputValue::Array(Vec::new()));
        self.array_value()
      }
    }
  }

  /// Gets the root value if it's an array or sets the root value as an array.
  ///
  /// Note: Use `.array_value_or_create()` to not overwrite the root value
  /// when it's not an array.
  pub fn array_value_or_set(&self) -> CstArray {
    match self.value() {
      Some(CstNode::Container(CstContainerNode::Array(node))) => node,
      _ => {
        self.set_value(CstInputValue::Array(Vec::new()));
        self.array_value().unwrap()
      }
    }
  }

  /// Sets trailing commas on this document's root container and all its descendants according to `mode`.
  ///
  /// Note: This does not cause future values to use trailing commas.
  /// That will always be determined based on whether the file uses
  /// trailing commas or not, so it's probably best to do this last.
  pub fn set_trailing_commas(&self, mode: TrailingCommaMode) {
    let mut arena = self.0.borrow_mut();
    if let Some(value_id) = arena.root_value_id()
      && arena.is_container(value_id)
    {
      arena.set_trailing_commas(mode, value_id);
    }
  }

  /// Clears all the children from the root node making it empty.
  pub fn clear_children(&self) {
    self.0.borrow_mut().clear_children(ROOT_NODE_ID);
  }

  /// Converts the root CST node to a `serde_json::Value`.
  ///
  /// Returns `None` if the root has no value node.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    self.0.borrow().to_serde_value(ROOT_NODE_ID)
  }

  fn arena(&self) -> &ArenaRef {
    &self.0
  }

  fn id(&self) -> NodeId {
    ROOT_NODE_ID
  }
}

impl Debug for CstRootNode {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    fmt_handle_debug(&self.0, ROOT_NODE_ID, "CstRootNode", f)
  }
}

impl Display for CstRootNode {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.0.borrow().fmt_node(ROOT_NODE_ID, f)
  }
}

/// Text surrounded in double or single quotes (ex. `"my string"`, `'my string'`).
#[derive(Clone)]
pub struct CstStringLit(NodeHandle);

impl_leaf_methods!(CstStringLit, StringLit);

impl CstStringLit {
  /// Sets the raw value of the string INCLUDING SURROUNDING QUOTES.
  pub fn set_raw_value(&self, value: String) {
    self.0.arena.borrow_mut().set_node_text(self.0.id, value);
  }

  /// Gets the raw unescaped value including quotes.
  pub fn raw_value(&self) -> String {
    self.0.arena.borrow().node_text(self.0.id).to_string()
  }

  /// Gets the decoded string value.
  pub fn decoded_value(&self) -> Result<String, ParseStringErrorKind> {
    let arena = self.0.arena.borrow();
    let raw = arena.node_text(self.0.id);
    crate::string::parse_string(raw)
      .map(|value| value.into_owned())
      .map_err(|err| err.kind)
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.0, InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    self.0.arena.borrow_mut().remove_comma_separated(self.0.id);
  }

  /// Converts a CST string literal to a `serde_json::Value`.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    self.decoded_value().ok().map(serde_json::Value::String)
  }
}

/// Property key that is missing quotes (ex. `prop: 4`).
#[derive(Clone)]
pub struct CstWordLit(NodeHandle);

impl_leaf_methods!(CstWordLit, WordLit);

impl CstWordLit {
  #[cfg(test)]
  fn new(arena: &ArenaRef, value: String) -> Self {
    let id = {
      let mut arena = arena.borrow_mut();
      let text = arena.alloc_text(value);
      arena.alloc(NodeData::WordLit(text))
    };
    Self(NodeHandle::new(arena, id))
  }

  /// Sets the raw value of the word literal.
  pub fn set_raw_value(&self, value: String) {
    self.0.arena.borrow_mut().set_node_text(self.0.id, value);
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.0, InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    self.0.arena.borrow_mut().remove_comma_separated(self.0.id);
  }
}

#[derive(Clone)]
pub struct CstNumberLit(NodeHandle);

impl_leaf_methods!(CstNumberLit, NumberLit);

impl CstNumberLit {
  #[cfg(test)]
  fn new(arena: &ArenaRef, value: String) -> Self {
    let id = {
      let mut arena = arena.borrow_mut();
      let text = arena.alloc_text(value);
      arena.alloc(NodeData::NumberLit(text))
    };
    Self(NodeHandle::new(arena, id))
  }

  /// Sets the raw string value of the number literal.
  pub fn set_raw_value(&self, value: String) {
    self.0.arena.borrow_mut().set_node_text(self.0.id, value);
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.0, InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    self.0.arena.borrow_mut().remove_comma_separated(self.0.id);
  }

  /// Converts a CST number literal to a `serde_json::Value`.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    let arena = self.0.arena.borrow();
    let raw = arena.node_text(self.0.id);
    Some(crate::common::number_str_to_serde_value(raw))
  }
}

/// Boolean (`true` or `false`).
#[derive(Clone)]
pub struct CstBooleanLit(NodeHandle);

impl_leaf_methods!(CstBooleanLit, BooleanLit);

impl CstBooleanLit {
  /// Gets the value of the boolean literal.
  pub fn value(&self) -> bool {
    let arena = self.0.arena.borrow();
    match arena.nodes[self.0.id.idx()].data {
      NodeData::BooleanLit(v) => v,
      _ => unreachable!(),
    }
  }

  /// Sets the value of the boolean literal.
  pub fn set_value(&self, value: bool) {
    let mut arena = self.0.arena.borrow_mut();
    match &mut arena.nodes[self.0.id.idx()].data {
      NodeData::BooleanLit(v) => *v = value,
      _ => unreachable!(),
    }
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.0, InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    self.0.arena.borrow_mut().remove_comma_separated(self.0.id);
  }

  /// Converts a CST boolean literal to a `serde_json::Value`.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    Some(serde_json::Value::Bool(self.value()))
  }
}

/// Null keyword (`null`).
#[derive(Clone)]
pub struct CstNullKeyword(NodeHandle);

impl CstNullKeyword {
  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.0, InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    self.0.arena.borrow_mut().remove_comma_separated(self.0.id);
  }

  /// Converts a CST null keyword to a `serde_json::Value`.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    Some(serde_json::Value::Null)
  }
}

impl_leaf_methods!(CstNullKeyword, NullKeyword);

/// Object literal that may contain properties (ex. `{}`, `{ "prop": 4 }`).
#[derive(Clone)]
pub struct CstObject(NodeHandle);

impl_node_handle_traits!(CstObject);
impl_container_methods!(CstObject, Object);

impl CstObject {
  add_root_node_method!();

  fn new_with_tokens(arena: &ArenaRef) -> Self {
    let id = {
      let mut arena = arena.borrow_mut();
      let open = arena.alloc(NodeData::Token('{'));
      let close = arena.alloc(NodeData::Token('}'));
      let id = arena.alloc_container(ContainerKind::Object, vec![open, close]);
      arena.reindex_children_from(id, 0);
      id
    };
    Self(NodeHandle::new(arena, id))
  }

  /// Array property by name.
  ///
  /// Returns `None` if the property doesn't exist or is not an array.
  pub fn array_value(&self, name: &str) -> Option<CstArray> {
    match self.get(name)?.value()? {
      CstNode::Container(CstContainerNode::Array(node)) => Some(node),
      _ => None,
    }
  }

  /// Ensures a property exists with an array value returning the array.
  ///
  /// Returns `None` if the property value exists, but is not an array.
  ///
  /// Note: Use `.array_value_or_set(..)` to overwrite an existing
  /// non-array property value.
  pub fn array_value_or_create(&self, name: &str) -> Option<CstArray> {
    match self.get(name) {
      Some(prop) => match prop.value()? {
        CstNode::Container(CstContainerNode::Array(node)) => Some(node),
        _ => None,
      },
      None => self.append(name, CstInputValue::Array(Vec::new())).array_value(),
    }
  }

  /// Ensures a property exists with an array value returning the array.
  ///
  /// Note: Use `.array_value_or_create(..)` to not overwrite an existing
  /// non-array property value.
  pub fn array_value_or_set(&self, name: &str) -> CstArray {
    match self.get(name) {
      Some(prop) => prop.array_value_or_set(),
      None => self
        .append(name, CstInputValue::Array(Vec::new()))
        .array_value()
        .unwrap(),
    }
  }

  /// Object property by name.
  ///
  /// Returns `None` if the property doesn't exist or is not an object.
  pub fn object_value(&self, name: &str) -> Option<CstObject> {
    match self.get(name)?.value()? {
      CstNode::Container(CstContainerNode::Object(node)) => Some(node),
      _ => None,
    }
  }

  /// Ensures a property exists with an object value returning the object.
  ///
  /// Returns `None` if the property value exists, but is not an object.
  ///
  /// Note: Use `.object_value_or_set(..)` to overwrite an existing
  /// non-object property value.
  pub fn object_value_or_create(&self, name: &str) -> Option<CstObject> {
    match self.get(name) {
      Some(prop) => match prop.value()? {
        CstNode::Container(CstContainerNode::Object(node)) => Some(node),
        _ => None,
      },
      None => self.append(name, CstInputValue::Object(Vec::new())).object_value(),
    }
  }

  /// Ensures a property exists with an object value returning the object.
  ///
  /// Note: Use `.object_value_or_create(..)` to not overwrite an existing
  /// non-object property value.
  pub fn object_value_or_set(&self, name: &str) -> CstObject {
    match self.get(name) {
      Some(prop) => prop.object_value_or_set(),
      None => self
        .append(name, CstInputValue::Object(Vec::new()))
        .object_value()
        .unwrap(),
    }
  }

  /// Property by name.
  ///
  /// Returns `None` if the property doesn't exist.
  pub fn get(&self, name: &str) -> Option<CstObjectProp> {
    let arena = self.0.arena.borrow();
    for &child_id in arena.children(self.0.id) {
      if matches!(arena.nodes[child_id.idx()].data, NodeData::ObjectProp(_)) && arena.prop_has_name(child_id, name) {
        return Some(CstObjectProp(NodeHandle::new(&self.0.arena, child_id)));
      }
    }
    None
  }

  /// Properties of the object.
  pub fn properties(&self) -> Vec<CstObjectProp> {
    let arena = self.0.arena.borrow();
    arena
      .children(self.0.id)
      .iter()
      .copied()
      .filter(|&id| matches!(arena.nodes[id.idx()].data, NodeData::ObjectProp(_)))
      .map(|id| CstObjectProp(NodeHandle::new(&self.0.arena, id)))
      .collect()
  }

  /// Appends a property to the object.
  ///
  /// Returns the inserted object property.
  pub fn append(&self, prop_name: &str, value: CstInputValue) -> CstObjectProp {
    self.insert_or_append(None, prop_name, value)
  }

  /// Inserts a property at the specified index.
  ///
  /// Returns the inserted object property.
  pub fn insert(&self, index: usize, prop_name: &str, value: CstInputValue) -> CstObjectProp {
    self.insert_or_append(Some(index), prop_name, value)
  }

  fn insert_or_append(&self, index: Option<usize>, prop_name: &str, value: CstInputValue) -> CstObjectProp {
    let inserted_id = {
      let mut arena = self.0.arena.borrow_mut();
      // infer before ensure_multiline turns a single-line object into a multiline one without trailing commas
      let uses_trailing_commas = arena.uses_trailing_commas(self.0.id);
      let expanded_to_multiline = arena.ensure_multiline(self.0.id);
      if expanded_to_multiline
        && uses_trailing_commas
        && let Some(last_prop_id) = arena.last_container_item(self.0.id)
        && arena.find_trailing_comma_id(last_prop_id).is_none()
      {
        let mut comma_index = arena.nodes[last_prop_id.idx()].child_index as usize + 1;
        let comma = arena.alloc(NodeData::Token(','));
        arena.insert_child(self.0.id, Some(&mut comma_index), comma);
      }
      arena.insert_or_append_to_container(
        self.0.id,
        index,
        InsertValue::Property(prop_name, value),
        uses_trailing_commas,
      )
    };
    CstObjectProp(NodeHandle::new(&self.0.arena, inserted_id))
  }

  /// Sorts the properties of the object.
  ///
  /// What was written with a property travels with it: the comments and blank lines above it, and
  /// a comment written after it on the same line. Whatever precedes the close brace, and whatever
  /// shares the open brace's line, belongs to no property and stays where it is. Each property
  /// gains or loses a comma to suit its new position, and whether the object ends with a trailing
  /// comma is preserved.
  ///
  /// A blank line under the open brace travels with the property it was written above, and one
  /// that would end up there instead is dropped, since a gap there reads as belonging to the
  /// object. A line comment that would otherwise comment out what now follows it gains a line
  /// break, which can make a single line object span several.
  ///
  /// Nothing moves until [`PropertySort::by`] or [`PropertySort::by_key`] says how to order them.
  ///
  /// # Example
  ///
  /// ```
  /// use jsonc_parser::ParseOptions;
  /// use jsonc_parser::cst::CstRootNode;
  ///
  /// let json_text = r#"{
  ///   "b": 2, // written about b
  ///   // written about a
  ///   "a": 1
  /// }"#;
  ///
  /// let root = CstRootNode::parse(json_text, &ParseOptions::default()).unwrap();
  /// let root_obj = root.object_value().unwrap();
  /// root_obj.sort_properties().by_key(|prop| prop.decoded_name());
  ///
  /// assert_eq!(root.to_string(), r#"{
  ///   // written about a
  ///   "a": 1,
  ///   "b": 2 // written about b
  /// }"#);
  /// ```
  pub fn sort_properties(&self) -> PropertySort<'_> {
    PropertySort {
      object: self,
      options: SortOptions::default(),
    }
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.0, InsertValue::Value(replacement))
  }

  /// Sets trailing commas on this object and all its descendants according to `mode`.
  pub fn set_trailing_commas(&self, mode: TrailingCommaMode) {
    self.0.arena.borrow_mut().set_trailing_commas(mode, self.0.id);
  }

  /// Ensures the object spans multiple lines.
  pub fn ensure_multiline(&self) {
    self.0.arena.borrow_mut().ensure_multiline(self.0.id);
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    self.0.arena.borrow_mut().remove_comma_separated(self.0.id);
  }

  /// Converts a CST object to a `serde_json::Value`.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    self.0.arena.borrow().to_serde_value(self.0.id)
  }
}

/// Property in an object (ex. `"prop": 5`).
#[derive(Clone)]
pub struct CstObjectProp(NodeHandle);

impl_node_handle_traits!(CstObjectProp);
impl_container_methods!(CstObjectProp, ObjectProp);

impl CstObjectProp {
  add_root_node_method!();

  /// Name of the object property.
  ///
  /// Returns `None` if the name doesn't exist.
  pub fn name(&self) -> Option<ObjectPropName> {
    let arena = self.0.arena.borrow();
    let name_id = arena.prop_name_id(self.0.id)?;
    match arena.nodes[name_id.idx()].data {
      NodeData::StringLit(_) => Some(ObjectPropName::String(CstStringLit(NodeHandle::new(
        &self.0.arena,
        name_id,
      )))),
      NodeData::WordLit(_) => Some(ObjectPropName::Word(CstWordLit(NodeHandle::new(
        &self.0.arena,
        name_id,
      )))),
      _ => None,
    }
  }

  /// Name of the object property with any escapes in it resolved.
  ///
  /// Returns `None` if the name doesn't exist or can't be decoded.
  pub fn decoded_name(&self) -> Option<String> {
    self.0.arena.borrow().prop_decoded_name(self.0.id)
  }

  pub fn property_index(&self) -> usize {
    let arena = self.0.arena.borrow();
    let Some(parent_info) = arena.parent_info(self.0.id) else {
      return 0;
    };
    if !matches!(arena.nodes[parent_info.parent.idx()].data, NodeData::Object(_)) {
      return 0;
    }
    arena
      .children(parent_info.parent)
      .iter()
      .filter(|&&child_id| matches!(arena.nodes[child_id.idx()].data, NodeData::ObjectProp(_)))
      .position(|&child_id| child_id == self.0.id)
      .unwrap_or(0)
  }

  pub fn set_value(&self, replacement: CstInputValue) {
    self.0.arena.borrow_mut().set_object_prop_value(self.0.id, replacement);
  }

  /// Value of the object property.
  ///
  /// Returns `None` if the value doesn't exist.
  pub fn value(&self) -> Option<CstNode> {
    let arena = self.0.arena.borrow();
    arena.prop_value_id(self.0.id).map(|id| arena.node(&self.0.arena, id))
  }

  /// Gets the value if its an object.
  pub fn object_value(&self) -> Option<CstObject> {
    self.value()?.as_object()
  }

  /// Gets the value if it's an object or sets the value as an object.
  pub fn object_value_or_set(&self) -> CstObject {
    match self.value() {
      Some(CstNode::Container(CstContainerNode::Object(node))) => node,
      existing => {
        let object = CstObject::new_with_tokens(self.arena());
        self.replace_value_node(existing, object.clone().into());
        object
      }
    }
  }

  /// Gets the value if its an array.
  pub fn array_value(&self) -> Option<CstArray> {
    self.value()?.as_array()
  }

  /// Gets the value if it's an array or sets the value as an array.
  pub fn array_value_or_set(&self) -> CstArray {
    match self.value() {
      Some(CstNode::Container(CstContainerNode::Array(node))) => node,
      existing => {
        let array = CstArray::new_with_tokens(self.arena());
        self.replace_value_node(existing, array.clone().into());
        array
      }
    }
  }

  /// Sibling object property coming before this one.
  pub fn previous_property(&self) -> Option<CstObjectProp> {
    let arena = self.0.arena.borrow();
    let parent_info = arena.parent_info(self.0.id)?;
    let children = arena.children(parent_info.parent);
    for &prev_id in children[..parent_info.child_index].iter().rev() {
      if matches!(arena.nodes[prev_id.idx()].data, NodeData::ObjectProp(_)) {
        return Some(CstObjectProp(NodeHandle::new(&self.0.arena, prev_id)));
      }
    }
    None
  }

  /// Sibling object property coming after this one.
  pub fn next_property(&self) -> Option<CstObjectProp> {
    let arena = self.0.arena.borrow();
    let parent_info = arena.parent_info(self.0.id)?;
    let children = arena.children(parent_info.parent);
    for &next_id in &children[parent_info.child_index + 1..] {
      if matches!(arena.nodes[next_id.idx()].data, NodeData::ObjectProp(_)) {
        return Some(CstObjectProp(NodeHandle::new(&self.0.arena, next_id)));
      }
    }
    None
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, key: &str, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.0, InsertValue::Property(key, replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    self.0.arena.borrow_mut().remove_comma_separated(self.0.id);
  }

  /// Converts a CST object property to a `serde_json::Value`.
  ///
  /// Returns the value of the property, or `None` if it has no value.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    self.0.arena.borrow().to_serde_value(self.0.id)
  }

  fn replace_value_node(&self, existing: Option<CstNode>, replacement: CstNode) {
    debug_assert!(Rc::ptr_eq(&self.0.arena, replacement.arena()));
    let mut arena = self.0.arena.borrow_mut();
    match existing {
      Some(node) => {
        let index = arena.nodes[node.id().idx()].child_index as usize;
        arena.replace_child_at(self.0.id, index, replacement.id());
      }
      None => {
        arena.append_child(self.0.id, replacement.id());
      }
    }
  }
}

/// An object property name that may or may not be in quotes (ex. `"prop"` in `"prop": 5`).
#[derive(Debug, Clone)]
pub enum ObjectPropName {
  String(CstStringLit),
  Word(CstWordLit),
}

impl ObjectPropName {
  add_root_node_method!();
  add_parent_info_methods!();

  /// Object property name if it's a string literal.
  pub fn as_string_lit(&self) -> Option<CstStringLit> {
    match self {
      ObjectPropName::String(n) => Some(n.clone()),
      ObjectPropName::Word(_) => None,
    }
  }

  /// Object property name if it's a word literal (no quotes).
  pub fn as_word_lit(&self) -> Option<CstWordLit> {
    match self {
      ObjectPropName::String(_) => None,
      ObjectPropName::Word(n) => Some(n.clone()),
    }
  }

  /// Decoded value of the string.
  pub fn decoded_value(&self) -> Result<String, ParseStringErrorKind> {
    match self {
      ObjectPropName::String(n) => n.decoded_value(),
      ObjectPropName::Word(n) => Ok(n.0.arena.borrow().node_text(n.0.id).to_string()),
    }
  }

  fn arena(&self) -> &ArenaRef {
    match self {
      ObjectPropName::String(n) => n.arena(),
      ObjectPropName::Word(n) => n.arena(),
    }
  }

  fn id(&self) -> NodeId {
    match self {
      ObjectPropName::String(n) => n.id(),
      ObjectPropName::Word(n) => n.id(),
    }
  }
}

impl From<ObjectPropName> for CstNode {
  fn from(value: ObjectPropName) -> Self {
    match value {
      ObjectPropName::String(n) => n.into(),
      ObjectPropName::Word(n) => n.into(),
    }
  }
}

/// Represents an array that may contain elements (ex. `[]`, `[1, 2, 3]`).
#[derive(Clone)]
pub struct CstArray(NodeHandle);

impl_node_handle_traits!(CstArray);
impl_container_methods!(CstArray, Array);

impl CstArray {
  add_root_node_method!();

  fn new_with_tokens(arena: &ArenaRef) -> Self {
    let id = {
      let mut arena = arena.borrow_mut();
      let open = arena.alloc(NodeData::Token('['));
      let close = arena.alloc(NodeData::Token(']'));
      let id = arena.alloc_container(ContainerKind::Array, vec![open, close]);
      arena.reindex_children_from(id, 0);
      id
    };
    Self(NodeHandle::new(arena, id))
  }

  /// Elements of the array.
  pub fn elements(&self) -> Vec<CstNode> {
    let arena = self.0.arena.borrow();
    arena
      .children(self.0.id)
      .iter()
      .copied()
      .filter(|&id| arena.is_element(id))
      .map(|id| arena.node(&self.0.arena, id))
      .collect()
  }

  /// Appends an element to the end of the array.
  ///
  /// Returns the appended node.
  pub fn append(&self, value: CstInputValue) -> CstNode {
    self.insert_or_append(None, value)
  }

  /// Inserts an element at the specified index.
  ///
  /// Returns the inserted node.
  pub fn insert(&self, index: usize, value: CstInputValue) -> CstNode {
    self.insert_or_append(Some(index), value)
  }

  /// Sorts the elements of the array.
  ///
  /// Behaves like [`CstObject::sort_properties`], moving what was written with an element along
  /// with it. Nothing moves until [`ElementSort::by`] or [`ElementSort::by_key`] says how to
  /// order them.
  ///
  /// # Example
  ///
  /// ```
  /// use jsonc_parser::ParseOptions;
  /// use jsonc_parser::cst::CstRootNode;
  ///
  /// let json_text = r#"[
  ///   "b", // written about b
  ///   // written about a
  ///   "a"
  /// ]"#;
  ///
  /// let root = CstRootNode::parse(json_text, &ParseOptions::default()).unwrap();
  /// let array = root.array_value().unwrap();
  /// array.sort_elements().by_key(|element| element.to_string());
  ///
  /// assert_eq!(root.to_string(), r#"[
  ///   // written about a
  ///   "a",
  ///   "b" // written about b
  /// ]"#);
  /// ```
  pub fn sort_elements(&self) -> ElementSort<'_> {
    ElementSort {
      array: self,
      options: SortOptions::default(),
    }
  }

  /// Ensures the array spans multiple lines.
  pub fn ensure_multiline(&self) {
    self.0.arena.borrow_mut().ensure_multiline(self.0.id);
  }

  /// Sets trailing commas on this array and all its descendants according to `mode`.
  pub fn set_trailing_commas(&self, mode: TrailingCommaMode) {
    self.0.arena.borrow_mut().set_trailing_commas(mode, self.0.id);
  }

  fn insert_or_append(&self, index: Option<usize>, value: CstInputValue) -> CstNode {
    let inserted_id = {
      let mut arena = self.0.arena.borrow_mut();
      let uses_trailing_commas = arena.uses_trailing_commas(self.0.id);
      arena.insert_or_append_to_container(self.0.id, index, InsertValue::Value(value), uses_trailing_commas)
    };
    self.0.arena.borrow().node(&self.0.arena, inserted_id)
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.0, InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    self.0.arena.borrow_mut().remove_comma_separated(self.0.id);
  }

  /// Converts a CST array to a `serde_json::Value`.
  ///
  /// Returns `None` if any element cannot be converted to a value.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    self.0.arena.borrow().to_serde_value(self.0.id)
  }
}

/// Insignificant token found in the file (ex. colon, comma, brace, etc.).
#[derive(Clone)]
pub struct CstToken(NodeHandle);

impl_leaf_methods!(CstToken, Token);

impl CstToken {
  #[cfg(test)]
  fn new(arena: &ArenaRef, value: char) -> Self {
    let id = arena.borrow_mut().alloc(NodeData::Token(value));
    Self(NodeHandle::new(arena, id))
  }

  /// Sets the char value of the token.
  pub fn set_value(&self, value: char) {
    let mut arena = self.0.arena.borrow_mut();
    match &mut arena.nodes[self.0.id.idx()].data {
      NodeData::Token(v) => *v = value,
      _ => unreachable!(),
    }
  }

  /// Char value of the token.
  pub fn value(&self) -> char {
    let arena = self.0.arena.borrow();
    match arena.nodes[self.0.id.idx()].data {
      NodeData::Token(v) => v,
      _ => unreachable!(),
    }
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    Into::<CstNode>::into(self).remove_raw()
  }
}

/// Blank space excluding newlines.
#[derive(Clone)]
pub struct CstWhitespace(NodeHandle);

impl_leaf_methods!(CstWhitespace, Whitespace);

impl CstWhitespace {
  #[cfg(test)]
  fn new(arena: &ArenaRef, value: String) -> Self {
    let id = {
      let mut arena = arena.borrow_mut();
      let text = arena.alloc_text(value);
      arena.alloc(NodeData::Whitespace(text))
    };
    Self(NodeHandle::new(arena, id))
  }

  /// Sets the whitespace value.
  pub fn set_value(&self, value: String) {
    self.0.arena.borrow_mut().set_node_text(self.0.id, value);
  }

  /// Whitespace value of the node.
  pub fn value(&self) -> String {
    self.0.arena.borrow().node_text(self.0.id).to_string()
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    Into::<CstNode>::into(self).remove_raw()
  }
}

/// Kind of newline.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CstNewlineKind {
  #[default]
  LineFeed,
  CarriageReturnLineFeed,
  CarriageReturn,
}

impl CstNewlineKind {
  fn as_str(self) -> &'static str {
    match self {
      CstNewlineKind::LineFeed => "\n",
      CstNewlineKind::CarriageReturnLineFeed => "\r\n",
      CstNewlineKind::CarriageReturn => "\r",
    }
  }
}

/// Newline character (Lf, crlf, or cr).
#[derive(Clone)]
pub struct CstNewline(NodeHandle);

impl_leaf_methods!(CstNewline, Newline);

impl CstNewline {
  /// Whether this is a line feed (LF), carriage return line feed (CRLF), or carriage return (CR).
  pub fn kind(&self) -> CstNewlineKind {
    let arena = self.0.arena.borrow();
    match arena.nodes[self.0.id.idx()].data {
      NodeData::Newline(k) => k,
      _ => unreachable!(),
    }
  }

  /// Sets the newline kind.
  pub fn set_kind(&self, kind: CstNewlineKind) {
    let mut arena = self.0.arena.borrow_mut();
    match &mut arena.nodes[self.0.id.idx()].data {
      NodeData::Newline(k) => *k = kind,
      _ => unreachable!(),
    }
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    Into::<CstNode>::into(self).remove_raw()
  }
}

#[derive(Clone)]
pub struct CstComment(NodeHandle);

impl_leaf_methods!(CstComment, Comment);

impl CstComment {
  /// Whether this is a line comment.
  pub fn is_line_comment(&self) -> bool {
    self.0.arena.borrow().node_text(self.0.id).starts_with("//")
  }

  /// Sets the raw value of the comment.
  ///
  /// This SHOULD include `//` or be surrounded in `/* ... */` or
  /// else you'll be inserting a syntax error.
  pub fn set_raw_value(&self, value: String) {
    self.0.arena.borrow_mut().set_node_text(self.0.id, value);
  }

  /// Raw value of the comment including `//` or `/* ... */`.
  pub fn raw_value(&self) -> String {
    self.0.arena.borrow().node_text(self.0.id).to_string()
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    if self.is_line_comment() {
      let is_in_root = matches!(self.parent(), Some(CstContainerNode::Root(_)));
      let mut found_prev_newline = false;
      let mut had_prev_non_whitespace = false;

      for node in self.previous_siblings() {
        if let CstNode::Leaf(CstLeafNode::Whitespace(ws)) = &node {
          if is_in_root && ws.child_index() == 0 && ws.value().starts_with('\u{FEFF}') {
            if ws.value().len() > '\u{FEFF}'.len_utf8() {
              ws.set_value("\u{FEFF}".to_string());
            }
          } else {
            node.remove_raw();
          }
        } else {
          if node.is_newline() {
            found_prev_newline = true;
            node.remove_raw();
          } else {
            had_prev_non_whitespace = true;
          }
          break;
        }
      }

      if !found_prev_newline
        && !had_prev_non_whitespace
        && let Some(next) = self.next_sibling()
        && next.is_newline()
      {
        next.remove_raw();
      }
    }

    Into::<CstNode>::into(self).remove_raw()
  }
}

struct CstParser<'a> {
  text: &'a str,
  scanner: Scanner<'a>,
  arena: CstArena,
  children_scratch: Vec<NodeId>,
  last_pos: usize,
  allow_comments: bool,
  allow_trailing_commas: bool,
  allow_missing_commas: bool,
  allow_loose_object_property_names: bool,
}

impl<'a> CstParser<'a> {
  fn new(text: &'a str, parse_options: &ParseOptions) -> Self {
    Self {
      text,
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
      arena: CstArena::with_capacity_for_text(text.len()),
      children_scratch: Vec::with_capacity(64),
      last_pos: 0,
      allow_comments: parse_options.allow_comments,
      allow_trailing_commas: parse_options.allow_trailing_commas,
      allow_missing_commas: parse_options.allow_missing_commas,
      allow_loose_object_property_names: parse_options.allow_loose_object_property_names,
    }
  }

  fn parse(mut self) -> Result<CstRootNode, ParseError> {
    let mut stack = Vec::new();
    if let Some(token) = self.scan_token_emitting_trivia(ROOT_NODE_ID, false)? {
      self.parse_value_token(ROOT_NODE_ID, false, token, &mut stack)?;

      while let Some(frame) = stack.last() {
        match *frame {
          ParseFrame::Object {
            id,
            start,
            scratch_start,
            after_value,
            after_value_end,
          } => {
            let token = if after_value {
              self.scan_object_comma_or_next(id, after_value_end)?
            } else {
              self.scan_token_emitting_trivia(id, true)?
            };
            match token {
              Some(Token::CloseBrace) => {
                let close = self.arena.alloc(NodeData::Token('}'));
                self.children_scratch.push(close);
                self.finish_scratch_container(id, scratch_start);
                stack.pop();
                if let Some(parent) = stack.last_mut() {
                  parent.set_after_value_end(self.scanner.token_end());
                }
              }
              None => {
                return Err(self.scanner.create_error_for_range(
                  crate::common::Range::new(start, self.scanner.token_end()),
                  ParseErrorKind::UnterminatedObject,
                ));
              }
              Some(token) => {
                let name_data = match token {
                  Token::String(_) => {
                    NodeData::StringLit(self.source_text(self.scanner.token_start(), self.scanner.token_end()))
                  }
                  token => match token.as_loose_property_name() {
                    Some(_) if self.allow_loose_object_property_names => {
                      NodeData::WordLit(self.source_text(self.scanner.token_start(), self.scanner.token_end()))
                    }
                    Some(_) => {
                      return Err(
                        self
                          .scanner
                          .create_error_for_current_token(ParseErrorKind::ExpectedStringObjectProperty),
                      );
                    }
                    None => {
                      return Err(
                        self
                          .scanner
                          .create_error_for_current_token(ParseErrorKind::UnexpectedTokenInObject),
                      );
                    }
                  },
                };

                let prop_id = self
                  .arena
                  .alloc_container(ContainerKind::ObjectProp, Vec::with_capacity(4));
                self.children_scratch.push(prop_id);
                let name_id = self.arena.alloc(name_data);
                self.arena.append_child(prop_id, name_id);

                match self.scan_token_emitting_trivia(prop_id, false)? {
                  Some(Token::Colon) => {
                    let colon = self.arena.alloc(NodeData::Token(':'));
                    self.arena.append_child(prop_id, colon);
                  }
                  _ => {
                    return Err(
                      self
                        .scanner
                        .create_error_for_current_token(ParseErrorKind::ExpectedColonAfterObjectKey),
                    );
                  }
                }

                let Some(value_token) = self.scan_token_emitting_trivia(prop_id, false)? else {
                  return Err(
                    self
                      .scanner
                      .create_error_for_current_token(ParseErrorKind::ExpectedObjectValue),
                  );
                };
                if let Some(ParseFrame::Object { after_value, .. }) = stack.last_mut() {
                  *after_value = true;
                }
                let prev_depth = stack.len();
                self.parse_value_token(prop_id, false, value_token, &mut stack)?;
                if stack.len() == prev_depth
                  && let Some(parent) = stack.last_mut()
                {
                  parent.set_after_value_end(self.scanner.token_end());
                }
              }
            }
          }
          ParseFrame::Array {
            id,
            start,
            scratch_start,
            after_value,
            after_value_end,
          } => {
            let token = if after_value {
              self.scan_array_comma_or_next(id, after_value_end)?
            } else {
              self.scan_token_emitting_trivia(id, true)?
            };
            match token {
              Some(Token::CloseBracket) => {
                let close = self.arena.alloc(NodeData::Token(']'));
                self.children_scratch.push(close);
                self.finish_scratch_container(id, scratch_start);
                stack.pop();
                if let Some(parent) = stack.last_mut() {
                  parent.set_after_value_end(self.scanner.token_end());
                }
              }
              None => {
                return Err(self.scanner.create_error_for_range(
                  crate::common::Range::new(start, self.scanner.token_end()),
                  ParseErrorKind::UnterminatedArray,
                ));
              }
              Some(value_token) => {
                if let Some(ParseFrame::Array { after_value, .. }) = stack.last_mut() {
                  *after_value = true;
                }
                let prev_depth = stack.len();
                self.parse_value_token(id, true, value_token, &mut stack)?;
                if stack.len() == prev_depth
                  && let Some(parent) = stack.last_mut()
                {
                  parent.set_after_value_end(self.scanner.token_end());
                }
              }
            }
          }
        }
      }

      if self.scan_token_emitting_trivia(ROOT_NODE_ID, false)?.is_some() {
        return Err(
          self
            .scanner
            .create_error_for_current_token(ParseErrorKind::MultipleRootJsonValues),
        );
      }
    }

    debug_assert!(self.children_scratch.is_empty());
    self.arena.source = self.text.into();
    Ok(CstRootNode(Rc::new(RefCell::new(self.arena))))
  }

  fn parse_value_token(
    &mut self,
    parent_id: NodeId,
    parent_uses_scratch: bool,
    token: Token<'a>,
    stack: &mut Vec<ParseFrame>,
  ) -> Result<(), ParseError> {
    match token {
      Token::OpenBrace => {
        if stack.len() >= 512 {
          return Err(
            self
              .scanner
              .create_error_for_current_token(ParseErrorKind::NestingDepthExceeded),
          );
        }
        let start = self.scanner.token_start();
        let obj_id = self.arena.alloc_container(ContainerKind::Object, Vec::new());
        self.append_target_child(parent_id, parent_uses_scratch, obj_id);
        let scratch_start = self.children_scratch.len();
        let open = self.arena.alloc(NodeData::Token('{'));
        self.children_scratch.push(open);
        stack.push(ParseFrame::Object {
          id: obj_id,
          start,
          scratch_start,
          after_value: false,
          after_value_end: 0,
        });
        Ok(())
      }
      Token::OpenBracket => {
        if stack.len() >= 512 {
          return Err(
            self
              .scanner
              .create_error_for_current_token(ParseErrorKind::NestingDepthExceeded),
          );
        }
        let start = self.scanner.token_start();
        let arr_id = self.arena.alloc_container(ContainerKind::Array, Vec::new());
        self.append_target_child(parent_id, parent_uses_scratch, arr_id);
        let scratch_start = self.children_scratch.len();
        let open = self.arena.alloc(NodeData::Token('['));
        self.children_scratch.push(open);
        stack.push(ParseFrame::Array {
          id: arr_id,
          start,
          scratch_start,
          after_value: false,
          after_value_end: 0,
        });
        Ok(())
      }
      Token::String(_) => {
        let text = self.source_text(self.scanner.token_start(), self.scanner.token_end());
        let id = self.arena.alloc(NodeData::StringLit(text));
        self.append_target_child(parent_id, parent_uses_scratch, id);
        Ok(())
      }
      Token::Number(_) => {
        let text = self.source_text(self.scanner.token_start(), self.scanner.token_end());
        let id = self.arena.alloc(NodeData::NumberLit(text));
        self.append_target_child(parent_id, parent_uses_scratch, id);
        Ok(())
      }
      Token::Boolean(value) => {
        let id = self.arena.alloc(NodeData::BooleanLit(value));
        self.append_target_child(parent_id, parent_uses_scratch, id);
        Ok(())
      }
      Token::Null => {
        let id = self.arena.alloc(NodeData::NullKeyword);
        self.append_target_child(parent_id, parent_uses_scratch, id);
        Ok(())
      }
      Token::CloseBracket => Err(
        self
          .scanner
          .create_error_for_current_token(ParseErrorKind::UnexpectedCloseBracket),
      ),
      Token::CloseBrace => Err(
        self
          .scanner
          .create_error_for_current_token(ParseErrorKind::UnexpectedCloseBrace),
      ),
      Token::Comma => Err(
        self
          .scanner
          .create_error_for_current_token(ParseErrorKind::UnexpectedComma),
      ),
      Token::Colon => Err(
        self
          .scanner
          .create_error_for_current_token(ParseErrorKind::UnexpectedColon),
      ),
      Token::Word(_) => Err(
        self
          .scanner
          .create_error_for_current_token(ParseErrorKind::UnexpectedWord),
      ),
      Token::CommentLine(_) | Token::CommentBlock(_) => unreachable!(),
    }
  }

  fn scan_object_comma_or_next(
    &mut self,
    container: NodeId,
    after_value_end: usize,
  ) -> Result<Option<Token<'a>>, ParseError> {
    match self.scan_token_emitting_trivia(container, true)? {
      Some(Token::Comma) => {
        let comma_range = crate::common::Range::new(self.scanner.token_start(), self.scanner.token_end());
        let comma = self.arena.alloc(NodeData::Token(','));
        self.children_scratch.push(comma);
        let next = self.scan_token_emitting_trivia(container, true)?;
        if matches!(next, Some(Token::CloseBrace)) && !self.allow_trailing_commas {
          return Err(
            self
              .scanner
              .create_error_for_range(comma_range, ParseErrorKind::TrailingCommasNotAllowed),
          );
        }
        Ok(next)
      }
      Some(Token::String(_) | Token::Word(_) | Token::Number(_) | Token::Boolean(_) | Token::Null)
        if !self.allow_missing_commas =>
      {
        Err(self.scanner.create_error_for_range(
          crate::common::Range::new(after_value_end, after_value_end),
          ParseErrorKind::ExpectedComma,
        ))
      }
      token => Ok(token),
    }
  }

  fn scan_array_comma_or_next(
    &mut self,
    container: NodeId,
    after_value_end: usize,
  ) -> Result<Option<Token<'a>>, ParseError> {
    match self.scan_token_emitting_trivia(container, true)? {
      Some(Token::Comma) => {
        let comma_range = crate::common::Range::new(self.scanner.token_start(), self.scanner.token_end());
        let comma = self.arena.alloc(NodeData::Token(','));
        self.children_scratch.push(comma);
        let next = self.scan_token_emitting_trivia(container, true)?;
        if matches!(next, Some(Token::CloseBracket)) && !self.allow_trailing_commas {
          return Err(
            self
              .scanner
              .create_error_for_range(comma_range, ParseErrorKind::TrailingCommasNotAllowed),
          );
        }
        Ok(next)
      }
      Some(ref token) if !self.allow_missing_commas && token.is_value_start() => {
        Err(self.scanner.create_error_for_range(
          crate::common::Range::new(after_value_end, after_value_end),
          ParseErrorKind::ExpectedComma,
        ))
      }
      token => Ok(token),
    }
  }

  fn scan_token_emitting_trivia(
    &mut self,
    container: NodeId,
    to_scratch: bool,
  ) -> Result<Option<Token<'a>>, ParseError> {
    loop {
      let token = self.scanner.scan_next()?;
      let token_start = self.scanner.token_start();
      if token_start > self.last_pos {
        self.emit_whitespace(container, to_scratch, self.last_pos, token_start);
      }
      match token {
        Some(Token::CommentLine(_) | Token::CommentBlock(_)) => {
          if !self.allow_comments {
            return Err(
              self
                .scanner
                .create_error_for_current_token(ParseErrorKind::CommentsNotAllowed),
            );
          }
          let token_end = self.scanner.token_end();
          let text = self.source_text(token_start, token_end);
          let id = self.arena.alloc(NodeData::Comment(text));
          self.append_target_child(container, to_scratch, id);
          self.last_pos = token_end;
        }
        Some(token) => {
          self.last_pos = self.scanner.token_end();
          return Ok(Some(token));
        }
        None => {
          self.last_pos = self.text.len();
          return Ok(None);
        }
      }
    }
  }

  fn emit_whitespace(&mut self, container: NodeId, to_scratch: bool, from: usize, to: usize) {
    let bytes = self.text.as_bytes();
    let mut last = from;
    let mut i = from;
    while i < to {
      let b = bytes[i];
      if b == b'\r' {
        if i > last {
          let text = self.source_text(last, i);
          let id = self.arena.alloc(NodeData::Whitespace(text));
          self.append_target_child(container, to_scratch, id);
        }
        if i + 1 < to && bytes[i + 1] == b'\n' {
          let id = self
            .arena
            .alloc(NodeData::Newline(CstNewlineKind::CarriageReturnLineFeed));
          self.append_target_child(container, to_scratch, id);
          i += 2;
        } else {
          let id = self.arena.alloc(NodeData::Newline(CstNewlineKind::CarriageReturn));
          self.append_target_child(container, to_scratch, id);
          i += 1;
        }
        last = i;
      } else if b == b'\n' {
        if i > last {
          let text = self.source_text(last, i);
          let id = self.arena.alloc(NodeData::Whitespace(text));
          self.append_target_child(container, to_scratch, id);
        }
        let id = self.arena.alloc(NodeData::Newline(CstNewlineKind::LineFeed));
        self.append_target_child(container, to_scratch, id);
        i += 1;
        last = i;
      } else {
        i += 1;
      }
    }
    if last < to {
      let text = self.source_text(last, to);
      let id = self.arena.alloc(NodeData::Whitespace(text));
      self.append_target_child(container, to_scratch, id);
    }
  }

  #[inline]
  fn append_target_child(&mut self, container: NodeId, to_scratch: bool, child_id: NodeId) {
    if to_scratch {
      self.children_scratch.push(child_id);
    } else {
      self.arena.append_child(container, child_id);
    }
  }

  fn finish_scratch_container(&mut self, container_id: NodeId, scratch_start: usize) {
    let count = self.children_scratch.len() - scratch_start;
    let mut children = Vec::with_capacity(count);
    children.extend(self.children_scratch.drain(scratch_start..));
    let list_idx = self.arena.children_list_idx(container_id);
    self.arena.children_lists[list_idx] = children;
    self.arena.reindex_children_from(container_id, 0);
  }

  #[inline]
  fn source_text(&mut self, start: usize, end: usize) -> TextRef {
    let len = end - start;
    if let (Ok(start), Ok(len)) = (u32::try_from(start), u32::try_from(len))
      && len < STATIC_TEXT_TAG
    {
      TextRef { start, len }
    } else {
      self.arena.alloc_text(self.text[start..end].to_string())
    }
  }
}

enum ParseFrame {
  Object {
    id: NodeId,
    start: usize,
    scratch_start: usize,
    after_value: bool,
    after_value_end: usize,
  },
  Array {
    id: NodeId,
    start: usize,
    scratch_start: usize,
    after_value: bool,
    after_value_end: usize,
  },
}

impl ParseFrame {
  #[inline]
  fn set_after_value_end(&mut self, end: usize) {
    match self {
      ParseFrame::Object { after_value_end, .. } | ParseFrame::Array { after_value_end, .. } => {
        *after_value_end = end;
      }
    }
  }
}

/// A sort of an object's properties, waiting to be told how to order them.
///
/// Built by [`CstObject::sort_properties`].
#[must_use = "nothing is sorted until `by` or `by_key` is called"]
pub struct PropertySort<'a> {
  object: &'a CstObject,
  options: SortOptions<'a>,
}

impl<'a> PropertySort<'a> {
  /// Leaves a comment that heads a group of properties where it was written.
  ///
  /// A comment with a blank line above it reads as a heading for the properties beneath it rather
  /// than as a description of the first of them, so it stays put and the properties sort past it.
  /// Without this, every comment above a property travels with that property, which carries a
  /// heading off to wherever its first property happens to land.
  ///
  /// The blank line itself stays too, as does a blank line with no comment under it.
  ///
  /// # Example
  ///
  /// ```
  /// use jsonc_parser::ParseOptions;
  /// use jsonc_parser::cst::CstRootNode;
  ///
  /// let json_text = r#"{
  ///   "prop": 1,
  ///
  ///   // section
  ///   "prop2": 2,
  ///   "prop1": 1
  /// }"#;
  ///
  /// let root = CstRootNode::parse(json_text, &ParseOptions::default()).unwrap();
  /// let root_obj = root.object_value().unwrap();
  /// root_obj
  ///   .sort_properties()
  ///   .pin_comment_headers()
  ///   .by_key(|prop| prop.decoded_name());
  ///
  /// assert_eq!(root.to_string(), r#"{
  ///   "prop": 1,
  ///
  ///   // section
  ///   "prop1": 1,
  ///   "prop2": 2
  /// }"#);
  /// ```
  pub fn pin_comment_headers(mut self) -> Self {
    self.options.header_rule = HeaderRule::BlankLine;
    self
  }

  /// Decides for each property how much of what was written above it is a heading for what
  /// follows rather than part of the property.
  ///
  /// `rule` is handed the property and the comments written above it, in the order they appear,
  /// and returns how many of them, counting from the top, stay where they were written. The rest
  /// travel with the property, while any blank line under what stayed stays with the header.
  ///
  /// Returning `comments.len()` pins every comment above the property and `0` pins none (a
  /// leading blank line above the comments still stays put), so
  /// [`PropertySort::pin_comment_headers`] is `if prop.has_blank_line_before() { comments.len() }
  /// else { 0 }`. A count in between splits a block that is partly a heading and partly a note
  /// about the property itself.
  ///
  /// The rule is only consulted where a header could be written, which is a property on a line of
  /// its own; it is not called for an object written on one line.
  ///
  /// The rule must not change the object's children. Doing so leaves the sort with nothing safe to
  /// write back, so it gives up and leaves the object as the rule left it.
  pub fn pin_comment_headers_with(mut self, mut rule: impl FnMut(&CstObjectProp, &[CstComment]) -> usize + 'a) -> Self {
    self.options.header_rule = HeaderRule::Custom(Box::new(move |element, comments| match element {
      CstNode::Container(CstContainerNode::ObjectProp(prop)) => rule(prop, comments),
      _ => 0,
    }));
    self
  }

  /// Sorts each run of properties between blank lines on its own, so that no property crosses one.
  ///
  /// A blank line, and whatever was written under it, is the boundary between two groups, and a
  /// boundary stays where it is. A rule set by [`PropertySort::pin_comment_headers_with`] still
  /// decides what travels with the properties inside each group.
  ///
  /// # Example
  ///
  /// ```
  /// use jsonc_parser::ParseOptions;
  /// use jsonc_parser::cst::CstRootNode;
  ///
  /// let json_text = r#"{
  ///   "m": 1,
  ///
  ///   // section
  ///   "z": 2,
  ///   "a": 3
  /// }"#;
  ///
  /// let root = CstRootNode::parse(json_text, &ParseOptions::default()).unwrap();
  /// let root_obj = root.object_value().unwrap();
  /// root_obj
  ///   .sort_properties()
  ///   .within_groups()
  ///   .by_key(|prop| prop.decoded_name());
  ///
  /// // "m" stays above the blank line and only "z" and "a" trade places
  /// assert_eq!(root.to_string(), r#"{
  ///   "m": 1,
  ///
  ///   // section
  ///   "a": 3,
  ///   "z": 2
  /// }"#);
  /// ```
  pub fn within_groups(mut self) -> Self {
    self.options.within_groups = true;
    self
  }

  /// Sorts the properties with the given comparator.
  ///
  /// The sort is stable, so properties that compare equal keep the order they were written in. The
  /// comparator must describe a total order, as the sort may panic otherwise, and it must not
  /// change the object's children; see [`PropertySort::pin_comment_headers_with`]. A child that
  /// isn't a property, which is only possible if the tree has been manipulated into holding
  /// something else, sorts above every property.
  pub fn by(self, mut compare: impl FnMut(&CstObjectProp, &CstObjectProp) -> Ordering) {
    sort_comma_separated_children(&self.object.0.arena, self.object.0.id, self.options, |groups| {
      groups.sort_by(|left, right| match (&left.element, &right.element) {
        (
          CstNode::Container(CstContainerNode::ObjectProp(left)),
          CstNode::Container(CstContainerNode::ObjectProp(right)),
        ) => compare(left, right),
        // an object holds properties, so non-properties only appear if the tree was manipulated;
        // ordering them before properties keeps the comparator transitive and matches `by_key`
        (CstNode::Container(CstContainerNode::ObjectProp(_)), _) => Ordering::Greater,
        (_, CstNode::Container(CstContainerNode::ObjectProp(_))) => Ordering::Less,
        _ => Ordering::Equal,
      })
    });
  }

  /// Sorts the properties by a key, which is worked out once per property.
  ///
  /// A child that isn't a property, which is only possible if the tree has been manipulated into
  /// holding something else, has no key and sorts above every property. Behaves like
  /// [`PropertySort::by`] in every other respect.
  pub fn by_key<K: Ord>(self, mut key: impl FnMut(&CstObjectProp) -> K) {
    sort_comma_separated_children(&self.object.0.arena, self.object.0.id, self.options, |groups| {
      groups.sort_by_cached_key(|group| match &group.element {
        CstNode::Container(CstContainerNode::ObjectProp(prop)) => Some(key(prop)),
        _ => None,
      })
    });
  }
}

/// A sort of an array's elements, waiting to be told how to order them.
///
/// Built by [`CstArray::sort_elements`].
#[must_use = "nothing is sorted until `by` or `by_key` is called"]
pub struct ElementSort<'a> {
  array: &'a CstArray,
  options: SortOptions<'a>,
}

impl<'a> ElementSort<'a> {
  /// Leaves a comment that heads a group of elements where it was written.
  ///
  /// Behaves like [`PropertySort::pin_comment_headers`].
  pub fn pin_comment_headers(mut self) -> Self {
    self.options.header_rule = HeaderRule::BlankLine;
    self
  }

  /// Decides for each element how much of what was written above it is a heading for what follows
  /// rather than part of the element.
  ///
  /// Behaves like [`PropertySort::pin_comment_headers_with`].
  pub fn pin_comment_headers_with(mut self, rule: impl FnMut(&CstNode, &[CstComment]) -> usize + 'a) -> Self {
    self.options.header_rule = HeaderRule::Custom(Box::new(rule));
    self
  }

  /// Sorts each run of elements between blank lines on its own, so that no element crosses one.
  ///
  /// Behaves like [`PropertySort::within_groups`].
  pub fn within_groups(mut self) -> Self {
    self.options.within_groups = true;
    self
  }

  /// Sorts the elements with the given comparator.
  ///
  /// Behaves like [`PropertySort::by`].
  pub fn by(self, mut compare: impl FnMut(&CstNode, &CstNode) -> Ordering) {
    sort_comma_separated_children(&self.array.0.arena, self.array.0.id, self.options, |groups| {
      groups.sort_by(|left, right| compare(&left.element, &right.element))
    });
  }

  /// Sorts the elements by a key, which is worked out once per element.
  ///
  /// Behaves like [`PropertySort::by_key`].
  pub fn by_key<K: Ord>(self, mut key: impl FnMut(&CstNode) -> K) {
    sort_comma_separated_children(&self.array.0.arena, self.array.0.id, self.options, |groups| {
      groups.sort_by_cached_key(|group| key(&group.element))
    });
  }
}

type HeaderRuleFn<'a> = Box<dyn FnMut(&CstNode, &[CstComment]) -> usize + 'a>;

/// Decides how many of the comments written above an element stay where they are when it moves.
#[derive(Default)]
enum HeaderRule<'a> {
  #[default]
  None,
  BlankLine,
  Custom(HeaderRuleFn<'a>),
}

/// What a sort does with the trivia it moves past, set through [`PropertySort`] and [`ElementSort`].
#[derive(Default)]
struct SortOptions<'a> {
  header_rule: HeaderRule<'a>,
  within_groups: bool,
}

/// What sits between two elements and stays where it is, because it positions whatever comes next
/// rather than belonging to either element.
///
/// Both parts are stretches of the container's own children, which moving elements around only
/// ever copies, so they're held as ranges rather than as lists of their own.
struct Separator {
  /// The line break that ended the previous element line, whatever of the trivia under it was
  /// written as a header for what follows, and on a single line the space between two elements.
  before: Range<usize>,
  /// The indentation at the start of the element's line, or empty when the element shares a line
  /// with what precedes it.
  indent: Range<usize>,
  /// Whether `before` ends on a line break, placing the element on a line of its own.
  starts_line: bool,
}

/// Leading trivia belonging to an element, split between full lines above it and inline trivia
/// written directly before it on its own line.
struct LeadingTrivia {
  lines: Range<usize>,
  inline: Range<usize>,
}

/// An element of a comma separated container along with the trivia that travels with it.
///
/// Held as ranges for the same reason as [`Separator`].
struct SortableGroup {
  /// Where the element was written, so that a sort changing nothing can leave the tree alone.
  index: usize,
  /// Whether a blank line separates this element from the one before it, which is what divides a
  /// container into groups.
  starts_group: bool,
  /// Complete lines written above the element that belong to it: its own comments and blank lines.
  leading_lines: Range<usize>,
  /// The indentation on the element's original line, used when `leading_lines` forces a line break
  /// in an inline slot.
  original_indent: Range<usize>,
  /// Inline trivia written directly before the element on its own line (such as a block comment).
  inline_leading: Range<usize>,
  element: CstNode,
  element_id: NodeId,
  /// Whatever separates the element from its comma, the comma, and any comment written after that
  /// on the same line.
  trailing: Range<usize>,
  /// Where the element's comma sits, if it was written with one.
  comma: Option<usize>,
}

/// Reorders the elements of an object or array, moving what was written with each element along
/// with it and leaving the separators between them where they are.
///
/// `sort` is handed the elements of one group at a time, in the order they were written, and is
/// expected to sort them stably. Without [`SortOptions::within_groups`] there is a single group
/// holding everything.
fn sort_comma_separated_children(
  arena_ref: &ArenaRef,
  container_id: NodeId,
  mut options: SortOptions<'_>,
  mut sort: impl FnMut(&mut [SortableGroup]),
) {
  let children: Vec<NodeId> = {
    let arena = arena_ref.borrow();
    let current = arena.children(container_id);
    // the surrounding tokens are what the elements sit between, so there's nothing to sort without them
    if !arena.has_surrounding_tokens_in_slice(container_id, current) {
      return;
    }
    current.to_vec()
  };
  let region = &children[1..children.len() - 1];

  // Split the region into the groups that move and the separators that stay put. Each group is
  // preceded by exactly one separator, so the two line up.
  let mut separators: Vec<Separator> = Vec::new();
  let mut groups: Vec<SortableGroup> = Vec::new();
  let tail = if matches!(options.header_rule, HeaderRule::Custom(_)) {
    split_groups_with_custom_rule(arena_ref, region, &mut options, &mut separators, &mut groups)
  } else {
    let arena = arena_ref.borrow();
    split_groups_fast(&arena, arena_ref, region, &options, &mut separators, &mut groups)
  };

  if groups.len() < 2 {
    return;
  }

  // whether the author ended the container with a comma, which the new last element takes over
  let ends_with_comma = groups[groups.len() - 1].comma.is_some();
  if options.within_groups {
    // a blank line divides the container, and a divider is not something an element sorts past
    for group in groups.chunk_by_mut(|_, next| !next.starts_group) {
      sort(group);
    }
  } else {
    sort(&mut groups);
  }

  let mut arena = arena_ref.borrow_mut();
  // Changing the container while the sort runs would leave the ranges worked out above pointing
  // at children that have moved, so writing them back would undo the change and detach whatever
  // the caller is holding.
  if arena.children(container_id) != children.as_slice() {
    return;
  }
  if groups
    .iter()
    .enumerate()
    .all(|(position, group)| position == group.index)
  {
    return;
  }

  // a blank line here reads as a gap under the open token rather than as something written with
  // the element that follows, so it doesn't travel with a different element that sorted to the top
  if groups[0].index != 0 {
    let first_leading = &mut groups[0].leading_lines;
    first_leading.start += leading_blank_line_len(&arena, &region[first_leading.clone()]);
  }

  let newline_kind = if arena.is_connected_to_root(container_id) {
    arena.newline_kind()
  } else {
    CstNewlineKind::LineFeed
  };
  let last_index = groups.len() - 1;
  let mut new_children = Vec::with_capacity(children.len());
  new_children.push(children[0]);
  for (position, (separator, group)) in separators.into_iter().zip(groups).enumerate() {
    if !separator.starts_line && !group.leading_lines.is_empty() {
      // an inline slot cannot hold full-line leading trivia on the previous line, so break onto a
      // new line and copy the element's own line indentation as fresh whitespace nodes (the
      // original nodes belong to the element's original slot separator)
      let nl = arena.alloc(NodeData::Newline(newline_kind));
      new_children.push(nl);
      new_children.extend_from_slice(&region[group.leading_lines]);
      for &ws_id in &region[group.original_indent] {
        if let NodeData::Whitespace(text_ref) = arena.nodes[ws_id.idx()].data
          && !arena.text(text_ref).is_empty()
        {
          let copied = arena.copy_whitespace_text(text_ref);
          let ws = arena.alloc(NodeData::Whitespace(copied));
          new_children.push(ws);
        }
      }
    } else {
      new_children.extend_from_slice(&region[separator.before]);
      new_children.extend_from_slice(&region[group.leading_lines]);
      new_children.extend_from_slice(&region[separator.indent]);
    }
    new_children.extend_from_slice(&region[group.inline_leading]);
    new_children.push(group.element_id);
    let wants_comma = position < last_index || ends_with_comma;
    push_trailing(
      &mut arena,
      &mut new_children,
      region,
      group.trailing,
      group.comma,
      wants_comma,
    );
  }
  new_children.extend_from_slice(&region[tail]);
  new_children.push(children[children.len() - 1]);
  restore_line_comment_line_ends(&mut arena, &mut new_children, newline_kind);
  arena.set_children(container_id, new_children);
}

fn split_groups_fast(
  arena: &CstArena,
  arena_ref: &ArenaRef,
  region: &[NodeId],
  options: &SortOptions<'_>,
  separators: &mut Vec<Separator>,
  groups: &mut Vec<SortableGroup>,
) -> Range<usize> {
  let mut index = 0;
  loop {
    let run_start = index;
    while index < region.len() && !arena.is_element(region[index]) {
      index += 1;
    }
    if index == region.len() {
      // what follows the last element belongs to no element and stays where it is
      return run_start..region.len();
    }
    let run = run_start..index;
    let starts_group = arena.has_blank_line_ids(region[run.clone()].iter().copied());
    let (separator, leading) = split_separator_fast(arena, region, run, starts_group, options);
    let original_indent = separator.indent.clone();
    separators.push(separator);
    let trailing = index + 1..trailing_run_end(arena, region, index + 1);
    let element_id = region[index];
    groups.push(SortableGroup {
      index: groups.len(),
      starts_group,
      leading_lines: leading.lines,
      original_indent,
      inline_leading: leading.inline,
      element: arena.node(arena_ref, element_id),
      element_id,
      comma: region[trailing.clone()]
        .iter()
        .position(|&id| arena.is_comma(id))
        .map(|at| trailing.start + at),
      trailing: trailing.clone(),
    });
    index = trailing.end;
  }
}

fn split_groups_with_custom_rule(
  arena_ref: &ArenaRef,
  region: &[NodeId],
  options: &mut SortOptions<'_>,
  separators: &mut Vec<Separator>,
  groups: &mut Vec<SortableGroup>,
) -> Range<usize> {
  let mut index = 0;
  loop {
    let (run_start, next_index) = {
      let arena = arena_ref.borrow();
      let run_start = index;
      while index < region.len() && !arena.is_element(region[index]) {
        index += 1;
      }
      (run_start, index)
    };
    if next_index == region.len() {
      return run_start..region.len();
    }
    let run = run_start..next_index;
    let element_id = region[next_index];
    let (starts_group, element, maybe_split_inputs) = {
      let arena = arena_ref.borrow();
      let starts_group = arena.has_blank_line_ids(region[run.clone()].iter().copied());
      let element = arena.node(arena_ref, element_id);
      let nodes = &region[run.clone()];
      let split_inputs = if let Some(first_newline) = nodes.iter().position(|&id| arena.is_newline(id)) {
        let last_newline = nodes
          .iter()
          .rposition(|&id| arena.is_newline(id))
          .expect("at least one newline exists");
        let own_line_start = last_newline + 1;
        let above_lines = &nodes[first_newline + 1..own_line_start];
        let comments = if starts_group && options.within_groups {
          None
        } else {
          Some(
            above_lines
              .iter()
              .copied()
              .filter(|&id| arena.is_comment(id))
              .map(|id| CstComment(NodeHandle::new(arena_ref, id)))
              .collect::<Vec<_>>(),
          )
        };
        Some((first_newline, own_line_start, comments))
      } else {
        None
      };
      (starts_group, element, split_inputs)
    };

    let pinned_count = match (&mut options.header_rule, &maybe_split_inputs) {
      (HeaderRule::Custom(rule), Some((_, _, Some(comments)))) => Some(rule(&element, comments)),
      _ => None,
    };

    let (separator, leading, trailing, comma) = {
      let arena = arena_ref.borrow();
      let nodes = &region[run.clone()];
      let (separator, leading) = match maybe_split_inputs {
        None => {
          let before = nodes.iter().take_while(|&&id| arena.is_whitespace(id)).count();
          (
            Separator {
              before: run.start..run.start + before,
              indent: run.end..run.end,
              starts_line: false,
            },
            LeadingTrivia {
              lines: run.end..run.end,
              inline: run.start + before..run.end,
            },
          )
        }
        Some((first_newline, own_line_start, comments)) => {
          let above_lines = &nodes[first_newline + 1..own_line_start];
          let header_len = match (pinned_count, comments) {
            (Some(pinned), Some(comments)) => header_len_for_pinned(&arena, above_lines, pinned, comments.len()),
            _ => above_lines.len(),
          };
          let leading_start = first_newline + 1 + header_len;
          let indent_len = nodes[own_line_start..]
            .iter()
            .take_while(|&&id| arena.is_whitespace(id))
            .count();
          let inline_start = own_line_start + indent_len;
          (
            Separator {
              before: run.start..run.start + leading_start,
              indent: run.start + own_line_start..run.start + inline_start,
              starts_line: true,
            },
            LeadingTrivia {
              lines: run.start + leading_start..run.start + own_line_start,
              inline: run.start + inline_start..run.end,
            },
          )
        }
      };
      let trailing = next_index + 1..trailing_run_end(&arena, region, next_index + 1);
      let comma = region[trailing.clone()]
        .iter()
        .position(|&id| arena.is_comma(id))
        .map(|at| trailing.start + at);
      (separator, leading, trailing, comma)
    };

    let original_indent = separator.indent.clone();
    separators.push(separator);
    groups.push(SortableGroup {
      index: groups.len(),
      starts_group,
      leading_lines: leading.lines,
      original_indent,
      inline_leading: leading.inline,
      element,
      element_id,
      comma,
      trailing: trailing.clone(),
    });
    index = trailing.end;
  }
}

/// How much of the start of a run is blank lines, counting a line of nothing but whitespace as one.
///
/// Stops at the first line holding anything, so the indentation in front of a comment is left for
/// the comment rather than counted as a blank line of its own.
fn leading_blank_line_len(arena: &CstArena, run: &[NodeId]) -> usize {
  let mut len = 0;
  let mut index = 0;
  while index < run.len() {
    let mut end = index;
    while end < run.len() && arena.is_whitespace(run[end]) {
      end += 1;
    }
    if end < run.len() && arena.is_newline(run[end]) {
      index = end + 1;
      len = index;
    } else {
      break;
    }
  }
  len
}

/// Splits what was written between two elements into the separator, which stays where it is, and
/// the trivia belonging to the element that follows.
///
/// The separator is the line break that ended the previous element's line together with the
/// indentation under it, or on a single line the whitespace between the two elements. Both
/// position whatever comes next, so they belong to the slot rather than to either element. What
/// sits between them came with the element that follows and travels with it, except for however
/// much of it the sort's header rule says was written as a header for what comes next.
fn split_separator_fast(
  arena: &CstArena,
  region: &[NodeId],
  run: Range<usize>,
  starts_group: bool,
  options: &SortOptions<'_>,
) -> (Separator, LeadingTrivia) {
  let nodes = &region[run.clone()];
  let Some(first_newline) = nodes.iter().position(|&id| arena.is_newline(id)) else {
    // nothing indents anything on a single line, so all that is here is the space between the two
    let before = nodes.iter().take_while(|&&id| arena.is_whitespace(id)).count();
    return (
      Separator {
        before: run.start..run.start + before,
        indent: run.end..run.end,
        starts_line: false,
      },
      LeadingTrivia {
        lines: run.end..run.end,
        inline: run.start + before..run.end,
      },
    );
  };
  let last_newline = nodes
    .iter()
    .rposition(|&id| arena.is_newline(id))
    .expect("at least one newline exists");
  let own_line_start = last_newline + 1;
  let above_lines = &nodes[first_newline + 1..own_line_start];
  let header_len = if starts_group && options.within_groups {
    // the blank line and whatever was written under it are the boundary between two groups, and a
    // boundary is not something an element sorts past, so none of it travels
    above_lines.len()
  } else {
    match options.header_rule {
      HeaderRule::None => 0,
      HeaderRule::BlankLine => {
        if !above_lines.iter().any(|&id| arena.is_comment(id))
          || arena.has_blank_line_ids(
            region[..run.end]
              .iter()
              .rev()
              .copied()
              .take_while(|&id| arena.is_trivia(id)),
          )
        {
          above_lines.len()
        } else {
          leading_blank_line_len(arena, above_lines)
        }
      }
      HeaderRule::Custom(_) => unreachable!(),
    }
  };
  let leading_start = first_newline + 1 + header_len;
  let indent_len = nodes[own_line_start..]
    .iter()
    .take_while(|&&id| arena.is_whitespace(id))
    .count();
  let inline_start = own_line_start + indent_len;
  (
    Separator {
      before: run.start..run.start + leading_start,
      indent: run.start + own_line_start..run.start + inline_start,
      starts_line: true,
    },
    LeadingTrivia {
      lines: run.start + leading_start..run.start + own_line_start,
      inline: run.start + inline_start..run.end,
    },
  )
}

/// How much of what was written above an element was written as a header for it rather than as
/// part of it, and so stays where it is when the element moves.
///
/// The header runs up to the line the first comment that isn't part of it begins on, so that the
/// blank line under a header stays with the header where it reads.
fn header_len_for_pinned(arena: &CstArena, leading: &[NodeId], pinned: usize, total_comments: usize) -> usize {
  if pinned >= total_comments {
    return leading.len();
  }
  // A blank line is how the container was laid out rather than something written with the element,
  // so it stays put whenever the caller is deciding what travels, even when no comment does.
  let blank_lines = leading_blank_line_len(arena, leading);
  if pinned == 0 {
    return blank_lines;
  }
  let first_travelling = leading
    .iter()
    .enumerate()
    .filter(|(_, id)| arena.is_comment(**id))
    .map(|(index, _)| index)
    .nth(pinned)
    .expect("a comment past the pinned ones, since fewer were pinned than there are");
  // back up to the start of that comment's line, so that a header never ends part way along one
  // and leaves what follows glued to it
  let mut split = first_travelling;
  while split > 0 && !arena.is_newline(leading[split - 1]) {
    split -= 1;
  }
  split.max(blank_lines)
}

/// The end of the run after an element that was written with it: whatever separates the element
/// from its comma, the comma itself, and any comment written after that on the same line.
///
/// The comma comes along wherever the author put it, including on a later line, so that it can
/// never be mistaken for something belonging to the element that follows.
fn trailing_run_end(arena: &CstArena, region: &[NodeId], start: usize) -> usize {
  let mut end = start;
  for (index, &id) in region.iter().enumerate().skip(start) {
    if arena.is_element(id) {
      break;
    } else if arena.is_comma(id) {
      end = index + 1;
      break;
    }
  }
  // a comment after that was written with the element too, but only when nothing else shares its line
  if rest_of_line_is_trivia(arena, region, end) {
    for (index, &id) in region.iter().enumerate().skip(end) {
      if arena.is_newline(id) {
        break;
      } else if arena.is_multiline_comment(id) {
        // a multiline block comment ends on a later line, so it belongs to this element only if
        // nothing non-trivia shares its closing line
        if rest_of_line_is_trivia(arena, region, index + 1) {
          end = index + 1;
        } else {
          break;
        }
      } else if arena.is_comment(id) {
        end = index + 1;
      }
    }
  }
  end
}

/// Whether the rest of the line holds nothing but whitespace and comments, which is what decides
/// whether a comment there was written with what precedes it or with what follows.
///
/// Stops at a newline or a multiline block comment, whose embedded newline ends the current line.
fn rest_of_line_is_trivia(arena: &CstArena, region: &[NodeId], start: usize) -> bool {
  for &id in &region[start..] {
    if arena.is_newline(id) || arena.is_multiline_comment(id) {
      return true;
    }
    if !arena.is_whitespace(id) && !arena.is_comment(id) {
      return false;
    }
  }
  true
}

/// Writes out what followed the element, with its comma added or dropped to suit its new position.
fn push_trailing(
  arena: &mut CstArena,
  out: &mut Vec<NodeId>,
  region: &[NodeId],
  trailing: Range<usize>,
  comma: Option<usize>,
  wants_comma: bool,
) {
  match comma {
    Some(comma) if !wants_comma => {
      let has_after = comma + 1 < trailing.end;
      let mut ws_before_start = comma;
      while ws_before_start > trailing.start && arena.is_whitespace(region[ws_before_start - 1]) {
        ws_before_start -= 1;
      }
      let mut ws_after_end = comma + 1;
      while ws_after_end < trailing.end && arena.is_whitespace(region[ws_after_end]) {
        ws_after_end += 1;
      }
      let after_newline = ws_before_start > trailing.start && arena.is_newline(region[ws_before_start - 1]);
      // keep line indentation when trivia follows a line-leading comma, and drop the space that
      // offset the comma from that trivia instead
      let end = if !(after_newline && has_after) {
        ws_before_start
      } else {
        comma
      };
      let after_start = if after_newline && has_after {
        ws_after_end
      } else {
        comma + 1
      };
      out.extend_from_slice(&region[trailing.start..end]);
      out.extend_from_slice(&region[after_start..trailing.end]);
    }
    None if wants_comma => {
      out.push(arena.alloc(NodeData::Token(',')));
      out.extend_from_slice(&region[trailing]);
    }
    _ => out.extend_from_slice(&region[trailing]),
  }
}

/// Puts back the line break a line comment needs in order to end where it did.
///
/// A line comment runs to the end of its line, so moving one can leave it in front of what used to
/// come earlier, commenting out the next element or the closing token.
fn restore_line_comment_line_ends(arena: &mut CstArena, children: &mut Vec<NodeId>, newline_kind: CstNewlineKind) {
  let mut insert_after = Vec::new();
  let mut next_is_non_newline = false;
  for (index, &id) in children.iter().enumerate().rev() {
    if arena.is_line_comment(id) && next_is_non_newline {
      insert_after.push(index);
    }
    if arena.is_newline(id) {
      next_is_non_newline = false;
    } else if !arena.is_whitespace(id) {
      next_is_non_newline = true;
    }
  }
  if insert_after.is_empty() {
    return;
  }

  let mut rebuilt = Vec::with_capacity(children.len() + insert_after.len());
  let mut next_insert = insert_after.pop();
  for (index, id) in children.drain(..).enumerate() {
    rebuilt.push(id);
    if next_insert == Some(index) {
      rebuilt.push(arena.alloc(NodeData::Newline(newline_kind)));
      next_insert = insert_after.pop();
    }
  }
  *children = rebuilt;
}

fn replace_with(handle: NodeHandle, replacement: InsertValue) -> Option<CstNode> {
  let new_id = handle.arena.borrow_mut().replace_node(handle.id, replacement)?;
  Some(handle.arena.borrow().node(&handle.arena, new_id))
}

enum InsertValue<'a> {
  Value(CstInputValue),
  Property(&'a str, CstInputValue),
}

#[derive(Debug)]
struct Indents {
  current_indent: Cow<'static, str>,
  single_indent: Cow<'static, str>,
}

impl Indents {
  pub fn indent(&self) -> Indents {
    let current_indent = match (self.current_indent.as_ref(), self.single_indent.as_ref()) {
      ("", _) => self.single_indent.clone(),
      (_, "") => self.current_indent.clone(),
      ("  ", "  ") => Cow::Borrowed("    "),
      ("    ", "  ") => Cow::Borrowed("      "),
      ("      ", "  ") | ("    ", "    ") => Cow::Borrowed("        "),
      ("\t", "\t") => Cow::Borrowed("\t\t"),
      (cur, unit) => {
        let mut combined = String::with_capacity(cur.len() + unit.len());
        combined.push_str(cur);
        combined.push_str(unit);
        Cow::Owned(combined)
      }
    };
    Indents {
      current_indent,
      single_indent: self.single_indent.clone(),
    }
  }
}

#[inline]
fn intern_static_indent(s: &str) -> Cow<'static, str> {
  match s {
    "" => Cow::Borrowed(""),
    "  " => Cow::Borrowed("  "),
    "    " => Cow::Borrowed("    "),
    "      " => Cow::Borrowed("      "),
    "        " => Cow::Borrowed("        "),
    "\t" => Cow::Borrowed("\t"),
    "\t\t" => Cow::Borrowed("\t\t"),
    _ => Cow::Owned(s.to_string()),
  }
}

fn format_indent(base: &str, unit: &str, count: usize) -> Cow<'static, str> {
  if count == 0 {
    return intern_static_indent(base);
  }
  if base.is_empty() {
    match (unit, count) {
      ("  ", 1) => return Cow::Borrowed("  "),
      ("  ", 2) => return Cow::Borrowed("    "),
      ("  ", 3) => return Cow::Borrowed("      "),
      ("  ", 4) => return Cow::Borrowed("        "),
      ("    ", 1) => return Cow::Borrowed("    "),
      ("    ", 2) => return Cow::Borrowed("        "),
      ("\t", 1) => return Cow::Borrowed("\t"),
      ("\t", 2) => return Cow::Borrowed("\t\t"),
      _ if count == 1 => return intern_static_indent(unit),
      _ => {}
    }
  }
  let mut result = String::with_capacity(base.len() + unit.len() * count);
  result.push_str(base);
  for _ in 0..count {
    result.push_str(unit);
  }
  Cow::Owned(result)
}

struct AncestorIterator {
  // pre-emptively store the next ancestor in case
  // the currently returned sibling is removed
  next: Option<CstContainerNode>,
}

impl AncestorIterator {
  pub fn new(node: CstNode) -> Self {
    Self { next: node.parent() }
  }
}

impl Iterator for AncestorIterator {
  type Item = CstContainerNode;

  fn next(&mut self) -> Option<Self::Item> {
    let next = self.next.take()?;
    self.next = next.parent();
    Some(next)
  }
}

struct NextSiblingIterator {
  // pre-emptively store the next sibling in case
  // the currently returned sibling is removed
  next: Option<CstNode>,
}

impl NextSiblingIterator {
  pub fn new(node: CstNode) -> Self {
    Self {
      next: node.next_sibling(),
    }
  }
}

impl Iterator for NextSiblingIterator {
  type Item = CstNode;

  fn next(&mut self) -> Option<Self::Item> {
    let next_sibling = self.next.take()?;
    self.next = next_sibling.next_sibling();
    Some(next_sibling)
  }
}

struct PreviousSiblingIterator {
  // pre-emptively store the previous sibling in case
  // the currently returned sibling is removed
  previous: Option<CstNode>,
}

impl PreviousSiblingIterator {
  pub fn new(node: CstNode) -> Self {
    Self {
      previous: node.previous_sibling(),
    }
  }
}

impl Iterator for PreviousSiblingIterator {
  type Item = CstNode;

  fn next(&mut self) -> Option<Self::Item> {
    let previous_sibling = self.previous.take()?;
    self.previous = previous_sibling.previous_sibling();
    Some(previous_sibling)
  }
}

const ROOT_NODE_ID: NodeId = NodeId(0);
const NO_PARENT: u32 = u32::MAX;
const OWNED_TEXT_TAG: u32 = u32::MAX;
const STATIC_TEXT_TAG: u32 = u32::MAX - 1;
const STATIC_TEXTS: &[&str] = &[" ", "  ", "    ", "      ", "        ", "\t", "\t\t"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NodeId(u32);

impl NodeId {
  #[inline]
  fn idx(self) -> usize {
    self.0 as usize
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ParentInfo {
  parent: NodeId,
  child_index: usize,
}

type ArenaRef = Rc<RefCell<CstArena>>;

#[derive(Clone)]
struct NodeHandle {
  arena: ArenaRef,
  id: NodeId,
}

impl NodeHandle {
  fn new(arena: &ArenaRef, id: NodeId) -> Self {
    Self {
      arena: Rc::clone(arena),
      id,
    }
  }
}

/// Compact 8-byte reference to a slice of `CstArena::source` (`len < STATIC_TEXT_TAG`),
/// a shared entry in `STATIC_TEXTS` (`len == STATIC_TEXT_TAG`), or an index into
/// `CstArena::owned_texts` (`len == OWNED_TEXT_TAG`).
#[derive(Clone, Copy)]
struct TextRef {
  start: u32,
  len: u32,
}

#[derive(Clone, Copy)]
enum ContainerKind {
  Object,
  ObjectProp,
  Array,
}

#[derive(Clone, Copy)]
struct NodeEntry {
  parent: u32,
  child_index: u32,
  data: NodeData,
}

impl NodeEntry {
  #[inline]
  fn parent_info(&self) -> Option<ParentInfo> {
    if self.parent == NO_PARENT {
      None
    } else {
      Some(ParentInfo {
        parent: NodeId(self.parent),
        child_index: self.child_index as usize,
      })
    }
  }
}

#[derive(Clone, Copy)]
enum NodeData {
  Root(u32),
  Object(u32),
  ObjectProp(u32),
  Array(u32),
  BooleanLit(bool),
  NullKeyword,
  NumberLit(TextRef),
  StringLit(TextRef),
  WordLit(TextRef),
  Token(char),
  Whitespace(TextRef),
  Newline(CstNewlineKind),
  Comment(TextRef),
}

// append-only arena so detached handles remain valid until all handles to the CST drop
struct CstArena {
  source: Box<str>,
  nodes: Vec<NodeEntry>,
  children_lists: Vec<Vec<NodeId>>,
  owned_texts: Vec<String>,
}

impl CstArena {
  fn with_capacity_for_text(text_len: usize) -> Self {
    let node_cap = (text_len / 4).clamp(16, 262_144);
    let container_cap = (text_len / 24).clamp(4, 65_536);
    let mut nodes = Vec::with_capacity(node_cap);
    let mut children_lists = Vec::with_capacity(container_cap);
    children_lists.push(Vec::new());
    nodes.push(NodeEntry {
      parent: NO_PARENT,
      child_index: 0,
      data: NodeData::Root(0),
    });
    Self {
      source: Box::from(""),
      nodes,
      children_lists,
      owned_texts: Vec::new(),
    }
  }

  #[inline]
  fn parent_info(&self, id: NodeId) -> Option<ParentInfo> {
    self.nodes[id.idx()].parent_info()
  }

  #[inline]
  fn alloc(&mut self, data: NodeData) -> NodeId {
    let raw_id = u32::try_from(self.nodes.len()).expect("CST arena node limit exceeded");
    assert!(raw_id < NO_PARENT, "CST arena node limit exceeded");
    self.nodes.push(NodeEntry {
      parent: NO_PARENT,
      child_index: 0,
      data,
    });
    NodeId(raw_id)
  }

  #[inline]
  fn alloc_container(&mut self, kind: ContainerKind, children: Vec<NodeId>) -> NodeId {
    let list_idx = u32::try_from(self.children_lists.len()).expect("CST arena container limit exceeded");
    self.children_lists.push(children);
    let data = match kind {
      ContainerKind::Object => NodeData::Object(list_idx),
      ContainerKind::ObjectProp => NodeData::ObjectProp(list_idx),
      ContainerKind::Array => NodeData::Array(list_idx),
    };
    self.alloc(data)
  }

  #[inline]
  fn alloc_text(&mut self, value: String) -> TextRef {
    let idx = u32::try_from(self.owned_texts.len()).expect("CST arena text limit exceeded");
    self.owned_texts.push(value);
    TextRef {
      start: idx,
      len: OWNED_TEXT_TAG,
    }
  }

  #[inline]
  fn alloc_whitespace(&mut self, value: &str) -> TextRef {
    let static_idx = match value {
      " " => Some(0),
      "  " => Some(1),
      "    " => Some(2),
      "      " => Some(3),
      "        " => Some(4),
      "\t" => Some(5),
      "\t\t" => Some(6),
      _ => None,
    };
    if let Some(idx) = static_idx {
      TextRef {
        start: idx,
        len: STATIC_TEXT_TAG,
      }
    } else {
      self.alloc_text(value.to_string())
    }
  }

  #[inline]
  fn copy_whitespace_text(&mut self, text_ref: TextRef) -> TextRef {
    if text_ref.len < OWNED_TEXT_TAG {
      text_ref
    } else {
      let cloned = self.owned_texts[text_ref.start as usize].clone();
      self.alloc_text(cloned)
    }
  }

  #[inline]
  fn text(&self, text_ref: TextRef) -> &str {
    if text_ref.len < STATIC_TEXT_TAG {
      let start = text_ref.start as usize;
      &self.source[start..start + text_ref.len as usize]
    } else if text_ref.len == OWNED_TEXT_TAG {
      &self.owned_texts[text_ref.start as usize]
    } else {
      STATIC_TEXTS[text_ref.start as usize]
    }
  }

  #[inline]
  fn node_text(&self, id: NodeId) -> &str {
    let text_ref = match self.nodes[id.idx()].data {
      NodeData::StringLit(t)
      | NodeData::WordLit(t)
      | NodeData::NumberLit(t)
      | NodeData::Whitespace(t)
      | NodeData::Comment(t) => t,
      _ => unreachable!("expected text leaf node"),
    };
    self.text(text_ref)
  }

  fn set_node_text(&mut self, id: NodeId, value: String) {
    let text_ref = match self.nodes[id.idx()].data {
      NodeData::StringLit(t)
      | NodeData::WordLit(t)
      | NodeData::NumberLit(t)
      | NodeData::Whitespace(t)
      | NodeData::Comment(t) => t,
      _ => unreachable!("expected text leaf node"),
    };
    if text_ref.len == OWNED_TEXT_TAG {
      self.owned_texts[text_ref.start as usize] = value;
    } else {
      let new_ref = self.alloc_text(value);
      match &mut self.nodes[id.idx()].data {
        NodeData::StringLit(t)
        | NodeData::WordLit(t)
        | NodeData::NumberLit(t)
        | NodeData::Whitespace(t)
        | NodeData::Comment(t) => *t = new_ref,
        _ => unreachable!(),
      }
    }
  }

  #[inline]
  fn children_list_idx(&self, id: NodeId) -> usize {
    match self.nodes[id.idx()].data {
      NodeData::Root(idx) | NodeData::Object(idx) | NodeData::ObjectProp(idx) | NodeData::Array(idx) => idx as usize,
      _ => unreachable!("expected container node"),
    }
  }

  #[inline]
  fn children(&self, id: NodeId) -> &[NodeId] {
    let list_idx = self.children_list_idx(id);
    &self.children_lists[list_idx]
  }

  #[inline]
  fn children_mut(&mut self, id: NodeId) -> &mut Vec<NodeId> {
    let list_idx = self.children_list_idx(id);
    &mut self.children_lists[list_idx]
  }

  #[inline]
  fn is_container(&self, id: NodeId) -> bool {
    matches!(
      self.nodes[id.idx()].data,
      NodeData::Root(_) | NodeData::Object(_) | NodeData::ObjectProp(_) | NodeData::Array(_)
    )
  }

  #[inline]
  fn is_trivia(&self, id: NodeId) -> bool {
    matches!(
      self.nodes[id.idx()].data,
      NodeData::Whitespace(_) | NodeData::Newline(_) | NodeData::Comment(_)
    )
  }

  #[inline]
  fn is_token(&self, id: NodeId) -> bool {
    matches!(self.nodes[id.idx()].data, NodeData::Token(_))
  }

  #[inline]
  fn is_whitespace(&self, id: NodeId) -> bool {
    matches!(self.nodes[id.idx()].data, NodeData::Whitespace(_))
  }

  #[inline]
  fn is_newline(&self, id: NodeId) -> bool {
    matches!(self.nodes[id.idx()].data, NodeData::Newline(_))
  }

  #[inline]
  fn is_comment(&self, id: NodeId) -> bool {
    matches!(self.nodes[id.idx()].data, NodeData::Comment(_))
  }

  #[inline]
  fn is_line_comment(&self, id: NodeId) -> bool {
    matches!(self.nodes[id.idx()].data, NodeData::Comment(t) if self.text(t).starts_with("//"))
  }

  #[inline]
  fn is_multiline_comment(&self, id: NodeId) -> bool {
    matches!(
      self.nodes[id.idx()].data,
      NodeData::Comment(t) if self.text(t).as_bytes().iter().any(|&b| b == b'\n' || b == b'\r')
    )
  }

  #[inline]
  fn is_comma(&self, id: NodeId) -> bool {
    matches!(self.nodes[id.idx()].data, NodeData::Token(','))
  }

  #[inline]
  fn token_char(&self, id: NodeId) -> Option<char> {
    match self.nodes[id.idx()].data {
      NodeData::Token(c) => Some(c),
      _ => None,
    }
  }

  #[inline]
  fn is_element(&self, id: NodeId) -> bool {
    !self.is_trivia(id) && !self.is_token(id)
  }

  #[inline]
  fn container_delimiter_tokens(&self, id: NodeId) -> Option<(char, char)> {
    match self.nodes[id.idx()].data {
      NodeData::Object(_) => Some(('{', '}')),
      NodeData::Array(_) => Some(('[', ']')),
      _ => None,
    }
  }

  #[inline]
  fn has_surrounding_tokens(&self, container_id: NodeId) -> bool {
    self.has_surrounding_tokens_in_slice(container_id, self.children(container_id))
  }

  #[inline]
  fn has_surrounding_tokens_in_slice(&self, container_id: NodeId, children: &[NodeId]) -> bool {
    let Some((open, close)) = self.container_delimiter_tokens(container_id) else {
      return false;
    };
    children.len() >= 2
      && self.token_char(children[0]) == Some(open)
      && self.token_char(children[children.len() - 1]) == Some(close)
  }

  #[inline]
  fn is_container_item(&self, is_object: bool, child_id: NodeId) -> bool {
    if is_object {
      matches!(self.nodes[child_id.idx()].data, NodeData::ObjectProp(_))
    } else {
      self.is_element(child_id)
    }
  }

  fn last_container_item(&self, container_id: NodeId) -> Option<NodeId> {
    let is_object = matches!(self.nodes[container_id.idx()].data, NodeData::Object(_));
    self
      .children(container_id)
      .iter()
      .rev()
      .copied()
      .find(|&id| self.is_container_item(is_object, id))
  }

  fn is_connected_to_root(&self, mut id: NodeId) -> bool {
    while let Some(info) = self.parent_info(id) {
      id = info.parent;
    }
    id == ROOT_NODE_ID
  }

  fn node(&self, arena: &ArenaRef, id: NodeId) -> CstNode {
    match self.nodes[id.idx()].data {
      NodeData::Root(_) => CstNode::Container(CstContainerNode::Root(CstRootNode(Rc::clone(arena)))),
      NodeData::Object(_) => CstNode::Container(CstContainerNode::Object(CstObject(NodeHandle::new(arena, id)))),
      NodeData::ObjectProp(_) => {
        CstNode::Container(CstContainerNode::ObjectProp(CstObjectProp(NodeHandle::new(arena, id))))
      }
      NodeData::Array(_) => CstNode::Container(CstContainerNode::Array(CstArray(NodeHandle::new(arena, id)))),
      NodeData::BooleanLit(_) => CstNode::Leaf(CstLeafNode::BooleanLit(CstBooleanLit(NodeHandle::new(arena, id)))),
      NodeData::NullKeyword => CstNode::Leaf(CstLeafNode::NullKeyword(CstNullKeyword(NodeHandle::new(arena, id)))),
      NodeData::NumberLit(_) => CstNode::Leaf(CstLeafNode::NumberLit(CstNumberLit(NodeHandle::new(arena, id)))),
      NodeData::StringLit(_) => CstNode::Leaf(CstLeafNode::StringLit(CstStringLit(NodeHandle::new(arena, id)))),
      NodeData::WordLit(_) => CstNode::Leaf(CstLeafNode::WordLit(CstWordLit(NodeHandle::new(arena, id)))),
      NodeData::Token(_) => CstNode::Leaf(CstLeafNode::Token(CstToken(NodeHandle::new(arena, id)))),
      NodeData::Whitespace(_) => CstNode::Leaf(CstLeafNode::Whitespace(CstWhitespace(NodeHandle::new(arena, id)))),
      NodeData::Newline(_) => CstNode::Leaf(CstLeafNode::Newline(CstNewline(NodeHandle::new(arena, id)))),
      NodeData::Comment(_) => CstNode::Leaf(CstLeafNode::Comment(CstComment(NodeHandle::new(arena, id)))),
    }
  }

  fn container_node(&self, arena: &ArenaRef, id: NodeId) -> CstContainerNode {
    match self.nodes[id.idx()].data {
      NodeData::Root(_) => CstContainerNode::Root(CstRootNode(Rc::clone(arena))),
      NodeData::Object(_) => CstContainerNode::Object(CstObject(NodeHandle::new(arena, id))),
      NodeData::ObjectProp(_) => CstContainerNode::ObjectProp(CstObjectProp(NodeHandle::new(arena, id))),
      NodeData::Array(_) => CstContainerNode::Array(CstArray(NodeHandle::new(arena, id))),
      _ => unreachable!("parent node must be a container"),
    }
  }

  fn root_value_id(&self) -> Option<NodeId> {
    self
      .children(ROOT_NODE_ID)
      .iter()
      .copied()
      .find(|&id| !self.is_trivia(id))
  }

  fn prop_name_index_and_id(&self, prop_id: NodeId) -> Option<(usize, NodeId)> {
    for (index, &child_id) in self.children(prop_id).iter().enumerate() {
      match self.nodes[child_id.idx()].data {
        NodeData::StringLit(_) | NodeData::WordLit(_) => return Some((index, child_id)),
        NodeData::Token(':') => return None,
        _ => {
          // someone may have manipulated this object such that this is no longer there
        }
      }
    }
    None
  }

  fn prop_name_id(&self, prop_id: NodeId) -> Option<NodeId> {
    self.prop_name_index_and_id(prop_id).map(|(_, id)| id)
  }

  fn prop_decoded_name(&self, prop_id: NodeId) -> Option<String> {
    let name_id = self.prop_name_id(prop_id)?;
    match self.nodes[name_id.idx()].data {
      NodeData::StringLit(text_ref) => crate::string::parse_string(self.text(text_ref))
        .ok()
        .map(|s| s.into_owned()),
      NodeData::WordLit(text_ref) => Some(self.text(text_ref).to_string()),
      _ => None,
    }
  }

  fn prop_has_name(&self, prop_id: NodeId, name: &str) -> bool {
    let Some(name_id) = self.prop_name_id(prop_id) else {
      return false;
    };
    match self.nodes[name_id.idx()].data {
      NodeData::StringLit(text_ref) => {
        let raw = self.text(text_ref);
        let bytes = raw.as_bytes();
        // every escape sequence strictly shrinks byte length, so a valid literal has
        // `raw.len() == name.len() + 2` when unescaped and `raw.len() > name.len() + 2` when escaped
        let expected_unescaped_len = name.len() + 2;
        if bytes.len() < expected_unescaped_len {
          return false;
        }
        if bytes.len() == expected_unescaped_len {
          if &bytes[1..bytes.len() - 1] != name.as_bytes() {
            return false;
          }
        } else if !bytes.contains(&b'\\') {
          return false;
        }
        crate::string::parse_string(raw).ok().as_deref() == Some(name)
      }
      NodeData::WordLit(text_ref) => self.text(text_ref) == name,
      _ => false,
    }
  }

  fn prop_value_id(&self, prop_id: NodeId) -> Option<NodeId> {
    let (name_index, _) = self.prop_name_index_and_id(prop_id)?;
    self.prop_value_id_after(prop_id, name_index)
  }

  fn prop_value_id_after(&self, prop_id: NodeId, name_index: usize) -> Option<NodeId> {
    let mut children = self.children(prop_id)[name_index + 1..].iter().copied();

    // first, skip over the colon token
    for child_id in children.by_ref() {
      if matches!(self.nodes[child_id.idx()].data, NodeData::Token(':')) {
        break;
      }
    }

    // now find the value
    for child_id in children {
      match self.nodes[child_id.idx()].data {
        NodeData::BooleanLit(_)
        | NodeData::NullKeyword
        | NodeData::NumberLit(_)
        | NodeData::StringLit(_)
        | NodeData::WordLit(_)
        | NodeData::Object(_)
        | NodeData::Array(_) => return Some(child_id),
        NodeData::Root(_) | NodeData::ObjectProp(_) => return None,
        NodeData::Token(_) | NodeData::Whitespace(_) | NodeData::Newline(_) | NodeData::Comment(_) => {
          // ignore
        }
      }
    }
    None
  }

  #[cfg(feature = "serde_json")]
  fn prop_decoded_name_and_value_id(&self, prop_id: NodeId) -> Option<(String, NodeId)> {
    let (name_index, name_id) = self.prop_name_index_and_id(prop_id)?;
    let value_id = self.prop_value_id_after(prop_id, name_index)?;
    let name = match self.nodes[name_id.idx()].data {
      NodeData::StringLit(text_ref) => crate::string::parse_string(self.text(text_ref))
        .ok()
        .map(|s| s.into_owned())?,
      NodeData::WordLit(text_ref) => self.text(text_ref).to_string(),
      _ => return None,
    };
    Some((name, value_id))
  }

  fn newline_kind(&self) -> CstNewlineKind {
    let root_children = self.children(ROOT_NODE_ID);
    let mut first_container: Option<NodeId> = None;
    let mut container_count = 0usize;
    for &child_id in root_children {
      match self.nodes[child_id.idx()].data {
        NodeData::Newline(kind) => return kind,
        NodeData::Root(_) | NodeData::Object(_) | NodeData::ObjectProp(_) | NodeData::Array(_) => {
          if first_container.is_none() {
            first_container = Some(child_id);
          }
          container_count += 1;
        }
        _ => {}
      }
    }

    let Some(first_id) = first_container else {
      return CstNewlineKind::LineFeed;
    };

    // fast path: a normal document has a single root value container; scan it directly before
    // allocating a BFS queue
    if container_count == 1 {
      let mut has_nested = false;
      for &child_id in self.children(first_id) {
        match self.nodes[child_id.idx()].data {
          NodeData::Newline(kind) => return kind,
          NodeData::Root(_) | NodeData::Object(_) | NodeData::ObjectProp(_) | NodeData::Array(_) => {
            has_nested = true;
          }
          _ => {}
        }
      }
      if !has_nested {
        return CstNewlineKind::LineFeed;
      }
    }

    let mut queue: VecDeque<NodeId> = VecDeque::new();
    if container_count == 1 {
      for &child_id in self.children(first_id) {
        if self.is_container(child_id) {
          queue.push_back(child_id);
        }
      }
    } else {
      for &child_id in root_children {
        if self.is_container(child_id) {
          queue.push_back(child_id);
        }
      }
    }

    while let Some(container_id) = queue.pop_front() {
      for &child_id in self.children(container_id) {
        match self.nodes[child_id.idx()].data {
          NodeData::Root(_) | NodeData::Object(_) | NodeData::ObjectProp(_) | NodeData::Array(_) => {
            queue.push_back(child_id);
          }
          NodeData::Newline(kind) => return kind,
          _ => {}
        }
      }
    }
    CstNewlineKind::LineFeed
  }

  fn find_trailing_comma_index(&self, children: &[NodeId], index: usize) -> Option<usize> {
    for (offset, &sibling_id) in children[index + 1..].iter().enumerate() {
      match self.nodes[sibling_id.idx()].data {
        NodeData::Token(',') => return Some(index + 1 + offset),
        NodeData::Whitespace(_) | NodeData::Newline(_) | NodeData::Comment(_) => {}
        _ => return None,
      }
    }
    None
  }

  fn find_trailing_comma_id(&self, node_id: NodeId) -> Option<NodeId> {
    let parent_info = self.parent_info(node_id)?;
    let children = self.children(parent_info.parent);
    let comma_idx = self.find_trailing_comma_index(children, parent_info.child_index)?;
    Some(children[comma_idx])
  }

  fn has_blank_line_ids(&self, run: impl IntoIterator<Item = NodeId>) -> bool {
    let mut ended_a_line = false;
    for id in run {
      if self.is_newline(id) {
        if ended_a_line {
          return true;
        }
        ended_a_line = true;
      } else if !self.is_whitespace(id) {
        ended_a_line = false;
      }
    }
    false
  }

  fn has_blank_line_before(&self, id: NodeId) -> bool {
    let Some(parent_info) = self.parent_info(id) else {
      return false;
    };
    let siblings = &self.children(parent_info.parent)[..parent_info.child_index];
    self.has_blank_line_ids(siblings.iter().rev().copied().take_while(|&sid| self.is_trivia(sid)))
  }

  fn indent_text_cow(&self, id: NodeId) -> Option<Cow<'_, str>> {
    let parent_info = self.parent_info(id)?;
    let siblings = &self.children(parent_info.parent)[..parent_info.child_index];
    let allow_start_of_file = matches!(self.nodes[parent_info.parent.idx()].data, NodeData::Root(_));
    self.indent_text_from_rev_siblings(siblings.iter().rev().copied(), allow_start_of_file)
  }

  fn indent_text_from_rev_siblings(
    &self,
    rev_siblings: impl Iterator<Item = NodeId>,
    allow_start_of_file: bool,
  ) -> Option<Cow<'_, str>> {
    let mut last_whitespace: Option<Cow<'_, str>> = None;
    for prev_id in rev_siblings {
      match self.nodes[prev_id.idx()].data {
        NodeData::Newline(_) => {
          return last_whitespace.filter(|s| !s.is_empty());
        }
        NodeData::Whitespace(text_ref) => {
          let ws = self.text(text_ref);
          last_whitespace = match last_whitespace {
            Some(existing) => {
              let mut combined = String::with_capacity(ws.len() + existing.len());
              combined.push_str(ws);
              combined.push_str(&existing);
              Some(Cow::Owned(combined))
            }
            None => Some(Cow::Borrowed(ws)),
          };
        }
        NodeData::Comment(_) => {
          last_whitespace = None;
        }
        _ => return None,
      }
    }
    if !allow_start_of_file {
      return None;
    }
    // a leading BOM at the start of the file is not indentation
    let text = last_whitespace?;
    let trimmed = text.trim_start_matches('\u{FEFF}');
    if trimmed.is_empty() {
      None
    } else if trimmed.len() == text.len() {
      Some(text)
    } else {
      match text {
        Cow::Borrowed(b) => Some(Cow::Borrowed(b.trim_start_matches('\u{FEFF}'))),
        Cow::Owned(_) => Some(Cow::Owned(trimmed.to_string())),
      }
    }
  }

  fn single_indent_text_cow(&self) -> Option<Cow<'static, str>> {
    let root_value_id = self.root_value_id()?;
    if !self.is_container(root_value_id) {
      return None;
    }
    let root_indent = self.indent_text_cow(root_value_id).unwrap_or_default();
    for &child_id in self.children(root_value_id) {
      if !self.is_element(child_id) {
        continue;
      }
      if let Some(child_indent) = self.indent_text_cow(child_id)
        && let Some(single_indent) = child_indent.strip_prefix(root_indent.as_ref())
        && !single_indent.is_empty()
      {
        return Some(intern_static_indent(single_indent));
      }
    }
    None
  }

  fn single_indent_text(&self) -> Option<String> {
    self.single_indent_text_cow().map(Cow::into_owned)
  }

  fn discover_root_single_indent(&self, root_indent: &str) -> Option<Cow<'static, str>> {
    if let Some(single_indent) = self.single_indent_text_cow() {
      return Some(single_indent);
    }
    // fall back to indented comments in an otherwise empty root container
    let root_value_id = self.root_value_id()?;
    if !self.is_container(root_value_id) {
      return None;
    }
    for &child_id in self.children(root_value_id) {
      if self.is_comment(child_id)
        && let Some(child_indent) = self.indent_text_cow(child_id)
        && let Some(single_indent) = child_indent.strip_prefix(root_indent)
        && !single_indent.is_empty()
      {
        return Some(intern_static_indent(single_indent));
      }
    }
    None
  }

  fn compute_indents(&self, node_id: NodeId) -> Indents {
    let mut indent_level = 0usize;
    let effective_node_indent = self.indent_text_cow(node_id).or_else(|| {
      let parent_id = self.parent_info(node_id)?.parent;
      if matches!(self.nodes[parent_id.idx()].data, NodeData::ObjectProp(_)) {
        self.indent_text_cow(parent_id)
      } else {
        None
      }
    });
    let mut stored_last_indent = effective_node_indent.clone();

    let mut cur = node_id;
    let mut next_ancestor = self.parent_info(cur).map(|p| p.parent);
    while let Some(anc) = next_ancestor
      && matches!(self.nodes[anc.idx()].data, NodeData::ObjectProp(_))
    {
      cur = anc;
      next_ancestor = self.parent_info(anc).map(|p| p.parent);
    }

    let mut reached_root = cur == ROOT_NODE_ID;
    while let Some(ancestor) = next_ancestor {
      if ancestor == ROOT_NODE_ID {
        reached_root = true;
        break;
      }
      next_ancestor = self.parent_info(ancestor).map(|p| p.parent);

      if let Some(parent_of_ancestor) = next_ancestor
        && matches!(self.nodes[parent_of_ancestor.idx()].data, NodeData::ObjectProp(_))
      {
        continue;
      }

      indent_level += 1;

      if let Some(indent_text) = self.indent_text_cow(ancestor) {
        match stored_last_indent {
          Some(last_indent) => {
            if let Some(single_indent_text) = last_indent.strip_prefix(indent_text.as_ref())
              && !single_indent_text.is_empty()
            {
              return Indents {
                current_indent: format_indent(&last_indent, single_indent_text, indent_level - 1),
                single_indent: intern_static_indent(single_indent_text),
              };
            }
            stored_last_indent = None;
          }
          None => {
            stored_last_indent = Some(indent_text);
          }
        }
      } else {
        stored_last_indent = None;
      }
    }

    let root_indent = if reached_root {
      self
        .root_value_id()
        .and_then(|v| self.indent_text_cow(v))
        .unwrap_or_default()
    } else {
      Cow::Borrowed("")
    };

    if indent_level == 1
      && let Some(indent_text) = effective_node_indent
    {
      let single_indent = indent_text
        .strip_prefix(root_indent.as_ref())
        .filter(|s| !s.is_empty())
        .map(intern_static_indent)
        .or_else(|| {
          if reached_root {
            self.discover_root_single_indent(root_indent.as_ref())
          } else {
            None
          }
        })
        .unwrap_or(Cow::Borrowed("  "));
      return Indents {
        current_indent: intern_static_indent(&indent_text),
        single_indent,
      };
    }

    // try to discover the single indent level by looking at the root node's children
    if reached_root && let Some(single_indent) = self.discover_root_single_indent(root_indent.as_ref()) {
      return Indents {
        current_indent: format_indent(root_indent.as_ref(), &single_indent, indent_level),
        single_indent,
      };
    }

    // assume two space indentation
    let single_indent = Cow::Borrowed("  ");
    Indents {
      current_indent: format_indent(root_indent.as_ref(), &single_indent, indent_level),
      single_indent,
    }
  }

  fn container_uses_trailing_commas(&self, container_id: NodeId) -> Option<bool> {
    let is_object = match self.nodes[container_id.idx()].data {
      NodeData::Object(_) => true,
      NodeData::Array(_) => false,
      _ => return None,
    };
    let children = self.children(container_id);
    let last_idx = children
      .iter()
      .rposition(|&cid| self.is_container_item(is_object, cid))?;
    if self.find_trailing_comma_index(children, last_idx).is_some() {
      Some(true)
    } else if children.iter().any(|&cid| self.is_newline(cid)) {
      Some(false)
    } else {
      None
    }
  }

  fn uses_trailing_commas(&self, node_id: NodeId) -> bool {
    if self.is_container(node_id) {
      if let Some(result) = self.container_uses_trailing_commas(node_id) {
        return result;
      }
      let mut pending: VecDeque<NodeId> = VecDeque::new();
      for &child_id in self.children(node_id) {
        if self.is_container(child_id) {
          pending.push_back(child_id);
        }
      }
      while let Some(current_id) = pending.pop_front() {
        if let Some(result) = self.container_uses_trailing_commas(current_id) {
          return result;
        }
        for &child_id in self.children(current_id) {
          if self.is_container(child_id) {
            pending.push_back(child_id);
          }
        }
      }
    }

    let mut cur = node_id;
    while let Some(parent_info) = self.parent_info(cur) {
      if let Some(result) = self.container_uses_trailing_commas(parent_info.parent) {
        return result;
      }
      cur = parent_info.parent;
    }

    false
  }

  fn has_separating_newline_in_slice(&self, slice: &[NodeId]) -> bool {
    for &id in slice {
      if self.is_newline(id) {
        return true;
      } else if !self.is_trivia(id) {
        return false;
      }
    }
    false
  }

  fn trailing_owned_comment_end(&self, container_id: NodeId, anchor_idx: usize) -> usize {
    let children = self.children(container_id);
    let mut end = anchor_idx + 1;
    let mut idx = end;
    let mut last_comment_idx: Option<usize> = None;
    while idx < children.len() {
      let cid = children[idx];
      match self.nodes[cid.idx()].data {
        NodeData::Whitespace(_) => {
          idx += 1;
        }
        NodeData::Newline(_) => {
          if let Some(c_idx) = last_comment_idx {
            end = c_idx + 1;
          }
          return end;
        }
        NodeData::Comment(_) => {
          if self.is_multiline_comment(cid) {
            let mut has_following_non_trivia = false;
            for &rest_id in &children[idx + 1..] {
              match self.nodes[rest_id.idx()].data {
                NodeData::Whitespace(_) => {}
                NodeData::Newline(_) => break,
                NodeData::Comment(_) => {
                  if self.is_multiline_comment(rest_id) {
                    break;
                  }
                }
                _ => {
                  has_following_non_trivia = true;
                  break;
                }
              }
            }
            if !has_following_non_trivia {
              end = idx + 1;
              last_comment_idx = None;
              idx += 1;
              continue;
            } else {
              if let Some(c_idx) = last_comment_idx {
                end = c_idx + 1;
              }
              return end;
            }
          }
          last_comment_idx = Some(idx);
          idx += 1;
        }
        _ => {
          return end;
        }
      }
    }
    if let Some(c_idx) = last_comment_idx {
      end = c_idx + 1;
    }
    end
  }

  fn reindex_children_from(&mut self, parent_id: NodeId, start: usize) {
    let list_idx = self.children_list_idx(parent_id);
    let children = &self.children_lists[list_idx];
    for (i, &child_id) in children.iter().enumerate().skip(start) {
      let entry = &mut self.nodes[child_id.idx()];
      entry.parent = parent_id.0;
      entry.child_index = u32::try_from(i).expect("CST child count limit exceeded");
    }
  }

  #[inline]
  fn append_child(&mut self, parent_id: NodeId, child_id: NodeId) {
    let list_idx = self.children_list_idx(parent_id);
    let children = &mut self.children_lists[list_idx];
    let child_index = u32::try_from(children.len()).expect("CST child count limit exceeded");
    children.push(child_id);
    let entry = &mut self.nodes[child_id.idx()];
    entry.parent = parent_id.0;
    entry.child_index = child_index;
  }

  #[inline]
  fn replace_child_at(&mut self, parent_id: NodeId, index: usize, new_child_id: NodeId) {
    let list_idx = self.children_list_idx(parent_id);
    let old_child_id = std::mem::replace(&mut self.children_lists[list_idx][index], new_child_id);
    self.nodes[old_child_id.idx()].parent = NO_PARENT;
    let entry = &mut self.nodes[new_child_id.idx()];
    entry.parent = parent_id.0;
    entry.child_index = u32::try_from(index).expect("CST child count limit exceeded");
  }

  fn insert_child(&mut self, parent_id: NodeId, index: Option<&mut usize>, child_id: NodeId) {
    match index {
      Some(index) => {
        let insert_index = *index;
        *index += 1;
        self.children_mut(parent_id).insert(insert_index, child_id);
        self.reindex_children_from(parent_id, insert_index);
      }
      None => self.append_child(parent_id, child_id),
    }
  }

  fn set_children(&mut self, parent_id: NodeId, new_children: Vec<NodeId>) {
    let old = std::mem::replace(self.children_mut(parent_id), new_children);
    // a child that isn't in the new list has left the tree, so it loses its parent
    for old_id in old {
      self.nodes[old_id.idx()].parent = NO_PARENT;
    }
    self.reindex_children_from(parent_id, 0);
  }

  fn clear_children(&mut self, parent_id: NodeId) {
    let children = std::mem::take(self.children_mut(parent_id));
    for child_id in children {
      self.nodes[child_id.idx()].parent = NO_PARENT;
    }
  }

  fn remove_child_set_no_parent(&mut self, parent_id: NodeId, index: usize) {
    let removed = {
      let children = self.children_mut(parent_id);
      if index < children.len() {
        Some(children.remove(index))
      } else {
        None
      }
    };
    if let Some(child_id) = removed {
      self.nodes[child_id.idx()].parent = NO_PARENT;
      self.reindex_children_from(parent_id, index);
    }
  }

  fn replace_node(&mut self, node_id: NodeId, replacement: InsertValue) -> Option<NodeId> {
    let parent_info = self.parent_info(node_id)?;
    let parent_id = parent_info.parent;
    let indents = if matches!(self.nodes[parent_id.idx()].data, NodeData::ObjectProp(_)) {
      self.compute_indents(parent_id)
    } else {
      self.compute_indents(node_id)
    };
    let style_info = StyleInfo {
      newline_kind: if self.is_connected_to_root(parent_id) {
        self.newline_kind()
      } else {
        CstNewlineKind::LineFeed
      },
      uses_trailing_commas: self.uses_trailing_commas(node_id),
    };
    let new_id = self.build_input_value(replacement, &style_info, &indents);
    self.replace_child_at(parent_id, parent_info.child_index, new_id);
    Some(new_id)
  }

  fn set_root_value(&mut self, root_value: CstInputValue) {
    let style_info = StyleInfo {
      newline_kind: self.newline_kind(),
      uses_trailing_commas: self.uses_trailing_commas(ROOT_NODE_ID),
    };
    let mut indents = self.compute_indents(ROOT_NODE_ID);
    if let Some(existing_id) = self.root_value_id() {
      let existing_index = self.nodes[existing_id.idx()].child_index as usize;
      let new_id = self.build_input_value(InsertValue::Value(root_value), &style_info, &indents);
      self.replace_child_at(ROOT_NODE_ID, existing_index, new_id);
      return;
    }

    let mut index = {
      let children = self.children(ROOT_NODE_ID);
      if children.last().is_some_and(|&id| self.is_newline(id)) {
        children.len() - 1
      } else {
        children.len()
      }
    };
    let prev_is_comment = index > 0 && self.is_comment(self.children(ROOT_NODE_ID)[index - 1]);
    if prev_is_comment {
      // insert a newline if the last node before is a comment
      let nl = self.alloc(NodeData::Newline(style_info.newline_kind));
      self.insert_child(ROOT_NODE_ID, Some(&mut index), nl);
    }
    let needs_trailing_newline = index >= self.children(ROOT_NODE_ID).len();
    if needs_trailing_newline {
      let nl = self.alloc(NodeData::Newline(style_info.newline_kind));
      self.insert_child(ROOT_NODE_ID, Some(&mut index), nl);
      index -= 1;
    }
    if let Some(line_indent) =
      self.indent_text_from_rev_siblings(self.children(ROOT_NODE_ID)[..index].iter().rev().copied(), true)
    {
      indents.current_indent = intern_static_indent(&line_indent);
    }
    let new_id = self.build_input_value(InsertValue::Value(root_value), &style_info, &indents);
    self.insert_child(ROOT_NODE_ID, Some(&mut index), new_id);
  }

  fn set_object_prop_value(&mut self, prop_id: NodeId, replacement: CstInputValue) {
    let maybe_value_id = self.prop_value_id(prop_id);
    let indents = self.compute_indents(prop_id);
    let style_info = StyleInfo {
      newline_kind: if self.is_connected_to_root(prop_id) {
        self.newline_kind()
      } else {
        CstNewlineKind::LineFeed
      },
      uses_trailing_commas: self.uses_trailing_commas(maybe_value_id.unwrap_or(prop_id)),
    };
    let new_id = self.build_input_value(InsertValue::Value(replacement), &style_info, &indents);
    match maybe_value_id {
      Some(existing_id) => {
        let value_index = self.nodes[existing_id.idx()].child_index as usize;
        self.replace_child_at(prop_id, value_index, new_id);
      }
      None => {
        self.append_child(prop_id, new_id);
      }
    }
  }

  fn trim_inner_start_and_end_blanklines(&mut self, container_id: NodeId) {
    let (front_remove, back_remove) = {
      let children = self.children(container_id);
      if !self.has_surrounding_tokens_in_slice(container_id, children) {
        return;
      }

      let inner_end = children.len() - 1;
      let mut i = 1;

      // scan forward past the first newline, then mark immediately following blank lines
      let mut front_remove = 0..0;
      while i < inner_end && self.is_whitespace(children[i]) {
        i += 1;
      }
      if i < inner_end {
        if self.is_newline(children[i]) {
          i += 1;
          let start = i;
          let mut end = i;
          while i < inner_end {
            if self.is_whitespace(children[i]) {
              i += 1;
            } else if self.is_newline(children[i]) {
              i += 1;
              end = i;
            } else {
              i += 1;
              break;
            }
          }
          front_remove = start..end;
        } else {
          i += 1;
        }
      }

      // scan backward over the unconsumed remainder past the last newline, then mark preceding blank lines
      let mut back_remove = 0..0;
      let mut j = inner_end;
      while j > i && self.is_whitespace(children[j - 1]) {
        j -= 1;
      }
      if j > i && self.is_newline(children[j - 1]) {
        j -= 1;
        let end = j;
        let mut start = j;
        while j > i {
          if self.is_whitespace(children[j - 1]) {
            j -= 1;
          } else if self.is_newline(children[j - 1]) {
            j -= 1;
            start = j;
          } else {
            break;
          }
        }
        back_remove = start..end;
      }

      if front_remove.is_empty() && back_remove.is_empty() {
        return;
      }
      (front_remove, back_remove)
    };

    let list_idx = self.children_list_idx(container_id);
    if !back_remove.is_empty() {
      for &id in &self.children_lists[list_idx][back_remove.clone()] {
        self.nodes[id.idx()].parent = NO_PARENT;
      }
      self.children_lists[list_idx].drain(back_remove.clone());
    }
    if !front_remove.is_empty() {
      for &id in &self.children_lists[list_idx][front_remove.clone()] {
        self.nodes[id.idx()].parent = NO_PARENT;
      }
      self.children_lists[list_idx].drain(front_remove.clone());
    }
    let reindex_start = if !front_remove.is_empty() {
      front_remove.start
    } else {
      back_remove.start
    };
    self.reindex_children_from(container_id, reindex_start);
  }

  fn ensure_multiline(&mut self, container_id: NodeId) -> bool {
    {
      let children = self.children(container_id);
      if !self.has_surrounding_tokens_in_slice(container_id, children) || children.iter().any(|&c| self.is_newline(c)) {
        return false;
      }
    }

    let indents = self.compute_indents(container_id);
    let child_indents = indents.indent();
    let newline_kind = if self.is_connected_to_root(container_id) {
      self.newline_kind()
    } else {
      CstNewlineKind::LineFeed
    };

    let list_idx = self.children_list_idx(container_id);
    let old_children = std::mem::take(&mut self.children_lists[list_idx]);
    let mut new_children = Vec::with_capacity(old_children.len() * 2 + 2);
    let mut iter = old_children.into_iter();
    let (Some(open), Some(close)) = (iter.next(), iter.next_back()) else {
      unreachable!();
    };
    new_children.push(open);

    // insert a newline at the start of every part
    let mut trailing_whitespace: Vec<NodeId> = Vec::new();
    while let Some(child) = iter.next() {
      if self.is_whitespace(child) {
        self.nodes[child.idx()].parent = NO_PARENT;
        continue;
      }

      new_children.push(self.alloc(NodeData::Newline(newline_kind)));
      if !child_indents.current_indent.is_empty() {
        let ws_text = self.alloc_whitespace(&child_indents.current_indent);
        new_children.push(self.alloc(NodeData::Whitespace(ws_text)));
      }
      new_children.push(child);

      // consume the next tokens until the next comma
      trailing_whitespace.clear();
      for next_child in iter.by_ref() {
        if self.is_whitespace(next_child) {
          trailing_whitespace.push(next_child);
        } else {
          new_children.append(&mut trailing_whitespace);
          let is_comma = self.is_comma(next_child);
          new_children.push(next_child);
          if is_comma {
            break;
          }
        }
      }
      for detached_ws in trailing_whitespace.drain(..) {
        self.nodes[detached_ws.idx()].parent = NO_PARENT;
      }
    }

    // insert the last newline
    new_children.push(self.alloc(NodeData::Newline(newline_kind)));
    if !indents.current_indent.is_empty() {
      let ws_text = self.alloc_whitespace(&indents.current_indent);
      new_children.push(self.alloc(NodeData::Whitespace(ws_text)));
    }
    new_children.push(close);

    self.children_lists[list_idx] = new_children;
    self.reindex_children_from(container_id, 0);
    true
  }

  fn insert_or_append_to_container(
    &mut self,
    container_id: NodeId,
    index: Option<usize>,
    value: InsertValue,
    uses_trailing_commas: bool,
  ) -> NodeId {
    self.trim_inner_start_and_end_blanklines(container_id);

    let is_object = matches!(self.nodes[container_id.idx()].data, NodeData::Object(_));
    let (first_element_id, previous_node_id, next_node_id) = {
      let children = self.children(container_id);
      match index {
        None => {
          let first = children
            .iter()
            .copied()
            .find(|&cid| self.is_container_item(is_object, cid));
          let prev = if first.is_some() {
            children
              .iter()
              .rev()
              .copied()
              .find(|&cid| self.is_container_item(is_object, cid))
          } else {
            None
          };
          (first, prev, None)
        }
        Some(target_idx) => {
          let mut first = None;
          let mut prev = None;
          let mut next = None;
          let mut count = 0usize;
          for &cid in children {
            if !self.is_container_item(is_object, cid) {
              continue;
            }
            if count == 0 {
              first = Some(cid);
            }
            if count == target_idx {
              next = Some(cid);
              break;
            }
            prev = Some(cid);
            count += 1;
          }
          (first, prev, next)
        }
      }
    };
    let elements_is_empty = first_element_id.is_none();

    let style_info = StyleInfo {
      newline_kind: if self.is_connected_to_root(container_id) {
        self.newline_kind()
      } else {
        CstNewlineKind::LineFeed
      },
      uses_trailing_commas,
    };
    let indents = self.compute_indents(container_id);
    let child_indents = first_element_id
      .map(|id| self.compute_indents(id))
      .unwrap_or_else(|| indents.indent());
    let has_newline = self.children(container_id).iter().any(|&cid| self.is_newline(cid));
    let force_multiline = has_newline
      || match &value {
        InsertValue::Value(v) => v.force_multiline(),
        InsertValue::Property(..) => true,
      };

    let mut prepend_comma = false;
    let insert_index = if let Some(prev_id) = previous_node_id {
      if let Some(comma_id) = self.find_trailing_comma_id(prev_id) {
        let comma_idx = self.nodes[comma_id.idx()].child_index as usize;
        self.trailing_owned_comment_end(container_id, comma_idx)
      } else {
        let prev_idx = self.nodes[prev_id.idx()].child_index as usize;
        let comment_end = self.trailing_owned_comment_end(container_id, prev_idx);
        if comment_end == prev_idx + 1 {
          prepend_comma = true;
          prev_idx + 1
        } else {
          let mut comma_pos = prev_idx + 1;
          let comma = self.alloc(NodeData::Token(','));
          self.insert_child(container_id, Some(&mut comma_pos), comma);
          self.trailing_owned_comment_end(container_id, prev_idx + 1)
        }
      }
    } else {
      let delimiters = self.container_delimiter_tokens(container_id);
      let children = self.children(container_id);
      if elements_is_empty {
        let has_close =
          delimiters.is_some_and(|(_, close)| children.last().and_then(|&c| self.token_char(c)) == Some(close));
        let mut idx = if has_close { children.len() - 1 } else { children.len() };
        while idx > 0 && (self.is_whitespace(children[idx - 1]) || self.is_newline(children[idx - 1])) {
          idx -= 1;
        }
        idx
      } else if delimiters.is_some_and(|(open, _)| children.first().and_then(|&c| self.token_char(c)) == Some(open)) {
        self.trailing_owned_comment_end(container_id, 0)
      } else {
        0
      }
    };

    let inserted_id = self.build_input_value(value, &style_info, &child_indents);

    let mut to_insert = [NodeId(0); 8];
    let mut to_insert_len = 0usize;
    let mut push_id = |id: NodeId| {
      to_insert[to_insert_len] = id;
      to_insert_len += 1;
    };

    if prepend_comma {
      push_id(self.alloc(NodeData::Token(',')));
    }
    if previous_node_id.is_some() {
      if force_multiline {
        push_id(self.alloc(NodeData::Newline(style_info.newline_kind)));
        if !child_indents.current_indent.is_empty() {
          let ws = self.alloc_whitespace(&child_indents.current_indent);
          push_id(self.alloc(NodeData::Whitespace(ws)));
        }
      } else {
        let ws = self.alloc_whitespace(" ");
        push_id(self.alloc(NodeData::Whitespace(ws)));
      }
    } else if force_multiline {
      push_id(self.alloc(NodeData::Newline(style_info.newline_kind)));
      if !child_indents.current_indent.is_empty() {
        let ws = self.alloc_whitespace(&child_indents.current_indent);
        push_id(self.alloc(NodeData::Whitespace(ws)));
      }
    }
    push_id(inserted_id);

    let mut remove_ws_end = insert_index;
    if next_node_id.is_some() {
      push_id(self.alloc(NodeData::Token(',')));
      if force_multiline {
        let needs_newline = !self.has_separating_newline_in_slice(&self.children(container_id)[insert_index..]);
        if needs_newline {
          let children = self.children(container_id);
          while remove_ws_end < children.len() && self.is_whitespace(children[remove_ws_end]) {
            remove_ws_end += 1;
          }
          push_id(self.alloc(NodeData::Newline(style_info.newline_kind)));
          if !child_indents.current_indent.is_empty() {
            let ws = self.alloc_whitespace(&child_indents.current_indent);
            push_id(self.alloc(NodeData::Whitespace(ws)));
          }
        }
      } else if !self
        .children(container_id)
        .get(insert_index)
        .is_some_and(|&id| self.is_whitespace(id))
      {
        let ws = self.alloc_whitespace(" ");
        push_id(self.alloc(NodeData::Whitespace(ws)));
      }
    } else {
      if style_info.uses_trailing_commas && force_multiline {
        push_id(self.alloc(NodeData::Token(',')));
      }
      if elements_is_empty && force_multiline {
        {
          let children = self.children(container_id);
          while remove_ws_end < children.len() && self.is_whitespace(children[remove_ws_end]) {
            remove_ws_end += 1;
          }
        }
        if !self.has_separating_newline_in_slice(&self.children(container_id)[remove_ws_end..]) {
          push_id(self.alloc(NodeData::Newline(style_info.newline_kind)));
          if !indents.current_indent.is_empty() {
            let ws = self.alloc_whitespace(&indents.current_indent);
            push_id(self.alloc(NodeData::Whitespace(ws)));
          }
        }
      }
    }

    let list_idx = self.children_list_idx(container_id);
    if remove_ws_end > insert_index {
      for &detached_id in &self.children_lists[list_idx][insert_index..remove_ws_end] {
        self.nodes[detached_id.idx()].parent = NO_PARENT;
      }
    }
    self.children_lists[list_idx].splice(insert_index..remove_ws_end, to_insert[..to_insert_len].iter().copied());
    self.reindex_children_from(container_id, insert_index);
    inserted_id
  }

  fn set_trailing_commas(&mut self, mode: TrailingCommaMode, root_container_id: NodeId) {
    let mut stack = vec![root_container_id];
    while let Some(container_id) = stack.pop() {
      let is_object = match self.nodes[container_id.idx()].data {
        NodeData::Object(_) => true,
        NodeData::Array(_) => false,
        _ => continue,
      };

      let action = {
        let children = self.children(container_id);
        children
          .iter()
          .rposition(|&cid| self.is_container_item(is_object, cid))
          .and_then(|last_idx| {
            let trailing_comma_idx = self.find_trailing_comma_index(children, last_idx);
            let should_have_trailing_comma = match mode {
              TrailingCommaMode::Never => false,
              TrailingCommaMode::IfMultiline => children.iter().any(|&cid| self.is_newline(cid)),
            };
            if should_have_trailing_comma {
              trailing_comma_idx.is_none().then_some((true, last_idx + 1))
            } else {
              trailing_comma_idx.map(|comma_idx| (false, comma_idx))
            }
          })
      };

      match action {
        Some((true, mut insert_idx)) => {
          let comma = self.alloc(NodeData::Token(','));
          self.insert_child(container_id, Some(&mut insert_idx), comma);
        }
        Some((false, comma_idx)) => {
          self.remove_child_set_no_parent(container_id, comma_idx);
        }
        None => {}
      }

      let list_idx = self.children_list_idx(container_id);
      let len = self.children_lists[list_idx].len();
      for i in (0..len).rev() {
        let child_id = self.children_lists[list_idx][i];
        if !self.is_container_item(is_object, child_id) {
          continue;
        }
        let nested_id = if matches!(self.nodes[child_id.idx()].data, NodeData::ObjectProp(_)) {
          self.prop_value_id(child_id)
        } else {
          Some(child_id)
        };
        if let Some(nested_id) = nested_id
          && matches!(
            self.nodes[nested_id.idx()].data,
            NodeData::Array(_) | NodeData::Object(_)
          )
        {
          stack.push(nested_id);
        }
      }
    }
  }

  fn remove_comma_separated(&mut self, node_id: NodeId) {
    let Some(parent_info) = self.parent_info(node_id) else {
      return;
    };
    let parent_id = parent_info.parent;
    let node_idx = parent_info.child_index;
    let closing_token = self.container_delimiter_tokens(parent_id).map(|(_, close)| close);
    let is_in_array_or_obj = closing_token.is_some();
    let parent_is_root = matches!(self.nodes[parent_id.idx()].data, NodeData::Root(_));

    let (prev_remove_start, prev_comma_idx, after_remove_end, needs_space) = {
      let children = self.children(parent_id);
      let trailing_comma_idx = self.find_trailing_comma_index(children, node_idx);
      let has_next_element = is_in_array_or_obj
        && children[node_idx + 1..]
          .iter()
          .copied()
          .find(|&id| !self.is_trivia(id) && !self.is_comma(id))
          .is_some_and(|id| self.token_char(id) != closing_token);
      let comma_on_same_line = match trailing_comma_idx {
        None => true,
        Some(comma_idx) => !children[node_idx + 1..comma_idx].iter().any(|&id| self.is_newline(id)),
      };
      let after_anchor_idx = trailing_comma_idx.unwrap_or(node_idx);
      let next_same_line = children[after_anchor_idx + 1..]
        .iter()
        .copied()
        .find_map(|id| {
          if self.is_newline(id) {
            Some(None)
          } else if !self.is_trivia(id) {
            Some(Some(id))
          } else {
            None
          }
        })
        .flatten();
      let next_same_line_is_close =
        is_in_array_or_obj && next_same_line.is_some_and(|id| self.token_char(id) == closing_token);
      let next_same_line_is_element = next_same_line.is_some() && !next_same_line_is_close;

      let mut prev_start = node_idx;
      let mut prev_boundary: Option<NodeId> = None;
      while prev_start > 0 {
        let prev_id = children[prev_start - 1];
        if self.is_trivia(prev_id) && !self.is_newline(prev_id) && !self.is_multiline_comment(prev_id) {
          prev_start -= 1;
        } else {
          prev_boundary = Some(prev_id);
          break;
        }
      }
      let starts_own_line = match prev_boundary {
        Some(boundary) => self.is_newline(boundary),
        None => parent_is_root,
      };
      let preserve_leading_indent = starts_own_line && comma_on_same_line && next_same_line_is_element;

      let keep_separator_before_node = is_in_array_or_obj
        && !preserve_leading_indent
        && prev_boundary.is_some_and(|id| self.is_element(id))
        && children
          .get(after_anchor_idx + 1)
          .is_some_and(|&id| self.is_element(id));

      if preserve_leading_indent || keep_separator_before_node {
        while prev_start < node_idx && self.is_whitespace(children[prev_start]) {
          prev_start += 1;
        }
      }

      let mut found_newline = false;
      let mut prev_comma_idx = None;
      let mut after_end = node_idx + 1;
      if let Some(comma_idx) = trailing_comma_idx {
        found_newline = !comma_on_same_line;
        after_end = comma_idx + 1;
      } else if is_in_array_or_obj && !has_next_element {
        for idx in (0..prev_start).rev() {
          let prev_id = children[idx];
          if self.is_comma(prev_id) {
            prev_comma_idx = Some(idx);
            break;
          } else if !self.is_trivia(prev_id) {
            break;
          }
        }
      }

      if preserve_leading_indent {
        while after_end < children.len() && self.is_whitespace(children[after_end]) {
          after_end += 1;
        }
      } else if !found_newline && !next_same_line_is_element {
        // remove owned trailing trivia on the line, and the newline only when the node started its own line
        while after_end < children.len() {
          let sid = children[after_end];
          if self.is_trivia(sid) {
            if self.is_newline(sid) {
              if starts_own_line {
                after_end += 1;
              }
              break;
            } else if self.is_whitespace(sid)
              && children
                .get(after_end + 1)
                .is_some_and(|&next_id| !self.is_trivia(next_id))
            {
              break;
            }
            after_end += 1;
          } else {
            break;
          }
        }
      }

      // prevent adjacent comma-less elements or properties from fusing into one token
      let prev_neighbor = if prev_start > 0 {
        let p = prev_start - 1;
        if prev_comma_idx == Some(p) {
          (p > 0).then(|| children[p - 1])
        } else {
          Some(children[p])
        }
      } else {
        None
      };
      let next_neighbor = children.get(after_end).copied();
      let needs_space = is_in_array_or_obj
        && prev_neighbor.is_some_and(|id| self.is_element(id))
        && next_neighbor.is_some_and(|id| self.is_element(id));

      (prev_start, prev_comma_idx, after_end, needs_space)
    };

    let space_id = needs_space.then(|| {
      let ws = self.alloc_whitespace(" ");
      self.alloc(NodeData::Whitespace(ws))
    });

    let list_idx = self.children_list_idx(parent_id);
    for &id in &self.children_lists[list_idx][prev_remove_start..after_remove_end] {
      self.nodes[id.idx()].parent = NO_PARENT;
    }
    if let Some(comma_idx) = prev_comma_idx {
      let comma_id = self.children_lists[list_idx][comma_idx];
      self.nodes[comma_id.idx()].parent = NO_PARENT;
    }

    if let Some(space_id) = space_id {
      self.children_lists[list_idx][prev_remove_start] = space_id;
      self.children_lists[list_idx].drain(prev_remove_start + 1..after_remove_end);
    } else {
      self.children_lists[list_idx].drain(prev_remove_start..after_remove_end);
    }
    if let Some(comma_idx) = prev_comma_idx {
      self.children_lists[list_idx].remove(comma_idx);
    }

    if parent_is_root {
      if self.children_lists[list_idx]
        .iter()
        .all(|&c| self.is_whitespace(c) || self.is_newline(c))
      {
        self.clear_children(parent_id);
        return;
      }
    } else if is_in_array_or_obj {
      let len = self.children_lists[list_idx].len();
      if len > 2
        && self.has_surrounding_tokens(parent_id)
        && self.children_lists[list_idx][1..len - 1]
          .iter()
          .all(|&c| self.is_whitespace(c) || self.is_newline(c))
      {
        for &id in &self.children_lists[list_idx][1..len - 1] {
          self.nodes[id.idx()].parent = NO_PARENT;
        }
        self.children_lists[list_idx].drain(1..len - 1);
        self.reindex_children_from(parent_id, 0);
        return;
      }
    }

    let reindex_start = prev_comma_idx.unwrap_or(prev_remove_start);
    self.reindex_children_from(parent_id, reindex_start);
  }

  fn append_newline_and_indent(&mut self, parent_id: NodeId, newline_kind: CstNewlineKind, indent: &str) {
    let nl = self.alloc(NodeData::Newline(newline_kind));
    self.append_child(parent_id, nl);
    if !indent.is_empty() {
      let text = self.alloc_whitespace(indent);
      let ws = self.alloc(NodeData::Whitespace(text));
      self.append_child(parent_id, ws);
    }
  }

  fn build_input_value(&mut self, value: InsertValue, style_info: &StyleInfo, indents: &Indents) -> NodeId {
    let mut indent_buf = String::new();
    let single_indent = indents.single_indent.as_ref();
    let (root_id, initial_frame) = match value {
      InsertValue::Value(value) => {
        self.build_input_node(value, &indents.current_indent, &mut indent_buf, single_indent)
      }
      InsertValue::Property(prop_name, value) => self.build_input_property(
        prop_name,
        value,
        &indents.current_indent,
        &mut indent_buf,
        single_indent,
      ),
    };
    let Some(first_frame) = initial_frame else {
      return root_id;
    };

    let mut stack = vec![first_frame];
    while let Some(frame) = stack.last_mut() {
      let next_frame = match frame {
        InsertFrame::Array {
          array_id,
          elements,
          is_multiline,
          outer_indent_len,
        } => {
          let array_id = *array_id;
          let is_multiline = *is_multiline;
          let outer_indent_len = *outer_indent_len;
          if let Some(elem) = elements.next() {
            if is_multiline {
              self.append_newline_and_indent(array_id, style_info.newline_kind, &indent_buf);
            }
            let (elem_id, next_frame) = self.build_input_node(elem, "", &mut indent_buf, single_indent);
            self.append_child(array_id, elem_id);
            if style_info.uses_trailing_commas && is_multiline || elements.peek().is_some() {
              let comma = self.alloc(NodeData::Token(','));
              self.append_child(array_id, comma);
              if !is_multiline {
                let text = self.alloc_whitespace(" ");
                let space = self.alloc(NodeData::Whitespace(text));
                self.append_child(array_id, space);
              }
            }
            next_frame
          } else {
            if is_multiline {
              indent_buf.truncate(outer_indent_len);
              self.append_newline_and_indent(array_id, style_info.newline_kind, &indent_buf);
            }
            let close = self.alloc(NodeData::Token(']'));
            self.append_child(array_id, close);
            stack.pop();
            continue;
          }
        }
        InsertFrame::Object {
          object_id,
          properties,
          outer_indent_len,
        } => {
          let object_id = *object_id;
          let outer_indent_len = *outer_indent_len;
          if let Some((prop_name, prop_value)) = properties.next() {
            self.append_newline_and_indent(object_id, style_info.newline_kind, &indent_buf);
            let (prop_id, next_frame) =
              self.build_input_property(&prop_name, prop_value, "", &mut indent_buf, single_indent);
            self.append_child(object_id, prop_id);
            if style_info.uses_trailing_commas || properties.peek().is_some() {
              let comma = self.alloc(NodeData::Token(','));
              self.append_child(object_id, comma);
            }
            next_frame
          } else {
            indent_buf.truncate(outer_indent_len);
            self.append_newline_and_indent(object_id, style_info.newline_kind, &indent_buf);
            let close = self.alloc(NodeData::Token('}'));
            self.append_child(object_id, close);
            stack.pop();
            continue;
          }
        }
      };

      if let Some(next_frame) = next_frame {
        stack.push(next_frame);
      }
    }

    root_id
  }

  fn build_input_node(
    &mut self,
    value: CstInputValue,
    initial_indent: &str,
    indent_buf: &mut String,
    single_indent: &str,
  ) -> (NodeId, Option<InsertFrame>) {
    let is_multiline = value.force_multiline();
    match value {
      CstInputValue::Null => (self.alloc(NodeData::NullKeyword), None),
      CstInputValue::Bool(value) => (self.alloc(NodeData::BooleanLit(value)), None),
      CstInputValue::Number(value) => {
        let text = self.alloc_text(value);
        (self.alloc(NodeData::NumberLit(text)), None)
      }
      CstInputValue::String(value) => {
        let text = self.alloc_text(escape_string_lit(&value));
        (self.alloc(NodeData::StringLit(text)), None)
      }
      CstInputValue::Array(elements) => {
        let cap = if elements.is_empty() { 2 } else { elements.len() * 3 + 2 };
        let array_id = self.alloc_container(ContainerKind::Array, Vec::with_capacity(cap));
        let open = self.alloc(NodeData::Token('['));
        self.append_child(array_id, open);
        if elements.is_empty() {
          let close = self.alloc(NodeData::Token(']'));
          self.append_child(array_id, close);
          (array_id, None)
        } else {
          let outer_indent_len = if is_multiline {
            if indent_buf.is_empty() && !initial_indent.is_empty() {
              indent_buf.reserve(initial_indent.len() + single_indent.len());
              indent_buf.push_str(initial_indent);
            }
            let len = indent_buf.len();
            indent_buf.push_str(single_indent);
            len
          } else {
            0
          };
          (
            array_id,
            Some(InsertFrame::Array {
              array_id,
              elements: elements.into_iter().peekable(),
              is_multiline,
              outer_indent_len,
            }),
          )
        }
      }
      CstInputValue::Object(properties) => {
        let cap = if properties.is_empty() {
          2
        } else {
          properties.len() * 4 + 4
        };
        let object_id = self.alloc_container(ContainerKind::Object, Vec::with_capacity(cap));
        let open = self.alloc(NodeData::Token('{'));
        self.append_child(object_id, open);
        if properties.is_empty() {
          let close = self.alloc(NodeData::Token('}'));
          self.append_child(object_id, close);
          (object_id, None)
        } else {
          if indent_buf.is_empty() && !initial_indent.is_empty() {
            indent_buf.reserve(initial_indent.len() + single_indent.len());
            indent_buf.push_str(initial_indent);
          }
          let outer_indent_len = indent_buf.len();
          indent_buf.push_str(single_indent);
          (
            object_id,
            Some(InsertFrame::Object {
              object_id,
              properties: properties.into_iter().peekable(),
              outer_indent_len,
            }),
          )
        }
      }
    }
  }

  fn build_input_property(
    &mut self,
    prop_name: &str,
    value: CstInputValue,
    initial_indent: &str,
    indent_buf: &mut String,
    single_indent: &str,
  ) -> (NodeId, Option<InsertFrame>) {
    let name_text = self.alloc_text(escape_string_lit(prop_name));
    let name = self.alloc(NodeData::StringLit(name_text));
    let colon = self.alloc(NodeData::Token(':'));
    let space_text = self.alloc_whitespace(" ");
    let space = self.alloc(NodeData::Whitespace(space_text));
    let (val_id, next_frame) = self.build_input_node(value, initial_indent, indent_buf, single_indent);
    let prop_id = self.alloc_container(ContainerKind::ObjectProp, vec![name, colon, space, val_id]);
    self.reindex_children_from(prop_id, 0);
    (prop_id, next_frame)
  }

  fn fmt_node<W: Write>(&self, id: NodeId, f: &mut W) -> std::fmt::Result {
    match self.nodes[id.idx()].data {
      NodeData::Root(list_idx)
      | NodeData::Object(list_idx)
      | NodeData::ObjectProp(list_idx)
      | NodeData::Array(list_idx) => {
        let buf_cap = if id == ROOT_NODE_ID || self.children_lists[list_idx as usize].len() > 8 {
          4096
        } else {
          256
        };
        let mut buf = String::with_capacity(buf_cap);
        let mut stack: Vec<std::slice::Iter<'_, NodeId>> = Vec::with_capacity(16);
        stack.push(self.children_lists[list_idx as usize].iter());
        while let Some(iter) = stack.last_mut() {
          let mut next_children = None;
          for &child_id in iter.by_ref() {
            match self.nodes[child_id.idx()].data {
              NodeData::Root(idx) | NodeData::Object(idx) | NodeData::ObjectProp(idx) | NodeData::Array(idx) => {
                next_children = Some(self.children_lists[idx as usize].iter());
                break;
              }
              NodeData::Token(c) => {
                if buf.len() + 4 > buf_cap {
                  f.write_str(&buf)?;
                  buf.clear();
                }
                buf.push(c);
              }
              leaf => {
                let s = self.leaf_str(leaf);
                if buf.len() + s.len() <= buf_cap {
                  buf.push_str(s);
                } else {
                  if !buf.is_empty() {
                    f.write_str(&buf)?;
                    buf.clear();
                  }
                  if s.len() >= buf_cap {
                    f.write_str(s)?;
                  } else {
                    buf.push_str(s);
                  }
                }
              }
            }
          }
          if let Some(children_iter) = next_children {
            stack.push(children_iter);
          } else {
            stack.pop();
          }
        }
        if !buf.is_empty() {
          f.write_str(&buf)?;
        }
        Ok(())
      }
      NodeData::Token(c) => f.write_char(c),
      leaf => f.write_str(self.leaf_str(leaf)),
    }
  }

  #[inline]
  fn leaf_str(&self, data: NodeData) -> &str {
    match data {
      NodeData::BooleanLit(v) => {
        if v {
          "true"
        } else {
          "false"
        }
      }
      NodeData::NullKeyword => "null",
      NodeData::NumberLit(v)
      | NodeData::StringLit(v)
      | NodeData::WordLit(v)
      | NodeData::Whitespace(v)
      | NodeData::Comment(v) => self.text(v),
      NodeData::Newline(k) => k.as_str(),
      NodeData::Token(_) | NodeData::Root(_) | NodeData::Object(_) | NodeData::ObjectProp(_) | NodeData::Array(_) => {
        unreachable!("expected string-backed leaf node")
      }
    }
  }

  fn fmt_debug(&self, id: NodeId, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self.nodes[id.idx()].data {
      NodeData::Root(_) => f
        .debug_struct("CstRootNode")
        .field("text", &DebugArenaText(self, id))
        .finish(),
      NodeData::Object(_) => f
        .debug_struct("CstObject")
        .field("text", &DebugArenaText(self, id))
        .finish(),
      NodeData::ObjectProp(_) => f
        .debug_struct("CstObjectProp")
        .field("text", &DebugArenaText(self, id))
        .finish(),
      NodeData::Array(_) => f
        .debug_struct("CstArray")
        .field("text", &DebugArenaText(self, id))
        .finish(),
      NodeData::BooleanLit(v) => f.debug_tuple("CstBooleanLit").field(&v).finish(),
      NodeData::NullKeyword => f.write_str("CstNullKeyword"),
      NodeData::NumberLit(v) => f.debug_tuple("CstNumberLit").field(&self.text(v)).finish(),
      NodeData::StringLit(v) => f.debug_tuple("CstStringLit").field(&self.text(v)).finish(),
      NodeData::WordLit(v) => f.debug_tuple("CstWordLit").field(&self.text(v)).finish(),
      NodeData::Token(c) => f.debug_tuple("CstToken").field(&c).finish(),
      NodeData::Whitespace(v) => f.debug_tuple("CstWhitespace").field(&self.text(v)).finish(),
      NodeData::Newline(k) => f.debug_tuple("CstNewline").field(&k).finish(),
      NodeData::Comment(v) => f.debug_tuple("CstComment").field(&self.text(v)).finish(),
    }
  }

  #[cfg(feature = "serde_json")]
  fn to_serde_value(&self, root_id: NodeId) -> Option<serde_json::Value> {
    enum SerdeFrame<'a> {
      Object {
        map: serde_json::map::Map<String, serde_json::Value>,
        children: std::slice::Iter<'a, NodeId>,
        pending_key: Option<String>,
      },
      Array {
        elements: Vec<serde_json::Value>,
        children: std::slice::Iter<'a, NodeId>,
      },
    }

    fn resolve_node<'a>(arena: &'a CstArena, mut id: NodeId) -> Option<Result<serde_json::Value, SerdeFrame<'a>>> {
      loop {
        match arena.nodes[id.idx()].data {
          NodeData::BooleanLit(v) => return Some(Ok(serde_json::Value::Bool(v))),
          NodeData::NullKeyword => return Some(Ok(serde_json::Value::Null)),
          NodeData::NumberLit(raw) => return Some(Ok(crate::common::number_str_to_serde_value(arena.text(raw)))),
          NodeData::StringLit(raw) => {
            return crate::string::parse_string(arena.text(raw))
              .ok()
              .map(|s| Ok(serde_json::Value::String(s.into_owned())));
          }
          NodeData::WordLit(_)
          | NodeData::Token(_)
          | NodeData::Whitespace(_)
          | NodeData::Newline(_)
          | NodeData::Comment(_) => return None,
          NodeData::Root(_) => id = arena.root_value_id()?,
          NodeData::ObjectProp(_) => id = arena.prop_value_id(id)?,
          NodeData::Object(list_idx) => {
            let children = &arena.children_lists[list_idx as usize];
            let capacity = children
              .iter()
              .filter(|&&cid| matches!(arena.nodes[cid.idx()].data, NodeData::ObjectProp(_)))
              .count();
            return Some(Err(SerdeFrame::Object {
              map: serde_json::map::Map::with_capacity(capacity),
              children: children.iter(),
              pending_key: None,
            }));
          }
          NodeData::Array(list_idx) => {
            let children = &arena.children_lists[list_idx as usize];
            let capacity = children.iter().filter(|&&cid| arena.is_element(cid)).count();
            return Some(Err(SerdeFrame::Array {
              elements: Vec::with_capacity(capacity),
              children: children.iter(),
            }));
          }
        }
      }
    }

    let mut stack = Vec::new();
    let mut completed: Option<Option<serde_json::Value>> = match resolve_node(self, root_id) {
      None => return None,
      Some(Ok(value)) => return Some(value),
      Some(Err(frame)) => {
        stack.push(frame);
        None
      }
    };

    loop {
      if let Some(child_result) = completed.take() {
        let Some(parent) = stack.last_mut() else {
          return child_result;
        };
        match parent {
          SerdeFrame::Object { map, pending_key, .. } => {
            let key = pending_key.take().unwrap();
            if let Some(value) = child_result {
              map.insert(key, value);
            }
          }
          SerdeFrame::Array { elements, .. } => {
            if let Some(value) = child_result {
              elements.push(value);
            } else {
              stack.pop();
              completed = Some(None);
              continue;
            }
          }
        }
      }

      let Some(frame) = stack.last_mut() else {
        unreachable!();
      };

      match frame {
        SerdeFrame::Object {
          map,
          children,
          pending_key,
        } => {
          let mut next_frame = None;
          for &child_id in children.by_ref() {
            if !matches!(self.nodes[child_id.idx()].data, NodeData::ObjectProp(_)) {
              continue;
            }
            let Some((name, value_id)) = self.prop_decoded_name_and_value_id(child_id) else {
              continue;
            };
            match resolve_node(self, value_id) {
              None => continue,
              Some(Ok(value)) => {
                map.insert(name, value);
              }
              Some(Err(child_frame)) => {
                *pending_key = Some(name);
                next_frame = Some(child_frame);
                break;
              }
            }
          }
          if let Some(child_frame) = next_frame {
            stack.push(child_frame);
          } else {
            let Some(SerdeFrame::Object { map, .. }) = stack.pop() else {
              unreachable!();
            };
            completed = Some(Some(serde_json::Value::Object(map)));
          }
        }
        SerdeFrame::Array { elements, children } => {
          let mut next_frame = None;
          let mut failed = false;
          for &child_id in children.by_ref() {
            if !self.is_element(child_id) {
              continue;
            }
            match resolve_node(self, child_id) {
              None => {
                failed = true;
                break;
              }
              Some(Ok(value)) => {
                elements.push(value);
              }
              Some(Err(child_frame)) => {
                next_frame = Some(child_frame);
                break;
              }
            }
          }
          if failed {
            stack.pop();
            completed = Some(None);
          } else if let Some(child_frame) = next_frame {
            stack.push(child_frame);
          } else {
            let Some(SerdeFrame::Array { elements, .. }) = stack.pop() else {
              unreachable!();
            };
            completed = Some(Some(serde_json::Value::Array(elements)));
          }
        }
      }
    }
  }
}

enum InsertFrame {
  Array {
    array_id: NodeId,
    elements: std::iter::Peekable<std::vec::IntoIter<CstInputValue>>,
    is_multiline: bool,
    outer_indent_len: usize,
  },
  Object {
    object_id: NodeId,
    properties: std::iter::Peekable<std::vec::IntoIter<(String, CstInputValue)>>,
    outer_indent_len: usize,
  },
}

fn fmt_handle_debug(
  arena: &ArenaRef,
  id: NodeId,
  type_name: &str,
  f: &mut std::fmt::Formatter<'_>,
) -> std::fmt::Result {
  match arena.try_borrow() {
    Ok(arena) => arena.fmt_debug(id, f),
    Err(_) => f.debug_struct(type_name).field("id", &id.0).finish_non_exhaustive(),
  }
}

struct DebugArenaText<'a>(&'a CstArena, NodeId);

impl Debug for DebugArenaText<'_> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_char('"')?;
    self.0.fmt_node(self.1, &mut EscapedWriter(f))?;
    f.write_char('"')
  }
}

struct EscapedWriter<'a, 'b>(&'a mut std::fmt::Formatter<'b>);

impl Write for EscapedWriter<'_, '_> {
  fn write_str(&mut self, s: &str) -> std::fmt::Result {
    for ch in s.chars() {
      self.write_char(ch)?;
    }
    Ok(())
  }

  fn write_char(&mut self, ch: char) -> std::fmt::Result {
    if ch == '\'' {
      return self.0.write_char('\'');
    }
    for escaped in ch.escape_debug() {
      self.0.write_char(escaped)?;
    }
    Ok(())
  }
}

fn escape_string_lit(value: &str) -> String {
  let bytes = value.as_bytes();
  let mut escaped = String::with_capacity(bytes.len() + 2);
  escaped.push('"');
  let mut last = 0;
  let mut i = 0;
  while i < bytes.len() {
    let b = bytes[i];
    if (0x20..0x7F).contains(&b) && b != b'"' && b != b'\\' {
      i += 1;
      continue;
    }
    if b < 0x80 {
      if i > last {
        escaped.push_str(&value[last..i]);
      }
      match b {
        b'"' => escaped.push_str("\\\""),
        b'\\' => escaped.push_str("\\\\"),
        0x08 => escaped.push_str("\\b"),
        0x0c => escaped.push_str("\\f"),
        b'\n' => escaped.push_str("\\n"),
        b'\r' => escaped.push_str("\\r"),
        b'\t' => escaped.push_str("\\t"),
        _ => {
          let _ = write!(escaped, "\\u{:04x}", b);
        }
      }
      i += 1;
      last = i;
    } else if b == 0xC2 && i + 1 < bytes.len() && (0x80..=0x9F).contains(&bytes[i + 1]) {
      // C1 control characters U+0080..=U+009F are encoded in UTF-8 as 0xC2 0x80..=0x9F
      if i > last {
        escaped.push_str(&value[last..i]);
      }
      let _ = write!(escaped, "\\u{:04x}", bytes[i + 1]);
      i += 2;
      last = i;
    } else {
      i += 1;
    }
  }
  if last < bytes.len() {
    escaped.push_str(&value[last..]);
  }
  escaped.push('"');
  escaped
}

#[cfg(test)]
mod test {
  use pretty_assertions::assert_eq;

  use crate::ParseStringErrorKind;
  use crate::cst::CstInputValue;
  use crate::cst::CstNewlineKind;
  use crate::cst::TrailingCommaMode;
  use crate::json;

  use super::CstRootNode;

  #[test]
  fn single_indent_text() {
    let cases = [
      (
        "  ",
        r#"
{
  "prop": {
    "nested": 4
  }
}
    "#,
      ),
      (
        "  ",
        r#"
{
  /* test */ "prop": {}
}
    "#,
      ),
      (
        "    ",
        r#"
{
    /* test */  "prop": {}
}
    "#,
      ),
      (
        "\t",
        "
{
\t/* test */  \"prop\": {}
}
    ",
      ),
    ];
    for (expected, text) in cases {
      let root = build_cst(text);
      assert_eq!(root.single_indent_text(), Some(expected.to_string()), "Text: {}", text);
    }
  }

  #[test]
  fn modify_values() {
    let cst = build_cst(
      r#"{
    "value": 5,
    // comment
    "value2": "hello",
    value3: true
}"#,
    );

    let root_value = cst.value().unwrap();
    let root_obj = root_value.as_object().unwrap();
    {
      let prop = root_obj.get("value").unwrap();
      prop
        .value()
        .unwrap()
        .as_number_lit()
        .unwrap()
        .set_raw_value("10".to_string());
      assert!(prop.trailing_comma().is_some());
      assert!(prop.previous_property().is_none());
      assert_eq!(
        prop.next_property().unwrap().name().unwrap().decoded_value().unwrap(),
        "value2"
      );
      assert_eq!(prop.indent_text().unwrap(), "    ");
    }
    {
      let prop = root_obj.get("value2").unwrap();
      prop
        .value()
        .unwrap()
        .as_string_lit()
        .unwrap()
        .set_raw_value("\"5\"".to_string());
      assert!(prop.trailing_comma().is_some());
      assert_eq!(
        prop
          .previous_property()
          .unwrap()
          .name()
          .unwrap()
          .decoded_value()
          .unwrap(),
        "value"
      );
      assert_eq!(
        prop.next_property().unwrap().name().unwrap().decoded_value().unwrap(),
        "value3"
      );
    }
    {
      let prop = root_obj.get("value3").unwrap();
      prop.value().unwrap().as_boolean_lit().unwrap().set_value(false);
      prop
        .name()
        .unwrap()
        .as_word_lit()
        .unwrap()
        .set_raw_value("value4".to_string());
      assert!(prop.trailing_comma().is_none());
      assert_eq!(
        prop
          .previous_property()
          .unwrap()
          .name()
          .unwrap()
          .decoded_value()
          .unwrap(),
        "value2"
      );
      assert!(prop.next_property().is_none());
    }

    assert_eq!(
      cst.to_string(),
      r#"{
    "value": 10,
    // comment
    "value2": "5",
    value4: false
}"#
    );
  }

  #[test]
  fn remove_properties() {
    fn run_test(prop_name: &str, json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_value = cst.value().unwrap();
      let root_obj = root_value.as_object().unwrap();
      let prop = root_obj.get(prop_name).unwrap();
      prop.remove();
      assert_eq!(cst.to_string(), expected);
    }

    run_test(
      "value2",
      r#"{
    "value": 5,
    // comment
    "value2": "hello",
    value3: true
}"#,
      r#"{
    "value": 5,
    // comment
    value3: true
}"#,
    );

    run_test(
      "value2",
      r#"{
    "value": 5,
    // comment
    "value2": "hello"
    ,value3: true
}"#,
      // this is fine... people doing stupid things
      r#"{
    "value": 5,
    // comment
value3: true
}"#,
    );

    run_test("value", r#"{ "value": 5 }"#, r#"{}"#);
    run_test("value", r#"{ "value": 5, "value2": 6 }"#, r#"{ "value2": 6 }"#);
    run_test("value2", r#"{ "value": 5, "value2": 6 }"#, r#"{ "value": 5 }"#);
  }

  #[test]
  fn insert_properties() {
    fn run_test(index: usize, prop_name: &str, value: CstInputValue, json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_value = cst.value().unwrap();
      let root_obj = root_value.as_object().unwrap();
      root_obj.insert(index, prop_name, value);
      assert_eq!(cst.to_string(), expected, "Initial text: {}", json);
    }

    run_test(
      0,
      "propName",
      json!([1]),
      r#"{}"#,
      r#"{
  "propName": [1]
}"#,
    );

    // inserting before first prop
    run_test(
      0,
      "value0",
      json!([1]),
      r#"{
    "value1": 5
}"#,
      r#"{
    "value0": [1],
    "value1": 5
}"#,
    );

    // inserting before first prop with leading comment
    run_test(
      0,
      "value0",
      json!([1]),
      r#"{
    // some comment
    "value1": 5
}"#,
      r#"{
    "value0": [1],
    // some comment
    "value1": 5
}"#,
    );

    // inserting after last prop with trailing comment
    run_test(
      1,
      "value1",
      json!({
        "value": 1
      }),
      r#"{
    "value0": 5 // comment
}"#,
      r#"{
    "value0": 5, // comment
    "value1": {
        "value": 1
    }
}"#,
    );

    // maintain trailing comma
    run_test(
      1,
      "propName",
      json!(true),
      r#"{
  "value": 4,
}"#,
      r#"{
  "value": 4,
  "propName": true,
}"#,
    );

    // insert when is on a single line
    run_test(
      1,
      "propName",
      json!(true),
      r#"{ "value": 4 }"#,
      r#"{
  "value": 4,
  "propName": true
}"#,
    );

    // insert when is on a single line with trailing comma
    run_test(
      1,
      "propName",
      json!(true),
      r#"{ "value": 4, }"#,
      r#"{
  "value": 4,
  "propName": true,
}"#,
    );
  }

  #[test]
  fn remove_array_elements() {
    fn run_test(index: usize, json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_value = cst.value().unwrap();
      let root_array = root_value.as_array().unwrap();
      let element = root_array.elements().get(index).unwrap().clone();
      element.remove();
      assert_eq!(cst.to_string(), expected);
    }

    run_test(
      0,
      r#"[
      1,
]"#,
      r#"[]"#,
    );
    run_test(
      0,
      r#"[
      1,
      2,
]"#,
      r#"[
      2,
]"#,
    );
    run_test(
      0,
      r#"[
      1,
      2,
]"#,
      r#"[
      2,
]"#,
    );

    run_test(
      1,
      r#"[
      1, // other comment
      2, // trailing comment
]"#,
      r#"[
      1, // other comment
]"#,
    );

    run_test(
      1,
      r#"[
      1, // comment
      2
]"#,
      r#"[
      1 // comment
]"#,
    );

    run_test(1, r#"[1, 2]"#, r#"[1]"#);
    run_test(1, r#"[ 1, 2 /* test */ ]"#, r#"[ 1 ]"#);
    run_test(1, r#"[1, /* test */ 2]"#, r#"[1]"#);
    run_test(
      1,
      r#"[1 /* a */, /* b */ 2 /* c */, /* d */ true]"#,
      r#"[1 /* a */, /* d */ true]"#,
    );
  }

  #[test]
  fn insert_array_element() {
    #[track_caller]
    fn run_test(index: usize, value: CstInputValue, json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_value = cst.value().unwrap();
      let root_array = root_value.as_array().unwrap();
      root_array.insert(index, value);
      assert_eq!(cst.to_string(), expected, "Initial text: {}", json);
    }

    run_test(0, json!([1]), r#"[]"#, r#"[[1]]"#);
    run_test(0, json!([1, true, false, {}]), r#"[]"#, r#"[[1, true, false, {}]]"#);
    run_test(0, json!(10), r#"[]"#, r#"[10]"#);
    run_test(0, json!(10), r#"[1]"#, r#"[10, 1]"#);
    run_test(1, json!(10), r#"[1]"#, r#"[1, 10]"#);
    run_test(
      0,
      json!(10),
      r#"[
    1
]"#,
      r#"[
    10,
    1
]"#,
    );
    run_test(
      0,
      json!(10),
      r#"[
    /* test */ 1
]"#,
      r#"[
    10,
    /* test */ 1
]"#,
    );

    run_test(
      0,
      json!({
        "value": 1,
      }),
      r#"[]"#,
      r#"[
  {
    "value": 1
  }
]"#,
    );

    // only comment
    run_test(
      0,
      json!({
        "value": 1,
      }),
      r#"[
    // comment
]"#,
      r#"[
    // comment
    {
        "value": 1
    }
]"#,
    );

    // blank line
    run_test(
      0,
      json!({
        "value": 1,
      }),
      r#"[

]"#,
      r#"[
  {
    "value": 1
  }
]"#,
    );
  }

  #[test]
  fn append_to_multiline_array_does_not_expose_phantom_string_lit() {
    // regression test for https://github.com/dprint/jsonc-parser/issues/78
    let cst = build_cst(
      r#"{
  "servers": [
    {"name": "linear"},
    {"name": "supabase"}
  ]
}"#,
    );
    let arr = cst.object_value_or_create().unwrap().array_value("servers").unwrap();
    arr.append(CstInputValue::Object(vec![(
      "name".to_string(),
      CstInputValue::String("github".to_string()),
    )]));

    let elements = arr.elements();
    assert_eq!(elements.len(), 3);
    for el in &elements {
      assert!(
        el.as_string_lit().is_none(),
        "element should not be a string lit: {:?}",
        el
      );
      assert!(el.as_object().is_some(), "element should be an object: {:?}", el);
    }
  }

  #[test]
  fn insert_array_element_trailing_commas() {
    let cst = build_cst(
      r#"{
    "prop": [
      1,
      2,
    ]
}"#,
    );
    cst
      .object_value_or_create()
      .unwrap()
      .array_value("prop")
      .unwrap()
      .append(json!(3));
    assert_eq!(
      cst.to_string(),
      r#"{
    "prop": [
      1,
      2,
      3,
    ]
}"#
    );
  }

  #[test]
  fn remove_comment() {
    #[track_caller]
    fn run_test(json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_value = cst.value().unwrap();
      let root_obj = root_value.as_object().unwrap();
      root_obj
        .children()
        .into_iter()
        .filter_map(|c| c.as_comment())
        .next()
        .unwrap()
        .remove();
      assert_eq!(cst.to_string(), expected);
    }

    run_test(
      r#"{
    "value": 5,
    // comment
    "value2": "hello",
    value3: true
}"#,
      r#"{
    "value": 5,
    "value2": "hello",
    value3: true
}"#,
    );

    run_test(
      r#"{
    "value": 5,  // comment
    "value2": "hello",
    value3: true
}"#,
      r#"{
    "value": 5,
    "value2": "hello",
    value3: true
}"#,
    );
  }

  #[test]
  fn object_value_or_create() {
    // existing
    {
      let cst = build_cst(r#"{ "value": 1 }"#);
      let obj = cst.object_value_or_create().unwrap();
      assert!(obj.get("value").is_some());
    }
    // empty file
    {
      let cst = build_cst(r#""#);
      cst.object_value_or_create().unwrap();
      assert_eq!(cst.to_string(), "{}\n");
    }
    // comment
    {
      let cst = build_cst("// Copyright something");
      cst.object_value_or_create().unwrap();
      assert_eq!(cst.to_string(), "// Copyright something\n{}\n");
    }
    // comment and newline
    {
      let cst = build_cst("// Copyright something\n");
      cst.object_value_or_create().unwrap();
      assert_eq!(cst.to_string(), "// Copyright something\n{}\n");
    }
  }

  #[test]
  fn array_ensure_multiline() {
    // empty
    {
      let cst = build_cst(r#"[]"#);
      cst.value().unwrap().as_array().unwrap().ensure_multiline();
      assert_eq!(cst.to_string(), "[\n]");
    }
    // whitespace only
    {
      let cst = build_cst(r#"[   ]"#);
      cst.value().unwrap().as_array().unwrap().ensure_multiline();
      assert_eq!(cst.to_string(), "[\n]");
    }
    // comments only
    {
      let cst = build_cst(r#"[  /* test */  ]"#);
      cst.value().unwrap().as_array().unwrap().ensure_multiline();
      assert_eq!(cst.to_string(), "[\n  /* test */\n]");
    }
    // elements
    {
      let cst = build_cst(r#"[  1,   2, /* test */ 3  ]"#);
      cst.value().unwrap().as_array().unwrap().ensure_multiline();
      assert_eq!(
        cst.to_string(),
        r#"[
  1,
  2,
  /* test */ 3
]"#
      );
    }
    // elements deep
    {
      let cst = build_cst(
        r#"{
  "prop": {
    "value": [  1,   2, /* test */ 3  ]
  }
}"#,
      );
      cst
        .value()
        .unwrap()
        .as_object()
        .unwrap()
        .get("prop")
        .unwrap()
        .value()
        .unwrap()
        .as_object()
        .unwrap()
        .get("value")
        .unwrap()
        .value()
        .unwrap()
        .as_array()
        .unwrap()
        .ensure_multiline();
      assert_eq!(
        cst.to_string(),
        r#"{
  "prop": {
    "value": [
      1,
      2,
      /* test */ 3
    ]
  }
}"#
      );
    }
    // \r\n newlines
    {
      let cst = build_cst("[  1,   2, /* test */ 3  ]\r\n");
      cst.value().unwrap().as_array().unwrap().ensure_multiline();
      assert_eq!(cst.to_string(), "[\r\n  1,\r\n  2,\r\n  /* test */ 3\r\n]\r\n");
    }
  }

  #[test]
  fn object_ensure_multiline() {
    // empty
    {
      let cst = build_cst(r#"{}"#);
      cst.value().unwrap().as_object().unwrap().ensure_multiline();
      assert_eq!(cst.to_string(), "{\n}");
    }
    // whitespace only
    {
      let cst = build_cst(r#"{   }"#);
      cst.value().unwrap().as_object().unwrap().ensure_multiline();
      assert_eq!(cst.to_string(), "{\n}");
    }
    // comments only
    {
      let cst = build_cst(r#"{  /* test */  }"#);
      cst.value().unwrap().as_object().unwrap().ensure_multiline();
      assert_eq!(cst.to_string(), "{\n  /* test */\n}");
    }
    // elements
    {
      let cst = build_cst(r#"{  prop: 1,   prop2: 2, /* test */ prop3: 3  }"#);
      cst.value().unwrap().as_object().unwrap().ensure_multiline();
      assert_eq!(
        cst.to_string(),
        r#"{
  prop: 1,
  prop2: 2,
  /* test */ prop3: 3
}"#
      );
    }
    // elements deep
    {
      let cst = build_cst(
        r#"{
  "prop": {
    "value": {  prop: 1,   prop2: 2, /* test */ prop3: 3  }
  }
}"#,
      );
      cst
        .value()
        .unwrap()
        .as_object()
        .unwrap()
        .get("prop")
        .unwrap()
        .value()
        .unwrap()
        .as_object()
        .unwrap()
        .get("value")
        .unwrap()
        .value()
        .unwrap()
        .as_object()
        .unwrap()
        .ensure_multiline();
      assert_eq!(
        cst.to_string(),
        r#"{
  "prop": {
    "value": {
      prop: 1,
      prop2: 2,
      /* test */ prop3: 3
    }
  }
}"#
      );
    }
  }

  #[test]
  fn sets_trailing_commas() {
    fn run_test(input: &str, mode: crate::cst::TrailingCommaMode, expected: &str) {
      let cst = build_cst(input);
      let root_value = cst.value().unwrap();
      let root_obj = root_value.as_object().unwrap();
      root_obj.set_trailing_commas(mode);
      assert_eq!(cst.to_string(), expected);
    }

    // empty object
    run_test(
      r#"{
}"#,
      TrailingCommaMode::Never,
      r#"{
}"#,
    );
    run_test(
      r#"{
    // test
}"#,
      TrailingCommaMode::IfMultiline,
      r#"{
    // test
}"#,
    );

    // single-line object
    run_test(r#"{"a": 1}"#, TrailingCommaMode::Never, r#"{"a": 1}"#);
    run_test(r#"{"a": 1}"#, TrailingCommaMode::IfMultiline, r#"{"a": 1}"#);
    run_test(r#"{"a": 1,}"#, TrailingCommaMode::IfMultiline, r#"{"a": 1}"#);
    run_test(r#"{ "a": 1, }"#, TrailingCommaMode::IfMultiline, r#"{ "a": 1 }"#);
    // single-line array
    {
      let cst = build_cst("[1, 2,]");
      cst.set_trailing_commas(TrailingCommaMode::IfMultiline);
      assert_eq!(cst.to_string(), "[1, 2]");
    }
    // multiline object
    run_test(
      r#"{
  "a": 1,
  "b": 2,
  "c": [1, 2, 3,],
  "d": [
      1
  ],
  "e": {"x": 1,}
}"#,
      TrailingCommaMode::IfMultiline,
      r#"{
  "a": 1,
  "b": 2,
  "c": [1, 2, 3],
  "d": [
      1,
  ],
  "e": {"x": 1},
}"#,
    );
    run_test(
      r#"{
"a": 1,
"b": 2,
}"#,
      TrailingCommaMode::Never,
      r#"{
"a": 1,
"b": 2
}"#,
    );
  }

  #[test]
  fn or_create_methods() {
    let cst = build_cst("");
    let obj = cst.object_value_or_create().unwrap();
    assert_eq!(cst.to_string(), "{}\n");
    assert!(cst.array_value_or_create().is_none());
    assert_eq!(obj.object_value_or_create("prop").unwrap().to_string(), "{}");
    assert!(obj.array_value_or_create("prop").is_none());
    assert_eq!(obj.array_value_or_create("prop2").unwrap().to_string(), "[]");
    assert_eq!(
      cst.to_string(),
      r#"{
  "prop": {},
  "prop2": []
}
"#
    );
  }

  #[test]
  fn or_set_methods() {
    let cst = build_cst("");
    let array = cst.array_value_or_set();
    assert_eq!(array.to_string(), "[]");
    assert_eq!(cst.to_string(), "[]\n");
    let object = cst.object_value_or_set();
    assert_eq!(object.to_string(), "{}");
    assert_eq!(cst.to_string(), "{}\n");
    let value = object.array_value_or_set("test");
    assert_eq!(value.to_string(), "[]");
    assert_eq!(cst.to_string(), "{\n  \"test\": []\n}\n");
    let value = object.object_value_or_set("test");
    assert_eq!(value.to_string(), "{}");
    assert_eq!(cst.to_string(), "{\n  \"test\": {}\n}\n");
    let value = object.array_value_or_set("test");
    assert_eq!(value.to_string(), "[]");
    assert_eq!(cst.to_string(), "{\n  \"test\": []\n}\n");
    value.append(json!(1));
    assert_eq!(cst.to_string(), "{\n  \"test\": [1]\n}\n");
    let value = object.object_value_or_set("test");
    assert_eq!(value.to_string(), "{}");
    assert_eq!(cst.to_string(), "{\n  \"test\": {}\n}\n");
    let test_prop = object.get("test").unwrap();
    assert!(test_prop.object_value().is_some());
    assert!(test_prop.array_value().is_none());
    test_prop.array_value_or_set();
    assert_eq!(cst.to_string(), "{\n  \"test\": []\n}\n");
    assert!(test_prop.object_value().is_none());
    assert!(test_prop.array_value().is_some());
    test_prop.object_value_or_set();
    assert_eq!(cst.to_string(), "{\n  \"test\": {}\n}\n");
  }

  #[test]
  fn expression_properties_and_values() {
    #[track_caller]
    fn run_test(value: CstInputValue, expected: &str) {
      let cst = build_cst("");
      cst.set_value(value);
      assert_eq!(cst.to_string(), format!("{}\n", expected));
    }

    run_test(json!(1), "1");
    run_test(json!("test"), "\"test\"");
    {
      let text = "test";
      run_test(json!(text), "\"test\"");
    }
    {
      let num = 1;
      run_test(json!(num), "1");
    }
    {
      let vec = vec![1, 2, 3];
      run_test(json!(vec), "[1, 2, 3]");
    }
    {
      let vec = vec![1, 2, 3];
      run_test(
        json!({
          "value": vec,
        }),
        r#"{
  "value": [1, 2, 3]
}"#,
      );
    }
    run_test(
      json!({
        notQuoted: 1,
        "quoted": 2,
      }),
      r#"{
  "notQuoted": 1,
  "quoted": 2
}"#,
    )
  }

  #[test]
  fn property_index() {
    let cst = build_cst("{ \"prop\": 1, \"prop2\": 2, \"prop3\": 3 }");
    let object = cst.object_value().unwrap();
    for (i, prop) in object.properties().into_iter().enumerate() {
      assert_eq!(prop.property_index(), i);
    }
  }

  #[test]
  fn element_index() {
    let cst = build_cst("[1, 2, true ,false]");
    let array = cst.array_value().unwrap();
    for (i, prop) in array.elements().into_iter().enumerate() {
      assert_eq!(prop.element_index().unwrap(), i);
    }
  }

  #[test]
  fn missing_comma_between_array_elements() {
    build_cst("[1 2]");

    // but is strict when strict
    let options = crate::ParseOptions {
      allow_missing_commas: false,
      ..Default::default()
    };
    assert_eq!(
      CstRootNode::parse("[1 2]", &options).err().unwrap().to_string(),
      "Expected comma on line 1 column 3"
    );
    CstRootNode::parse("[1, 2]", &options).unwrap();
  }

  #[test]
  fn comments_not_allowed() {
    let options = crate::ParseOptions {
      allow_comments: false,
      ..Default::default()
    };
    assert_eq!(
      CstRootNode::parse("[1] // 1", &options).err().unwrap().to_string(),
      "Comments are not allowed on line 1 column 5"
    );
    assert_eq!(
      CstRootNode::parse("[1 /* 1 */]", &options).err().unwrap().to_string(),
      "Comments are not allowed on line 1 column 4"
    );
    assert_eq!(
      CstRootNode::parse("// 1", &options).err().unwrap().to_string(),
      "Comments are not allowed on line 1 column 1"
    );
    assert_eq!(
      CstRootNode::parse("/* 1 */", &options).err().unwrap().to_string(),
      "Comments are not allowed on line 1 column 1"
    );
    CstRootNode::parse("[1]", &options).unwrap();
  }

  #[test]
  fn sort_properties() {
    #[track_caller]
    fn run_test(json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_obj = cst.object_value().unwrap();
      root_obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      // the result is still the same json, and sorting it again changes nothing
      build_cst(&cst.to_string());
      let sorted = cst.to_string();
      root_obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), sorted);
    }

    run_test("{\n  \"b\": 2,\n  \"a\": 1\n}", "{\n  \"a\": 1,\n  \"b\": 2\n}");
    // a single line object keeps the spacing that separates its properties
    run_test("{ \"b\": 2, \"a\": 1 }", "{ \"a\": 1, \"b\": 2 }");
    run_test("{\"b\":2,\"a\":1}", "{\"a\":1,\"b\":2}");
    // the trailing comma the object was written with belongs to whatever ends up last
    run_test("{\n  \"b\": 2,\n  \"a\": 1,\n}", "{\n  \"a\": 1,\n  \"b\": 2,\n}");
    // nothing to do
    run_test("{}", "{}");
    run_test("{ \"a\": 1 }", "{ \"a\": 1 }");
    run_test("{\n  \"a\": 1,\n  \"b\": 2\n}", "{\n  \"a\": 1,\n  \"b\": 2\n}");
    // values are moved as they were written, not reformatted
    run_test(
      "{\n  \"b\": { \"z\": 1 },\n  \"a\": [3,   1]\n}",
      "{\n  \"a\": [3,   1],\n  \"b\": { \"z\": 1 }\n}",
    );
    // word (unquoted) names sort by the same name the parser reads
    run_test("{\n  b: 2,\n  a: 1\n}", "{\n  a: 1,\n  b: 2\n}");
    // an escape is decoded to find the name, and left as written when the property moves
    run_test(
      "{\n  \"b\": 2,\n  \"\\u0061\": 1\n}",
      "{\n  \"\\u0061\": 1,\n  \"b\": 2\n}",
    );
    // properties sharing a name keep the order they were written in
    run_test(
      "{\n  \"b\": 2,\n  \"a\": \"first\",\n  \"a\": \"second\"\n}",
      "{\n  \"a\": \"first\",\n  \"a\": \"second\",\n  \"b\": 2\n}",
    );
    // a comma is added where the new order needs one, even if the author left it out
    run_test("{\n  \"b\": 2\n  \"a\": 1\n}", "{\n  \"a\": 1,\n  \"b\": 2\n}");
    // a comma written at the start of a line belongs to the property above it
    run_test("{\n  \"b\": 2\n  , \"a\": 1\n}", "{\n  \"a\": 1, \"b\": 2\n\n}");
    // the space that offset a removed comma goes with it
    run_test("{ \"b\": 2 , \"a\": 1 }", "{ \"a\": 1, \"b\": 2 }");
    // properties keep their indentation when they change lines
    run_test("{\n  \"b\": 2, \"a\": 1\n}", "{\n  \"a\": 1, \"b\": 2\n}");
    // carriage returns survive the move
    run_test(
      "{\r\n  \"b\": 2,\r\n  \"a\": 1\r\n}",
      "{\r\n  \"a\": 1,\r\n  \"b\": 2\r\n}",
    );
  }

  #[test]
  fn sort_properties_moves_comments_and_blank_lines() {
    #[track_caller]
    fn run_test(json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_obj = cst.object_value().unwrap();
      root_obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      build_cst(&cst.to_string());
      let sorted = cst.to_string();
      root_obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), sorted);
    }

    // a comment above a property was written with it and travels with it
    run_test(
      "{\n  // about b\n  \"b\": 2,\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  // about b\n  \"b\": 2\n}",
    );
    // so does a comment written after it on the same line, which loses the comma it sat behind
    run_test(
      "{\n  \"b\": 2, // about b\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  \"b\": 2 // about b\n}",
    );
    // and gains one when it moves off the end
    run_test(
      "{\n  \"b\": 2,\n  \"a\": 1 // about a\n}",
      "{\n  \"a\": 1, // about a\n  \"b\": 2\n}",
    );
    // a comment on the open brace line belongs to no property and stays where it is
    run_test(
      "{ // about the object\n  \"b\": 2,\n  \"a\": 1\n}",
      "{ // about the object\n  \"a\": 1,\n  \"b\": 2\n}",
    );
    // as does one written under the last property
    run_test(
      "{\n  \"b\": 2,\n  \"a\": 1\n  // dangling\n}",
      "{\n  \"a\": 1,\n  \"b\": 2\n  // dangling\n}",
    );
    // a comment between two properties on one line was written above the second of them
    run_test(
      "{ \"b\": 2, /* between */ \"a\": 1 }",
      "{ /* between */ \"a\": 1, \"b\": 2 }",
    );
    // a block comment above a property travels like a line comment does
    run_test(
      "{\n  /* about b */\n  \"b\": 2,\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  /* about b */\n  \"b\": 2\n}",
    );
    // a blank line above a property travels with it
    run_test(
      "{\n  \"c\": 3,\n  \"a\": 1,\n\n  \"b\": 2\n}",
      "{\n  \"a\": 1,\n\n  \"b\": 2,\n  \"c\": 3\n}",
    );
    // but one that ends up under the open brace reads as a gap rather than as part of a property
    run_test("{\n  \"b\": 2,\n\n  \"a\": 1\n}", "{\n  \"a\": 1,\n  \"b\": 2\n}");
    // a blank line under the open brace stays when the first property does not move
    run_test(
      "{\n\n  \"a\": 1,\n  \"c\": 3,\n  \"b\": 2\n}",
      "{\n\n  \"a\": 1,\n  \"b\": 2,\n  \"c\": 3\n}",
    );
    run_test(
      "{\n\n  // about a\n  \"a\": 1,\n  \"c\": 3,\n  \"b\": 2\n}",
      "{\n\n  // about a\n  \"a\": 1,\n  \"b\": 2,\n  \"c\": 3\n}",
    );
    // dropping a line-leading comma keeps its line indentation when a comment follows it
    run_test(
      "{\n  \"b\": 2\n  , // about b\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  \"b\": 2\n  // about b\n}",
    );
    run_test(
      "{\n  \"b\": 2\n  ,/* about b */\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  \"b\": 2\n  /* about b */\n}",
    );
    run_test(
      "{\n  \"b\": 2\n, // about b\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  \"b\": 2\n// about b\n}",
    );
  }

  #[test]
  fn sort_properties_mixed_lines_and_inline_comments() {
    #[track_caller]
    fn run_test(json: &str, expected: &str, expected_reversed: &str) {
      let cst = build_cst(json);
      let root_obj = cst.object_value().unwrap();
      root_obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      build_cst(&cst.to_string());
      // sorting again changes nothing
      root_obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      // reverse sorting and re-sorting preserves comments and indentation
      root_obj
        .sort_properties()
        .by_key(|prop| std::cmp::Reverse(prop.decoded_name()));
      assert_eq!(cst.to_string(), expected_reversed);
      build_cst(&cst.to_string());
      root_obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
    }

    // full-line comment landing in an inline slot breaks onto a new line with its indentation
    run_test(
      "{\n  // about b\n  \"b\": 2, \"a\": 1\n}",
      "{\n  \"a\": 1,\n  // about b\n  \"b\": 2\n}",
      "{\n  // about b\n  \"b\": 2,\n  \"a\": 1\n}",
    );
    // full-line comment landing on the open brace line breaks onto a new line rather than detaching
    run_test(
      "{ \"b\": 2,\n  // about a\n  \"a\": 1\n}",
      "{\n  // about a\n  \"a\": 1,\n  \"b\": 2\n}",
      "{\n  \"b\": 2,\n  // about a\n  \"a\": 1\n}",
    );
    // inline block comment landing in a line-start slot sits after the slot's indentation
    run_test(
      "{\n  \"b\": 2, /* about a */ \"a\": 1\n}",
      "{\n  /* about a */ \"a\": 1, \"b\": 2\n}",
      "{\n  \"b\": 2, /* about a */ \"a\": 1\n}",
    );
    // inline block comments on multi-line properties keep the property line's indentation
    run_test(
      "{\n    \"b\": 2,\n    /* about a */\"a\": 1\n}",
      "{\n    /* about a */\"a\": 1,\n    \"b\": 2\n}",
      "{\n    \"b\": 2,\n    /* about a */\"a\": 1\n}",
    );
    run_test(
      "{\n  \"b\": 2,\n  /* about a */ \"a\": 1\n}",
      "{\n  /* about a */ \"a\": 1,\n  \"b\": 2\n}",
      "{\n  \"b\": 2,\n  /* about a */ \"a\": 1\n}",
    );

    // an inline block comment on a group boundary line stays with its property, not the boundary
    let json = "{\n  \"z\": 1,\n\n  /* header */ \"c\": 2,\n  // about a\n  \"a\": 1,\n  \"b\": 3\n}";
    let cst = build_cst(json);
    let root_obj = cst.object_value().unwrap();
    root_obj
      .sort_properties()
      .within_groups()
      .by_key(|prop| prop.decoded_name());
    let expected = "{\n  \"z\": 1,\n\n  // about a\n  \"a\": 1,\n  \"b\": 3,\n  /* header */ \"c\": 2\n}";
    assert_eq!(cst.to_string(), expected);
    build_cst(&cst.to_string());
    root_obj
      .sort_properties()
      .within_groups()
      .by_key(|prop| prop.decoded_name());
    assert_eq!(cst.to_string(), expected);

    let cst = build_cst(json);
    let root_obj = cst.object_value().unwrap();
    root_obj
      .sort_properties()
      .pin_comment_headers()
      .by_key(|prop| prop.decoded_name());
    let expected = "{\n  // about a\n  \"a\": 1,\n\n  \"b\": 3,\n  /* header */ \"c\": 2,\n  \"z\": 1\n}";
    assert_eq!(cst.to_string(), expected);
    build_cst(&cst.to_string());
    root_obj
      .sort_properties()
      .pin_comment_headers()
      .by_key(|prop| prop.decoded_name());
    assert_eq!(cst.to_string(), expected);
  }

  #[test]
  fn sort_properties_pinning_comment_headers() {
    #[track_caller]
    fn run_test(json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_obj = cst.object_value().unwrap();
      root_obj
        .sort_properties()
        .pin_comment_headers()
        .by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      build_cst(&cst.to_string());
    }

    // a comment under a blank line heads what follows, so the properties sort past it
    run_test(
      "{\n  \"prop\": 1,\n\n  // section\n  \"prop2\": 2,\n  \"prop1\": 1\n}",
      "{\n  \"prop\": 1,\n\n  // section\n  \"prop1\": 1,\n  \"prop2\": 2\n}",
    );
    // but a comment written flush against its property still describes it and travels with it
    run_test(
      "{\n  // about b\n  \"b\": 2,\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  // about b\n  \"b\": 2\n}",
    );
    // the two can sit in the same object while both annotated properties move
    run_test(
      "{\n  \"c\": 3,\n\n  // section\n  \"d\": 4,\n  // about a\n  \"a\": 1,\n  \"b\": 2\n}",
      "{\n  // about a\n  \"a\": 1,\n\n  // section\n  \"b\": 2,\n  \"c\": 3,\n  \"d\": 4\n}",
    );
    // a blank line with no comment under it stays where it is as well
    run_test(
      "{\n  \"c\": 3,\n\n  \"b\": 2,\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n\n  \"b\": 2,\n  \"c\": 3\n}",
    );
    // every heading stays over its own group
    run_test(
      "{\n\n  // first\n  \"d\": 4,\n  \"c\": 3,\n\n  // second\n  \"b\": 2,\n  \"a\": 1\n}",
      "{\n\n  // first\n  \"a\": 1,\n  \"b\": 2,\n\n  // second\n  \"c\": 3,\n  \"d\": 4\n}",
    );
    // a block comment heads a group the same way
    run_test(
      "{\n  \"c\": 3,\n\n  /* section */\n  \"b\": 2,\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n\n  /* section */\n  \"b\": 2,\n  \"c\": 3\n}",
    );
    // an object with no blank lines sorts exactly as it does without the option
    run_test("{\n  \"b\": 2,\n  \"a\": 1\n}", "{\n  \"a\": 1,\n  \"b\": 2\n}");
  }

  #[test]
  fn sort_properties_within_groups() {
    #[track_caller]
    fn run_test(json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_obj = cst.object_value().unwrap();
      root_obj
        .sort_properties()
        .within_groups()
        .by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      build_cst(&cst.to_string());
    }

    // a blank line divides the object and nothing sorts across it
    run_test(
      "{\n  \"m\": 1,\n\n  // section\n  \"z\": 2,\n  \"a\": 3\n}",
      "{\n  \"m\": 1,\n\n  // section\n  \"a\": 3,\n  \"z\": 2\n}",
    );
    // every group sorts on its own
    run_test(
      "{\n  \"d\": 4,\n  \"c\": 3,\n\n  \"b\": 2,\n  \"a\": 1\n}",
      "{\n  \"c\": 3,\n  \"d\": 4,\n\n  \"a\": 1,\n  \"b\": 2\n}",
    );
    // the trailing comma still belongs to whatever ends the object
    run_test(
      "{\n  \"b\": 2,\n\n  \"d\": 4,\n  \"c\": 3,\n}",
      "{\n  \"b\": 2,\n\n  \"c\": 3,\n  \"d\": 4,\n}",
    );
    // a group of one has nothing to sort
    run_test("{\n  \"b\": 2,\n\n  \"a\": 1\n}", "{\n  \"b\": 2,\n\n  \"a\": 1\n}");
    // an object with no blank line is one group
    run_test("{\n  \"b\": 2,\n  \"a\": 1\n}", "{\n  \"a\": 1,\n  \"b\": 2\n}");
    // a comment directly under the blank line is part of the boundary and stays with it
    run_test(
      "{\n  \"z\": 1,\n\n  // section\n  \"b\": 2,\n  \"a\": 3\n}",
      "{\n  \"z\": 1,\n\n  // section\n  \"a\": 3,\n  \"b\": 2\n}",
    );
    // but one written further down the group belongs to its property and travels with it
    run_test(
      "{\n  \"z\": 1,\n\n  \"c\": 3,\n  // about b\n  \"b\": 2,\n  \"a\": 0\n}",
      "{\n  \"z\": 1,\n\n  \"a\": 0,\n  // about b\n  \"b\": 2,\n  \"c\": 3\n}",
    );
  }

  #[test]
  fn sort_properties_pinning_some_of_the_comments() {
    #[track_caller]
    fn run_test(json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_obj = cst.object_value().unwrap();
      // only the first comment above a property heads its group; the rest are its own
      root_obj
        .sort_properties()
        .pin_comment_headers_with(|prop, _| if prop.has_blank_line_before() { 1 } else { 0 })
        .by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      build_cst(&cst.to_string());
    }

    // the first comment heads the group and the second travels with its moving property
    run_test(
      "{\n  \"b\": 2,\n\n  // section\n  // about d\n  \"d\": 4,\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n\n  // section\n  \"b\": 2,\n  // about d\n  \"d\": 4\n}",
    );
    // a blank line between the header and the note keeps the blank with the header
    run_test(
      "{\n  \"b\": 2,\n\n  // section\n\n  // about d\n  \"d\": 4,\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n\n  // section\n\n  \"b\": 2,\n  // about d\n  \"d\": 4\n}",
    );
    // returning 0 pins no comments while leaving a leading blank line in place
    let cst = build_cst("{\n  \"b\": 2,\n\n  // about d\n  \"d\": 4,\n  \"a\": 1\n}");
    let root_obj = cst.object_value().unwrap();
    root_obj
      .sort_properties()
      .pin_comment_headers_with(|_, _| 0)
      .by_key(|prop| prop.decoded_name());
    assert_eq!(
      cst.to_string(),
      "{\n  \"a\": 1,\n\n  \"b\": 2,\n  // about d\n  \"d\": 4\n}"
    );
    build_cst(&cst.to_string());
  }

  #[test]
  fn sort_gives_up_when_the_comparator_changes_the_object() {
    let text = "{
  \"b\": 2,
  \"a\": 1
}";
    let cst = build_cst(text);
    let root_obj = cst.object_value().unwrap();
    root_obj.sort_properties().by_key(|prop| {
      // removing a property leaves the sort with nothing safe to write back
      if prop.decoded_name().as_deref() == Some("b") {
        prop.clone().remove();
      }
      prop.decoded_name()
    });

    // the removal stands, but nothing was reordered on top of it
    assert_eq!(
      cst.to_string(),
      "{
  \"a\": 1
}"
    );
  }

  #[test]
  fn sort_gives_up_when_the_comparator_replaces_a_member() {
    let cst = build_cst("{\n  \"b\": 2,\n  \"a\": 1\n}");
    let root_obj = cst.object_value().unwrap();
    root_obj.sort_properties().by_key(|prop| {
      let name = prop.decoded_name();
      // a replacement leaves the child count alone, so only checking that would miss it
      if name.as_deref() == Some("b") {
        prop.clone().replace_with("zzz", json!(9));
      }
      name
    });

    // the replacement stands and nothing was reordered on top of it
    assert_eq!(cst.to_string(), "{\n  \"zzz\": 9,\n  \"a\": 1\n}");
  }

  #[test]
  fn sort_keeps_line_comments_ending_their_line() {
    #[track_caller]
    fn run_test(json: &str, expected: &str) {
      let cst = build_cst(json);
      let root_obj = cst.object_value().unwrap();
      root_obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      // without the line break the comment would swallow whatever follows it
      build_cst(&cst.to_string());
      let sorted = cst.to_string();
      root_obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), sorted);
    }

    // a line comment that would swallow the property after it gains a line break
    run_test(
      "{\"b\": 2, \"a\": 1 // about a\n}",
      "{\"a\": 1, // about a\n \"b\": 2\n}",
    );
    // and one that would swallow the close brace gains one too
    run_test(
      "{ \"b\": 2, // about b\n  \"a\": 1 }",
      "{ \"a\": 1,\n  \"b\": 2 // about b\n }",
    );
    // a block comment needs no such help
    run_test(
      "{\"b\": 2, \"a\": 1 /* about a */}",
      "{\"a\": 1, /* about a */ \"b\": 2}",
    );
  }

  #[test]
  fn sort_properties_keeps_the_tree_usable() {
    let cst = build_cst("{\n  \"b\": 2,\n  \"a\": 1\n}");
    let root_obj = cst.object_value().unwrap();
    let b = root_obj.get("b").unwrap();
    root_obj.sort_properties().by_key(|prop| prop.decoded_name());

    // the handle taken before the sort still points at the same property in its new place
    assert_eq!(b.decoded_name().unwrap(), "b");
    assert_eq!(b.property_index(), 1);
    assert_eq!(
      root_obj
        .properties()
        .iter()
        .map(|p| p.decoded_name().unwrap())
        .collect::<Vec<_>>(),
      ["a", "b"]
    );
    // and the property that moved can still be edited afterwards
    b.set_value(json!(3));
    assert_eq!(cst.to_string(), "{\n  \"a\": 1,\n  \"b\": 3\n}");
  }

  #[test]
  fn sort_elements() {
    #[track_caller]
    fn run_test(json: &str, expected: &str) {
      let cst = build_cst(json);
      let array = cst.array_value().unwrap();
      array.sort_elements().by_key(|element| element.to_string());
      assert_eq!(cst.to_string(), expected);
      build_cst(&cst.to_string());
      let sorted = cst.to_string();
      array.sort_elements().by_key(|element| element.to_string());
      assert_eq!(cst.to_string(), sorted);
    }

    run_test("[3, 1, 2]", "[1, 2, 3]");
    run_test("[\n  3,\n  1\n]", "[\n  1,\n  3\n]");
    // the trailing comma the array was written with belongs to whatever ends up last
    run_test("[\n  3,\n  1,\n]", "[\n  1,\n  3,\n]");
    // a comment above an element travels with it
    run_test("[\n  // about 3\n  3,\n  1\n]", "[\n  1,\n  // about 3\n  3\n]");
    // as does one written after it on the same line
    run_test("[\n  3, // about 3\n  1\n]", "[\n  1,\n  3 // about 3\n]");
    // a line comment that would swallow the close bracket gains a line break
    run_test("[2, // about 2\n1]", "[1,\n2 // about 2\n]");
    // a blank line above an element travels with it
    run_test("[\n  3,\n\n  1\n]", "[\n  1,\n  3\n]");
    // a blank line under the open bracket stays when the first element does not move
    run_test("[\n\n  1,\n  3,\n  2\n]", "[\n\n  1,\n  2,\n  3\n]");
    // mixed single-line and multi-line comments keep ownership and indentation
    #[track_caller]
    fn run_round_trip(json: &str, expected: &str, expected_reversed: &str) {
      let cst = build_cst(json);
      let array = cst.array_value().unwrap();
      array.sort_elements().by_key(|element| element.to_string());
      assert_eq!(cst.to_string(), expected);
      build_cst(&cst.to_string());
      array.sort_elements().by_key(|element| element.to_string());
      assert_eq!(cst.to_string(), expected);
      array
        .sort_elements()
        .by_key(|element| std::cmp::Reverse(element.to_string()));
      assert_eq!(cst.to_string(), expected_reversed);
      build_cst(&cst.to_string());
      array.sort_elements().by_key(|element| element.to_string());
      assert_eq!(cst.to_string(), expected);
    }

    run_round_trip(
      "[\n  // about 2\n  2, 1\n]",
      "[\n  1,\n  // about 2\n  2\n]",
      "[\n  // about 2\n  2,\n  1\n]",
    );
    run_round_trip(
      "[ 2,\n  // about 1\n  1\n]",
      "[\n  // about 1\n  1,\n  2\n]",
      "[\n  2,\n  // about 1\n  1\n]",
    );
    run_round_trip(
      "[\n  2, /* about 1 */ 1\n]",
      "[\n  /* about 1 */ 1, 2\n]",
      "[\n  2, /* about 1 */ 1\n]",
    );
    run_round_trip(
      "[\n    2,\n    /* about 1 */1\n]",
      "[\n    /* about 1 */1,\n    2\n]",
      "[\n    2,\n    /* about 1 */1\n]",
    );
    // dropping a line-leading comma keeps its line indentation before a comment
    run_test("[\n  2\n  , // about 2\n  1\n]", "[\n  1,\n  2\n  // about 2\n]");
    // an inline block comment on a group boundary line stays with its element
    let cst = build_cst("[\n  3,\n\n  /* header */ 2,\n  // about 1\n  1\n]");
    let array = cst.array_value().unwrap();
    array
      .sort_elements()
      .within_groups()
      .by_key(|element| element.to_string());
    assert_eq!(cst.to_string(), "[\n  3,\n\n  // about 1\n  1,\n  /* header */ 2\n]");
    build_cst(&cst.to_string());
    // nothing to do
    run_test("[]", "[]");
    run_test("[1]", "[1]");
    // an array sorts before an object by text, so these are already in order
    run_test("[\n  [3, 2],\n  {\"a\": 1}\n]", "[\n  [3, 2],\n  {\"a\": 1}\n]");
  }

  #[test]
  fn sort_restores_many_line_comment_line_ends() {
    // 2,500 inline elements followed by 2,500 line-commented elements that sort ahead of them,
    // forcing a newline insertion after every line comment in a single pass
    let mut text = String::from("{ ");
    for i in 0..2_500 {
      text.push_str(&format!("\"b{i:04}\": {i}, "));
    }
    for i in 0..2_500 {
      if i > 0 {
        text.push_str("  ");
      }
      text.push_str(&format!("\"a{i:04}\": {i}"));
      if i + 1 < 2_500 {
        text.push(',');
      }
      text.push_str(&format!(" // c{i}\n"));
    }
    text.push('}');

    let cst = build_cst(&text);
    let obj = cst.object_value().unwrap();
    obj.sort_properties().by_key(|prop| prop.decoded_name());

    let sorted = cst.to_string();
    let reparsed = build_cst(&sorted);
    let names: Vec<String> = reparsed
      .object_value()
      .unwrap()
      .properties()
      .into_iter()
      .map(|p| p.decoded_name().unwrap())
      .collect();
    assert_eq!(names.len(), 5_000);
    assert_eq!(names[0], "a0000");
    assert_eq!(names[2_499], "a2499");
    assert_eq!(names[2_500], "b0000");
    assert_eq!(names[4_999], "b2499");
    assert!(names.windows(2).all(|w| w[0] < w[1]));
    for i in [0, 1, 1_234, 2_499] {
      assert!(sorted.contains(&format!("// c{i}\n")));
    }

    // sorting again leaves the tree unchanged
    obj.sort_properties().by_key(|prop| prop.decoded_name());
    assert_eq!(cst.to_string(), sorted);
  }

  #[test]
  fn sort_drops_contiguous_whitespace_runs_around_removed_comma() {
    #[track_caller]
    fn remove_comments_and_sort(json: &str, expected: &str) {
      let cst = build_cst(json);
      let obj = cst.object_value().unwrap();
      for child in obj.children() {
        if let Some(comment) = child.as_comment()
          && !comment.is_line_comment()
        {
          comment.remove();
        }
      }
      obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      build_cst(&cst.to_string());
      let sorted = cst.to_string();
      obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), sorted);
    }

    remove_comments_and_sort(r#"{ "b": 2 /* c */ , "a": 1 }"#, r#"{ "a": 1, "b": 2 }"#);
    remove_comments_and_sort(r#"{ "b": 2 /* c1 */ /* c2 */ , "a": 1 }"#, r#"{ "a": 1, "b": 2 }"#);
    remove_comments_and_sort(
      "{\n  \"b\": 2\n  , /* c */ // about b\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  \"b\": 2\n  // about b\n}",
    );
    remove_comments_and_sort(
      "{\n  \"b\": 2\n  /* c */ ,\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  \"b\": 2\n\n}",
    );
  }

  #[test]
  fn sort_handles_multiline_block_comments_on_element_lines() {
    #[track_caller]
    fn run_round_trip(json: &str, expected: &str) {
      let cst = build_cst(json);
      let obj = cst.object_value().unwrap();
      obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      build_cst(&cst.to_string());
      obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), expected);
      obj
        .sort_properties()
        .by_key(|prop| std::cmp::Reverse(prop.decoded_name()));
      assert_eq!(cst.to_string(), json);
      build_cst(&cst.to_string());
    }

    run_round_trip(
      "{\n  \"b\": 2, /* about b */ /*\n  about a */ \"a\": 1\n}",
      "{\n  /*\n  about a */ \"a\": 1, \"b\": 2 /* about b */\n}",
    );
    run_round_trip(
      "{\n  \"b\": 2, /* line1\n  line2 */\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  \"b\": 2 /* line1\n  line2 */\n}",
    );
    run_round_trip(
      "{\r  \"b\": 2, /* about b */ /*\r  about a */ \"a\": 1\r}",
      "{\r  /*\r  about a */ \"a\": 1, \"b\": 2 /* about b */\r}",
    );
    run_round_trip(
      "{\n  \"b\": 2, /* line1\n  line2 */ // after\n  \"a\": 1\n}",
      "{\n  \"a\": 1,\n  \"b\": 2 /* line1\n  line2 */ // after\n}",
    );
    run_round_trip(
      "{\n  \"b\": 2, /* about b */ /* line1\n  line2 */ /* about a */ \"a\": 1\n}",
      "{\n  /* line1\n  line2 */ /* about a */ \"a\": 1, \"b\": 2 /* about b */\n}",
    );
    run_round_trip(
      "{\n  \"b\": 2, /* line1\n  line2 */ /* line3\n  line4 */ \"a\": 1\n}",
      "{\n  /* line3\n  line4 */ \"a\": 1, \"b\": 2 /* line1\n  line2 */\n}",
    );

    // array elements follow the same ownership rules
    let cst = build_cst("[\n  2, /* about 2 */ /*\n  about 1 */ 1\n]");
    let arr = cst.array_value().unwrap();
    arr.sort_elements().by_key(|el| el.to_string());
    assert_eq!(cst.to_string(), "[\n  /*\n  about 1 */ 1, 2 /* about 2 */\n]");
    build_cst(&cst.to_string());
  }

  #[test]
  fn sort_properties_by_is_transitive_with_non_property_children() {
    fn build_object_with_stray_nodes() -> (CstRootNode, super::CstObject) {
      let mut parts = Vec::new();
      for i in (0..30).rev() {
        parts.push(format!("\"k{i:02}\": {i}"));
      }
      let cst = build_cst(&format!("{{{}}}", parts.join(", ")));
      let obj = cst.object_value().unwrap();
      let container: super::CstContainerNode = obj.clone().into();
      // insert non-property children at multiple positions so sorting exercises transitivity
      for (pos, value) in [(1usize, "901"), (10, "902"), (25, "903")] {
        let mut insert_at = pos;
        let arena = container.arena();
        container.raw_insert_child(
          Some(&mut insert_at),
          super::CstNumberLit::new(arena, value.to_string()).into(),
        );
        container.raw_insert_child(Some(&mut insert_at), super::CstToken::new(arena, ',').into());
        container.raw_insert_child(
          Some(&mut insert_at),
          super::CstWhitespace::new(arena, " ".to_string()).into(),
        );
      }
      (cst, obj)
    }

    let (cst_by, obj_by) = build_object_with_stray_nodes();
    obj_by
      .sort_properties()
      .by(|left, right| left.decoded_name().cmp(&right.decoded_name()));

    let (cst_key, obj_key) = build_object_with_stray_nodes();
    obj_key.sort_properties().by_key(|prop| prop.decoded_name());

    assert_eq!(cst_by.to_string(), cst_key.to_string());
    // non-property children sort before properties and keep their relative order
    assert!(cst_by.to_string().starts_with("{901, 902, 903, \"k00\": 0,"));
  }

  #[track_caller]
  fn build_cst(text: &str) -> CstRootNode {
    CstRootNode::parse(text, &crate::ParseOptions::default()).unwrap()
  }

  #[cfg(feature = "serde_json")]
  mod serde_tests {
    use super::build_cst;
    use serde_json::Value as SerdeValue;
    use std::str::FromStr;

    #[test]
    fn test_cst_to_serde_value_primitives() {
      let root = build_cst(r#"42"#);
      let value = root.to_serde_value().unwrap();
      assert_eq!(value, SerdeValue::Number(serde_json::Number::from_str("42").unwrap()));

      let root = build_cst(r#""hello""#);
      let value = root.to_serde_value().unwrap();
      assert_eq!(value, SerdeValue::String("hello".to_string()));

      let root = build_cst(r#"true"#);
      let value = root.to_serde_value().unwrap();
      assert_eq!(value, SerdeValue::Bool(true));

      let root = build_cst(r#"false"#);
      let value = root.to_serde_value().unwrap();
      assert_eq!(value, SerdeValue::Bool(false));

      let root = build_cst(r#"null"#);
      let value = root.to_serde_value().unwrap();
      assert_eq!(value, SerdeValue::Null);
    }

    #[test]
    fn test_cst_to_serde_value_json5_numbers() {
      let root = build_cst(r#"[.5, -.5, +5., 5.e3, NaN]"#);
      let value = root.to_serde_value().unwrap();
      assert_eq!(value, serde_json::json!([0.5, -0.5, 5.0, 5000.0, "NaN"]));
      assert!(value[2].is_f64());
      assert_eq!(root.to_string(), "[.5, -.5, +5., 5.e3, NaN]");
    }

    #[test]
    fn test_cst_to_serde_value_hexadecimal_numbers_outside_i64() {
      let text = r#"[0x0, -0x0, 0x7FFFFFFFFFFFFFFF, -0x7FFFFFFFFFFFFFFF, 0x8000000000000000, +0xFFFFFFFFFFFFFFFF, 0XFFFFFFFFFFFFFFFF, -0x8000000000000000, -0X8000000000000000, 0x10000000000000000, -0x8000000000000001]"#;
      let root = build_cst(text);
      let value = root.to_serde_value().unwrap();
      assert_eq!(
        value,
        serde_json::json!([
          0,
          0,
          i64::MAX,
          -i64::MAX,
          9_223_372_036_854_775_808_u64,
          u64::MAX,
          u64::MAX,
          i64::MIN,
          i64::MIN,
          "0x10000000000000000",
          "-0x8000000000000001",
        ])
      );
      assert!(value[4].is_u64() && !value[4].is_i64());
      assert!(value[7].is_i64() && !value[7].is_u64());
      assert_eq!(root.to_string(), text);

      // malformed raw values set via `set_raw_value` fall back to strings without panicking
      let root = build_cst("0");
      let number_lit = root.value().unwrap().as_number_lit().unwrap();
      for raw in [
        "0x",
        "0x+1",
        "0x-1",
        "-0x-1",
        "-0x-80000000000000000000000000000000",
        "--0x1",
        "+-0x1",
        "-+0x1",
        "++1",
        "+-1",
        "+-0",
        "+-0.5",
        "+-.5",
        "+-5.",
        "-+1",
        "--1",
      ] {
        number_lit.set_raw_value(raw.to_string());
        assert_eq!(number_lit.to_serde_value(), Some(SerdeValue::String(raw.to_string())));
      }
    }

    #[test]
    fn test_cst_json5_strings_and_line_terminators() {
      let text = "{\r  // a\r  'k': 'line\\\ncontinued \\x41\\v',\u{2028}  // b\r  \"it\\'s\": 1,\r}";
      let root = build_cst(text);
      assert_eq!(root.to_string(), text);
      assert_eq!(
        root.to_serde_value().unwrap(),
        serde_json::json!({ "k": "linecontinued A\u{0B}", "it's": 1 })
      );
    }

    #[test]
    fn test_cst_to_serde_value_array() {
      let root = build_cst(r#"[1, 2, 3]"#);
      let value = root.to_serde_value().unwrap();
      let expected = SerdeValue::Array(vec![
        SerdeValue::Number(serde_json::Number::from_str("1").unwrap()),
        SerdeValue::Number(serde_json::Number::from_str("2").unwrap()),
        SerdeValue::Number(serde_json::Number::from_str("3").unwrap()),
      ]);
      assert_eq!(value, expected);
    }

    #[test]
    fn test_cst_to_serde_value_array_with_comments() {
      let root = build_cst(
        r#"[
        // comment 1
        1,
        2, // comment 2
        3
      ]"#,
      );
      let value = root.to_serde_value().unwrap();
      let expected = SerdeValue::Array(vec![
        SerdeValue::Number(serde_json::Number::from_str("1").unwrap()),
        SerdeValue::Number(serde_json::Number::from_str("2").unwrap()),
        SerdeValue::Number(serde_json::Number::from_str("3").unwrap()),
      ]);
      assert_eq!(value, expected);
    }

    #[test]
    fn test_cst_to_serde_value_object() {
      let root = build_cst(
        r#"{
        "name": "Alice",
        "age": 30,
        "active": true
      }"#,
      );
      let value = root.to_serde_value().unwrap();

      let mut expected_map = serde_json::map::Map::new();
      expected_map.insert("name".to_string(), SerdeValue::String("Alice".to_string()));
      expected_map.insert(
        "age".to_string(),
        SerdeValue::Number(serde_json::Number::from_str("30").unwrap()),
      );
      expected_map.insert("active".to_string(), SerdeValue::Bool(true));

      assert_eq!(value, SerdeValue::Object(expected_map));
    }

    #[test]
    fn test_cst_to_serde_value_object_with_comments() {
      let root = build_cst(
        r#"{
        // This is a name
        "name": "Bob",
        /* age field */
        "age": 25
      }"#,
      );
      let value = root.to_serde_value().unwrap();

      let mut expected_map = serde_json::map::Map::new();
      expected_map.insert("name".to_string(), SerdeValue::String("Bob".to_string()));
      expected_map.insert(
        "age".to_string(),
        SerdeValue::Number(serde_json::Number::from_str("25").unwrap()),
      );

      assert_eq!(value, SerdeValue::Object(expected_map));
    }

    #[test]
    fn test_cst_to_serde_value_nested() {
      let root = build_cst(
        r#"{
        "person": {
          "name": "Charlie",
          "hobbies": ["reading", "gaming"]
        },
        "count": 42
      }"#,
      );
      let value = root.to_serde_value().unwrap();

      let hobbies = vec![
        SerdeValue::String("reading".to_string()),
        SerdeValue::String("gaming".to_string()),
      ];

      let mut person_map = serde_json::map::Map::new();
      person_map.insert("name".to_string(), SerdeValue::String("Charlie".to_string()));
      person_map.insert("hobbies".to_string(), SerdeValue::Array(hobbies));

      let mut expected_map = serde_json::map::Map::new();
      expected_map.insert("person".to_string(), SerdeValue::Object(person_map));
      expected_map.insert(
        "count".to_string(),
        SerdeValue::Number(serde_json::Number::from_str("42").unwrap()),
      );

      assert_eq!(value, SerdeValue::Object(expected_map));
    }

    #[test]
    fn test_cst_to_serde_value_with_trailing_comma() {
      let root = build_cst(
        r#"{
        "a": 1,
        "b": 2,
      }"#,
      );
      let value = root.to_serde_value().unwrap();

      let mut expected_map = serde_json::map::Map::new();
      expected_map.insert(
        "a".to_string(),
        SerdeValue::Number(serde_json::Number::from_str("1").unwrap()),
      );
      expected_map.insert(
        "b".to_string(),
        SerdeValue::Number(serde_json::Number::from_str("2").unwrap()),
      );

      assert_eq!(value, SerdeValue::Object(expected_map));
    }

    #[test]
    fn test_cst_to_serde_value_empty_structures() {
      let root = build_cst(r#"{}"#);
      let value = root.to_serde_value().unwrap();
      assert_eq!(value, SerdeValue::Object(serde_json::map::Map::new()));

      let root = build_cst(r#"[]"#);
      let value = root.to_serde_value().unwrap();
      assert_eq!(value, SerdeValue::Array(Vec::new()));
    }

    #[test]
    fn test_cst_to_serde_value_scientific_notation() {
      let root = build_cst(r#"0.3e+025"#);
      let value = root.to_serde_value().unwrap();
      assert_eq!(
        value,
        SerdeValue::Number(serde_json::Number::from_str("0.3e+025").unwrap())
      );
    }

    #[test]
    fn test_cst_node_to_serde_value() {
      let root = build_cst(r#"{ "test": 123 }"#);
      let value_node = root.value().unwrap();
      let json_value = value_node.to_serde_value().unwrap();

      let mut expected_map = serde_json::map::Map::new();
      expected_map.insert(
        "test".to_string(),
        SerdeValue::Number(serde_json::Number::from_str("123").unwrap()),
      );

      assert_eq!(json_value, SerdeValue::Object(expected_map));
    }

    #[test]
    fn test_cst_object_prop_to_serde_value() {
      let root = build_cst(r#"{ "key": [1, 2, 3] }"#);
      let obj = root.value().unwrap().as_object().unwrap();
      let prop = obj.get("key").unwrap();
      let prop_value = prop.to_serde_value().unwrap();

      let expected = SerdeValue::Array(vec![
        SerdeValue::Number(serde_json::Number::from_str("1").unwrap()),
        SerdeValue::Number(serde_json::Number::from_str("2").unwrap()),
        SerdeValue::Number(serde_json::Number::from_str("3").unwrap()),
      ]);

      assert_eq!(prop_value, expected);
    }
  }

  #[test]
  fn new_escaped_handles_backslashes() {
    let cst = build_cst(r#"{"key": "old"}"#);
    let root_obj = cst.object_value().unwrap();
    let prop = root_obj.get("key").unwrap();
    // String containing a backslash: /.github/workflows/lint\.yaml$/
    prop.set_value(json!("/.github/workflows/lint\\.yaml$/"));
    assert_eq!(cst.to_string(), r#"{"key": "/.github/workflows/lint\\.yaml$/"}"#,);
    // Verify decoded value roundtrips correctly
    let decoded = root_obj
      .get("key")
      .unwrap()
      .value()
      .unwrap()
      .as_string_lit()
      .unwrap()
      .decoded_value()
      .unwrap();
    assert_eq!(decoded, "/.github/workflows/lint\\.yaml$/");
  }

  #[test]
  fn new_escaped_handles_control_characters() {
    let cst = build_cst(r#"{}"#);
    let root_obj = cst.object_value_or_create().unwrap();

    root_obj.append("tab", json!("hello\tworld"));
    root_obj.append("newline", json!("hello\nworld"));
    root_obj.append("cr", json!("hello\rworld"));
    root_obj.append("backspace", json!("hello\u{08}world"));
    root_obj.append("formfeed", json!("hello\u{0c}world"));

    let text = cst.to_string();
    assert!(text.contains(r#""hello\tworld""#), "tab not escaped: {}", text);
    assert!(text.contains(r#""hello\nworld""#), "newline not escaped: {}", text);
    assert!(text.contains(r#""hello\rworld""#), "cr not escaped: {}", text);
    assert!(text.contains(r#""hello\bworld""#), "backspace not escaped: {}", text);
    assert!(text.contains(r#""hello\fworld""#), "formfeed not escaped: {}", text);

    // Verify decoded values roundtrip correctly
    for (key, expected) in [
      ("tab", "hello\tworld"),
      ("newline", "hello\nworld"),
      ("cr", "hello\rworld"),
      ("backspace", "hello\u{08}world"),
      ("formfeed", "hello\u{0c}world"),
    ] {
      let decoded = root_obj
        .get(key)
        .unwrap()
        .value()
        .unwrap()
        .as_string_lit()
        .unwrap()
        .decoded_value()
        .unwrap();
      assert_eq!(decoded, expected, "roundtrip failed for key: {}", key);
    }
  }

  #[test]
  fn new_escaped_handles_quotes_and_backslashes_together() {
    let cst = build_cst(r#"{}"#);
    let root_obj = cst.object_value_or_create().unwrap();

    root_obj.append("mixed", json!("say \"hello\\world\""));

    let text = cst.to_string();
    assert!(
      text.contains(r#""say \"hello\\world\"""#),
      "mixed escaping failed: {}",
      text
    );

    let decoded = root_obj
      .get("mixed")
      .unwrap()
      .value()
      .unwrap()
      .as_string_lit()
      .unwrap()
      .decoded_value()
      .unwrap();
    assert_eq!(decoded, "say \"hello\\world\"");
  }

  #[test]
  fn new_escaped_in_array_values() {
    let cst = build_cst(r#"{"items": []}"#);
    let root_obj = cst.object_value().unwrap();
    let arr = root_obj.array_value("items").unwrap();

    arr.append(json!("path\\to\\file"));
    arr.append(json!("line1\nline2"));

    let text = cst.to_string();
    assert!(
      text.contains(r#""path\\to\\file""#),
      "backslash in array element: {}",
      text
    );
    assert!(text.contains(r#""line1\nline2""#), "newline in array element: {}", text);
  }

  #[test]
  fn new_escaped_property_name_with_special_chars() {
    let cst = build_cst(r#"{}"#);
    let root_obj = cst.object_value_or_create().unwrap();

    root_obj.append("key\\with\\backslash", json!("value"));

    let text = cst.to_string();
    assert!(
      text.contains(r#""key\\with\\backslash""#),
      "property name escaping failed: {}",
      text
    );

    let decoded = root_obj
      .properties()
      .first()
      .unwrap()
      .name()
      .unwrap()
      .decoded_value()
      .unwrap();
    assert_eq!(decoded, "key\\with\\backslash");
  }

  #[test]
  fn lone_carriage_return_ends_line_comment() {
    // a lone \r ends a line comment, so edits should behave the same as with \n
    #[track_caller]
    fn run_test(json: &str, edit: impl Fn(&CstRootNode)) {
      let lf_cst = build_cst(json);
      edit(&lf_cst);
      let cr_cst = build_cst(&json.replace('\n', "\r"));
      assert_eq!(cr_cst.newline_kind(), CstNewlineKind::CarriageReturn);
      edit(&cr_cst);
      assert_eq!(cr_cst.to_string(), lf_cst.to_string().replace('\n', "\r"));
    }

    run_test("[ // note\n]", |cst| {
      cst.array_value().unwrap().append(json!(3));
    });
    run_test("[\n  1 // one\n]", |cst| {
      cst.array_value().unwrap().append(json!(3));
    });
    run_test("{\n  \"b\": 1, // bee\n  \"a\": 2\n}", |cst| {
      cst
        .object_value()
        .unwrap()
        .sort_properties()
        .by_key(|prop| prop.decoded_name());
    });
  }

  #[test]
  fn byte_order_mark_round_trip_and_edits() {
    // round-trip with leading and internal BOM
    let text = "\u{FEFF}{\n  \"a\":\u{FEFF}1\n}";
    let root = build_cst(text);
    assert_eq!(root.to_string(), text);
    assert_eq!(root.object_value().unwrap().indent_text(), None);
    #[cfg(feature = "serde_json")]
    assert_eq!(root.to_serde_value().unwrap(), serde_json::json!({ "a": 1 }));

    // appending preserves the leading BOM and existing indentation
    root.object_value().unwrap().append("b", json!(2));
    assert_eq!(root.to_string(), "\u{FEFF}{\n  \"a\":\u{FEFF}1,\n  \"b\": 2\n}");

    // a BOM-only document preserves the BOM when setting a root value
    let bom_only = build_cst("\u{FEFF}");
    assert!(bom_only.value().is_none());
    assert_eq!(bom_only.to_string(), "\u{FEFF}");
    bom_only.set_value(json!({ "a": 1 }));
    assert_eq!(bom_only.to_string(), "\u{FEFF}{\n  \"a\": 1\n}\n");

    // an indented root after a leading BOM does not include the BOM in indent_text
    let indented = build_cst("\u{FEFF}  {\n    \"a\": 1\n  }");
    let root_obj = indented.object_value().unwrap();
    assert_eq!(root_obj.indent_text().as_deref(), Some("  "));
    root_obj.get("a").unwrap().set_value(json!({ "nested": true }));
    assert_eq!(
      indented.to_string(),
      "\u{FEFF}  {\n    \"a\": {\n      \"nested\": true\n    }\n  }"
    );
  }

  #[test]
  fn vertical_tab_after_unquoted_property_name_round_trips() {
    let text = "{a\x0B:\x0B1}";
    let root = build_cst(text);
    assert_eq!(root.to_string(), text);
    #[cfg(feature = "serde_json")]
    assert_eq!(root.to_serde_value().unwrap(), serde_json::json!({ "a": 1 }));
  }

  #[test]
  fn string_lit_set_raw_value_malformed_and_valid() {
    let root = build_cst(r#""initial""#);
    let string_lit = root.value().unwrap().as_string_lit().unwrap();

    for raw in [
      "",
      "a",
      "abc'",
      "é'",
      "'a",
      "\"a",
      "'",
      "\"",
      "\"a'",
      "'a\"",
      "\"a\\",
      "\"a\"extra",
      "'a'extra",
      "\"a\\n\"extra",
      "\"a\"\"b\"",
      "\"a\" ",
      " \"a\"",
      "\"a\"é",
    ] {
      string_lit.set_raw_value(raw.to_string());
      assert_eq!(
        string_lit.decoded_value(),
        Err(ParseStringErrorKind::UnterminatedStringLiteral),
        "raw={raw:?}",
      );
      #[cfg(feature = "serde_json")]
      {
        assert_eq!(string_lit.to_serde_value(), None, "raw={raw:?}");
        assert_eq!(root.to_serde_value(), None, "raw={raw:?}");
      }
    }

    for (raw, expected_err) in [
      (r#""\1""#, ParseStringErrorKind::InvalidEscape),
      (r#""\x4""#, ParseStringErrorKind::ExpectedTwoHexDigits),
      (r#""\u123""#, ParseStringErrorKind::ExpectedFourHexDigits),
      ("\"a\nb\"", ParseStringErrorKind::UnexpectedControlCharacter),
    ] {
      string_lit.set_raw_value(raw.to_string());
      assert_eq!(string_lit.decoded_value(), Err(expected_err), "raw={raw:?}");
      #[cfg(feature = "serde_json")]
      assert_eq!(string_lit.to_serde_value(), None, "raw={raw:?}");
    }

    for (raw, expected) in [
      (r#""""#, ""),
      ("''", ""),
      (r#""hello""#, "hello"),
      ("'hello'", "hello"),
      (r#""café € 😀""#, "café € 😀"),
      ("'café € 😀'", "café € 😀"),
      (
        r#""line1\nline2\t\"quoted\"\\path\u0041\uD83D\uDE00""#,
        "line1\nline2\t\"quoted\"\\pathA😀",
      ),
      (r#"'it\'s \"quoted\" \x41\v\0'"#, "it's \"quoted\" A\u{0B}\0"),
      ("'line\\\ncontinued'", "linecontinued"),
      ("'line\\\r\ncontinued'", "linecontinued"),
      (r#""it\'s""#, "it's"),
    ] {
      string_lit.set_raw_value(raw.to_string());
      assert_eq!(string_lit.decoded_value().unwrap(), expected, "raw={raw:?}");
      #[cfg(feature = "serde_json")]
      {
        assert_eq!(
          string_lit.to_serde_value(),
          Some(serde_json::Value::String(expected.to_string())),
          "raw={raw:?}",
        );
        assert_eq!(
          root.to_serde_value(),
          Some(serde_json::Value::String(expected.to_string())),
          "raw={raw:?}",
        );
      }
    }

    // malformed raw value on a quoted property name
    let obj_root = build_cst(r#"{"a": 1}"#);
    let obj = obj_root.object_value().unwrap();
    let prop = obj.get("a").unwrap();
    let key_lit = prop.name().unwrap().as_string_lit().unwrap();
    for raw in ["", "abc'", "é'", "\"a\"extra", "'a'extra"] {
      key_lit.set_raw_value(raw.to_string());
      assert_eq!(
        prop.name().unwrap().decoded_value(),
        Err(ParseStringErrorKind::UnterminatedStringLiteral),
        "raw={raw:?}",
      );
      assert_eq!(prop.decoded_name(), None, "raw={raw:?}");
      assert!(obj.get("a").is_none(), "raw={raw:?}");
      assert!(obj.get("bc").is_none(), "raw={raw:?}");
      #[cfg(feature = "serde_json")]
      assert_eq!(obj.to_serde_value(), Some(serde_json::json!({})), "raw={raw:?}");
    }
  }

  #[test]
  fn remove_child_after_removing_container_delimiter_tokens() {
    // object with single property: open, close, or both braces removed
    for (remove_open, remove_close, expected) in [(true, false, "}"), (false, true, "{"), (true, true, "")] {
      let cst = build_cst(r#"{"a": 1}"#);
      let obj = cst.object_value().unwrap();
      let children = obj.children();
      if remove_open {
        children.first().unwrap().as_token().unwrap().remove();
      }
      if remove_close {
        children.last().unwrap().as_token().unwrap().remove();
      }
      obj.get("a").unwrap().remove();
      assert_eq!(cst.to_string(), expected);
    }

    // array with single element: open, close, or both brackets removed
    for (remove_open, remove_close, expected) in [(true, false, "]"), (false, true, "["), (true, true, "")] {
      let cst = build_cst("[1]");
      let arr = cst.array_value().unwrap();
      let children = arr.children();
      if remove_open {
        children.first().unwrap().as_token().unwrap().remove();
      }
      if remove_close {
        children.last().unwrap().as_token().unwrap().remove();
      }
      arr.elements().into_iter().next().unwrap().remove();
      assert_eq!(cst.to_string(), expected);
    }

    // removing a sibling when a delimiter is missing preserves whitespace around remaining items
    {
      let cst = build_cst(r#"{"a": 1, "b": 2 }"#);
      let obj = cst.object_value().unwrap();
      obj.children().first().unwrap().as_token().unwrap().remove();
      obj.get("b").unwrap().remove();
      assert_eq!(cst.to_string(), r#""a": 1 }"#);
    }
    {
      let cst = build_cst("[ 1, 2]");
      let arr = cst.array_value().unwrap();
      arr.children().last().unwrap().as_token().unwrap().remove();
      arr.elements().into_iter().nth(1).unwrap().remove();
      assert_eq!(cst.to_string(), "[ 1");
    }
  }

  #[test]
  fn comments_after_unquoted_property_names_round_trip() {
    for (text, key) in [
      ("{ foo/*comment*/: 1 }", "foo"),
      ("{ foo//comment\n: 1 }", "foo"),
      ("{ foo//comment\r\n: 1 }", "foo"),
      ("{ foo//comment\r: 1 }", "foo"),
      ("{ café/*comment*/: 1 }", "café"),
      ("{ foo/*a*//*b*/: 1 }", "foo"),
    ] {
      let root = build_cst(text);
      assert_eq!(root.to_string(), text);
      let obj = root.object_value().unwrap();
      assert!(obj.get(key).is_some(), "missing key {key} for {text}");
      #[cfg(feature = "serde_json")]
      assert_eq!(root.to_serde_value().unwrap(), serde_json::json!({ key: 1 }));
    }

    // mutations preserve comments written directly after unquoted property names
    {
      let root = build_cst("{ foo/*comment*/: 1 }");
      root.object_value().unwrap().get("foo").unwrap().set_value(json!(2));
      assert_eq!(root.to_string(), "{ foo/*comment*/: 2 }");
    }
    {
      let root = build_cst("{\n  b//comment\n  : 2,\n  a/*c*/: 1\n}");
      root
        .object_value()
        .unwrap()
        .sort_properties()
        .by_key(|p| p.decoded_name());
      assert_eq!(root.to_string(), "{\n  a/*c*/: 1,\n  b//comment\n  : 2\n}");
      root.object_value().unwrap().get("b").unwrap().remove();
      assert_eq!(root.to_string(), "{\n  a/*c*/: 1\n}");
    }

    for (text, expected_range) in [
      ("[foo]", crate::common::Range::new(1, 4)),
      (r#"{"a": foo}"#, crate::common::Range::new(6, 9)),
      (r#"{"a": foo, "b": 1}"#, crate::common::Range::new(6, 9)),
    ] {
      let err = CstRootNode::parse(text, &Default::default()).unwrap_err();
      assert!(
        matches!(err.kind(), crate::errors::ParseErrorKind::UnexpectedWord),
        "input: {text}"
      );
      assert_eq!(err.range(), expected_range, "input: {text}");
    }

    let err = CstRootNode::parse("{ foo/bar: 1 }", &Default::default()).unwrap_err();
    assert!(matches!(err.kind(), crate::errors::ParseErrorKind::UnexpectedToken));
  }

  #[test]
  fn ensure_multiline_after_removing_container_delimiter_tokens() {
    // empty object: open, close, or both braces removed
    for (remove_open, remove_close, expected) in [(true, false, "}"), (false, true, "{"), (true, true, "")] {
      let cst = build_cst("{}");
      let obj = cst.object_value().unwrap();
      let children = obj.children();
      if remove_open {
        children.first().unwrap().as_token().unwrap().remove();
      }
      if remove_close {
        children.last().unwrap().as_token().unwrap().remove();
      }
      obj.ensure_multiline();
      assert_eq!(cst.to_string(), expected);
    }

    // empty array: open, close, or both brackets removed
    for (remove_open, remove_close, expected) in [(true, false, "]"), (false, true, "["), (true, true, "")] {
      let cst = build_cst("[]");
      let arr = cst.array_value().unwrap();
      let children = arr.children();
      if remove_open {
        children.first().unwrap().as_token().unwrap().remove();
      }
      if remove_close {
        children.last().unwrap().as_token().unwrap().remove();
      }
      arr.ensure_multiline();
      assert_eq!(cst.to_string(), expected);
    }

    // non-empty containers missing a delimiter are left unchanged
    {
      let cst = build_cst(r#"{"a": 1, "b": 2}"#);
      let obj = cst.object_value().unwrap();
      obj.children().first().unwrap().as_token().unwrap().remove();
      obj.ensure_multiline();
      assert_eq!(cst.to_string(), r#""a": 1, "b": 2}"#);
    }
    {
      let cst = build_cst("[1, 2]");
      let arr = cst.array_value().unwrap();
      arr.children().last().unwrap().as_token().unwrap().remove();
      arr.ensure_multiline();
      assert_eq!(cst.to_string(), "[1, 2");
    }
    // trailing comma must not be mistaken for a closing delimiter
    {
      let cst = build_cst("[1,]");
      let arr = cst.array_value().unwrap();
      arr.children().last().unwrap().as_token().unwrap().remove();
      arr.ensure_multiline();
      assert_eq!(cst.to_string(), "[1,");
    }
  }

  #[test]
  fn append_and_sort_after_removing_container_delimiter_tokens() {
    // appending to an empty object or array with missing delimiters does not panic or invert delimiter order
    {
      let cst = build_cst("{}");
      let obj = cst.object_value().unwrap();
      for child in obj.children() {
        child.as_token().unwrap().remove();
      }
      let prop = obj.append("a", json!(1));
      assert_eq!(prop.decoded_name().as_deref(), Some("a"));
      assert_eq!(cst.to_string(), "\n  \"a\": 1\n");
    }
    {
      let cst = build_cst("{}");
      let obj = cst.object_value().unwrap();
      obj.children().first().unwrap().as_token().unwrap().remove();
      let prop = obj.append("a", json!(1));
      assert_eq!(prop.decoded_name().as_deref(), Some("a"));
      assert_eq!(cst.to_string(), "\n  \"a\": 1\n}");
    }
    {
      let cst = build_cst("{}");
      let obj = cst.object_value().unwrap();
      obj.children().last().unwrap().as_token().unwrap().remove();
      obj.append("a", json!(1));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1\n");
    }
    {
      let cst = build_cst("[]");
      let arr = cst.array_value().unwrap();
      for child in arr.children() {
        child.as_token().unwrap().remove();
      }
      arr.append(json!(1));
      assert_eq!(cst.to_string(), "1");
    }
    {
      let cst = build_cst("[]");
      let arr = cst.array_value().unwrap();
      arr.children().first().unwrap().as_token().unwrap().remove();
      arr.append(json!(1));
      assert_eq!(cst.to_string(), "1]");
    }
    {
      let cst = build_cst("[]");
      let arr = cst.array_value().unwrap();
      arr.children().last().unwrap().as_token().unwrap().remove();
      arr.append(json!(1));
      assert_eq!(cst.to_string(), "[1");
    }
    {
      let cst = build_cst("[/* c */]");
      let arr = cst.array_value().unwrap();
      arr.children().last().unwrap().as_token().unwrap().remove();
      arr.append(json!(1));
      assert_eq!(cst.to_string(), "[/* c */1");
    }

    // inserting at index 0 when the opening delimiter is missing inserts before existing items
    {
      let cst = build_cst("[1]");
      let arr = cst.array_value().unwrap();
      arr.children().first().unwrap().as_token().unwrap().remove();
      arr.insert(0, json!(2));
      assert_eq!(cst.to_string(), "2, 1]");
      let elems: Vec<String> = arr.elements().into_iter().map(|e| e.to_string()).collect();
      assert_eq!(elems, vec!["2", "1"]);
    }
    {
      let cst = build_cst("[/* c */ 1]");
      let arr = cst.array_value().unwrap();
      arr.children().first().unwrap().as_token().unwrap().remove();
      arr.insert(0, json!(2));
      assert_eq!(cst.to_string(), "2, /* c */ 1]");
      let elems: Vec<String> = arr.elements().into_iter().map(|e| e.to_string()).collect();
      assert_eq!(elems, vec!["2", "1"]);
    }
    {
      let cst = build_cst(r#"{"a": 1}"#);
      let obj = cst.object_value().unwrap();
      obj.children().first().unwrap().as_token().unwrap().remove();
      obj.insert(0, "b", json!(2));
      assert_eq!(cst.to_string(), "\n  \"b\": 2,\n  \"a\": 1}");
      let names: Vec<Option<String>> = obj.properties().into_iter().map(|p| p.decoded_name()).collect();
      assert_eq!(names, vec![Some("b".to_string()), Some("a".to_string())]);
    }

    // blank-line trimming skips containers missing an opening or closing delimiter
    {
      let cst = build_cst("{\n\n  \"a\": 1\n\n}");
      let obj = cst.object_value().unwrap();
      obj.children().first().unwrap().as_token().unwrap().remove();
      obj.append("b", json!(2));
      assert_eq!(cst.to_string(), "\n\n  \"a\": 1,\n  \"b\": 2\n\n}");
    }
    {
      let cst = build_cst("{\n\n  \"a\": 1\n\n}");
      let obj = cst.object_value().unwrap();
      obj.children().first().unwrap().as_token().unwrap().remove();
      obj.insert(0, "b", json!(2));
      assert_eq!(cst.to_string(), "\n  \"b\": 2,\n\n  \"a\": 1\n\n}");
    }
    {
      let cst = build_cst("{\n\n  \"a\": 1\n\n}");
      let obj = cst.object_value().unwrap();
      obj.children().last().unwrap().as_token().unwrap().remove();
      obj.append("b", json!(2));
      assert_eq!(cst.to_string(), "{\n\n  \"a\": 1,\n  \"b\": 2\n\n");
    }
    {
      let cst = build_cst("[\n\n  1\n\n]");
      let arr = cst.array_value().unwrap();
      arr.children().first().unwrap().as_token().unwrap().remove();
      arr.append(json!(2));
      assert_eq!(cst.to_string(), "\n\n  1,\n  2\n\n]");
    }
    {
      let cst = build_cst("[\n\n  1\n\n]");
      let arr = cst.array_value().unwrap();
      arr.children().first().unwrap().as_token().unwrap().remove();
      arr.insert(0, json!(2));
      assert_eq!(cst.to_string(), "\n  2,\n\n  1\n\n]");
    }
    {
      let cst = build_cst("[\n\n  1\n\n]");
      let arr = cst.array_value().unwrap();
      arr.children().last().unwrap().as_token().unwrap().remove();
      arr.append(json!(2));
      assert_eq!(cst.to_string(), "[\n\n  1,\n  2\n\n");
    }

    // sorting skips containers whose opening or closing delimiter was removed, even with a trailing comma
    {
      let cst = build_cst("[2, 1,]");
      let arr = cst.array_value().unwrap();
      arr.children().last().unwrap().as_token().unwrap().remove();
      arr.sort_elements().by_key(|el| el.to_string());
      assert_eq!(cst.to_string(), "[2, 1,");
    }
    {
      let cst = build_cst(r#"{"b": 2, "a": 1}"#);
      let obj = cst.object_value().unwrap();
      obj.children().last().unwrap().as_token().unwrap().remove();
      obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), r#"{"b": 2, "a": 1"#);
    }
    {
      let cst = build_cst(r#"{"b": 2, "a": 1,}"#);
      let obj = cst.object_value().unwrap();
      obj.children().last().unwrap().as_token().unwrap().remove();
      obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), r#"{"b": 2, "a": 1,"#);
    }
    {
      let cst = build_cst(r#"{"b": 2, "a": 1}"#);
      let obj = cst.object_value().unwrap();
      obj.children().first().unwrap().as_token().unwrap().remove();
      obj.sort_properties().by_key(|prop| prop.decoded_name());
      assert_eq!(cst.to_string(), r#""b": 2, "a": 1}"#);
    }
  }

  #[test]
  fn object_prop_name_stops_at_colon() {
    // string value after colon is not returned as the property name when the key is removed
    {
      let cst = build_cst(r#"{"a": "hello"}"#);
      let obj = cst.object_value().unwrap();
      let prop = obj.get("a").unwrap();
      prop.name().unwrap().as_string_lit().unwrap().remove();
      assert!(prop.name().is_none());
      assert_eq!(prop.decoded_name(), None);
      assert!(prop.value().is_none());
      assert!(obj.get("hello").is_none());
    }
    // unquoted word key removed before string value
    {
      let cst = build_cst(r#"{a: "hello"}"#);
      let obj = cst.object_value().unwrap();
      let prop = obj.get("a").unwrap();
      prop.name().unwrap().as_word_lit().unwrap().remove();
      assert!(prop.name().is_none());
      assert_eq!(prop.decoded_name(), None);
      assert!(prop.value().is_none());
    }
    // word literal after colon is not returned as the property name when the key is removed
    {
      let cst = build_cst(r#"{"a": 1}"#);
      let obj = cst.object_value().unwrap();
      let prop = obj.get("a").unwrap();
      prop.value().unwrap().remove();
      let prop_container: super::CstContainerNode = prop.clone().into();
      prop_container.raw_append_child(super::CstWordLit::new(prop_container.arena(), "word".to_string()).into());
      prop.name().unwrap().as_string_lit().unwrap().remove();
      assert!(prop.name().is_none());
      assert_eq!(prop.decoded_name(), None);
      assert!(obj.get("word").is_none());
    }
  }

  #[test]
  fn object_prop_value_or_set_after_removing_colon_or_name() {
    // removing the colon token does not panic in object_value_or_set or array_value_or_set
    {
      let cst = build_cst(r#"{"a": 1}"#);
      let prop = cst.object_value().unwrap().get("a").unwrap();
      prop
        .children()
        .into_iter()
        .find(|c| c.token_char() == Some(':'))
        .unwrap()
        .remove();
      let nested = prop.object_value_or_set();
      assert!(nested.parent().and_then(|p| p.as_object_prop()).is_some());
      assert!(nested.root_node().is_some());
      nested.append("x", json!(2));
      assert_eq!(nested.get("x").unwrap().to_string(), r#""x": 2"#);
      assert_eq!(cst.to_string(), "{\"a\" 1{\n    \"x\": 2\n  }}");
    }
    {
      let cst = build_cst(r#"{"a": 1}"#);
      let prop = cst.object_value().unwrap().get("a").unwrap();
      prop
        .children()
        .into_iter()
        .find(|c| c.token_char() == Some(':'))
        .unwrap()
        .remove();
      let nested = prop.array_value_or_set();
      assert!(nested.parent().and_then(|p| p.as_object_prop()).is_some());
      assert!(nested.root_node().is_some());
      nested.append(json!(2));
      assert_eq!(nested.to_string(), "[2]");
      assert_eq!(cst.to_string(), r#"{"a" 1[2]}"#);
    }
    // removing the property name does not panic in object_value_or_set or array_value_or_set
    {
      let cst = build_cst(r#"{"a": "hello"}"#);
      let prop = cst.object_value().unwrap().get("a").unwrap();
      prop.name().unwrap().as_string_lit().unwrap().remove();
      let nested = prop.object_value_or_set();
      assert!(nested.parent().and_then(|p| p.as_object_prop()).is_some());
      assert!(nested.root_node().is_some());
      nested.append("x", json!(2));
      assert_eq!(nested.get("x").unwrap().to_string(), r#""x": 2"#);
      assert_eq!(cst.to_string(), "{: \"hello\"{\n    \"x\": 2\n  }}");
    }
    {
      let cst = build_cst(r#"{"a": "hello"}"#);
      let prop = cst.object_value().unwrap().get("a").unwrap();
      prop.name().unwrap().as_string_lit().unwrap().remove();
      let nested = prop.array_value_or_set();
      assert!(nested.parent().and_then(|p| p.as_object_prop()).is_some());
      assert!(nested.root_node().is_some());
      nested.append(json!(2));
      assert_eq!(nested.to_string(), "[2]");
      assert_eq!(cst.to_string(), r#"{: "hello"[2]}"#);
    }
    // replacing a primitive preserves surrounding trivia and detaches the old value
    {
      let cst = build_cst(r#"{"a": /* c */ 1}"#);
      let prop = cst.object_value().unwrap().get("a").unwrap();
      let old = prop.value().unwrap();
      let nested = prop.object_value_or_set();
      assert!(old.parent().is_none());
      assert!(nested.parent().and_then(|p| p.as_object_prop()).is_some());
      assert_eq!(cst.to_string(), r#"{"a": /* c */ {}}"#);
    }
    // setting a container when an existing value was removed attaches cleanly
    {
      let cst = build_cst(r#"{"a": 1}"#);
      let prop = cst.object_value().unwrap().get("a").unwrap();
      prop.value().unwrap().remove();
      let nested = prop.object_value_or_set();
      assert!(nested.parent().and_then(|p| p.as_object_prop()).is_some());
      assert!(prop.object_value().is_some());
      assert_eq!(cst.to_string(), r#"{"a":{}}"#);
    }
    {
      let cst = build_cst(r#"{"a": 1}"#);
      let prop = cst.object_value().unwrap().get("a").unwrap();
      prop.value().unwrap().remove();
      let nested = prop.array_value_or_set();
      assert!(nested.parent().and_then(|p| p.as_object_prop()).is_some());
      assert!(prop.array_value().is_some());
      assert_eq!(cst.to_string(), r#"{"a":[]}"#);
    }
  }

  #[test]
  fn remove_comma_separated_with_missing_commas() {
    // missing comma before the removed element leaves earlier commas intact
    {
      let cst = build_cst("[1, 2 3]");
      let arr = cst.array_value().unwrap();
      arr.elements().into_iter().nth(2).unwrap().remove();
      assert_eq!(cst.to_string(), "[1, 2]");
    }
    {
      let cst = build_cst(r#"{"a": 1, "b": 2 "c": 3}"#);
      let obj = cst.object_value().unwrap();
      obj.get("c").unwrap().remove();
      assert_eq!(cst.to_string(), r#"{"a": 1, "b": 2}"#);
    }
    {
      let cst = build_cst("[1, /* c */\n 2 /* d */\n 3]");
      let arr = cst.array_value().unwrap();
      arr.elements().into_iter().nth(2).unwrap().remove();
      assert_eq!(cst.to_string(), "[1, /* c */\n 2 /* d */\n]");
    }
    // directly preceding commas are removed, including across trivia
    {
      let cst = build_cst("[1, 2]");
      let arr = cst.array_value().unwrap();
      arr.elements().into_iter().nth(1).unwrap().remove();
      assert_eq!(cst.to_string(), "[1]");
    }
    {
      let cst = build_cst("[1, /* c */ 2]");
      let arr = cst.array_value().unwrap();
      arr.elements().into_iter().nth(1).unwrap().remove();
      assert_eq!(cst.to_string(), "[1]");
    }
    {
      let cst = build_cst("[1, /* c */\n 2]");
      let arr = cst.array_value().unwrap();
      arr.elements().into_iter().nth(1).unwrap().remove();
      assert_eq!(cst.to_string(), "[1 /* c */\n]");
    }
    // clearing many whitespace and newline children when emptying a container
    {
      let input = format!("[{}1{}]", "\n  ".repeat(200), "\n  ".repeat(200));
      let cst = build_cst(&input);
      let arr = cst.array_value().unwrap();
      let dropped = arr.children()[1].clone();
      arr.elements().into_iter().next().unwrap().remove();
      assert_eq!(cst.to_string(), "[]");
      assert_eq!(arr.children().len(), 2);
      assert!(dropped.parent().is_none());
      assert_eq!(arr.children()[1].child_index(), 1);
    }
  }

  #[cfg(feature = "serde_json")]
  #[test]
  fn array_to_serde_value_returns_none_for_unconvertible_element() {
    let cst = build_cst(r#"[1, "ok", 3]"#);
    let arr = cst.array_value().unwrap();
    let str_lit = arr.elements()[1].as_string_lit().unwrap();
    str_lit.set_raw_value("\"unterminated".to_string());
    assert_eq!(arr.to_serde_value(), None);
    assert_eq!(cst.to_serde_value(), None);

    str_lit.set_raw_value(r#""fixed""#.to_string());
    assert_eq!(arr.to_serde_value(), Some(serde_json::json!([1, "fixed", 3])));

    // nested array propagates None
    let nested_cst = build_cst(r#"[[1, "ok"], 2]"#);
    let inner_arr = nested_cst.array_value().unwrap().elements()[0].as_array().unwrap();
    inner_arr.elements()[1]
      .as_string_lit()
      .unwrap()
      .set_raw_value("'bad".to_string());
    assert_eq!(nested_cst.to_serde_value(), None);

    // object property with unconvertible array is omitted without failing the parent object
    let obj_cst = build_cst(r#"{"bad": [1, "ok"], "good": 2}"#);
    let bad_arr = obj_cst.object_value().unwrap().array_value("bad").unwrap();
    bad_arr.elements()[1]
      .as_string_lit()
      .unwrap()
      .set_raw_value("'bad".to_string());
    assert_eq!(bad_arr.to_serde_value(), None);
    assert_eq!(obj_cst.to_serde_value(), Some(serde_json::json!({"good": 2})));
  }

  #[test]
  fn ensure_multiline_large_and_edge_cases() {
    // large minified object
    {
      let props: Vec<String> = (0..500).map(|i| format!("\"p{i}\":{i}")).collect();
      let input = format!("{{{}}}", props.join(","));
      let cst = build_cst(&input);
      let obj = cst.object_value().unwrap();
      obj.ensure_multiline();
      let expected_body: Vec<String> = (0..500)
        .map(|i| {
          if i < 499 {
            format!("  \"p{i}\":{i},")
          } else {
            format!("  \"p{i}\":{i}")
          }
        })
        .collect();
      assert_eq!(cst.to_string(), format!("{{\n{}\n}}", expected_body.join("\n")));
      assert_eq!(obj.properties().len(), 500);
      assert_eq!(
        obj
          .get("p499")
          .unwrap()
          .previous_property()
          .unwrap()
          .decoded_name()
          .as_deref(),
        Some("p498")
      );
    }
    // edge cases: trailing comma, missing commas, comments, whitespace before comma, already multiline
    for (input, expected) in [
      ("{}", "{\n}"),
      ("{   }", "{\n}"),
      ("[  /* c */  ]", "[\n  /* c */\n]"),
      ("[ 1, 2, ]", "[\n  1,\n  2,\n]"),
      ("[ 1 2 3 ]", "[\n  1 2 3\n]"),
      ("[ 1 /* a */ , 2 /* b */ ]", "[\n  1 /* a */ ,\n  2 /* b */\n]"),
      ("[\n1, 2]", "[\n1, 2]"),
    ] {
      let cst = build_cst(input);
      match cst.value().unwrap() {
        super::CstNode::Container(super::CstContainerNode::Object(obj)) => obj.ensure_multiline(),
        super::CstNode::Container(super::CstContainerNode::Array(arr)) => arr.ensure_multiline(),
        _ => unreachable!(),
      }
      assert_eq!(cst.to_string(), expected, "input={input:?}");
    }
    // dropped whitespace children are detached from their parent
    {
      let cst = build_cst("[ 1, 2 ]");
      let arr = cst.array_value().unwrap();
      let dropped = arr.children()[1].clone();
      assert!(dropped.is_whitespace());
      arr.ensure_multiline();
      assert_eq!(cst.to_string(), "[\n  1,\n  2\n]");
      assert!(dropped.parent().is_none());
    }
  }

  #[test]
  fn root_node_on_root_and_preserves_root_style() {
    // root_node() returns Some(root) when invoked on CstNode or CstContainerNode wrapping CstRootNode
    {
      let root = build_cst("{\r\n    \"a\": 1\r\n}");
      let container: super::CstContainerNode = root.clone().into();
      let node: super::CstNode = root.clone().into();
      assert_eq!(
        container.root_node().unwrap().newline_kind(),
        CstNewlineKind::CarriageReturnLineFeed
      );
      assert_eq!(
        node.root_node().unwrap().newline_kind(),
        CstNewlineKind::CarriageReturnLineFeed
      );

      // detached non-root nodes return None
      let obj = root.object_value().unwrap();
      let obj_container: super::CstContainerNode = obj.clone().into();
      let obj_node: super::CstNode = obj.clone().into();
      obj.remove();
      assert!(obj_container.root_node().is_none());
      assert!(obj_node.root_node().is_none());
    }

    // CstRootNode::set_value preserves 4-space, tab, CRLF, and trailing comma style
    {
      let root = build_cst("{\n    \"a\": 1\n}");
      root.set_value(json!({ "b": 2 }));
      assert_eq!(root.to_string(), "{\n    \"b\": 2\n}");
    }
    {
      let root = build_cst("{\n\t\"a\": 1\n}");
      root.set_value(json!({ "b": 2 }));
      assert_eq!(root.to_string(), "{\n\t\"b\": 2\n}");
    }
    {
      let root = build_cst("{\r\n    \"a\": 1,\r\n}");
      root.set_value(json!({ "b": 2 }));
      assert_eq!(root.to_string(), "{\r\n    \"b\": 2,\r\n}");
    }

    // replace_with on the root value preserves CRLF, CR, indentation, and trailing commas
    {
      let root = build_cst("{\r\n    \"a\": 1\r\n}");
      root.object_value().unwrap().replace_with(json!({ "b": 2 }));
      assert_eq!(root.to_string(), "{\r\n    \"b\": 2\r\n}");
    }
    {
      let root = build_cst("{\r    \"a\": 1\r}");
      root.object_value().unwrap().replace_with(json!({ "b": 2 }));
      assert_eq!(root.to_string(), "{\r    \"b\": 2\r}");
    }
    {
      let root = build_cst("{\r\n\t\"a\": 1,\r\n}");
      root.object_value().unwrap().replace_with(json!({ "b": 2 }));
      assert_eq!(root.to_string(), "{\r\n\t\"b\": 2,\r\n}");
    }
    {
      let root = build_cst("// header\r\n1\r\n");
      root
        .value()
        .unwrap()
        .as_number_lit()
        .unwrap()
        .replace_with(json!({ "b": 2 }));
      assert_eq!(root.to_string(), "// header\r\n{\r\n  \"b\": 2\r\n}\r\n");
    }
  }

  #[test]
  fn replace_with_preserves_indentation() {
    // array element replacement
    {
      let cst = build_cst("[\n  1\n]");
      let el = cst.array_value().unwrap().elements()[0].as_number_lit().unwrap();
      el.replace_with(json!({ "a": 1 }));
      assert_eq!(cst.to_string(), "[\n  {\n    \"a\": 1\n  }\n]");
    }
    // nested 4-space array element replacement
    {
      let cst = build_cst("{\n    \"items\": [\n        1\n    ]\n}");
      let el = cst.object_value().unwrap().array_value("items").unwrap().elements()[0]
        .as_number_lit()
        .unwrap();
      el.replace_with(json!({ "a": 1 }));
      assert_eq!(
        cst.to_string(),
        "{\n    \"items\": [\n        {\n            \"a\": 1\n        }\n    ]\n}"
      );
    }
    // object property replacement
    {
      let cst = build_cst("{\n  \"x\": 1\n}");
      let prop = cst.object_value().unwrap().get("x").unwrap();
      prop.replace_with("y", json!({ "a": 1 }));
      assert_eq!(cst.to_string(), "{\n  \"y\": {\n    \"a\": 1\n  }\n}");
    }
    // nested 4-space object property replacement
    {
      let cst = build_cst("{\n    \"outer\": {\n        \"x\": 1\n    }\n}");
      let prop = cst
        .object_value()
        .unwrap()
        .object_value("outer")
        .unwrap()
        .get("x")
        .unwrap();
      prop.replace_with("y", json!({ "a": 1 }));
      assert_eq!(
        cst.to_string(),
        "{\n    \"outer\": {\n        \"y\": {\n            \"a\": 1\n        }\n    }\n}"
      );
    }
    // object property value replacement preserves property indent
    {
      let cst = build_cst("{\n    \"x\": 1\n}");
      let val = cst
        .object_value()
        .unwrap()
        .get("x")
        .unwrap()
        .value()
        .unwrap()
        .as_number_lit()
        .unwrap();
      val.replace_with(json!({ "a": 1 }));
      assert_eq!(cst.to_string(), "{\n    \"x\": {\n        \"a\": 1\n    }\n}");
    }
    // object property value replacement inside mixed-indent nested object keeps property indent
    {
      let cst = build_cst("{\n  \"a\": {\n      \"x\": 1\n  }\n}");
      let val = cst
        .object_value()
        .unwrap()
        .object_value("a")
        .unwrap()
        .get("x")
        .unwrap()
        .value()
        .unwrap()
        .as_number_lit()
        .unwrap();
      val.replace_with(json!({ "b": 2 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": {\n      \"x\": {\n          \"b\": 2\n      }\n  }\n}"
      );
    }
  }

  #[test]
  fn insert_indents_following_sibling_at_child_indent() {
    // inserting a multiline object before an inline array element indents the following element
    {
      let cst = build_cst("[1]");
      cst.array_value().unwrap().insert(0, json!({ "a": 1 }));
      assert_eq!(cst.to_string(), "[\n  {\n    \"a\": 1\n  },\n  1]");
    }
    // inserting between same-line array elements in a multiline array
    {
      let cst = build_cst("[\n  1,2\n]");
      cst.array_value().unwrap().insert(1, json!(10));
      assert_eq!(cst.to_string(), "[\n  1,\n  10,\n  2\n]");
    }
    // inserting between same-line properties in a nested multiline object
    {
      let cst = build_cst("{\n  \"nested\": {\n    \"a\": 1,\"b\": 2\n  }\n}");
      cst
        .object_value()
        .unwrap()
        .object_value("nested")
        .unwrap()
        .insert(1, "mid", json!(10));
      assert_eq!(
        cst.to_string(),
        "{\n  \"nested\": {\n    \"a\": 1,\n    \"mid\": 10,\n    \"b\": 2\n  }\n}"
      );
    }
    // inserting between same-line elements in a nested 4-space array
    {
      let cst = build_cst("{\n    \"arr\": [\n        1,2\n    ]\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("arr")
        .unwrap()
        .insert(1, json!(10));
      assert_eq!(
        cst.to_string(),
        "{\n    \"arr\": [\n        1,\n        10,\n        2\n    ]\n}"
      );
    }
    // existing inline whitespace before the following sibling is replaced by child indent
    {
      let cst = build_cst("[\n  1, 2\n]");
      cst.array_value().unwrap().insert(1, json!(10));
      assert_eq!(cst.to_string(), "[\n  1,\n  10,\n  2\n]");
    }
    {
      let cst = build_cst("{\n  \"nested\": {\n    \"a\": 1, \"b\": 2\n  }\n}");
      cst
        .object_value()
        .unwrap()
        .object_value("nested")
        .unwrap()
        .insert(1, "mid", json!(10));
      assert_eq!(
        cst.to_string(),
        "{\n  \"nested\": {\n    \"a\": 1,\n    \"mid\": 10,\n    \"b\": 2\n  }\n}"
      );
    }
    {
      let cst = build_cst("[ 1 ]");
      cst.array_value().unwrap().insert(0, json!({ "a": 1 }));
      assert_eq!(cst.to_string(), "[\n  {\n    \"a\": 1\n  },\n  1 ]");
    }
  }

  #[test]
  fn uses_trailing_commas_detection() {
    // zero-indented multiline object and array
    assert!(build_cst("{\n\"a\": 1,\n}").uses_trailing_commas());
    assert!(!build_cst("{\n\"a\": 1\n}").uses_trailing_commas());
    assert!(build_cst("[\n1,\n]").uses_trailing_commas());
    assert!(!build_cst("[\n1\n]").uses_trailing_commas());

    // single-line containers
    assert!(build_cst(r#"{ "a": 1, }"#).uses_trailing_commas());
    assert!(build_cst(r#"{"a": 1,}"#).uses_trailing_commas());
    assert!(!build_cst(r#"{ "a": 1 }"#).uses_trailing_commas());
    assert!(!build_cst("[1, 2]").uses_trailing_commas());

    // empty containers, single-line containers, properties, and leaves inherit ancestor trailing comma style
    {
      let cst = build_cst(
        "{\n  \"a\": 1,\n  \"empty_obj\": {},\n  \"inline_obj\": { \"x\": 1 },\n  \"empty_arr\": [],\n  \"inline_arr\": [1, 2],\n}",
      );
      let root_obj = cst.object_value().unwrap();
      let prop_a = root_obj.get("a").unwrap();
      let empty_obj = root_obj.object_value("empty_obj").unwrap();
      let inline_obj = root_obj.object_value("inline_obj").unwrap();
      let empty_arr = root_obj.array_value("empty_arr").unwrap();
      let inline_arr = root_obj.array_value("inline_arr").unwrap();

      assert!(prop_a.uses_trailing_commas());
      assert!(prop_a.value().unwrap().uses_trailing_commas());
      assert!(empty_obj.uses_trailing_commas());
      assert!(inline_obj.uses_trailing_commas());
      assert!(empty_arr.uses_trailing_commas());
      assert!(inline_arr.uses_trailing_commas());

      empty_obj.append("x", json!(2));
      inline_obj.append("y", json!(2));
      prop_a.set_value(json!({ "b": 3 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": {\n    \"b\": 3,\n  },\n  \"empty_obj\": {\n    \"x\": 2,\n  },\n  \"inline_obj\": {\n    \"x\": 1,\n    \"y\": 2,\n  },\n  \"empty_arr\": [],\n  \"inline_arr\": [1, 2],\n}"
      );
    }

    // explicit multiline container without trailing commas does not inherit ancestor trailing commas
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"no_trailing\": {\n    \"x\": 2\n  },\n}");
      let no_trailing = cst.object_value().unwrap().object_value("no_trailing").unwrap();
      assert!(!no_trailing.uses_trailing_commas());
      assert!(!no_trailing.get("x").unwrap().value().unwrap().uses_trailing_commas());
    }

    // explicit multiline container with trailing commas inside non-trailing parent
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"with_trailing\": {\n    \"x\": 2,\n  }\n}");
      let with_trailing = cst.object_value().unwrap().object_value("with_trailing").unwrap();
      assert!(!cst.uses_trailing_commas());
      assert!(with_trailing.uses_trailing_commas());
      assert!(with_trailing.get("x").unwrap().value().unwrap().uses_trailing_commas());
    }
  }

  #[test]
  fn no_empty_whitespace_nodes_and_indent_text_edge_cases() {
    fn assert_no_empty_whitespace(node: &super::CstNode) {
      match node {
        super::CstNode::Leaf(super::CstLeafNode::Whitespace(ws)) => {
          assert!(!ws.value().is_empty(), "found empty CstWhitespace node");
        }
        super::CstNode::Container(container) => {
          for child in container.children() {
            assert_no_empty_whitespace(&child);
          }
        }
        super::CstNode::Leaf(_) => {}
      }
    }

    // appending, removing, and re-appending inside a comment-only container preserves indentation
    {
      let cst = build_cst("[/* c */]");
      let arr = cst.array_value().unwrap();
      arr.append(json!({ "a": 1 }));
      assert_eq!(cst.to_string(), "[/* c */\n  {\n    \"a\": 1\n  }\n]");
      assert_no_empty_whitespace(&cst.clone().into());
      arr.elements()[0].clone().remove();
      arr.append(json!(1));
      assert_eq!(cst.to_string(), "[/* c */\n  1\n]");
      assert_no_empty_whitespace(&cst.clone().into());
    }
    {
      let cst = build_cst("{/* c */}");
      let obj = cst.object_value().unwrap();
      obj.append("a", json!(1));
      assert_eq!(cst.to_string(), "{\n  /* c */\n  \"a\": 1\n}");
      assert_no_empty_whitespace(&cst.clone().into());
      obj.get("a").unwrap().remove();
      obj.append("b", json!(2));
      assert_eq!(cst.to_string(), "{\n  /* c */\n  \"b\": 2\n}");
      assert_no_empty_whitespace(&cst.clone().into());
    }

    // root set_value, container inserts, and ensure_multiline omit empty whitespace nodes
    {
      let cst = build_cst("");
      cst.set_value(json!({ "a": 1 }));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1\n}\n");
      assert_no_empty_whitespace(&cst.clone().into());
    }
    {
      let cst = build_cst("");
      cst.set_value(json!([{ "a": 1 }]));
      assert_eq!(cst.to_string(), "[\n  {\n    \"a\": 1\n  }\n]\n");
      assert_no_empty_whitespace(&cst.clone().into());
    }
    {
      let cst = build_cst("{}");
      let obj = cst.object_value().unwrap();
      obj.append("b", json!(2));
      obj.insert(0, "a", json!(1));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1,\n  \"b\": 2\n}");
      assert_no_empty_whitespace(&cst.clone().into());
    }
    {
      let cst = build_cst("{ \"a\": 1 }");
      cst.object_value().unwrap().ensure_multiline();
      assert_eq!(cst.to_string(), "{\n  \"a\": 1\n}");
      assert_no_empty_whitespace(&cst.clone().into());
    }

    // an empty whitespace node before a child does not produce empty indentation
    {
      let cst = build_cst("{\n  \"a\": 1\n}");
      let obj = cst.object_value().unwrap();
      for child in obj.children() {
        if let Some(ws) = child.as_whitespace() {
          ws.set_value(String::new());
        }
      }
      assert_eq!(obj.get("a").unwrap().indent_text(), None);
      assert_eq!(cst.single_indent_text(), None);
      obj.append("b", json!(2));
      assert_eq!(cst.to_string(), "{\n\"a\": 1,\n  \"b\": 2\n}");
    }

    // inline space inside a non-root container missing its open delimiter is not file-start indentation
    {
      let cst = build_cst("[ 1]");
      let arr = cst.array_value().unwrap();
      arr.children().first().unwrap().as_token().unwrap().remove();
      assert_eq!(arr.elements()[0].indent_text(), None);
    }
    {
      let cst = build_cst("{ \"a\": 1}");
      let obj = cst.object_value().unwrap();
      obj.children().first().unwrap().as_token().unwrap().remove();
      assert_eq!(obj.get("a").unwrap().indent_text(), None);
    }
  }

  #[test]
  fn insert_into_empty_container_trailing_comma_and_whitespace() {
    // trailing comma goes right after the inserted value, before the closing newline and indent
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"arr\": [],\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("arr")
        .unwrap()
        .append(json!({ "x": 1 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"arr\": [\n    {\n      \"x\": 1,\n    },\n  ],\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"arr\": [],\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("arr")
        .unwrap()
        .insert(0, json!({ "x": 1 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"arr\": [\n    {\n      \"x\": 1,\n    },\n  ],\n}"
      );
    }
    // whitespace-padded empty array drops old padding before the closing delimiter
    {
      let cst = build_cst("{\n  \"a\": [   ]\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("a")
        .unwrap()
        .append(json!({ "x": 1 }));
      assert_eq!(cst.to_string(), "{\n  \"a\": [\n    {\n      \"x\": 1\n    }\n  ]\n}");
    }
    {
      let cst = build_cst("[   ]");
      cst.array_value().unwrap().append(json!({ "x": 1 }));
      assert_eq!(cst.to_string(), "[\n  {\n    \"x\": 1\n  }\n]");
    }
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"arr\": [   ],\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("arr")
        .unwrap()
        .append(json!({ "x": 1 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"arr\": [\n    {\n      \"x\": 1,\n    },\n  ],\n}"
      );
    }
    // empty container with inline block comment preserves the comment and trims trailing spaces
    {
      let cst = build_cst("{\n  \"a\": [ /* c */ ]\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("a")
        .unwrap()
        .append(json!({ "x": 1 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": [ /* c */\n    {\n      \"x\": 1\n    }\n  ]\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"arr\": [ /* c */ ],\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("arr")
        .unwrap()
        .append(json!({ "x": 1 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"arr\": [ /* c */\n    {\n      \"x\": 1,\n    },\n  ],\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"arr\": [ /* c */ ],\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("arr")
        .unwrap()
        .insert(0, json!({ "x": 1 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"arr\": [ /* c */\n    {\n      \"x\": 1,\n    },\n  ],\n}"
      );
    }
    // multiline empty array with comment and trailing spaces before newline
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"arr\": [\n    // comment\n  ],\n}");
      cst.object_value().unwrap().array_value("arr").unwrap().append(json!(1));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"arr\": [\n    // comment\n    1,\n  ],\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"arr\": [\n    /* c */   \n  ],\n}");
      cst.object_value().unwrap().array_value("arr").unwrap().append(json!(1));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"arr\": [\n    /* c */\n    1,\n  ],\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": [   \n  ]\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("a")
        .unwrap()
        .append(json!({ "x": 1 }));
      assert_eq!(cst.to_string(), "{\n  \"a\": [\n    {\n      \"x\": 1\n    }\n  ]\n}");
    }
  }

  #[test]
  fn insert_single_line_array_spacing() {
    for (input, index, value, expected) in [
      ("[1, 2]", 1, json!(10), "[1, 10, 2]"),
      ("[1,2]", 1, json!(10), "[1, 10, 2]"),
      ("[1, 2]", 0, json!(0), "[0, 1, 2]"),
      ("[ 1, 2 ]", 0, json!(0), "[0, 1, 2 ]"),
      ("[ 1, 2 ]", 1, json!(10), "[ 1, 10, 2 ]"),
      ("[1, /* c */ 2]", 1, json!(10), "[1, 10, /* c */ 2]"),
      ("[1,/* c */ 2]", 1, json!(10), "[1, 10, /* c */ 2]"),
    ] {
      let cst = build_cst(input);
      cst.array_value().unwrap().insert(index, value);
      assert_eq!(cst.to_string(), expected, "input={input:?}");
    }
  }

  #[test]
  fn remove_comma_separated_non_last_missing_commas() {
    for (input, index, expected, expected_len) in [
      ("[1, [2]3]", 1, "[1,3]", 2),
      (r#"[true, "x"false]"#, 1, "[true,false]", 2),
      ("[1, 2 3]", 1, "[1, 3]", 2),
      ("[1 [2]3]", 1, "[1 3]", 2),
      (r#"[true "x"false]"#, 1, "[true false]", 2),
      ("[1[2]3]", 1, "[1 3]", 2),
      (r#"[true"x"false]"#, 1, "[true false]", 2),
      ("[1 /* c */ [2]3]", 1, "[1 3]", 2),
      ("[1/* c */[2]3]", 1, "[1 3]", 2),
      ("[1 2,3]", 1, "[1 3]", 2),
      ("[1 2 3]", 1, "[1 3]", 2),
      ("[\n  1,\n  2\n  3\n]", 1, "[\n  1,\n  3\n]", 2),
      ("[\n  1\n  2\n  3\n]", 1, "[\n  1\n  3\n]", 2),
      ("[1, 2 /* a */ 3]", 1, "[1, /* a */ 3]", 2),
    ] {
      let cst = build_cst(input);
      cst.array_value().unwrap().elements()[index].clone().remove();
      let output = cst.to_string();
      assert_eq!(output, expected, "input={input:?}");
      let reparsed = build_cst(&output);
      assert_eq!(
        reparsed.array_value().unwrap().elements().len(),
        expected_len,
        "output={output:?}"
      );
    }

    for (input, prop, expected) in [
      (r#"{"a": true, "b": "x"c: 2}"#, "b", r#"{"a": true,c: 2}"#),
      (r#"{"a": true"b": "x"c: 2}"#, "b", r#"{"a": true c: 2}"#),
    ] {
      let cst = build_cst(input);
      cst.object_value().unwrap().get(prop).unwrap().remove();
      let output = cst.to_string();
      assert_eq!(output, expected, "input={input:?}");
      let reparsed = build_cst(&output);
      let obj = reparsed.object_value().unwrap();
      assert_eq!(obj.properties().len(), 2, "output={output:?}");
      assert!(obj.get("a").is_some());
      assert!(obj.get("c").is_some());
    }
  }

  #[test]
  fn remove_comma_separated_shared_line_preserves_newlines_and_indent() {
    // removing a property sharing a line with a preceding sibling or opening brace preserves the line break
    for (input, prop, expected) in [
      (
        "{\n  \"a\": 1, \"b\": 2,\n  \"c\": 3\n}",
        "b",
        "{\n  \"a\": 1,\n  \"c\": 3\n}",
      ),
      ("{ \"a\": 1,\n  \"b\": 2\n}", "a", "{\n  \"b\": 2\n}"),
      (
        "{\n  \"a\": 1, \"b\": 2, // about b\n  \"c\": 3\n}",
        "b",
        "{\n  \"a\": 1,\n  \"c\": 3\n}",
      ),
      ("{\n  \"a\": 1, \"b\": 2 // about b\n}", "b", "{\n  \"a\": 1\n}"),
      ("{\n  \"a\": 1\n}", "a", "{}"),
      (
        "{\n    \"a\": 1, \"b\": 2,\n    \"c\": 3\n}",
        "a",
        "{\n    \"b\": 2,\n    \"c\": 3\n}",
      ),
    ] {
      let cst = build_cst(input);
      cst.object_value().unwrap().get(prop).unwrap().remove();
      assert_eq!(cst.to_string(), expected, "input={input:?}");
    }

    // nested object property sharing a line with a preceding property
    {
      let cst = build_cst("{\n  \"nested\": {\n    \"a\": 1, \"b\": 2\n  }\n}");
      cst
        .object_value()
        .unwrap()
        .object_value("nested")
        .unwrap()
        .get("b")
        .unwrap()
        .remove();
      assert_eq!(cst.to_string(), "{\n  \"nested\": {\n    \"a\": 1\n  }\n}");
    }

    // array elements sharing a line preserve newlines and leading line indentation
    for (input, index, expected) in [
      ("[\n  1, 2,\n  // about 3\n  3\n]", 1, "[\n  1,\n  // about 3\n  3\n]"),
      ("[1,\n  2\n]", 0, "[\n  2\n]"),
      ("[\n  1, 2, /* c */\n]", 1, "[\n  1,\n]"),
      ("[ 1, 2 /* test */ ]", 1, "[ 1 ]"),
      ("[\n    1, 2,\n    3\n]", 0, "[\n    2,\n    3\n]"),
      ("[\n    /* c */ 1, 2,\n    3\n]", 0, "[\n    2,\n    3\n]"),
      ("[\n    1, /* c */ 2,\n    3\n]", 0, "[\n    /* c */ 2,\n    3\n]"),
      ("[\n1, 2,\n3\n]", 0, "[\n2,\n3\n]"),
      ("[\n    1 2\n    3\n]", 0, "[\n    2\n    3\n]"),
      ("[\n    [1]2,\n    3\n]", 0, "[\n    2,\n    3\n]"),
    ] {
      let cst = build_cst(input);
      cst.array_value().unwrap().elements()[index].clone().remove();
      assert_eq!(cst.to_string(), expected, "input={input:?}");
    }
  }

  #[test]
  fn remove_line_comment_first_line_and_bom() {
    for (input, expected) in [
      ("// header\n{\n  \"a\": 1\n}", "{\n  \"a\": 1\n}"),
      ("  // header\n{\n  \"a\": 1\n}", "{\n  \"a\": 1\n}"),
      ("// header\r\n{}", "{}"),
      ("// header\r{}", "{}"),
      ("\u{FEFF}// header\n{}", "\u{FEFF}{}"),
      ("\u{FEFF}  // header\n{}", "\u{FEFF}{}"),
      ("\u{FEFF}// header\r\n{}", "\u{FEFF}{}"),
      ("\u{FEFF}// header", "\u{FEFF}"),
      ("{} // trailing\n", "{}\n"),
      ("\u{FEFF}\n// header\n{}", "\u{FEFF}\n{}"),
      ("// header\n\n{}", "\n{}"),
    ] {
      let cst = build_cst(input);
      cst
        .children()
        .into_iter()
        .filter_map(|c| c.as_comment())
        .next()
        .unwrap()
        .remove();
      assert_eq!(cst.to_string(), expected, "input={input:?}");
    }

    // removing a line comment after a block comment on a BOM-prefixed first line keeps both BOM and newline
    {
      let cst = build_cst("\u{FEFF}/* block */ // line\n{}");
      cst
        .children()
        .into_iter()
        .filter_map(|c| c.as_comment())
        .nth(1)
        .unwrap()
        .remove();
      assert_eq!(cst.to_string(), "\u{FEFF}/* block */\n{}");
    }

    // removing sequential line comments after a BOM preserves the BOM
    {
      let cst = build_cst("\u{FEFF}// c1\n// c2\n{}");
      let comments: Vec<_> = cst.children().into_iter().filter_map(|c| c.as_comment()).collect();
      comments[0].clone().remove();
      assert_eq!(cst.to_string(), "\u{FEFF}// c2\n{}");
      comments[1].clone().remove();
      assert_eq!(cst.to_string(), "\u{FEFF}{}");
    }

    // line comment on the opening brace line keeps the newline
    {
      let cst = build_cst("{ // comment\n  \"a\": 1\n}");
      cst
        .object_value()
        .unwrap()
        .children()
        .into_iter()
        .filter_map(|c| c.as_comment())
        .next()
        .unwrap()
        .remove();
      assert_eq!(cst.to_string(), "{\n  \"a\": 1\n}");
    }
  }

  #[test]
  fn insert_at_zero_preserves_opening_line_comments() {
    // object with line or block comment on opening brace line
    {
      let cst = build_cst("{ // header\n  \"a\": 1\n}");
      cst.object_value().unwrap().insert(0, "z", json!(0));
      assert_eq!(cst.to_string(), "{ // header\n  \"z\": 0,\n  \"a\": 1\n}");
    }
    {
      let cst = build_cst("{ /* header */\n  \"a\": 1\n}");
      cst.object_value().unwrap().insert(0, "z", json!(0));
      assert_eq!(cst.to_string(), "{ /* header */\n  \"z\": 0,\n  \"a\": 1\n}");
    }
    {
      let cst = build_cst("{ /* a */ /* b */\n  \"x\": 1\n}");
      cst.object_value().unwrap().insert(0, "z", json!(0));
      assert_eq!(cst.to_string(), "{ /* a */ /* b */\n  \"z\": 0,\n  \"x\": 1\n}");
    }
    // array with line or block comment on opening bracket line
    {
      let cst = build_cst("[ // header\n  1\n]");
      cst.array_value().unwrap().insert(0, json!(0));
      assert_eq!(cst.to_string(), "[ // header\n  0,\n  1\n]");
    }
    {
      let cst = build_cst("[ /* header */\n  1\n]");
      cst.array_value().unwrap().insert(0, json!(0));
      assert_eq!(cst.to_string(), "[ /* header */\n  0,\n  1\n]");
    }
    // inline block comment owned by the first item stays attached to that item
    {
      let cst = build_cst("{ /* c */ \"a\": 1 }");
      cst.object_value().unwrap().insert(0, "z", json!(0));
      assert_eq!(cst.to_string(), "{\n  \"z\": 0,\n  /* c */ \"a\": 1\n}");
    }
    {
      let cst = build_cst("{ /* c */ \"a\": 1\n}");
      cst.object_value().unwrap().insert(0, "z", json!(0));
      assert_eq!(cst.to_string(), "{\n  \"z\": 0,\n  /* c */ \"a\": 1\n}");
    }
    {
      let cst = build_cst("[ /* c */ 1 ]");
      cst.array_value().unwrap().insert(0, json!(0));
      assert_eq!(cst.to_string(), "[0, /* c */ 1 ]");
    }
  }

  #[test]
  fn insert_into_single_line_object_inherits_trailing_commas() {
    // inserting before existing properties expands and adds a trailing comma to the last property
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"obj\": { \"x\": 1 },\n}");
      cst
        .object_value()
        .unwrap()
        .object_value("obj")
        .unwrap()
        .insert(0, "y", json!({ "z": 2 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"obj\": {\n    \"y\": {\n      \"z\": 2,\n    },\n    \"x\": 1,\n  },\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"obj\": { \"x\": 1, \"w\": 2 },\n}");
      cst
        .object_value()
        .unwrap()
        .object_value("obj")
        .unwrap()
        .insert(1, "y", json!(3));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"obj\": {\n    \"x\": 1,\n    \"y\": 3,\n    \"w\": 2,\n  },\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"obj\": { \"x\": 1 /* c */ },\n}");
      cst
        .object_value()
        .unwrap()
        .object_value("obj")
        .unwrap()
        .insert(0, "y", json!(2));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"obj\": {\n    \"y\": 2,\n    \"x\": 1, /* c */\n  },\n}"
      );
    }
    // single-line root object without trailing commas does not gain one
    {
      let cst = build_cst("{ \"value\": 4 }");
      cst.object_value().unwrap().insert(0, "first", json!(1));
      assert_eq!(cst.to_string(), "{\n  \"first\": 1,\n  \"value\": 4\n}");
    }
    // single-line root object with an existing trailing comma does not gain a duplicate comma
    {
      let cst = build_cst("{ \"value\": 4, }");
      cst.object_value().unwrap().insert(0, "first", json!(1));
      assert_eq!(cst.to_string(), "{\n  \"first\": 1,\n  \"value\": 4,\n}");
    }
    // explicit multiline object without trailing commas inside a trailing-comma parent does not gain one
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"obj\": {\n    \"x\": 1\n  },\n}");
      cst
        .object_value()
        .unwrap()
        .object_value("obj")
        .unwrap()
        .insert(0, "y", json!(2));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1,\n  \"obj\": {\n    \"y\": 2,\n    \"x\": 1\n  },\n}"
      );
    }
  }

  #[test]
  fn replace_with_preserves_target_trailing_comma_style() {
    // replacing a trailing-comma object inside a non-trailing array keeps trailing commas
    {
      let cst = build_cst("[\n  {\n    \"x\": 2,\n  }\n]");
      cst.array_value().unwrap().elements()[0]
        .as_object()
        .unwrap()
        .replace_with(json!({ "y": 3 }));
      assert_eq!(cst.to_string(), "[\n  {\n    \"y\": 3,\n  }\n]");
    }
    // replacing a non-trailing object inside a trailing-comma array omits trailing commas
    {
      let cst = build_cst("[\n  {\n    \"x\": 2\n  },\n]");
      cst.array_value().unwrap().elements()[0]
        .as_object()
        .unwrap()
        .replace_with(json!({ "y": 3 }));
      assert_eq!(cst.to_string(), "[\n  {\n    \"y\": 3\n  },\n]");
    }
    // replacing a property whose object uses trailing commas inside a non-trailing root object
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"b\": {\n    \"x\": 2,\n  }\n}");
      cst
        .object_value()
        .unwrap()
        .get("b")
        .unwrap()
        .replace_with("c", json!({ "y": 3 }));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1,\n  \"c\": {\n    \"y\": 3,\n  }\n}");
    }
    // replacing a property whose object omits trailing commas inside a trailing-comma root object
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"b\": {\n    \"x\": 2\n  },\n}");
      cst
        .object_value()
        .unwrap()
        .get("b")
        .unwrap()
        .replace_with("c", json!({ "y": 3 }));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1,\n  \"c\": {\n    \"y\": 3\n  },\n}");
    }
    // replacing an array preserves its own trailing-comma style over the parent's
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"arr\": [\n    1,\n  ]\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("arr")
        .unwrap()
        .replace_with(json!({ "y": 3 }));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1,\n  \"arr\": {\n    \"y\": 3,\n  }\n}");
    }
    {
      let cst = build_cst("{\n  \"a\": 1,\n  \"arr\": [\n    1\n  ],\n}");
      cst
        .object_value()
        .unwrap()
        .array_value("arr")
        .unwrap()
        .replace_with(json!({ "y": 3 }));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1,\n  \"arr\": {\n    \"y\": 3\n  },\n}");
    }
    // replacing a leaf or empty container inherits ancestor trailing-comma style
    {
      let cst = build_cst("{\n  \"a\": 1,\n}");
      cst
        .object_value()
        .unwrap()
        .get("a")
        .unwrap()
        .value()
        .unwrap()
        .as_number_lit()
        .unwrap()
        .replace_with(json!({ "y": 3 }));
      assert_eq!(cst.to_string(), "{\n  \"a\": {\n    \"y\": 3,\n  },\n}");
    }
    {
      let cst = build_cst("[\n  {},\n]");
      cst.array_value().unwrap().elements()[0]
        .as_object()
        .unwrap()
        .replace_with(json!({ "y": 3 }));
      assert_eq!(cst.to_string(), "[\n  {\n    \"y\": 3,\n  },\n]");
    }
  }

  #[test]
  fn same_line_comments_with_multiline_block_comments() {
    // leading_comments_same_line stops at multiline block comments
    for (input, expected) in [
      ("{\n  /* prev */ /* a\nb */ \"x\": 1\n}", vec![]),
      ("{\n  /* prev */ /* a\nb */ /* c */ \"x\": 1\n}", vec!["/* c */"]),
      ("{\n  /* a\rb */ \"x\": 1\n}", vec![]),
      ("{\n  /* c1 */ /* c2 */ \"x\": 1\n}", vec!["/* c2 */", "/* c1 */"]),
    ] {
      let cst = build_cst(input);
      let prop: super::CstNode = cst.object_value().unwrap().get("x").unwrap().into();
      let comments: Vec<String> = prop.leading_comments_same_line().map(|c| c.raw_value()).collect();
      assert_eq!(comments, expected, "input={input:?}");
    }

    // trailing_comments_same_line handles multiline block comments and closing-line ownership
    for (input, expected) in [
      ("{\n  \"a\": 1, /* line1\n  line2 */\n}", vec!["/* line1\n  line2 */"]),
      (
        "{\n  \"a\": 1, /* about a */ /*\n  about b */ \"b\": 2\n}",
        vec!["/* about a */"],
      ),
      (
        "{\n  \"a\": 1, /* line1\n  line2 */ /* line2_c */\n}",
        vec!["/* line1\n  line2 */"],
      ),
      ("{\n  \"a\": 1, /* single */ \"b\": 2\n}", vec![]),
      ("{\n  \"a\": 1, /* line1\n  line2 */ \"b\": 2\n}", vec![]),
      ("{\n  \"a\": 1, /* line1\r  line2 */\r}", vec!["/* line1\r  line2 */"]),
      (
        "{\n  \"a\": 1, /* line1\n  line2 */ /* line2\n  line3 */ \"b\": 2\n}",
        vec!["/* line1\n  line2 */"],
      ),
      (
        "{\n  \"a\": 1, /* a1 */ /* line1\n  line2 */ /* line2_c */ \"b\": 2\n}",
        vec!["/* a1 */"],
      ),
    ] {
      let cst = build_cst(input);
      let comma: super::CstNode = cst
        .object_value()
        .unwrap()
        .get("a")
        .unwrap()
        .trailing_comma()
        .unwrap()
        .into();
      let comments: Vec<String> = comma.trailing_comments_same_line().map(|c| c.raw_value()).collect();
      assert_eq!(comments, expected, "input={input:?}");
    }

    // appending after a property with an owned multiline trailing comment keeps it attached
    {
      let cst = build_cst("{\n  \"a\": 1, /* line1\n  line2 */\n}");
      cst.object_value().unwrap().append("b", json!(2));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1, /* line1\n  line2 */\n  \"b\": 2,\n}");
    }

    // inserting between a single-line trailing comment and a multiline leading comment preserves ownership
    {
      let cst = build_cst("{\n  \"a\": 1, /* about a */ /*\n  about b */ \"b\": 2\n}");
      cst.object_value().unwrap().insert(1, "mid", json!(3));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1, /* about a */\n  \"mid\": 3,\n  /*\n  about b */ \"b\": 2\n}"
      );
    }

    // owned multiline trailing comments followed by closing-line comments stay attached on append/insert
    {
      let cst = build_cst("{\n  \"a\": 1, /* line1\n  line2 */ // about a\n}");
      cst.object_value().unwrap().append("b", json!(2));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1, /* line1\n  line2 */ // about a\n  \"b\": 2,\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1, /* line1\n  line2 */ /* line2_c */\n}");
      cst.object_value().unwrap().append("b", json!(2));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1, /* line1\n  line2 */ /* line2_c */\n  \"b\": 2,\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1, /* line1\n  line2 */ // about a\n  \"b\": 2\n}");
      cst.object_value().unwrap().insert(1, "mid", json!(3));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1, /* line1\n  line2 */ // about a\n  \"mid\": 3,\n  \"b\": 2\n}"
      );
    }
    {
      let cst = build_cst("{ /* line1\n  line2 */ // header\n  \"a\": 1\n}");
      cst.object_value().unwrap().insert(0, "z", json!(0));
      assert_eq!(
        cst.to_string(),
        "{ /* line1\n  line2 */ // header\n  \"z\": 0,\n  \"a\": 1\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1, /* line1\n  line2 */ /* line2b\n  line3 */\n}");
      cst.object_value().unwrap().append("b", json!(2));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1, /* line1\n  line2 */ /* line2b\n  line3 */\n  \"b\": 2,\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": 1, /* line1\n  line2 */ /* line2\n  line3 */ \"b\": 2\n}");
      cst.object_value().unwrap().insert(1, "mid", json!(3));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1, /* line1\n  line2 */\n  \"mid\": 3,\n  /* line2\n  line3 */ \"b\": 2\n}"
      );
    }

    // removing an element after a multiline block comment does not delete the preceding sibling's owned comment
    {
      let cst = build_cst("{\n  \"a\": 1, /* about a */ /*\n  about b */ \"b\": 2\n}");
      cst.object_value().unwrap().get("b").unwrap().remove();
      assert_eq!(cst.to_string(), "{\n  \"a\": 1 /* about a */ /*\n  about b */\n}");
    }
    {
      let cst = build_cst("{\n  \"a\": 1, /* line1\n  line2 */ /* line2\n  line3 */ \"b\": 2\n}");
      cst.object_value().unwrap().get("b").unwrap().remove();
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": 1 /* line1\n  line2 */ /* line2\n  line3 */\n}"
      );
    }

    // removing a line-1 root value before a trailing comment removes the value's trailing newline
    {
      let cst = build_cst("{}\n// footer\n");
      cst.value().unwrap().remove();
      assert_eq!(cst.to_string(), "// footer\n");
    }

    // removing a non-last missing-comma element when the closing delimiter is missing keeps the comma
    {
      let cst = build_cst("[1, 2 3]");
      let arr = cst.array_value().unwrap();
      arr.children().last().unwrap().as_token().unwrap().remove();
      arr.elements()[1].clone().remove();
      assert_eq!(cst.to_string(), "[1, 3");
    }
  }

  #[test]
  fn compute_indents_nested_blank_lines_and_indented_root() {
    // equal ancestor indentation does not derive an empty single_indent step
    {
      let cst = build_cst("{\n  \"a\": {\n  \"b\": {}\n  }\n}");
      let b_obj = cst
        .object_value()
        .unwrap()
        .object_value("a")
        .unwrap()
        .object_value("b")
        .unwrap();
      b_obj.append("k", json!(1));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": {\n  \"b\": {\n      \"k\": 1\n    }\n  }\n}"
      );
    }
    {
      let cst = build_cst("  {\n  \"a\": 1\n  }");
      cst
        .object_value()
        .unwrap()
        .get("a")
        .unwrap()
        .set_value(json!({ "k": 1 }));
      assert_eq!(cst.to_string(), "  {\n  \"a\": {\n    \"k\": 1\n  }\n  }");
    }
    {
      let cst = build_cst("  {\n  \"a\": {}\n  }");
      cst
        .object_value()
        .unwrap()
        .object_value("a")
        .unwrap()
        .append("k", json!(1));
      assert_eq!(cst.to_string(), "  {\n  \"a\": {\n    \"k\": 1\n  }\n  }");
    }

    // blank lines with spaces do not override the indentation of real properties
    {
      let cst = build_cst("{\n \n    \"a\": 1\n}");
      cst.set_value(json!({ "b": 2 }));
      assert_eq!(cst.to_string(), "{\n    \"b\": 2\n}");
    }
    {
      let cst = build_cst("{\n \n}");
      cst.object_value().unwrap().append("a", json!(1));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1\n}");
    }
    {
      let cst = build_cst("{\n \n    // comment\n}");
      cst.object_value().unwrap().append("a", json!(1));
      assert_eq!(cst.to_string(), "{\n    // comment\n    \"a\": 1\n}");
    }

    // immediate ObjectProp ancestor indentation is preserved for its container value
    {
      let cst = build_cst("{\n  \"a\": {\n      \"x\": {}\n  }\n}");
      let x_obj = cst
        .object_value()
        .unwrap()
        .object_value("a")
        .unwrap()
        .object_value("x")
        .unwrap();
      x_obj.append("k", json!(1));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": {\n      \"x\": {\n          \"k\": 1\n      }\n  }\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": {\n      \"x\": []\n  }\n}");
      let x_arr = cst
        .object_value()
        .unwrap()
        .object_value("a")
        .unwrap()
        .array_value("x")
        .unwrap();
      x_arr.append(json!({ "k": 1 }));
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": {\n      \"x\": [\n          {\n              \"k\": 1\n          }\n      ]\n  }\n}"
      );
    }
    {
      let cst = build_cst("{\n  \"a\": {\n      \"x\": { \"k\": 1 }\n  }\n}");
      let x_obj = cst
        .object_value()
        .unwrap()
        .object_value("a")
        .unwrap()
        .object_value("x")
        .unwrap();
      x_obj.ensure_multiline();
      assert_eq!(
        cst.to_string(),
        "{\n  \"a\": {\n      \"x\": {\n          \"k\": 1\n      }\n  }\n}"
      );
    }

    // indented root objects, primitives, and whitespace-only documents keep base indentation
    {
      let cst = build_cst("  {\n    \"a\": 1\n  }");
      cst.set_value(json!({ "b": { "c": 2 } }));
      assert_eq!(cst.to_string(), "  {\n    \"b\": {\n      \"c\": 2\n    }\n  }");
    }
    {
      let cst = build_cst("  {\n      \"a\": 1\n  }");
      cst.set_value(json!({ "b": { "c": 2 } }));
      assert_eq!(cst.to_string(), "  {\n      \"b\": {\n          \"c\": 2\n      }\n  }");
    }
    {
      let cst = build_cst("  1");
      cst.set_value(json!({ "a": 1 }));
      assert_eq!(cst.to_string(), "  {\n    \"a\": 1\n  }");
    }
    {
      let cst = build_cst("  1");
      cst.object_value_or_set().append("a", json!(1));
      assert_eq!(cst.to_string(), "  {\n    \"a\": 1\n  }");
    }
    {
      let cst = build_cst("  { \"a\": 1 }");
      cst.object_value().unwrap().ensure_multiline();
      assert_eq!(cst.to_string(), "  {\n    \"a\": 1\n  }");
    }
    {
      let cst = build_cst("  {\n    \"a\": 1\n  }");
      cst.object_value().unwrap().replace_with(json!({ "b": 2 }));
      assert_eq!(cst.to_string(), "  {\n    \"b\": 2\n  }");
    }
    for (input, expected) in [
      ("", "{\n  \"a\": 1\n}\n"),
      ("  ", "  {\n    \"a\": 1\n  }\n"),
      ("// c\n  ", "// c\n  {\n    \"a\": 1\n  }\n"),
      ("// c\n  \n", "// c\n  {\n    \"a\": 1\n  }\n"),
      ("// c\r\n  ", "// c\r\n  {\r\n    \"a\": 1\r\n  }\r\n"),
      ("\u{FEFF}  ", "\u{FEFF}  {\n    \"a\": 1\n  }\n"),
      ("{\n}", "{\n  \"a\": 1\n}"),
      ("// comment", "// comment\n{\n  \"a\": 1\n}\n"),
      ("// comment\n", "// comment\n{\n  \"a\": 1\n}\n"),
    ] {
      let cst = build_cst(input);
      cst.set_value(json!({ "a": 1 }));
      assert_eq!(cst.to_string(), expected, "input={input:?}");
    }
    {
      let cst = build_cst("  ");
      cst.object_value_or_set().append("a", json!(1));
      assert_eq!(cst.to_string(), "  {\n    \"a\": 1\n  }\n");
    }
    {
      let cst = build_cst("// c\n  ");
      cst.object_value_or_set().append("a", json!(1));
      assert_eq!(cst.to_string(), "// c\n  {\n    \"a\": 1\n  }\n");
    }
  }

  #[test]
  fn single_indent_text_indented_root_multiple_children_and_removed_comment() {
    assert_eq!(
      build_cst("  {\n    \"a\": 1\n  }").single_indent_text().as_deref(),
      Some("  ")
    );
    assert_eq!(
      build_cst("  {\n      \"a\": 1\n  }").single_indent_text().as_deref(),
      Some("    ")
    );
    assert_eq!(
      build_cst("{ \"a\": 1,\n  \"b\": 2\n}").single_indent_text().as_deref(),
      Some("  ")
    );
    assert_eq!(build_cst("[1,\n    2\n]").single_indent_text().as_deref(), Some("    "));
    assert_eq!(
      build_cst("  {\n  \"a\": 1,\n    \"b\": 2\n  }")
        .single_indent_text()
        .as_deref(),
      Some("  ")
    );
    assert_eq!(
      build_cst("{\n \n    \"a\": 1\n}").single_indent_text().as_deref(),
      Some("    ")
    );

    // adjacent whitespace nodes left after removing a block comment combine into the full indent
    {
      let cst = build_cst("{\n  /* c */  \"a\": 1\n}");
      cst
        .object_value()
        .unwrap()
        .children()
        .into_iter()
        .find_map(|c| c.as_comment())
        .unwrap()
        .remove();
      assert_eq!(cst.single_indent_text().as_deref(), Some("    "));
    }
    {
      let cst = build_cst("  {\n    /* c */  \"a\": 1\n  }");
      cst
        .object_value()
        .unwrap()
        .children()
        .into_iter()
        .find_map(|c| c.as_comment())
        .unwrap()
        .remove();
      assert_eq!(cst.single_indent_text().as_deref(), Some("    "));
    }
  }

  #[test]
  fn depth_512_cst_operations_fit_in_1mb_stack() {
    let handle = std::thread::Builder::new()
      .stack_size(1024 * 1024)
      .spawn(|| {
        let cases = [
          format!("{}1{}", "{\"q\":".repeat(512), "}".repeat(512)),
          format!("{}1{}", "[".repeat(512), "]".repeat(512)),
          format!("{}1{}", "{\"q\":\n".repeat(512), "\n}".repeat(512)),
          format!("{}1{}", "[\n".repeat(512), "\n]".repeat(512)),
        ];

        for json in &cases {
          let root = CstRootNode::parse(json, &crate::ParseOptions::default()).unwrap();
          assert_eq!(root.to_string(), *json);
          let value_node = root.value().unwrap();
          assert_eq!(value_node.to_string(), *json);
          if let Some(obj) = root.object_value() {
            assert_eq!(obj.to_string(), *json);
            let prop = obj.properties().into_iter().next().unwrap();
            assert_eq!(prop.to_string(), json[1..json.len() - 1].trim());
          } else if let Some(arr) = root.array_value() {
            assert_eq!(arr.to_string(), *json);
          }

          assert_eq!(root.newline_kind(), CstNewlineKind::LineFeed);
          let mut deepest = value_node.clone();
          for _ in 0..512 {
            deepest = if let Some(obj) = deepest.as_object() {
              obj.get("q").unwrap().value().unwrap()
            } else if let Some(arr) = deepest.as_array() {
              arr.elements().into_iter().next().unwrap()
            } else {
              panic!("expected container at depth");
            };
          }
          assert_eq!(deepest.to_string(), "1");
          assert!(deepest.root_node().is_some());
          let expected_ancestors = if root.object_value().is_some() { 1025 } else { 513 };
          assert_eq!(deepest.ancestors().count(), expected_ancestors);

          root.set_trailing_commas(TrailingCommaMode::IfMultiline);
          let with_commas = root.to_string();
          if json.contains('\n') {
            assert_ne!(with_commas, *json);
          } else {
            assert_eq!(with_commas, *json);
          }

          root.set_trailing_commas(TrailingCommaMode::Never);
          assert_eq!(root.to_string(), *json);

          #[cfg(feature = "serde_json")]
          {
            let serde_val = root.to_serde_value().unwrap();
            let mut cursor = &serde_val;
            for _ in 0..512 {
              cursor = match cursor {
                serde_json::Value::Object(map) => &map["q"],
                serde_json::Value::Array(arr) => &arr[0],
                other => panic!("expected container, got {other:?}"),
              };
            }
            assert_eq!(*cursor, serde_json::json!(1));
            drop(serde_val);
          }

          drop(value_node);
          drop(root);
        }

        // dropping a root while retaining an inner subtree keeps the whole CST alive
        {
          let json = format!("{}1{}", "{\"q\":".repeat(512), "}".repeat(512));
          let root = CstRootNode::parse(&json, &crate::ParseOptions::default()).unwrap();
          let inner = root.object_value().unwrap().object_value("q").unwrap();
          drop(root);
          assert_eq!(
            inner.to_string(),
            format!("{}1{}", "{\"q\":".repeat(511), "}".repeat(511))
          );
          assert_eq!(inner.root_node().unwrap().to_string(), json);
          assert!(format!("{inner:?}").contains("CstObject"));
          drop(inner);
        }

        // inserting a depth-512 CstInputValue fits in 1 MB stack iteratively
        {
          let mut nested_obj = CstInputValue::Number("1".to_string());
          for _ in 0..512 {
            nested_obj = CstInputValue::Object(vec![("q".to_string(), nested_obj)]);
          }
          let root = build_cst("");
          root.set_value(nested_obj);
          let mut cursor = root.value().unwrap();
          for _ in 0..512 {
            cursor = cursor.as_object().unwrap().get("q").unwrap().value().unwrap();
          }
          assert_eq!(cursor.to_string(), "1");
          assert_eq!(cursor.ancestors().count(), 1025);
          drop(cursor);
          drop(root);
        }
        {
          let mut nested_arr = CstInputValue::Number("1".to_string());
          for _ in 0..512 {
            nested_arr = CstInputValue::Array(vec![nested_arr]);
          }
          let root = build_cst("");
          root.set_value(nested_arr);
          let mut cursor = root.value().unwrap();
          for _ in 0..512 {
            cursor = cursor.as_array().unwrap().elements().into_iter().next().unwrap();
          }
          assert_eq!(cursor.to_string(), "1");
          assert_eq!(cursor.ancestors().count(), 513);
          drop(cursor);
          drop(root);
        }

        let too_deep_cases = [
          format!("{}1{}", "{\"q\":".repeat(513), "}".repeat(513)),
          format!("{}1{}", "[".repeat(513), "]".repeat(513)),
        ];
        for json in &too_deep_cases {
          let err = CstRootNode::parse(json, &crate::ParseOptions::default()).unwrap_err();
          assert!(matches!(
            err.kind(),
            crate::errors::ParseErrorKind::NestingDepthExceeded
          ));
        }
      })
      .unwrap();
    handle.join().unwrap();
  }

  #[test]
  fn trim_inner_start_and_end_blanklines_large_and_edge_cases() {
    // large blank-line-only array completes in linear time
    {
      let input = format!("[{}]", "\n".repeat(20_000));
      let cst = build_cst(&input);
      let arr = cst.array_value().unwrap();
      let trimmed_newline = arr.children()[2].clone();
      arr.append(json!(1));
      assert_eq!(cst.to_string(), "[\n  1\n]");
      assert!(trimmed_newline.parent().is_none());
      for (i, child) in arr.children().iter().enumerate() {
        assert_eq!(child.child_index(), i);
      }
    }

    // large leading and trailing blank lines around an element
    {
      let input = format!("[\n{}  1\n{}]", "\n".repeat(10_000), "\n".repeat(10_000));
      let cst = build_cst(&input);
      let arr = cst.array_value().unwrap();
      arr.append(json!(2));
      assert_eq!(cst.to_string(), "[\n  1,\n  2\n]");
    }

    // spaces on blank lines, leading/trailing whitespace, and comments
    {
      let cst = build_cst("[\n  \n  // c\n  1\n  \n  \n]");
      cst.array_value().unwrap().append(json!(2));
      assert_eq!(cst.to_string(), "[\n  // c\n  1,\n  2\n]");
    }
    {
      let cst = build_cst("[  \n  \n  ]");
      let array = cst.array_value().unwrap();
      array
        .0
        .arena
        .borrow_mut()
        .trim_inner_start_and_end_blanklines(array.0.id);
      assert_eq!(cst.to_string(), "[  \n  ]");
      array.append(json!(1));
      assert_eq!(cst.to_string(), "[\n  1\n  ]");
    }
    {
      let cst = build_cst("[ 1\n\n\n ]");
      let array = cst.array_value().unwrap();
      array
        .0
        .arena
        .borrow_mut()
        .trim_inner_start_and_end_blanklines(array.0.id);
      assert_eq!(cst.to_string(), "[ 1\n ]");
      array.append(json!(2));
      assert_eq!(cst.to_string(), "[ 1,\n  2\n ]");
    }
    {
      let cst = build_cst("{\n  \n  \n  \"a\": 1\n  \n  \n}");
      cst.object_value().unwrap().append("b", json!(2));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1,\n  \"b\": 2\n}");
    }
  }

  #[test]
  fn dropping_root_keeps_tree_alive_for_descendant_handles() {
    // direct child keeps root alive and preserves CRLF, 4-space indent, and trailing commas
    {
      let obj = build_cst("// header\r\n{\r\n    \"a\": 1,\r\n}\r\n")
        .object_value()
        .unwrap();
      assert!(obj.parent().unwrap().is_root());
      assert!(obj.previous_sibling().is_some());
      assert!(obj.next_sibling().is_some());
      obj.append("b", json!(2));
      assert_eq!(
        obj.root_node().unwrap().to_string(),
        "// header\r\n{\r\n    \"a\": 1,\r\n    \"b\": 2,\r\n}\r\n"
      );
    }

    // deeply nested leaf handle keeps every ancestor and root alive without intermediate handles
    {
      let val = build_cst("{\r\n\t\"nested\": {\r\n\t\t\"items\": [10, 20],\r\n\t},\r\n}")
        .object_value()
        .unwrap()
        .object_value("nested")
        .unwrap()
        .array_value("items")
        .unwrap()
        .elements()[1]
        .as_number_lit()
        .unwrap();

      let ancestors = val.ancestors().collect::<Vec<_>>();
      assert_eq!(ancestors.len(), 6);
      assert!(ancestors.last().unwrap().is_root());
      assert_eq!(super::CstNode::from(val.clone()).element_index(), Some(1));

      let replaced = val.replace_with(json!({ "ok": true })).unwrap();
      assert_eq!(
        replaced.root_node().unwrap().to_string(),
        "{\r\n\t\"nested\": {\r\n\t\t\"items\": [10, {\r\n\t\t\t\t\"ok\": true,\r\n\t\t\t}],\r\n\t},\r\n}"
      );

      let prop = replaced.ancestors().find_map(|a| a.as_object_prop()).unwrap();
      let root = prop.root_node().unwrap();
      prop.remove();
      assert_eq!(root.to_string(), "{\r\n\t\"nested\": {},\r\n}");
    }

    // root leaf and ObjectPropName handles keep root alive
    {
      let root = build_cst("/* lead */ 42 /* trail */");
      let num = root.value().unwrap().as_number_lit().unwrap();
      drop(root);
      let new_node = num.replace_with(json!(99)).unwrap();
      assert_eq!(new_node.root_node().unwrap().to_string(), "/* lead */ 99 /* trail */");
    }
    {
      let root = build_cst("{ \"k\": 1 }");
      let name = root.object_value().unwrap().get("k").unwrap().name().unwrap();
      drop(root);
      name.as_string_lit().unwrap().set_raw_value("\"renamed\"".to_string());
      assert_eq!(name.root_node().unwrap().to_string(), "{ \"renamed\": 1 }");
    }
    {
      let root = build_cst("{ unquoted: 1 }");
      let name = root.object_value().unwrap().get("unquoted").unwrap().name().unwrap();
      drop(root);
      assert_eq!(name.decoded_value().unwrap(), "unquoted");
      name.as_word_lit().unwrap().set_raw_value("renamed".to_string());
      assert_eq!(name.decoded_value().unwrap(), "renamed");
      assert_eq!(name.root_node().unwrap().to_string(), "{ renamed: 1 }");
    }

    // sorting after dropping root still inherits CRLF from the root node
    {
      let obj = build_cst("{\r\n  \"b\": 2, // about b\r\n  \"a\": 1\r\n}")
        .object_value()
        .unwrap();
      obj.sort_properties().by_key(|p| p.decoded_name());
      assert_eq!(
        obj.root_node().unwrap().to_string(),
        "{\r\n  \"a\": 1,\r\n  \"b\": 2 // about b\r\n}"
      );
    }
  }

  #[test]
  fn detached_subtrees_after_removal_and_replacement() {
    // removing a property detaches the property while leaving its internal subtree consistent
    {
      let root = build_cst("{\n  \"a\": 1,\n  \"b\": 2\n}");
      let prop = root.object_value().unwrap().get("a").unwrap();
      let val = prop.value().unwrap();
      let name = prop.name().unwrap();
      prop.clone().remove();

      assert!(prop.parent().is_none());
      assert!(prop.root_node().is_none());
      assert_eq!(prop.child_index(), 0);
      // removing again is a no-op
      prop.remove();

      assert!(val.parent().unwrap().is_object_prop());
      assert!(val.root_node().is_none());
      assert_eq!(val.ancestors().count(), 1);
      assert!(name.parent().unwrap().is_object_prop());
      assert!(name.root_node().is_none());

      val.clone().remove();
      assert!(val.parent().is_none());
      assert!(val.root_node().is_none());
      assert_eq!(val.child_index(), 0);
      assert_eq!(root.to_string(), "{\n  \"b\": 2\n}");
    }

    // removing an ancestor property without holding intermediate containers
    {
      let root = build_cst("{\n  \"a\": {\n    \"b\": 1,\n    \"c\": 2\n  },\n  \"keep\": true\n}");
      let obj = root.object_value().unwrap();
      let b_prop = obj.object_value("a").unwrap().get("b").unwrap();
      obj.get("a").unwrap().remove();

      assert!(b_prop.root_node().is_none());
      assert!(b_prop.parent().unwrap().is_object());
      let ancestors = b_prop.ancestors().collect::<Vec<_>>();
      assert_eq!(ancestors.len(), 2);
      assert!(ancestors[0].is_object());
      assert!(ancestors[1].is_object_prop());
      assert!(ancestors[1].parent().is_none());

      // mutating the detached subtree does not affect the root
      b_prop.remove();
      assert_eq!(ancestors[0].to_string(), "{\n    \"c\": 2\n  }");
      assert_eq!(root.to_string(), "{\n  \"keep\": true\n}");
    }

    // root.set_value, root.clear_children, prop.set_value, and replace_with detach previous subtrees
    {
      let root = build_cst("{\n  \"a\": [1, 2]\n}");
      let elem = root.object_value().unwrap().array_value("a").unwrap().elements()[0].clone();
      root.set_value(json!({ "fresh": true }));

      assert!(elem.root_node().is_none());
      assert!(elem.parent().unwrap().is_array());
      elem.remove();
      assert_eq!(root.to_string(), "{\n  \"fresh\": true\n}");
    }
    {
      let root = build_cst("{\n  \"a\": 1\n}");
      let obj = root.object_value().unwrap();
      let prop = obj.get("a").unwrap();
      root.clear_children();

      assert!(obj.parent().is_none());
      assert!(obj.root_node().is_none());
      assert!(prop.parent().unwrap().is_object());
      assert!(prop.root_node().is_none());
      prop.remove();
      assert_eq!(obj.to_string(), "{}");
      assert_eq!(root.to_string(), "");
    }
    {
      let root = build_cst("{\n  \"a\": {\n    \"inner\": [1, 2]\n  }\n}");
      let prop_a = root.object_value().unwrap().get("a").unwrap();
      let inner_obj = prop_a.object_value().unwrap();
      let inner_elem = inner_obj.array_value("inner").unwrap().elements()[0].clone();
      prop_a.set_value(json!(42));

      assert!(inner_obj.parent().is_none());
      assert!(inner_obj.root_node().is_none());
      assert!(inner_elem.root_node().is_none());
      assert!(inner_elem.parent().unwrap().is_array());
      inner_elem.remove();
      assert_eq!(root.to_string(), "{\n  \"a\": 42\n}");
    }
    {
      let root = build_cst("[\n  { \"b\": 2, \"a\": 1 }\n]");
      let old_obj = root.array_value().unwrap().elements()[0].as_object().unwrap();
      let old_prop = old_obj.get("b").unwrap();
      let replaced = old_obj.clone().replace_with(json!("done")).unwrap();

      assert_eq!(replaced.to_string(), "\"done\"");
      assert!(old_obj.parent().is_none());
      assert!(old_obj.root_node().is_none());
      assert!(old_obj.previous_sibling().is_none());
      assert!(old_obj.next_sibling().is_none());
      assert_eq!(super::CstNode::from(old_obj.clone()).element_index(), None);
      assert!(old_obj.clone().replace_with(json!(0)).is_none());
      assert!(old_prop.root_node().is_none());

      // detached container operations remain safe and isolated from root
      old_obj.append("c", json!(3));
      old_obj.insert(0, "z", json!(0));
      old_obj.sort_properties().by_key(|p| p.decoded_name());
      assert_eq!(
        old_obj.to_string(),
        "{\n  \"a\": 1,\n  \"b\": 2,\n  \"c\": 3,\n  \"z\": 0\n}"
      );
      #[cfg(feature = "serde_json")]
      assert_eq!(
        old_obj.to_serde_value(),
        Some(serde_json::json!({ "a": 1, "b": 2, "c": 3, "z": 0 }))
      );

      old_prop.clone().remove();
      assert_eq!(old_prop.property_index(), 0);
      assert!(old_prop.previous_sibling().is_none());
      assert!(old_prop.next_sibling().is_none());
      assert!(old_prop.replace_with("x", json!(9)).is_none());
      assert_eq!(root.to_string(), "[\n  \"done\"\n]");
    }
    {
      let root = build_cst("[ [3, 1, 2] ]");
      let detached_arr = root.array_value().unwrap().elements()[0].as_array().unwrap();
      detached_arr.clone().remove();
      detached_arr.sort_elements().by_key(|n| n.to_string());
      assert_eq!(detached_arr.to_string(), "[1, 2, 3]");
      assert_eq!(root.to_string(), "[]");
    }
  }

  #[test]
  fn single_refcell_callback_and_iterator_reentrancy() {
    // mutating descendants inside pin_comment_headers_with and sort_elements does not trigger BorrowMutError
    {
      let root = build_cst("{\n  // header\n  \"b\": 2,\n  // note\n  \"a\": 1\n}");
      let obj = root.object_value().unwrap();
      obj
        .sort_properties()
        .pin_comment_headers_with(|prop, comments| {
          if let Some(num) = prop.value().and_then(|v| v.as_number_lit()) {
            num.set_raw_value(format!("{}0", num));
          }
          comments.len()
        })
        .by_key(|p| p.decoded_name());
      assert_eq!(
        root.to_string(),
        "{\n  // header\n  \"a\": 10,\n  // note\n  \"b\": 20\n}"
      );
    }
    {
      let root = build_cst("[\n  // c1\n  2,\n  // c2\n  1\n]");
      let arr = root.array_value().unwrap();
      arr
        .sort_elements()
        .pin_comment_headers_with(|el, _| {
          if let Some(num) = el.as_number_lit() {
            num.set_raw_value(format!("{}0", num));
          }
          0
        })
        .by_key(|el| el.to_string());
      assert_eq!(root.to_string(), "[\n  // c2\n  10,\n  // c1\n  20\n]");
    }

    // re-entrant sort inside comparator aborts cleanly without panicking
    {
      let root = build_cst("{ \"c\": 3, \"a\": 1, \"b\": 2 }");
      let obj = root.object_value().unwrap();
      let mut ran_inner = false;
      obj.sort_properties().by(|left, right| {
        if !ran_inner {
          ran_inner = true;
          obj.sort_properties().by_key(|p| p.decoded_name());
        }
        left.decoded_name().cmp(&right.decoded_name())
      });
      assert_eq!(root.to_string(), "{ \"a\": 1, \"b\": 2, \"c\": 3 }");
    }

    // removing nodes while iterating ancestors, siblings, and leading comments does not conflict
    {
      let root = build_cst("{ \"a\": { \"b\": [1, 2, 3] } }");
      let elem = root
        .object_value()
        .unwrap()
        .object_value("a")
        .unwrap()
        .array_value("b")
        .unwrap()
        .elements()[0]
        .clone();
      for sibling in elem.next_siblings() {
        if sibling.is_whitespace() {
          sibling.remove();
        }
      }
      assert_eq!(root.to_string(), "{ \"a\": { \"b\": [1,2,3] } }");

      let leaf = root
        .object_value()
        .unwrap()
        .object_value("a")
        .unwrap()
        .array_value("b")
        .unwrap()
        .elements()[0]
        .clone();
      for ancestor in leaf.ancestors() {
        if ancestor.is_array() {
          ancestor.remove();
        }
      }
      assert_eq!(root.to_string(), "{ \"a\": { \"b\": } }");
    }
    {
      let root = build_cst("[/* c1 */ /* c2 */ 1]");
      let elem = root.array_value().unwrap().elements()[0].clone();
      for comment in elem.leading_comments_same_line() {
        comment.remove();
      }
      assert_eq!(root.to_string(), "[  1]");

      for prev in elem.previous_siblings() {
        if prev.is_whitespace() {
          prev.remove();
        }
      }
      assert_eq!(root.to_string(), "[1]");
    }
  }

  #[test]
  fn arena_frees_without_leaks_when_all_handles_drop() {
    // dropping root before child keeps arena alive until the child drops
    {
      let root = build_cst("{\n  \"a\": [1, 2, 3],\n  \"b\": \"hello\"\n}");
      let weak = std::rc::Rc::downgrade(&root.0);
      let elem = root.object_value().unwrap().array_value("a").unwrap().elements()[2].clone();
      assert_eq!(weak.strong_count(), 2);

      drop(root);
      assert_eq!(weak.strong_count(), 1);
      let new_elem = elem.as_number_lit().unwrap().replace_with(json!(99)).unwrap();
      drop(elem);
      assert_eq!(weak.strong_count(), 1);
      assert_eq!(
        new_elem.root_node().unwrap().to_string(),
        "{\n  \"a\": [1, 2, 99],\n  \"b\": \"hello\"\n}"
      );

      drop(new_elem);
      assert_eq!(weak.strong_count(), 0);
    }

    // heavy mutations, removals, and sorting still leave zero leaked references
    {
      let root = build_cst("{\n  \"z\": 1,\n  \"a\": 2,\n  \"m\": [3, 4]\n}");
      let weak = std::rc::Rc::downgrade(&root.0);
      let obj = root.object_value().unwrap();
      obj.append("b", json!({ "nested": [true, false, null] }));
      obj.get("z").unwrap().remove();
      obj.sort_properties().by_key(|p| p.decoded_name());
      drop(obj);
      assert_eq!(weak.strong_count(), 1);
      drop(root);
      assert_eq!(weak.strong_count(), 0);
    }
  }

  #[test]
  fn debug_formats_only_target_node_and_handles_active_borrow() {
    let root =
      build_cst("{\n  // note\n  \"secret\": 1,\n  word: [true, null, 2, 'single'],\n  \"target\": \"hello\"\n}");
    let obj = root.object_value().unwrap();
    let target_prop = obj.get("target").unwrap();
    let target_val = target_prop.value().unwrap();
    let word_prop = obj.get("word").unwrap();
    let word_name = word_prop.name().unwrap();
    let arr = word_prop.array_value().unwrap();
    let arr_elems = arr.elements();

    let val_debug = format!("{target_val:?}");
    assert_eq!(val_debug, "Leaf(StringLit(CstStringLit(\"\\\"hello\\\"\")))");
    assert!(!val_debug.contains("secret"));

    let prop_debug = format!("{target_prop:?}");
    assert!(prop_debug.contains("CstObjectProp"), "got: {prop_debug}");
    assert!(prop_debug.contains("target"), "got: {prop_debug}");
    assert!(!prop_debug.contains("secret"), "got: {prop_debug}");

    // single quotes are not escaped in container Debug output
    let arr_debug = format!("{arr:?}");
    assert!(arr_debug.contains("CstArray"), "got: {arr_debug}");
    assert!(arr_debug.contains("'single'"), "got: {arr_debug}");
    assert!(!arr_debug.contains("\\'single\\'"), "got: {arr_debug}");
    assert!(!arr_debug.contains("secret"), "got: {arr_debug}");

    // exercise Debug for remaining leaf and container node types
    assert_eq!(format!("{word_name:?}"), "Word(CstWordLit(\"word\"))");
    assert_eq!(format!("{:?}", arr_elems[0]), "Leaf(BooleanLit(CstBooleanLit(true)))");
    assert_eq!(format!("{:?}", arr_elems[1]), "Leaf(NullKeyword(CstNullKeyword))");
    assert_eq!(format!("{:?}", arr_elems[2]), "Leaf(NumberLit(CstNumberLit(\"2\")))");
    let children = obj.children();
    assert!(format!("{:?}", children[0]).contains("CstToken('{')"));
    assert!(
      children
        .iter()
        .any(|c| format!("{c:?}").contains("CstNewline(LineFeed)"))
    );
    assert!(
      children
        .iter()
        .any(|c| format!("{c:?}").contains("CstWhitespace(\"  \")"))
    );
    assert!(
      children
        .iter()
        .any(|c| format!("{c:?}").contains("CstComment(\"// note\")"))
    );
    assert!(format!("{obj:?}").contains("CstObject"));
    assert!(format!("{root:?}").contains("CstRootNode"));

    // Debug does not panic for root or non-root handles even if the arena is mutably borrowed
    let _guard = root.0.borrow_mut();
    assert!(format!("{root:?}").contains("CstRootNode"));
    assert!(format!("{target_prop:?}").contains("CstObjectProp"));
    assert!(format!("{target_val:?}").contains("CstStringLit"));
  }

  #[test]
  fn cst_parser_error_parity_with_ast() {
    use crate::ParseOptions;

    let strict = ParseOptions {
      allow_comments: false,
      allow_trailing_commas: false,
      allow_loose_object_property_names: false,
      allow_missing_commas: false,
      allow_single_quoted_strings: false,
      allow_hexadecimal_numbers: false,
      allow_unary_plus_numbers: false,
      allow_bare_decimal_point_numbers: false,
      allow_non_finite_numbers: false,
      allow_extended_string_escapes: false,
    };
    let loose_names = ParseOptions {
      allow_loose_object_property_names: true,
      ..strict.clone()
    };

    let cases: &[(&str, &ParseOptions)] = &[
      ("{ \"a\": 1", &strict),
      ("[1, 2", &strict),
      ("{ foo: 1 }", &strict),
      ("{ 1: 2 }", &strict),
      ("{ \"a\" 1 }", &strict),
      ("{ \"a\": }", &strict),
      ("{ \"a\":", &strict),
      ("{ \"a\": 1, }", &strict),
      ("[1, ]", &strict),
      ("{ \"a\": 1 \"b\": 2 }", &strict),
      ("{ \"a\": 1 b: 2 }", &loose_names),
      ("[1 2]", &strict),
      ("// comment\n{}", &strict),
      ("/* comment */ {}", &strict),
      ("{} {}", &strict),
      ("]", &strict),
      ("}", &strict),
      (",", &strict),
      (":", &strict),
      ("foo", &strict),
      ("{ \"a\": ] }", &strict),
      ("{ \"a\": } }", &strict),
      ("{ \"a\": , }", &strict),
      ("{ \"a\": : }", &strict),
      ("{ \"a\": foo }", &strict),
      ("['single']", &strict),
      ("[0x10]", &strict),
      ("[+1]", &strict),
      ("[.5]", &strict),
      ("[NaN]", &strict),
      ("[\"\\x41\"]", &strict),
    ];

    for (input, opts) in cases {
      let ast_err = crate::parse_to_ast(input, &Default::default(), opts)
        .err()
        .unwrap_or_else(|| panic!("expected AST error for input: {input:?}"));
      let cst_err = CstRootNode::parse(input, opts).unwrap_err();
      assert_eq!(cst_err.kind(), ast_err.kind(), "kind mismatch for input: {input:?}");
      assert_eq!(cst_err.range(), ast_err.range(), "range mismatch for input: {input:?}");
    }

    // nesting depth limit matches AST for both objects and arrays
    let deep_arr = format!("{}{}", "[".repeat(513), "]".repeat(513));
    let ast_err = crate::parse_to_ast(&deep_arr, &Default::default(), &strict)
      .err()
      .unwrap();
    let cst_err = CstRootNode::parse(&deep_arr, &strict).unwrap_err();
    assert_eq!(cst_err.kind(), ast_err.kind());
    assert_eq!(cst_err.range(), ast_err.range());

    let deep_obj = format!("{}{}", "{\"a\":".repeat(513), "}".repeat(513));
    let ast_err = crate::parse_to_ast(&deep_obj, &Default::default(), &strict)
      .err()
      .unwrap();
    let cst_err = CstRootNode::parse(&deep_obj, &strict).unwrap_err();
    assert_eq!(cst_err.kind(), ast_err.kind());
    assert_eq!(cst_err.range(), ast_err.range());
  }

  #[test]
  fn prop_has_name_fast_path_edge_cases() {
    use super::ObjectPropName;
    use crate::ParseOptions;

    let opts = ParseOptions {
      allow_loose_object_property_names: true,
      allow_single_quoted_strings: true,
      allow_extended_string_escapes: true,
      ..ParseOptions::default()
    };
    let text = "{\n\
      \"\": 1,\n\
      '': 2,\n\
      \"\\u0061\": 3,\n\
      \"\\x62\": 4,\n\
      \"c\\\nd\": 5,\n\
      \"\\é\": 6,\n\
      \"héllo\": 7,\n\
      \"日本語\": 8,\n\
      \"😀\": 9,\n\
      \"a\\\"b\\\\c\\n\": 10,\n\
      wordKey: 11,\n\
      \"same\": 12\n\
    }";
    let root = CstRootNode::parse(text, &opts).unwrap();
    let obj = root.object_value().unwrap();

    assert_eq!(obj.get("").unwrap().value().unwrap().to_string(), "1");
    assert_eq!(obj.get("a").unwrap().value().unwrap().to_string(), "3");
    assert_eq!(obj.get("b").unwrap().value().unwrap().to_string(), "4");
    assert_eq!(obj.get("cd").unwrap().value().unwrap().to_string(), "5");
    assert_eq!(obj.get("é").unwrap().value().unwrap().to_string(), "6");
    assert_eq!(obj.get("héllo").unwrap().value().unwrap().to_string(), "7");
    assert_eq!(obj.get("日本語").unwrap().value().unwrap().to_string(), "8");
    assert_eq!(obj.get("😀").unwrap().value().unwrap().to_string(), "9");
    assert_eq!(obj.get("a\"b\\c\n").unwrap().value().unwrap().to_string(), "10");
    assert_eq!(obj.get("wordKey").unwrap().value().unwrap().to_string(), "11");
    assert!(obj.get("missing").is_none());
    assert!(obj.get("samf").is_none());
    assert!(obj.get("longer_key_than_anything").is_none());

    // malformed raw string values with the same byte length must not match falsely
    let same_prop = obj.get("same").unwrap();
    let name_lit = match same_prop.name().unwrap() {
      ObjectPropName::String(s) => s,
      ObjectPropName::Word(_) => unreachable!(),
    };
    name_lit.set_raw_value("xsamex".to_string());
    assert!(obj.get("same").is_none());
    name_lit.set_raw_value("\"a\\x\"".to_string());
    assert!(obj.get("a\\x").is_none());
    name_lit.set_raw_value("\"\\u007a\"".to_string());
    assert!(obj.get("z").is_some());
    assert!(obj.get("\\u007a").is_none());
  }

  #[test]
  fn source_backed_set_node_text_updates_in_place_without_affecting_siblings() {
    use super::CstLeafNode;
    use super::CstNode;
    use super::ObjectPropName;
    use crate::ParseOptions;

    let opts = ParseOptions {
      allow_loose_object_property_names: true,
      ..ParseOptions::default()
    };
    let root = CstRootNode::parse(
      "{\n  // c1\n  // c2\n  \"a\": \"val\",\n  \"b\": \"val\",\n  w1: 123,\n  w2: 123\n}",
      &opts,
    )
    .unwrap();
    let obj = root.object_value().unwrap();

    // mutate string literal: source -> owned, then owned -> owned in place
    let a_str = obj.get("a").unwrap().value().unwrap().as_string_lit().unwrap();
    let b_str = obj.get("b").unwrap().value().unwrap().as_string_lit().unwrap();
    a_str.set_raw_value("\"first\"".to_string());
    assert_eq!(a_str.raw_value(), "\"first\"");
    assert_eq!(b_str.raw_value(), "\"val\"");
    a_str.set_raw_value("\"second\"".to_string());
    assert_eq!(a_str.raw_value(), "\"second\"");
    assert_eq!(b_str.raw_value(), "\"val\"");

    // mutate word literal and number literal: source -> owned -> owned
    let w1_prop = obj.get("w1").unwrap();
    let w2_prop = obj.get("w2").unwrap();
    let ObjectPropName::Word(w1_word) = w1_prop.name().unwrap() else {
      unreachable!()
    };
    w1_word.set_raw_value("renamed1".to_string());
    w1_word.set_raw_value("renamed2".to_string());
    assert_eq!(w1_word.to_string(), "renamed2");
    assert_eq!(w2_prop.decoded_name(), Some("w2".to_string()));

    let n1 = w1_prop.value().unwrap().as_number_lit().unwrap();
    let n2 = w2_prop.value().unwrap().as_number_lit().unwrap();
    n1.set_raw_value("456".to_string());
    n1.set_raw_value("789".to_string());
    assert_eq!(n1.to_string(), "789");
    assert_eq!(n2.to_string(), "123");

    // mutate comment and whitespace: source -> owned -> owned
    let comments: Vec<_> = obj
      .children()
      .into_iter()
      .filter_map(|c| match c {
        CstNode::Leaf(CstLeafNode::Comment(comment)) => Some(comment),
        _ => None,
      })
      .collect();
    assert_eq!(comments.len(), 2);
    comments[0].set_raw_value("// updated1".to_string());
    comments[0].set_raw_value("// updated2".to_string());
    assert_eq!(comments[0].raw_value(), "// updated2");
    assert_eq!(comments[1].raw_value(), "// c2");

    let spaces: Vec<_> = obj
      .children()
      .into_iter()
      .filter_map(|c| match c {
        CstNode::Leaf(CstLeafNode::Whitespace(ws)) => Some(ws),
        _ => None,
      })
      .collect();
    assert!(spaces.len() >= 2);
    spaces[0].set_value("    ".to_string());
    spaces[0].set_value("\t".to_string());
    assert_eq!(spaces[0].value(), "\t");
    assert_eq!(spaces[1].value(), "  ");

    assert_eq!(
      root.to_string(),
      "{\n\t// updated2\n  // c2\n  \"a\": \"second\",\n  \"b\": \"val\",\n  renamed2: 789,\n  w2: 123\n}"
    );
  }

  #[test]
  fn static_and_copied_whitespace_mutations_do_not_alias() {
    use super::CstLeafNode;
    use super::CstNode;

    // static whitespace nodes produced by append (" " and "  ") must copy-on-write on mutation
    let root = build_cst("{}");
    let obj = root.object_value().unwrap();
    obj.append("a", json!(1));
    obj.append("b", json!(2));
    assert_eq!(root.to_string(), "{\n  \"a\": 1,\n  \"b\": 2\n}");

    let obj_spaces: Vec<_> = obj
      .children()
      .into_iter()
      .filter_map(|c| match c {
        CstNode::Leaf(CstLeafNode::Whitespace(ws)) => Some(ws),
        _ => None,
      })
      .collect();
    assert_eq!(obj_spaces.len(), 2);
    obj_spaces[0].set_value("    ".to_string());
    assert_eq!(obj_spaces[0].value(), "    ");
    assert_eq!(obj_spaces[1].value(), "  ");

    let prop_a_space = obj
      .get("a")
      .unwrap()
      .children()
      .into_iter()
      .find_map(|c| match c {
        CstNode::Leaf(CstLeafNode::Whitespace(ws)) => Some(ws),
        _ => None,
      })
      .unwrap();
    let prop_b_space = obj
      .get("b")
      .unwrap()
      .children()
      .into_iter()
      .find_map(|c| match c {
        CstNode::Leaf(CstLeafNode::Whitespace(ws)) => Some(ws),
        _ => None,
      })
      .unwrap();
    prop_a_space.set_value("   ".to_string());
    assert_eq!(prop_a_space.value(), "   ");
    assert_eq!(prop_b_space.value(), " ");
    assert_eq!(root.to_string(), "{\n    \"a\":   1,\n  \"b\": 2\n}");

    // copied whitespace from sorting inline-slot elements must not alias across source/static/owned indents
    for indent in ["  ", "\t", "          "] {
      let text = format!("{{\"b\": 2,\n{indent}// about a\n{indent}\"a\": 1\n}}");
      let root = build_cst(&text);
      let obj = root.object_value().unwrap();
      if indent.len() > 8 {
        // convert source-backed indent into an owned text entry before sort copies it
        for child in obj.children() {
          if let CstNode::Leaf(CstLeafNode::Whitespace(ws)) = child {
            ws.set_value(indent.to_string());
          }
        }
      }
      obj.sort_properties().by_key(|p| p.decoded_name());
      let all_ws: Vec<_> = obj
        .children()
        .into_iter()
        .filter_map(|c| match c {
          CstNode::Leaf(CstLeafNode::Whitespace(ws)) => Some(ws),
          _ => None,
        })
        .collect();
      assert!(all_ws.len() >= 2);
      all_ws[0].set_value("X".to_string());
      for other in &all_ws[1..] {
        assert_eq!(other.value(), indent, "mutating copied whitespace aliased a sibling");
      }
    }
  }

  #[test]
  fn escape_string_lit_control_chars_and_utf8() {
    let inputs = [
      ("", "\"\""),
      ("plain_ascii", "\"plain_ascii\""),
      ("\u{0000}\u{0007}\u{001f}", "\"\\u0000\\u0007\\u001f\""),
      ("\u{007f}", "\"\\u007f\""),
      ("\u{0080}\u{0085}\u{009f}", "\"\\u0080\\u0085\\u009f\""),
      ("\u{00a0}\u{00bf}", "\"\u{00a0}\u{00bf}\""),
      (
        "héllo\"\\/\n\r\t\u{0008}\u{000c}日本語\u{0080}😀\u{007f}",
        "\"héllo\\\"\\\\/\\n\\r\\t\\b\\f日本語\\u0080😀\\u007f\"",
      ),
    ];

    for (raw_input, expected_lit) in inputs {
      let root = build_cst("[]");
      let arr = root.array_value().unwrap();
      let inserted = arr.append(raw_input.into());
      let str_lit = inserted.as_string_lit().unwrap();
      assert_eq!(str_lit.raw_value(), expected_lit, "input: {raw_input:?}");
      assert_eq!(str_lit.decoded_value().unwrap(), raw_input, "round-trip: {raw_input:?}");
    }
  }

  #[test]
  fn build_input_value_nested_and_sibling_indentation() {
    // non-empty initial indent with nested & sibling objects/arrays and inline arrays
    let root = build_cst("{\n  \"outer\": {\n    \"target\": 1\n  }\n}");
    let outer = root.object_value().unwrap().object_value("outer").unwrap();
    outer.get("target").unwrap().set_value(json!({
      a: {
        deep: [1, 2, 3],
        nested_arr: [{ x: 1 }, { y: 2 }],
      },
      b: {
        empty_arr: [],
        empty_obj: {},
        inline: ["a", "b"],
      },
    }));
    assert_eq!(
      root.to_string(),
      "{\n  \"outer\": {\n    \"target\": {\n      \"a\": {\n        \"deep\": [1, 2, 3],\n        \"nested_arr\": [\n          {\n            \"x\": 1\n          },\n          {\n            \"y\": 2\n          }\n        ]\n      },\n      \"b\": {\n        \"empty_arr\": [],\n        \"empty_obj\": {},\n        \"inline\": [\"a\", \"b\"]\n      }\n    }\n  }\n}"
    );

    // empty initial indent (root level) with sibling containers and trailing single-line array
    let root = build_cst("");
    root.set_value(json!([
      { first: [1, 2] },
      { second: { inner: [3, 4] } },
      [5, 6],
    ]));
    assert_eq!(
      root.to_string(),
      "[\n  {\n    \"first\": [1, 2]\n  },\n  {\n    \"second\": {\n      \"inner\": [3, 4]\n    }\n  },\n  [5, 6]\n]\n"
    );
  }

  #[test]
  fn pin_comment_headers_matches_custom_rule_with_stray_token_line() {
    // manipulated container with a stray comma token on its own line above a property
    let make_case = || {
      let root = build_cst("{\n  \"b\": 2,\n  \"a\": 1\n}");
      let obj = root.object_value().unwrap();
      let mut insert_at = obj.get("a").unwrap().child_index();
      let arena = obj.arena();
      let container: super::CstContainerNode = obj.clone().into();
      container.raw_insert_child(Some(&mut insert_at), super::CstToken::new(arena, ',').into());
      let nl = arena
        .borrow_mut()
        .alloc(super::NodeData::Newline(CstNewlineKind::LineFeed));
      let ws = super::CstWhitespace::new(arena, "  ".to_string());
      arena.borrow_mut().insert_child(obj.0.id, Some(&mut insert_at), nl);
      container.raw_insert_child(Some(&mut insert_at), ws.into());
      (root, obj)
    };

    let (root_fast, obj_fast) = make_case();
    obj_fast
      .sort_properties()
      .pin_comment_headers()
      .by_key(|p| p.decoded_name());

    let (root_custom, obj_custom) = make_case();
    obj_custom
      .sort_properties()
      .pin_comment_headers_with(|prop, comments| {
        if prop.has_blank_line_before() {
          comments.len()
        } else {
          0
        }
      })
      .by_key(|p| p.decoded_name());

    assert_eq!(root_fast.to_string(), root_custom.to_string());
  }
}
