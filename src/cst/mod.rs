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

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::fmt::Display;
use std::ops::Range;
use std::rc::Rc;
use std::rc::Weak;

use super::common::Ranged;
use crate::ParseOptions;
use crate::ast;
use crate::errors::ParseError;
use crate::parse_to_ast;
use crate::string::ParseStringErrorKind;

mod input;

pub use input::*;

macro_rules! add_root_node_method {
  () => {
    /// Gets the root node.
    ///
    /// Returns `None` if this node has become disconnected from
    /// the tree by being removed.
    pub fn root_node(&self) -> Option<CstRootNode> {
      self
        .ancestors()
        .filter_map(|parent| match parent {
          CstContainerNode::Root(node) => Some(node),
          _ => None,
        })
        .next()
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
      self.parent_info().map(|p| p.parent.as_container_node())
    }

    /// An iterator of ancestors of this node.
    pub fn ancestors(&self) -> impl Iterator<Item = CstContainerNode> {
      AncestorIterator::new(self.clone().into())
    }

    /// Current child index of the node within the children of the
    /// parent node.
    pub fn child_index(&self) -> usize {
      self.parent_info().map(|p| p.child_index).unwrap_or(0)
    }

    /// Node that comes before this one that shares the same parent.
    pub fn previous_sibling(&self) -> Option<CstNode> {
      let parent_info = self.parent_info()?;
      if parent_info.child_index == 0 {
        return None;
      }
      parent_info
        .parent
        .as_container_node()
        .child_at_index(parent_info.child_index - 1)
    }

    /// Siblings coming before this node. This does not
    /// include cousins.
    pub fn previous_siblings(&self) -> impl Iterator<Item = CstNode> {
      PreviousSiblingIterator::new(self.clone().into())
    }

    /// Node that comes after this one that shares the same parent.
    pub fn next_sibling(&self) -> Option<CstNode> {
      let parent_info = self.parent_info()?;
      parent_info
        .parent
        .as_container_node()
        .child_at_index(parent_info.child_index + 1)
    }

    /// Siblings coming after this node. This does not
    /// include cousins.
    pub fn next_siblings(&self) -> impl Iterator<Item = CstNode> {
      NextSiblingIterator::new(self.clone().into())
    }

    /// Returns the indentation text if it can be determined.
    pub fn indent_text(&self) -> Option<String> {
      indent_text(&self.clone().into())
    }

    /// Whether a blank line separates this node, and the comments written above it, from
    /// whatever came before them.
    pub fn has_blank_line_before(&self) -> bool {
      has_blank_line_before(&self.clone().into())
    }

    /// Gets the trailing comma token of the node, if it exists.
    pub fn trailing_comma(&self) -> Option<CstToken> {
      find_trailing_comma(&self.clone().into())
    }

    /// Infers if the node or appropriate ancestor uses trailing commas.
    pub fn uses_trailing_commas(&self) -> bool {
      uses_trailing_commas(self.clone().into())
    }
  };
}

/// Whether a blank line separates the node, and the comments written above it, from what came
/// before them.
fn has_blank_line_before(node: &CstNode) -> bool {
  has_blank_line(node.previous_siblings().take_while(|n| n.is_trivia()))
}

fn find_trailing_comma(node: &CstNode) -> Option<CstToken> {
  for next_sibling in node.next_siblings() {
    match next_sibling {
      CstNode::Container(_) => return None,
      CstNode::Leaf(leaf) => match leaf {
        CstLeafNode::BooleanLit(_)
        | CstLeafNode::NullKeyword(_)
        | CstLeafNode::NumberLit(_)
        | CstLeafNode::StringLit(_)
        | CstLeafNode::WordLit(_) => return None,
        CstLeafNode::Token(token) => {
          if token.value() == ',' {
            return Some(token);
          } else {
            return None;
          }
        }
        CstLeafNode::Whitespace(_) | CstLeafNode::Newline(_) | CstLeafNode::Comment(_) => {
          // skip over
        }
      },
    }
  }

  None
}

macro_rules! add_parent_methods {
  () => {
    add_parent_info_methods!();

    fn parent_info(&self) -> Option<ParentInfo> {
      self.0.borrow().parent.clone()
    }

    fn set_parent(&self, parent: Option<ParentInfo>) {
      self.0.borrow_mut().parent = parent;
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
      add_parent_methods!();

      /// Children of the current node.
      pub fn children(&self) -> Vec<CstNode> {
        self.0.borrow().value.clone()
      }

      /// Children of the current node excluding comments, whitespace, newlines, and tokens.
      pub fn children_exclude_trivia_and_tokens(&self) -> Vec<CstNode> {
        self
          .0
          .borrow()
          .value
          .iter()
          .filter(|n| !n.is_trivia() && !n.is_token())
          .cloned()
          .collect()
      }

      /// Gets the child at the specified index.
      pub fn child_at_index(&self, index: usize) -> Option<CstNode> {
        self.0.borrow().value.get(index).cloned()
      }

      fn remove_child_set_no_parent(&self, index: usize) {
        let mut inner = self.0.borrow_mut();
        if index < inner.value.len() {
          let container = self.clone().into();
          let child = inner.value.remove(index);
          child.set_parent(None);

          // update the index of the remaining children
          for index in index..inner.value.len() {
            inner.value[index].set_parent(Some(ParentInfo {
              parent: WeakParent::from_container(&container),
              child_index: index,
            }));
          }
        }
      }
    }
  };
}

macro_rules! impl_leaf_methods {
  ($node_name:ident, $variant:ident) => {
    impl_from_leaf_or_container!($node_name, $variant, CstLeafNode, Leaf);

    impl $node_name {
      add_parent_methods!();
      add_root_node_method!();
    }
  };
}

#[derive(Debug, Clone)]
enum WeakParent {
  Root(Weak<CstRootNodeInner>),
  Object(Weak<CstObjectInner>),
  ObjectProp(Weak<CstObjectPropInner>),
  Array(Weak<CstArrayInner>),
}

impl WeakParent {
  pub fn from_container(container: &CstContainerNode) -> Self {
    match container {
      CstContainerNode::Root(node) => WeakParent::Root(Rc::downgrade(&node.0)),
      CstContainerNode::Object(node) => WeakParent::Object(Rc::downgrade(&node.0)),
      CstContainerNode::ObjectProp(node) => WeakParent::ObjectProp(Rc::downgrade(&node.0)),
      CstContainerNode::Array(node) => WeakParent::Array(Rc::downgrade(&node.0)),
    }
  }

  pub fn as_container_node(&self) -> CstContainerNode {
    // It's much better to panic here to let the developer know an ancestor has been
    // lost due to being dropped because if we did something like returning None then
    // it might create strange bugs that are hard to track down.
    const PANIC_MSG: &str = "Programming error. Ensure you keep around the RootNode for the duration of using the CST.";
    match self {
      WeakParent::Root(weak) => CstRootNode(weak.upgrade().expect(PANIC_MSG)).into(),
      WeakParent::Object(weak) => CstObject(weak.upgrade().expect(PANIC_MSG)).into(),
      WeakParent::ObjectProp(weak) => CstObjectProp(weak.upgrade().expect(PANIC_MSG)).into(),
      WeakParent::Array(weak) => CstArray(weak.upgrade().expect(PANIC_MSG)).into(),
    }
  }
}

#[derive(Clone, Debug)]
struct ParentInfo {
  pub parent: WeakParent,
  pub child_index: usize,
}

#[derive(Debug)]
struct CstValueInner<T> {
  parent: Option<ParentInfo>,
  value: T,
}

impl<T> CstValueInner<T> {
  fn new(value: T) -> Rc<RefCell<Self>> {
    Rc::new(RefCell::new(CstValueInner { parent: None, value }))
  }
}

#[derive(Debug)]
struct CstChildrenInner {
  parent: Option<ParentInfo>,
  value: Vec<CstNode>,
}

impl CstChildrenInner {
  fn new() -> Rc<RefCell<Self>> {
    Rc::new(RefCell::new(Self {
      parent: None,
      value: Vec::new(),
    }))
  }
}

impl Drop for CstChildrenInner {
  fn drop(&mut self) {
    if self.value.is_empty() {
      return;
    }
    // drain iteratively so dropping a deeply nested CST does not overflow the stack
    let mut stack = std::mem::take(&mut self.value);
    while let Some(node) = stack.pop() {
      if let CstNode::Container(container) = node
        && let Ok(cell) = Rc::try_unwrap(container.into_inner())
      {
        stack.append(&mut cell.into_inner().value);
      }
    }
  }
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
    self
      .previous_siblings()
      .take_while(|n| match n {
        CstNode::Leaf(CstLeafNode::Whitespace(_)) => true,
        CstNode::Leaf(CstLeafNode::Comment(comment)) => !comment_has_newline(comment),
        _ => false,
      })
      .filter_map(|n| match n {
        CstNode::Leaf(CstLeafNode::Comment(comment)) => Some(comment.clone()),
        _ => None,
      })
  }

  /// Comments that come after this one on the same line.
  ///
  /// Only returns owned trailing comments on the same line and not if owned by the next node.
  pub fn trailing_comments_same_line(&self) -> impl Iterator<Item = CstComment> {
    let mut comments = Vec::new();
    let mut siblings = self.next_siblings();
    while let Some(sibling) = siblings.next() {
      match sibling {
        CstNode::Leaf(CstLeafNode::Whitespace(_)) => {}
        CstNode::Leaf(CstLeafNode::Newline(_)) => break,
        CstNode::Leaf(CstLeafNode::Comment(comment)) => {
          if comment_has_newline(&comment) {
            // earlier single-line comments precede the embedded newline, while this comment is
            // owned only if nothing non-trivia shares its closing line
            let mut has_following_non_trivia = false;
            for rest in siblings {
              match rest {
                CstNode::Leaf(CstLeafNode::Whitespace(_)) => {}
                CstNode::Leaf(CstLeafNode::Newline(_)) => break,
                CstNode::Leaf(CstLeafNode::Comment(next_comment)) => {
                  if comment_has_newline(&next_comment) {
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
              comments.push(comment);
            }
            break;
          }
          comments.push(comment);
        }
        _ => {
          comments.clear();
          break;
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
    let child_index = self.child_index();
    let array = self.parent()?.as_array()?;
    array.elements().iter().position(|p| p.child_index() == child_index)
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

  fn parent_info(&self) -> Option<ParentInfo> {
    match self {
      CstNode::Container(node) => node.parent_info(),
      CstNode::Leaf(node) => node.parent_info(),
    }
  }

  fn set_parent(&self, parent: Option<ParentInfo>) {
    match self {
      CstNode::Container(node) => node.set_parent(parent),
      CstNode::Leaf(node) => node.set_parent(parent),
    }
  }

  /// Removes the node from the tree without making adjustments to any siblings.
  fn remove_raw(self) {
    let Some(parent_info) = self.parent_info() else {
      return; // already removed
    };
    parent_info
      .parent
      .as_container_node()
      .remove_child_set_no_parent(parent_info.child_index);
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
    cst_node_to_serde_value(self.clone())
  }
}

impl Display for CstNode {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      CstNode::Container(node) => fmt_container_inner(node.inner(), f),
      CstNode::Leaf(node) => node.fmt(f),
    }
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

  fn remove_child_set_no_parent(&self, index: usize) {
    match self {
      CstContainerNode::Root(n) => n.remove_child_set_no_parent(index),
      CstContainerNode::Object(n) => n.remove_child_set_no_parent(index),
      CstContainerNode::ObjectProp(n) => n.remove_child_set_no_parent(index),
      CstContainerNode::Array(n) => n.remove_child_set_no_parent(index),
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

  fn parent_info(&self) -> Option<ParentInfo> {
    match self {
      CstContainerNode::Root(node) => node.parent_info(),
      CstContainerNode::Object(node) => node.parent_info(),
      CstContainerNode::ObjectProp(node) => node.parent_info(),
      CstContainerNode::Array(node) => node.parent_info(),
    }
  }

  fn set_parent(&self, parent: Option<ParentInfo>) {
    match self {
      CstContainerNode::Root(node) => node.set_parent(parent),
      CstContainerNode::Object(node) => node.set_parent(parent),
      CstContainerNode::ObjectProp(node) => node.set_parent(parent),
      CstContainerNode::Array(node) => node.set_parent(parent),
    }
  }

  fn inner(&self) -> &Rc<RefCell<CstChildrenInner>> {
    match self {
      CstContainerNode::Root(node) => &node.0,
      CstContainerNode::Object(node) => &node.0,
      CstContainerNode::ObjectProp(node) => &node.0,
      CstContainerNode::Array(node) => &node.0,
    }
  }

  fn into_inner(self) -> Rc<RefCell<CstChildrenInner>> {
    match self {
      CstContainerNode::Root(node) => node.0,
      CstContainerNode::Object(node) => node.0,
      CstContainerNode::ObjectProp(node) => node.0,
      CstContainerNode::Array(node) => node.0,
    }
  }

  fn raw_append_child(&self, child: CstNode) {
    self.raw_insert_child(None, child);
  }

  fn raw_insert_child(&self, index: Option<&mut usize>, child: CstNode) {
    self.raw_insert_children(index, vec![child]);
  }

  fn raw_append_children(&self, children: Vec<CstNode>) {
    self.raw_insert_children(None, children);
  }

  /// Replaces every child of this container, reparenting the new children.
  fn raw_set_children(&self, children: Vec<CstNode>) {
    let weak_parent = WeakParent::from_container(self);
    let mut container = match self {
      CstContainerNode::Root(node) => node.0.borrow_mut(),
      CstContainerNode::Object(node) => node.0.borrow_mut(),
      CstContainerNode::ObjectProp(node) => node.0.borrow_mut(),
      CstContainerNode::Array(node) => node.0.borrow_mut(),
    };
    // a child that isn't in the new list has left the tree, so it loses its parent
    for child in &container.value {
      child.set_parent(None);
    }
    container.value = children;
    for (i, child) in container.value.iter().enumerate() {
      child.set_parent(Some(ParentInfo {
        parent: weak_parent.clone(),
        child_index: i,
      }));
    }
  }

  fn raw_insert_children(&self, index: Option<&mut usize>, children: Vec<CstNode>) {
    if children.is_empty() {
      return;
    }

    let weak_parent = WeakParent::from_container(self);
    let mut container = match self {
      CstContainerNode::Root(node) => node.0.borrow_mut(),
      CstContainerNode::Object(node) => node.0.borrow_mut(),
      CstContainerNode::ObjectProp(node) => node.0.borrow_mut(),
      CstContainerNode::Array(node) => node.0.borrow_mut(),
    };
    let insert_index = index.as_ref().map(|i| **i).unwrap_or(container.value.len());
    if let Some(i) = index {
      *i += children.len();
    }
    container.value.splice(insert_index..insert_index, children);

    // update the child index of all the nodes
    for (i, child) in container.value.iter().enumerate().skip(insert_index) {
      child.set_parent(Some(ParentInfo {
        parent: weak_parent.clone(),
        child_index: i,
      }));
    }
  }

  fn raw_insert_value_with_internal_indent(
    &self,
    insert_index: Option<&mut usize>,
    value: InsertValue,
    style_info: &StyleInfo,
    indents: &Indents,
  ) {
    match value {
      InsertValue::Value(value) => {
        let is_multiline = value.force_multiline();
        match value {
          CstInputValue::Null => {
            self.raw_insert_child(insert_index, CstLeafNode::NullKeyword(CstNullKeyword::new()).into());
          }
          CstInputValue::Bool(value) => {
            self.raw_insert_child(insert_index, CstLeafNode::BooleanLit(CstBooleanLit::new(value)).into());
          }
          CstInputValue::Number(value) => {
            self.raw_insert_child(insert_index, CstLeafNode::NumberLit(CstNumberLit::new(value)).into());
          }
          CstInputValue::String(value) => {
            self.raw_insert_child(
              insert_index,
              CstLeafNode::StringLit(CstStringLit::new_escaped(&value)).into(),
            );
          }
          CstInputValue::Array(elements) => {
            let array_node: CstContainerNode = CstArray::new_no_tokens().into();
            self.raw_insert_child(insert_index, array_node.clone().into());

            array_node.raw_append_child(CstToken::new('[').into());
            if !elements.is_empty() {
              let indents = indents.indent();
              let mut elements = elements.into_iter().peekable();
              while let Some(value) = elements.next() {
                if is_multiline {
                  array_node.raw_append_children(newline_and_indent(style_info.newline_kind, &indents.current_indent));
                }

                array_node.raw_insert_value_with_internal_indent(None, InsertValue::Value(value), style_info, &indents);

                if style_info.uses_trailing_commas && is_multiline || elements.peek().is_some() {
                  if is_multiline {
                    array_node.raw_append_child(CstToken::new(',').into());
                  } else {
                    array_node.raw_insert_children(
                      None,
                      vec![CstToken::new(',').into(), CstWhitespace::new(" ".to_string()).into()],
                    );
                  }
                }
              }
            }

            if is_multiline {
              array_node.raw_append_children(newline_and_indent(style_info.newline_kind, &indents.current_indent));
            }

            array_node.raw_append_child(CstToken::new(']').into());
          }
          CstInputValue::Object(properties) => {
            let object_node: CstContainerNode = CstObject::new_no_tokens().into();
            self.raw_insert_child(insert_index, object_node.clone().into());

            object_node.raw_append_child(CstToken::new('{').into());

            if !properties.is_empty() {
              {
                let indents = indents.indent();
                let mut properties = properties.into_iter().peekable();
                while let Some((prop_name, value)) = properties.next() {
                  object_node.raw_append_children(newline_and_indent(style_info.newline_kind, &indents.current_indent));
                  object_node.raw_insert_value_with_internal_indent(
                    None,
                    InsertValue::Property(&prop_name, value),
                    style_info,
                    &indents,
                  );
                  if style_info.uses_trailing_commas || properties.peek().is_some() {
                    object_node.raw_append_child(CstToken::new(',').into());
                  }
                }
              }

              object_node.raw_append_children(newline_and_indent(style_info.newline_kind, &indents.current_indent));
            }

            object_node.raw_append_child(CstToken::new('}').into());
          }
        }
      }
      InsertValue::Property(prop_name, value) => {
        let prop = CstContainerNode::ObjectProp(CstObjectProp::new());
        self.raw_insert_child(insert_index, prop.clone().into());
        prop.raw_insert_children(
          None,
          vec![
            CstStringLit::new_escaped(prop_name).into(),
            CstToken::new(':').into(),
            CstWhitespace::new(" ".to_string()).into(),
          ],
        );
        prop.raw_insert_value_with_internal_indent(None, InsertValue::Value(value), style_info, indents);
      }
    }
  }

  /// Converts a CST container node to a `serde_json::Value`.
  ///
  /// Returns `None` if the node cannot be converted to a value.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    cst_node_to_serde_value(self.clone().into())
  }
}

impl From<CstContainerNode> for CstNode {
  fn from(value: CstContainerNode) -> Self {
    CstNode::Container(value)
  }
}

impl Display for CstContainerNode {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    fmt_container_inner(self.inner(), f)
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

  fn parent_info(&self) -> Option<ParentInfo> {
    match self {
      CstLeafNode::BooleanLit(node) => node.parent_info(),
      CstLeafNode::NullKeyword(node) => node.parent_info(),
      CstLeafNode::NumberLit(node) => node.parent_info(),
      CstLeafNode::StringLit(node) => node.parent_info(),
      CstLeafNode::WordLit(node) => node.parent_info(),
      CstLeafNode::Token(node) => node.parent_info(),
      CstLeafNode::Whitespace(node) => node.parent_info(),
      CstLeafNode::Newline(node) => node.parent_info(),
      CstLeafNode::Comment(node) => node.parent_info(),
    }
  }

  fn set_parent(&self, parent: Option<ParentInfo>) {
    match self {
      CstLeafNode::BooleanLit(node) => node.set_parent(parent),
      CstLeafNode::NullKeyword(node) => node.set_parent(parent),
      CstLeafNode::NumberLit(node) => node.set_parent(parent),
      CstLeafNode::StringLit(node) => node.set_parent(parent),
      CstLeafNode::WordLit(node) => node.set_parent(parent),
      CstLeafNode::Token(node) => node.set_parent(parent),
      CstLeafNode::Whitespace(node) => node.set_parent(parent),
      CstLeafNode::Newline(node) => node.set_parent(parent),
      CstLeafNode::Comment(node) => node.set_parent(parent),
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
    match self {
      CstLeafNode::BooleanLit(node) => node.fmt(f),
      CstLeafNode::NullKeyword(node) => node.fmt(f),
      CstLeafNode::NumberLit(node) => node.fmt(f),
      CstLeafNode::StringLit(node) => node.fmt(f),
      CstLeafNode::WordLit(node) => node.fmt(f),
      CstLeafNode::Token(node) => node.fmt(f),
      CstLeafNode::Whitespace(node) => node.fmt(f),
      CstLeafNode::Newline(node) => node.fmt(f),
      CstLeafNode::Comment(node) => node.fmt(f),
    }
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

type CstRootNodeInner = RefCell<CstChildrenInner>;

/// Root node in the file.
///
/// The root node contains one value, whitespace, and comments.
#[derive(Debug, Clone)]
pub struct CstRootNode(Rc<CstRootNodeInner>);

impl_container_methods!(CstRootNode, Root);

impl CstRootNode {
  /// Parses the text into a CST.
  ///
  /// WARNING: You MUST not drop the root node for the duration of using the CST
  /// or a panic could occur in certain scenarios. This is because the CST uses weak
  /// references for ancestors and if the root node is dropped then the weak reference
  /// will be lost and the CST will panic to prevent bugs when a descendant node
  /// attempts to access an ancestor that was dropped.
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
    let parse_result = parse_to_ast(
      text,
      &crate::CollectOptions {
        comments: crate::CommentCollectionStrategy::AsTokens,
        tokens: true,
      },
      parse_options,
    )?;

    Ok(
      CstBuilder {
        text,
        tokens: parse_result.tokens.unwrap().into_iter().collect(),
      }
      .build(parse_result.value),
    )
  }

  /// Computes the single indentation text of the file.
  pub fn single_indent_text(&self) -> Option<String> {
    let root_value = self.value()?;
    let root_indent = root_value.indent_text().unwrap_or_default();
    for child in root_value.children_exclude_trivia_and_tokens() {
      if let Some(child_indent) = child.indent_text()
        && let Some(single_indent) = child_indent.strip_prefix(&root_indent)
        && !single_indent.is_empty()
      {
        return Some(single_indent.to_string());
      }
    }
    None
  }

  /// Newline kind used within the JSON text.
  pub fn newline_kind(&self) -> CstNewlineKind {
    let mut current_children: VecDeque<CstContainerNode> = VecDeque::from([self.clone().into()]);
    while let Some(child) = current_children.pop_front() {
      for child in child.children() {
        if let CstNode::Container(child) = child {
          current_children.push_back(child);
        } else if let CstNode::Leaf(CstLeafNode::Newline(node)) = child {
          return node.kind();
        }
      }
    }
    CstNewlineKind::LineFeed
  }

  /// Gets the root value found in the file.
  pub fn value(&self) -> Option<CstNode> {
    for child in &self.0.borrow().value {
      if !child.is_trivia() {
        return Some(child.clone());
      }
    }
    None
  }

  /// Sets potentially replacing the root value found in the JSON document.
  pub fn set_value(&self, root_value: CstInputValue) {
    let container: CstContainerNode = self.clone().into();
    let style_info = StyleInfo {
      newline_kind: self.newline_kind(),
      uses_trailing_commas: uses_trailing_commas(self.clone().into()),
    };
    let mut indents = compute_indents(&self.clone().into());
    let mut insert_index = if let Some(root_value) = self.value() {
      let index = root_value.child_index();
      root_value.remove_raw();
      index
    } else {
      let children = self.children();
      let mut index = match children.last() {
        Some(CstNode::Leaf(CstLeafNode::Newline(_))) => children.len() - 1,
        _ => children.len(),
      };
      let previous_node = if index == 0 { None } else { children.get(index - 1) };
      if let Some(CstNode::Leaf(CstLeafNode::Comment(_))) = previous_node {
        // insert a newline if the last node before is a comment
        container.raw_insert_child(Some(&mut index), CstNewline::new(style_info.newline_kind).into());
      }
      if self.child_at_index(index).is_none() {
        // insert a trailing newline
        container.raw_insert_child(Some(&mut index), CstNewline::new(style_info.newline_kind).into());
        index -= 1;
      }
      if let Some(line_indent) = indent_text_from_siblings(self.children()[..index].iter().rev().cloned(), true) {
        indents.current_indent = line_indent;
      }
      index
    };
    container.raw_insert_value_with_internal_indent(
      Some(&mut insert_index),
      InsertValue::Value(root_value),
      &style_info,
      &indents,
    );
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
    if let Some(CstNode::Container(container)) = self.value() {
      set_trailing_commas(mode, container);
    }
  }

  /// Clears all the children from the root node making it empty.
  pub fn clear_children(&self) {
    let children = std::mem::take(&mut self.0.borrow_mut().value);
    for child in children {
      child.set_parent(None);
    }
  }

  /// Converts the root CST node to a `serde_json::Value`.
  ///
  /// Returns `None` if the root has no value node.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    cst_node_to_serde_value(self.clone().into())
  }
}

impl Display for CstRootNode {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    fmt_container_inner(&self.0, f)
  }
}

/// Text surrounded in double or single quotes (ex. `"my string"`, `'my string'`).
#[derive(Debug, Clone)]
pub struct CstStringLit(Rc<RefCell<CstValueInner<String>>>);

impl_leaf_methods!(CstStringLit, StringLit);

impl CstStringLit {
  fn new(value: String) -> Self {
    Self(CstValueInner::new(value))
  }

  fn new_escaped(value: &str) -> Self {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for ch in value.chars() {
      match ch {
        '"' => escaped.push_str("\\\""),
        '\\' => escaped.push_str("\\\\"),
        '\u{08}' => escaped.push_str("\\b"),
        '\u{0c}' => escaped.push_str("\\f"),
        '\n' => escaped.push_str("\\n"),
        '\r' => escaped.push_str("\\r"),
        '\t' => escaped.push_str("\\t"),
        c if c.is_control() => {
          escaped.push_str(&format!("\\u{:04x}", c as u32));
        }
        c => escaped.push(c),
      }
    }
    escaped.push('"');
    Self::new(escaped)
  }

  /// Sets the raw value of the string INCLUDING SURROUNDING QUOTES.
  pub fn set_raw_value(&self, value: String) {
    self.0.borrow_mut().value = value;
  }

  /// Gets the raw unescaped value including quotes.
  pub fn raw_value(&self) -> String {
    self.0.borrow().value.clone()
  }

  /// Gets the decoded string value.
  pub fn decoded_value(&self) -> Result<String, ParseStringErrorKind> {
    let inner = self.0.borrow();
    crate::string::parse_string(&inner.value)
      .map(|value| value.into_owned())
      .map_err(|err| err.kind)
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.into(), InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    remove_comma_separated(self.into())
  }

  /// Converts a CST string literal to a `serde_json::Value`.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    self.decoded_value().ok().map(serde_json::Value::String)
  }
}

impl Display for CstStringLit {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.0.borrow().value)
  }
}

/// Property key that is missing quotes (ex. `prop: 4`).
#[derive(Debug, Clone)]
pub struct CstWordLit(Rc<RefCell<CstValueInner<String>>>);

impl_leaf_methods!(CstWordLit, WordLit);

impl CstWordLit {
  fn new(value: String) -> Self {
    Self(CstValueInner::new(value))
  }

  /// Sets the raw value of the word literal.
  pub fn set_raw_value(&self, value: String) {
    self.0.borrow_mut().value = value;
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.into(), InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    remove_comma_separated(self.into())
  }
}

impl Display for CstWordLit {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.0.borrow().value)
  }
}

#[derive(Debug, Clone)]
pub struct CstNumberLit(Rc<RefCell<CstValueInner<String>>>);

impl_leaf_methods!(CstNumberLit, NumberLit);

impl CstNumberLit {
  fn new(value: String) -> Self {
    Self(CstValueInner::new(value))
  }

  /// Sets the raw string value of the number literal.
  pub fn set_raw_value(&self, value: String) {
    self.0.borrow_mut().value = value;
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.into(), InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    remove_comma_separated(self.into())
  }

  /// Converts a CST number literal to a `serde_json::Value`.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    Some(crate::common::number_str_to_serde_value(&self.0.borrow().value))
  }
}

impl Display for CstNumberLit {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.0.borrow().value)
  }
}

/// Boolean (`true` or `false`).
#[derive(Debug, Clone)]
pub struct CstBooleanLit(Rc<RefCell<CstValueInner<bool>>>);

impl_leaf_methods!(CstBooleanLit, BooleanLit);

impl CstBooleanLit {
  fn new(value: bool) -> Self {
    Self(CstValueInner::new(value))
  }

  /// Gets the value of the boolean literal.
  pub fn value(&self) -> bool {
    self.0.borrow().value
  }

  /// Sets the value of the boolean literal.
  pub fn set_value(&self, value: bool) {
    self.0.borrow_mut().value = value;
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.into(), InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    remove_comma_separated(self.into())
  }

  /// Converts a CST boolean literal to a `serde_json::Value`.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    Some(serde_json::Value::Bool(self.value()))
  }
}

impl Display for CstBooleanLit {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    if self.0.borrow().value {
      write!(f, "true")
    } else {
      write!(f, "false")
    }
  }
}

/// Null keyword (`null`).
#[derive(Debug, Clone)]
pub struct CstNullKeyword(Rc<RefCell<CstValueInner<()>>>);

impl CstNullKeyword {
  fn new() -> Self {
    Self(CstValueInner::new(()))
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.into(), InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    remove_comma_separated(self.into())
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

impl Display for CstNullKeyword {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "null")
  }
}

type CstObjectInner = RefCell<CstChildrenInner>;

/// Object literal that may contain properties (ex. `{}`, `{ "prop": 4 }`).
#[derive(Debug, Clone)]
pub struct CstObject(Rc<CstObjectInner>);

impl_container_methods!(CstObject, Object);

impl CstObject {
  add_root_node_method!();

  fn new_no_tokens() -> Self {
    Self(CstChildrenInner::new())
  }

  fn new_with_tokens() -> Self {
    let object = CstObject::new_no_tokens();
    let container: CstContainerNode = object.clone().into();
    container.raw_append_children(vec![CstToken::new('{').into(), CstToken::new('}').into()]);
    object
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
      None => {
        self.append(name, CstInputValue::Array(Vec::new()));
        self.array_value(name)
      }
    }
  }

  /// Ensures a property exists with an array value returning the array.
  ///
  /// Note: Use `.array_value_or_create(..)` to not overwrite an existing
  /// non-array property value.
  pub fn array_value_or_set(&self, name: &str) -> CstArray {
    match self.get(name) {
      Some(prop) => prop.array_value_or_set(),
      None => {
        self.append(name, CstInputValue::Array(Vec::new()));
        self.array_value(name).unwrap()
      }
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
      None => {
        self.append(name, CstInputValue::Object(Vec::new()));
        self.object_value(name)
      }
    }
  }

  /// Ensures a property exists with an object value returning the object.
  ///
  /// Note: Use `.object_value_or_create(..)` to not overwrite an existing
  /// non-object property value.
  pub fn object_value_or_set(&self, name: &str) -> CstObject {
    match self.get(name) {
      Some(prop) => prop.object_value_or_set(),
      None => {
        self.append(name, CstInputValue::Object(Vec::new()));
        self.object_value(name).unwrap()
      }
    }
  }

  /// Property by name.
  ///
  /// Returns `None` if the property doesn't exist.
  pub fn get(&self, name: &str) -> Option<CstObjectProp> {
    for child in &self.0.borrow().value {
      if let CstNode::Container(CstContainerNode::ObjectProp(prop)) = child {
        let Some(prop_name) = prop.name() else {
          continue;
        };
        let Ok(prop_name_str) = prop_name.decoded_value() else {
          continue;
        };
        if prop_name_str == name {
          return Some(prop.clone());
        }
      }
    }
    None
  }

  /// Properties of the object.
  pub fn properties(&self) -> Vec<CstObjectProp> {
    self
      .0
      .borrow()
      .value
      .iter()
      .filter_map(|child| match child {
        CstNode::Container(CstContainerNode::ObjectProp(prop)) => Some(prop.clone()),
        _ => None,
      })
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
    let container = CstContainerNode::Object(self.clone());
    // infer before ensure_multiline turns a single-line object into a multiline one without trailing commas
    let uses_trailing_commas = uses_trailing_commas(container.clone().into());
    let expanded_to_multiline = ensure_multiline(&container);
    let properties: Vec<CstNode> = self.properties().into_iter().map(|c| c.into()).collect();
    if expanded_to_multiline
      && uses_trailing_commas
      && let Some(last_prop) = properties.last()
      && last_prop.trailing_comma().is_none()
    {
      let mut comma_index = last_prop.child_index() + 1;
      container.raw_insert_child(Some(&mut comma_index), CstToken::new(',').into());
    }
    insert_or_append_to_container(
      &container,
      properties,
      index,
      InsertValue::Property(prop_name, value),
      uses_trailing_commas,
    )
    .as_object_prop()
    .unwrap()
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
    replace_with(self.into(), InsertValue::Value(replacement))
  }

  /// Sets trailing commas on this object and all its descendants according to `mode`.
  pub fn set_trailing_commas(&self, mode: TrailingCommaMode) {
    set_trailing_commas(mode, self.clone().into());
  }

  /// Ensures the object spans multiple lines.
  pub fn ensure_multiline(&self) {
    ensure_multiline(&self.clone().into());
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    remove_comma_separated(self.into())
  }

  /// Converts a CST object to a `serde_json::Value`.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    cst_node_to_serde_value(self.clone().into())
  }
}

impl Display for CstObject {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    fmt_container_inner(&self.0, f)
  }
}

type CstObjectPropInner = RefCell<CstChildrenInner>;

/// Property in an object (ex. `"prop": 5`).
#[derive(Debug, Clone)]
pub struct CstObjectProp(Rc<CstObjectPropInner>);

impl_container_methods!(CstObjectProp, ObjectProp);

impl CstObjectProp {
  add_root_node_method!();

  fn new() -> Self {
    Self(CstChildrenInner::new())
  }

  /// Name of the object property.
  ///
  /// Returns `None` if the name doesn't exist.
  pub fn name(&self) -> Option<ObjectPropName> {
    for child in &self.0.borrow().value {
      match child {
        CstNode::Leaf(CstLeafNode::StringLit(node)) => return Some(ObjectPropName::String(node.clone())),
        CstNode::Leaf(CstLeafNode::WordLit(node)) => return Some(ObjectPropName::Word(node.clone())),
        CstNode::Leaf(CstLeafNode::Token(token)) if token.value() == ':' => return None,
        _ => {
          // someone may have manipulated this object such that this is no longer there
        }
      }
    }
    None
  }

  /// Name of the object property with any escapes in it resolved.
  ///
  /// Returns `None` if the name doesn't exist or can't be decoded.
  pub fn decoded_name(&self) -> Option<String> {
    match self.name()? {
      ObjectPropName::String(s) => s.decoded_value().ok(),
      ObjectPropName::Word(w) => Some(w.0.borrow().value.clone()),
    }
  }

  pub fn property_index(&self) -> usize {
    let child_index = self.child_index();
    let Some(parent) = self.parent().and_then(|p| p.as_object()) else {
      return 0;
    };
    parent
      .properties()
      .iter()
      .position(|p| p.child_index() == child_index)
      .unwrap_or(0)
  }

  pub fn set_value(&self, replacement: CstInputValue) {
    let maybe_value = self.value();
    let mut value_index = maybe_value
      .as_ref()
      .map(|v| v.child_index())
      .unwrap_or_else(|| self.children().len());
    let container: CstContainerNode = self.clone().into();
    let indents = compute_indents(&container.clone().into());
    let style_info = &StyleInfo {
      newline_kind: container.root_node().map(|v| v.newline_kind()).unwrap_or_default(),
      uses_trailing_commas: uses_trailing_commas(maybe_value.unwrap_or_else(|| container.clone().into())),
    };
    self.remove_child_set_no_parent(value_index);
    container.raw_insert_value_with_internal_indent(
      Some(&mut value_index),
      InsertValue::Value(replacement),
      style_info,
      &indents,
    );
  }

  /// Value of the object property.
  ///
  /// Returns `None` if the value doesn't exist.
  pub fn value(&self) -> Option<CstNode> {
    let name = self.name()?;
    let parent_info = name.parent_info()?;
    let children = &self.0.borrow().value;
    let mut children = children[parent_info.child_index + 1..].iter();

    // first, skip over the colon token
    for child in children.by_ref() {
      if let CstNode::Leaf(CstLeafNode::Token(token)) = child
        && token.value() == ':'
      {
        break;
      }
    }

    // now find the value
    for child in children {
      match child {
        CstNode::Leaf(leaf) => match leaf {
          CstLeafNode::BooleanLit(_)
          | CstLeafNode::NullKeyword(_)
          | CstLeafNode::NumberLit(_)
          | CstLeafNode::StringLit(_)
          | CstLeafNode::WordLit(_) => return Some(child.clone()),
          CstLeafNode::Token(_) | CstLeafNode::Whitespace(_) | CstLeafNode::Newline(_) | CstLeafNode::Comment(_) => {
            // ignore
          }
        },
        CstNode::Container(container) => match container {
          CstContainerNode::Object(_) | CstContainerNode::Array(_) => return Some(child.clone()),
          CstContainerNode::Root(_) | CstContainerNode::ObjectProp(_) => return None,
        },
      }
    }

    None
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
        let object = CstObject::new_with_tokens();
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
        let array = CstArray::new_with_tokens();
        self.replace_value_node(existing, array.clone().into());
        array
      }
    }
  }

  /// Sibling object property coming before this one.
  pub fn previous_property(&self) -> Option<CstObjectProp> {
    for sibling in self.previous_siblings() {
      if let CstNode::Container(CstContainerNode::ObjectProp(prop)) = sibling {
        return Some(prop);
      }
    }
    None
  }

  /// Sibling object property coming after this one.
  pub fn next_property(&self) -> Option<CstObjectProp> {
    for sibling in self.next_siblings() {
      if let CstNode::Container(CstContainerNode::ObjectProp(prop)) = sibling {
        return Some(prop);
      }
    }
    None
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, key: &str, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.into(), InsertValue::Property(key, replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    remove_comma_separated(self.into())
  }

  /// Converts a CST object property to a `serde_json::Value`.
  ///
  /// Returns the value of the property, or `None` if it has no value.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    cst_node_to_serde_value(self.clone().into())
  }

  fn replace_value_node(&self, existing: Option<CstNode>, replacement: CstNode) {
    let container: CstContainerNode = self.clone().into();
    match existing {
      Some(node) => {
        let mut index = node.child_index();
        node.remove_raw();
        container.raw_insert_child(Some(&mut index), replacement);
      }
      None => {
        container.raw_append_child(replacement);
      }
    }
  }
}

impl Display for CstObjectProp {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    fmt_container_inner(&self.0, f)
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
      ObjectPropName::Word(n) => Ok(n.0.borrow().value.clone()),
    }
  }

  fn parent_info(&self) -> Option<ParentInfo> {
    match self {
      ObjectPropName::String(n) => n.parent_info(),
      ObjectPropName::Word(n) => n.parent_info(),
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

type CstArrayInner = RefCell<CstChildrenInner>;

/// Represents an array that may contain elements (ex. `[]`, `[1, 2, 3]`).
#[derive(Debug, Clone)]
pub struct CstArray(Rc<CstArrayInner>);

impl_container_methods!(CstArray, Array);

impl CstArray {
  add_root_node_method!();

  fn new_no_tokens() -> Self {
    Self(CstChildrenInner::new())
  }

  fn new_with_tokens() -> Self {
    let array = CstArray::new_no_tokens();
    let container: CstContainerNode = array.clone().into();
    container.raw_append_children(vec![CstToken::new('[').into(), CstToken::new(']').into()]);
    array
  }

  /// Elements of the array.
  pub fn elements(&self) -> Vec<CstNode> {
    self
      .0
      .borrow()
      .value
      .iter()
      .filter(|child| match child {
        CstNode::Container(_) => true,
        CstNode::Leaf(leaf) => match leaf {
          CstLeafNode::BooleanLit(_)
          | CstLeafNode::NullKeyword(_)
          | CstLeafNode::NumberLit(_)
          | CstLeafNode::StringLit(_)
          | CstLeafNode::WordLit(_) => true,
          CstLeafNode::Token(_) | CstLeafNode::Whitespace(_) | CstLeafNode::Newline(_) | CstLeafNode::Comment(_) => {
            false
          }
        },
      })
      .cloned()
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
    ensure_multiline(&self.clone().into());
  }

  /// Sets trailing commas on this array and all its descendants according to `mode`.
  pub fn set_trailing_commas(&self, mode: TrailingCommaMode) {
    set_trailing_commas(mode, self.clone().into());
  }

  fn insert_or_append(&self, index: Option<usize>, value: CstInputValue) -> CstNode {
    let container = CstContainerNode::Array(self.clone());
    let uses_trailing_commas = uses_trailing_commas(container.clone().into());
    insert_or_append_to_container(
      &container,
      self.elements(),
      index,
      InsertValue::Value(value),
      uses_trailing_commas,
    )
  }

  /// Replaces this node with a new value.
  pub fn replace_with(self, replacement: CstInputValue) -> Option<CstNode> {
    replace_with(self.into(), InsertValue::Value(replacement))
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    remove_comma_separated(self.into())
  }

  /// Converts a CST array to a `serde_json::Value`.
  ///
  /// Returns `None` if any element cannot be converted to a value.
  ///
  /// Requires the `serde_json` feature.
  #[cfg(feature = "serde_json")]
  pub fn to_serde_value(&self) -> Option<serde_json::Value> {
    cst_node_to_serde_value(self.clone().into())
  }
}

impl Display for CstArray {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    fmt_container_inner(&self.0, f)
  }
}

/// Insignificant token found in the file (ex. colon, comma, brace, etc.).
#[derive(Debug, Clone)]
pub struct CstToken(Rc<RefCell<CstValueInner<char>>>);

impl_leaf_methods!(CstToken, Token);

impl CstToken {
  fn new(value: char) -> Self {
    Self(CstValueInner::new(value))
  }

  /// Sets the char value of the token.
  pub fn set_value(&self, value: char) {
    self.0.borrow_mut().value = value;
  }

  /// Char value of the token.
  pub fn value(&self) -> char {
    self.0.borrow().value
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    Into::<CstNode>::into(self).remove_raw()
  }
}

impl Display for CstToken {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.0.borrow().value)
  }
}

/// Blank space excluding newlines.
#[derive(Debug, Clone)]
pub struct CstWhitespace(Rc<RefCell<CstValueInner<String>>>);

impl_leaf_methods!(CstWhitespace, Whitespace);

impl CstWhitespace {
  fn new(value: String) -> Self {
    Self(CstValueInner::new(value))
  }

  /// Sets the whitespace value.
  pub fn set_value(&self, value: String) {
    self.0.borrow_mut().value = value;
  }

  /// Whitespace value of the node.
  pub fn value(&self) -> String {
    self.0.borrow().value.clone()
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    Into::<CstNode>::into(self).remove_raw()
  }
}

impl Display for CstWhitespace {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.0.borrow().value)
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

/// Newline character (Lf, crlf, or cr).
#[derive(Debug, Clone)]
pub struct CstNewline(Rc<RefCell<CstValueInner<CstNewlineKind>>>);

impl_leaf_methods!(CstNewline, Newline);

impl CstNewline {
  fn new(kind: CstNewlineKind) -> Self {
    Self(CstValueInner::new(kind))
  }

  /// Whether this is a line feed (LF), carriage return line feed (CRLF), or carriage return (CR).
  pub fn kind(&self) -> CstNewlineKind {
    self.0.borrow().value
  }

  /// Sets the newline kind.
  pub fn set_kind(&self, kind: CstNewlineKind) {
    self.0.borrow_mut().value = kind;
  }

  /// Removes the node from the JSON.
  pub fn remove(self) {
    Into::<CstNode>::into(self).remove_raw()
  }
}

impl Display for CstNewline {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self.0.borrow().value {
      #[allow(clippy::write_with_newline)] // better to be explicit
      CstNewlineKind::LineFeed => write!(f, "\n"),
      CstNewlineKind::CarriageReturnLineFeed => write!(f, "\r\n"),
      CstNewlineKind::CarriageReturn => write!(f, "\r"),
    }
  }
}

#[derive(Debug, Clone)]
pub struct CstComment(Rc<RefCell<CstValueInner<String>>>);

impl_leaf_methods!(CstComment, Comment);

impl CstComment {
  fn new(value: String) -> Self {
    Self(CstValueInner::new(value))
  }

  /// Whether this is a line comment.
  pub fn is_line_comment(&self) -> bool {
    self.0.borrow().value.starts_with("//")
  }

  /// Sets the raw value of the comment.
  ///
  /// This SHOULD include `//` or be surrounded in `/* ... */` or
  /// else you'll be inserting a syntax error.
  pub fn set_raw_value(&self, value: String) {
    self.0.borrow_mut().value = value;
  }

  /// Raw value of the comment including `//` or `/* ... */`.
  pub fn raw_value(&self) -> String {
    self.0.borrow().value.clone()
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

impl Display for CstComment {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.0.borrow().value)
  }
}

struct CstBuilder<'a> {
  pub text: &'a str,
  pub tokens: VecDeque<crate::tokens::TokenAndRange<'a>>,
}

impl<'a> CstBuilder<'a> {
  pub fn build(&mut self, ast_value: Option<crate::ast::Value<'a>>) -> CstRootNode {
    let root_node = CstContainerNode::Root(CstRootNode(CstChildrenInner::new()));

    if let Some(ast_value) = ast_value {
      let range = ast_value.range();
      self.scan_from_to(&root_node, 0, range.start);
      self.build_value(&root_node, ast_value);
      self.scan_from_to(&root_node, range.end, self.text.len());
    } else {
      self.scan_from_to(&root_node, 0, self.text.len());
    }

    match root_node {
      CstContainerNode::Root(node) => node,
      _ => unreachable!(),
    }
  }

  fn scan_from_to(&mut self, container: &CstContainerNode, from: usize, to: usize) {
    if from == to {
      return;
    }

    let mut last_from = from;
    while let Some(token) = self.tokens.front() {
      if token.range.end <= from {
        self.tokens.pop_front();
      } else if token.range.start < to {
        if token.range.start > last_from {
          self.build_whitespace(container, &self.text[last_from..token.range.start]);
        }
        let token = self.tokens.pop_front().unwrap();
        match token.token {
          crate::tokens::Token::OpenBrace
          | crate::tokens::Token::CloseBrace
          | crate::tokens::Token::OpenBracket
          | crate::tokens::Token::CloseBracket
          | crate::tokens::Token::Comma
          | crate::tokens::Token::Colon => {
            self.build_token(container, token.token.as_str().chars().next().unwrap());
          }
          crate::tokens::Token::Null
          | crate::tokens::Token::String(_)
          | crate::tokens::Token::Word(_)
          | crate::tokens::Token::Boolean(_)
          | crate::tokens::Token::Number(_) => unreachable!(
            "programming error parsing cst {:?} scanning {} to {}",
            token.token, from, to
          ),
          crate::tokens::Token::CommentLine(_) | crate::tokens::Token::CommentBlock(_) => {
            container
              .raw_append_child(CstComment::new(self.text[token.range.start..token.range.end].to_string()).into());
          }
        }
        last_from = token.range.end;
      } else {
        break;
      }
    }

    if last_from < to {
      self.build_whitespace(container, &self.text[last_from..to]);
    }
  }

  fn build_value(&mut self, container: &CstContainerNode, ast_value: ast::Value<'a>) {
    let mut stack = Vec::new();
    if let Some(frame) = self.append_value(container, ast_value) {
      stack.push(frame);
    }

    while let Some(frame) = stack.last_mut() {
      let next_frame = match frame {
        BuildFrame::Object {
          container,
          properties,
          last_range_end,
          end,
        } => {
          if let Some(prop) = properties.next() {
            self.scan_from_to(container, *last_range_end, prop.range.start);
            *last_range_end = prop.range.end;
            self.append_object_prop(container, prop)
          } else {
            self.scan_from_to(container, *last_range_end, *end);
            stack.pop();
            continue;
          }
        }
        BuildFrame::Array {
          container,
          elements,
          last_range_end,
          end,
        } => {
          if let Some(element) = elements.next() {
            let element_range = element.range();
            self.scan_from_to(container, *last_range_end, element_range.start);
            *last_range_end = element_range.end;
            self.append_value(container, element)
          } else {
            self.scan_from_to(container, *last_range_end, *end);
            stack.pop();
            continue;
          }
        }
      };

      if let Some(next_frame) = next_frame {
        stack.push(next_frame);
      }
    }
  }

  fn append_value(&self, container: &CstContainerNode, ast_value: ast::Value<'a>) -> Option<BuildFrame<'a>> {
    match ast_value {
      ast::Value::StringLit(string_lit) => {
        self.build_string_lit(container, string_lit);
        None
      }
      ast::Value::NumberLit(number_lit) => {
        container.raw_append_child(CstNumberLit::new(number_lit.value.to_string()).into());
        None
      }
      ast::Value::BooleanLit(boolean_lit) => {
        container.raw_append_child(CstBooleanLit::new(boolean_lit.value).into());
        None
      }
      ast::Value::Object(object) => {
        let object_container = CstContainerNode::Object(CstObject::new_no_tokens());
        container.raw_append_child(object_container.clone().into());
        Some(BuildFrame::Object {
          container: object_container,
          properties: object.properties.into_iter(),
          last_range_end: object.range.start,
          end: object.range.end,
        })
      }
      ast::Value::Array(array) => {
        let array_container = CstContainerNode::Array(CstArray::new_no_tokens());
        container.raw_append_child(array_container.clone().into());
        Some(BuildFrame::Array {
          container: array_container,
          elements: array.elements.into_iter(),
          last_range_end: array.range.start,
          end: array.range.end,
        })
      }
      ast::Value::NullKeyword(_) => {
        container.raw_append_child(CstNullKeyword::new().into());
        None
      }
    }
  }

  fn append_object_prop(&mut self, parent: &CstContainerNode, prop: ast::ObjectProp<'a>) -> Option<BuildFrame<'a>> {
    let container = CstContainerNode::ObjectProp(CstObjectProp::new());
    parent.raw_append_child(CstNode::Container(container.clone()));

    let name_range = prop.name.range();
    let value_range = prop.value.range();
    match prop.name {
      ast::ObjectPropName::String(string_lit) => {
        self.build_string_lit(&container, string_lit);
      }
      ast::ObjectPropName::Word(word_lit) => {
        container.raw_append_child(CstWordLit::new(word_lit.value.to_string()).into());
      }
    }

    self.scan_from_to(&container, name_range.end, value_range.start);
    self.append_value(&container, prop.value)
  }

  fn build_token(&self, container: &CstContainerNode, value: char) {
    container.raw_append_child(CstToken::new(value).into());
  }

  fn build_whitespace(&self, container: &CstContainerNode, value: &str) {
    if value.is_empty() {
      return;
    }

    let mut last_found_index = 0;
    let mut chars = value.char_indices().peekable();
    let maybe_add_previous_text = |from: usize, to: usize| {
      let text = &value[from..to];
      if !text.is_empty() {
        container.raw_append_child(CstWhitespace::new(text.to_string()).into());
      }
    };
    while let Some((i, c)) = chars.next() {
      if c == '\r' && chars.peek().map(|(_, c)| *c) == Some('\n') {
        maybe_add_previous_text(last_found_index, i);
        container.raw_append_child(CstNewline::new(CstNewlineKind::CarriageReturnLineFeed).into());
        last_found_index = i + 2;
        chars.next(); // move past the \n
      } else if c == '\r' {
        maybe_add_previous_text(last_found_index, i);
        container.raw_append_child(CstNewline::new(CstNewlineKind::CarriageReturn).into());
        last_found_index = i + 1;
      } else if c == '\n' {
        maybe_add_previous_text(last_found_index, i);
        container.raw_append_child(CstNewline::new(CstNewlineKind::LineFeed).into());
        last_found_index = i + 1;
      }
    }

    maybe_add_previous_text(last_found_index, value.len());
  }

  fn build_string_lit(&self, container: &CstContainerNode, lit: ast::StringLit<'_>) {
    container.raw_append_child(CstStringLit::new(self.text[lit.range.start..lit.range.end].to_string()).into());
  }
}

enum BuildFrame<'a> {
  Object {
    container: CstContainerNode,
    properties: std::vec::IntoIter<ast::ObjectProp<'a>>,
    last_range_end: usize,
    end: usize,
  },
  Array {
    container: CstContainerNode,
    elements: std::vec::IntoIter<ast::Value<'a>>,
    last_range_end: usize,
    end: usize,
  },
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
    self.options.header_rule = Some(Box::new(blank_line_header_rule));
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
    self.options.header_rule = Some(Box::new(move |element, comments| match element.as_object_prop() {
      Some(prop) => rule(&prop, comments),
      None => 0,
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
    let object = self.object.clone().into();
    sort_comma_separated_children(&object, self.options, |groups| {
      groups.sort_by(|left, right| {
        match (left.element.as_object_prop(), right.element.as_object_prop()) {
          (Some(left), Some(right)) => compare(&left, &right),
          // an object holds properties, so non-properties only appear if the tree was manipulated;
          // ordering them before properties keeps the comparator transitive and matches `by_key`
          (None, None) => Ordering::Equal,
          (None, Some(_)) => Ordering::Less,
          (Some(_), None) => Ordering::Greater,
        }
      })
    });
  }

  /// Sorts the properties by a key, which is worked out once per property.
  ///
  /// A child that isn't a property, which is only possible if the tree has been manipulated into
  /// holding something else, has no key and sorts above every property. Behaves like
  /// [`PropertySort::by`] in every other respect.
  pub fn by_key<K: Ord>(self, mut key: impl FnMut(&CstObjectProp) -> K) {
    let object = self.object.clone().into();
    sort_comma_separated_children(&object, self.options, |groups| {
      groups.sort_by_cached_key(|group| group.element.as_object_prop().map(|prop| key(&prop)))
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
  pub fn pin_comment_headers(self) -> Self {
    self.pin_comment_headers_with(blank_line_header_rule)
  }

  /// Decides for each element how much of what was written above it is a heading for what follows
  /// rather than part of the element.
  ///
  /// Behaves like [`PropertySort::pin_comment_headers_with`].
  pub fn pin_comment_headers_with(mut self, rule: impl FnMut(&CstNode, &[CstComment]) -> usize + 'a) -> Self {
    self.options.header_rule = Some(Box::new(rule));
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
    let array = self.array.clone().into();
    sort_comma_separated_children(&array, self.options, |groups| {
      groups.sort_by(|left, right| compare(&left.element, &right.element))
    });
  }

  /// Sorts the elements by a key, which is worked out once per element.
  ///
  /// Behaves like [`PropertySort::by_key`].
  pub fn by_key<K: Ord>(self, mut key: impl FnMut(&CstNode) -> K) {
    let array = self.array.clone().into();
    sort_comma_separated_children(&array, self.options, |groups| {
      groups.sort_by_cached_key(|group| key(&group.element))
    });
  }
}

/// Decides how many of the comments written above an element stay where they are when it moves.
type HeaderRule<'a> = Box<dyn FnMut(&CstNode, &[CstComment]) -> usize + 'a>;

/// What a sort does with the trivia it moves past, set through [`PropertySort`] and [`ElementSort`].
#[derive(Default)]
struct SortOptions<'a> {
  header_rule: Option<HeaderRule<'a>>,
  within_groups: bool,
}

impl SortOptions<'_> {
  /// How many of `comments` stay where they were written rather than travelling with `element`.
  fn pinned_comment_count(&mut self, element: &CstNode, comments: &[CstComment]) -> usize {
    match &mut self.header_rule {
      Some(rule) => rule(element, comments),
      None => 0,
    }
  }
}

/// The rule [`PropertySort::pin_comment_headers`] and [`ElementSort::pin_comment_headers`] use: a
/// comment with a blank line above it heads what follows rather than describing the first of them.
fn blank_line_header_rule(element: &CstNode, comments: &[CstComment]) -> usize {
  if element.has_blank_line_before() {
    comments.len()
  } else {
    0
  }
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
  container: &CstContainerNode,
  mut options: SortOptions<'_>,
  mut sort: impl FnMut(&mut [SortableGroup]),
) {
  let children = container.children();
  // the surrounding tokens are what the elements sit between, so there's nothing to sort without them
  if !has_surrounding_tokens(container, &children) {
    return;
  }
  let region = &children[1..children.len() - 1];

  // Split the region into the groups that move and the separators that stay put. Each group is
  // preceded by exactly one separator, so the two line up.
  let mut separators: Vec<Separator> = Vec::new();
  let mut groups: Vec<SortableGroup> = Vec::new();
  let mut index = 0;
  let tail = loop {
    let run_start = index;
    while index < region.len() && !is_sortable_element(&region[index]) {
      index += 1;
    }
    if index == region.len() {
      // what follows the last element belongs to no element and stays where it is
      break run_start..region.len();
    }
    let run = run_start..index;
    let starts_group = has_blank_line(region[run.clone()].iter().cloned());
    let (separator, leading) = split_separator(region, run, &region[index], starts_group, &mut options);
    let original_indent = separator.indent.clone();
    separators.push(separator);
    let trailing = index + 1..trailing_run_end(region, index + 1);
    groups.push(SortableGroup {
      index: groups.len(),
      starts_group,
      leading_lines: leading.lines,
      original_indent,
      inline_leading: leading.inline,
      element: region[index].clone(),
      comma: region[trailing.clone()]
        .iter()
        .position(|n| n.is_comma())
        .map(|at| trailing.start + at),
      trailing: trailing.clone(),
    });
    index = trailing.end;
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
  // Changing the container while the sort runs would leave the ranges worked out above pointing
  // at children that have moved, so writing them back would undo the change and detach whatever
  // the caller is holding. A child that was removed or replaced no longer answers to its slot.
  let unchanged = container.children().len() == children.len()
    && children
      .iter()
      .enumerate()
      .all(|(index, child)| child.parent_info().map(|info| info.child_index) == Some(index));
  if !unchanged {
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
    first_leading.start += leading_blank_line_len(&region[first_leading.clone()]);
  }

  let newline_kind = container
    .root_node()
    .map(|root| root.newline_kind())
    .unwrap_or(CstNewlineKind::LineFeed);
  let last_index = groups.len() - 1;
  let mut new_children = Vec::with_capacity(children.len());
  new_children.push(children[0].clone());
  for (position, (separator, group)) in separators.into_iter().zip(groups).enumerate() {
    if !separator.starts_line && !group.leading_lines.is_empty() {
      // an inline slot cannot hold full-line leading trivia on the previous line, so break onto a
      // new line and copy the element's own line indentation as fresh whitespace nodes (the
      // original nodes belong to the element's original slot separator)
      new_children.push(CstNewline::new(newline_kind).into());
      new_children.extend_from_slice(&region[group.leading_lines]);
      for node in &region[group.original_indent] {
        if let CstNode::Leaf(CstLeafNode::Whitespace(ws)) = node {
          let value = ws.value();
          if !value.is_empty() {
            new_children.push(CstWhitespace::new(value).into());
          }
        }
      }
    } else {
      new_children.extend_from_slice(&region[separator.before]);
      new_children.extend_from_slice(&region[group.leading_lines]);
      new_children.extend_from_slice(&region[separator.indent]);
    }
    new_children.extend_from_slice(&region[group.inline_leading]);
    new_children.push(group.element);
    let wants_comma = position < last_index || ends_with_comma;
    push_trailing(&mut new_children, region, group.trailing, group.comma, wants_comma);
  }
  new_children.extend_from_slice(&region[tail]);
  new_children.push(children[children.len() - 1].clone());
  restore_line_comment_line_ends(&mut new_children, newline_kind);
  container.raw_set_children(new_children);
}

/// Whether the node is something an object or array holds rather than the punctuation and trivia
/// written around it.
fn is_sortable_element(node: &CstNode) -> bool {
  !node.is_trivia() && !node.is_token()
}

/// How much of the start of a run is blank lines, counting a line of nothing but whitespace as one.
///
/// Stops at the first line holding anything, so the indentation in front of a comment is left for
/// the comment rather than counted as a blank line of its own.
fn leading_blank_line_len(run: &[CstNode]) -> usize {
  let mut len = 0;
  let mut index = 0;
  while index < run.len() {
    let mut end = index;
    while end < run.len() && run[end].is_whitespace() {
      end += 1;
    }
    if end < run.len() && run[end].is_newline() {
      index = end + 1;
      len = index;
    } else {
      break;
    }
  }
  len
}

/// Whether a run of trivia leaves a line empty, which is what marks a group boundary and what
/// tells a comment heading a group from one describing the element beneath it.
///
/// Reads the same either way round, so the run may be walked forwards or backwards.
fn has_blank_line(run: impl IntoIterator<Item = CstNode>) -> bool {
  let mut ended_a_line = false;
  for node in run {
    if node.is_newline() {
      if ended_a_line {
        return true;
      }
      ended_a_line = true;
    } else if !node.is_whitespace() {
      ended_a_line = false;
    }
  }
  false
}

/// Splits what was written between two elements into the separator, which stays where it is, and
/// the trivia belonging to the element that follows.
///
/// The separator is the line break that ended the previous element's line together with the
/// indentation under it, or on a single line the whitespace between the two elements. Both
/// position whatever comes next, so they belong to the slot rather than to either element. What
/// sits between them came with the element that follows and travels with it, except for however
/// much of it the sort's header rule says was written as a header for what comes next.
fn split_separator(
  region: &[CstNode],
  run: Range<usize>,
  element: &CstNode,
  starts_group: bool,
  options: &mut SortOptions<'_>,
) -> (Separator, LeadingTrivia) {
  let nodes = &region[run.clone()];
  let Some(first_newline) = nodes.iter().position(|n| n.is_newline()) else {
    // nothing indents anything on a single line, so all that is here is the space between the two
    let before = nodes.iter().take_while(|n| n.is_whitespace()).count();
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
    .rposition(|n| n.is_newline())
    .expect("at least one newline exists");
  let own_line_start = last_newline + 1;
  let above_lines = &nodes[first_newline + 1..own_line_start];
  let header_len = if starts_group && options.within_groups {
    // the blank line and whatever was written under it are the boundary between two groups, and a
    // boundary is not something an element sorts past, so none of it travels
    above_lines.len()
  } else {
    header_len(above_lines, element, options)
  };
  let leading_start = first_newline + 1 + header_len;
  let indent_len = nodes[own_line_start..].iter().take_while(|n| n.is_whitespace()).count();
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
fn header_len(leading: &[CstNode], element: &CstNode, options: &mut SortOptions<'_>) -> usize {
  // the common sort sets no rule at all, and then nothing above an element ever stays
  if options.header_rule.is_none() {
    return 0;
  }
  let comments = leading
    .iter()
    .filter_map(|node| match node {
      CstNode::Leaf(CstLeafNode::Comment(comment)) => Some(comment.clone()),
      _ => None,
    })
    .collect::<Vec<_>>();
  let pinned = options.pinned_comment_count(element, &comments);
  if pinned >= comments.len() {
    return leading.len();
  }
  // A blank line is how the container was laid out rather than something written with the element,
  // so it stays put whenever the caller is deciding what travels, even when no comment does.
  let blank_lines = leading_blank_line_len(leading);
  if pinned == 0 {
    return blank_lines;
  }
  let first_travelling = leading
    .iter()
    .enumerate()
    .filter(|(_, node)| node.is_comment())
    .map(|(index, _)| index)
    .nth(pinned)
    .expect("a comment past the pinned ones, since fewer were pinned than there are");
  // back up to the start of that comment's line, so that a header never ends part way along one
  // and leaves what follows glued to it
  let mut split = first_travelling;
  while split > 0 && !leading[split - 1].is_newline() {
    split -= 1;
  }
  split.max(blank_lines)
}

/// The end of the run after an element that was written with it: whatever separates the element
/// from its comma, the comma itself, and any comment written after that on the same line.
///
/// The comma comes along wherever the author put it, including on a later line, so that it can
/// never be mistaken for something belonging to the element that follows.
fn trailing_run_end(region: &[CstNode], start: usize) -> usize {
  let mut end = start;
  for (index, node) in region.iter().enumerate().skip(start) {
    if is_sortable_element(node) {
      break;
    } else if node.is_comma() {
      end = index + 1;
      break;
    }
  }
  // a comment after that was written with the element too, but only when nothing else shares its line
  if rest_of_line_is_trivia(region, end) {
    for (index, node) in region.iter().enumerate().skip(end) {
      if node.is_newline() {
        break;
      } else if is_multiline_comment(node) {
        // a multiline block comment ends on a later line, so it belongs to this element only if
        // nothing non-trivia shares its closing line
        if rest_of_line_is_trivia(region, index + 1) {
          end = index + 1;
        } else {
          break;
        }
      } else if node.is_comment() {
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
fn rest_of_line_is_trivia(region: &[CstNode], start: usize) -> bool {
  for node in &region[start..] {
    if node.is_newline() || is_multiline_comment(node) {
      return true;
    }
    if !node.is_whitespace() && !node.is_comment() {
      return false;
    }
  }
  true
}

/// Writes out what followed the element, with its comma added or dropped to suit its new position.
fn push_trailing(
  out: &mut Vec<CstNode>,
  region: &[CstNode],
  trailing: Range<usize>,
  comma: Option<usize>,
  wants_comma: bool,
) {
  match comma {
    Some(comma) if !wants_comma => {
      let has_after = comma + 1 < trailing.end;
      let mut ws_before_start = comma;
      while ws_before_start > trailing.start && region[ws_before_start - 1].is_whitespace() {
        ws_before_start -= 1;
      }
      let mut ws_after_end = comma + 1;
      while ws_after_end < trailing.end && region[ws_after_end].is_whitespace() {
        ws_after_end += 1;
      }
      let after_newline = ws_before_start > trailing.start && region[ws_before_start - 1].is_newline();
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
      out.push(CstToken::new(',').into());
      out.extend_from_slice(&region[trailing]);
    }
    _ => out.extend_from_slice(&region[trailing]),
  }
}

/// Puts back the line break a line comment needs in order to end where it did.
///
/// A line comment runs to the end of its line, so moving one can leave it in front of what used to
/// come earlier, commenting out the next element or the closing token.
fn restore_line_comment_line_ends(children: &mut Vec<CstNode>, newline_kind: CstNewlineKind) {
  let mut insert_after = Vec::new();
  let mut next_is_non_newline = false;
  for (index, node) in children.iter().enumerate().rev() {
    if is_line_comment(node) && next_is_non_newline {
      insert_after.push(index);
    }
    if node.is_newline() {
      next_is_non_newline = false;
    } else if !node.is_whitespace() {
      next_is_non_newline = true;
    }
  }
  if insert_after.is_empty() {
    return;
  }

  let mut rebuilt = Vec::with_capacity(children.len() + insert_after.len());
  let mut next_insert = insert_after.pop();
  for (index, node) in children.drain(..).enumerate() {
    rebuilt.push(node);
    if next_insert == Some(index) {
      rebuilt.push(CstNewline::new(newline_kind).into());
      next_insert = insert_after.pop();
    }
  }
  *children = rebuilt;
}

fn is_line_comment(node: &CstNode) -> bool {
  matches!(node, CstNode::Leaf(CstLeafNode::Comment(comment)) if comment.is_line_comment())
}

fn comment_has_newline(comment: &CstComment) -> bool {
  comment.0.borrow().value.contains(['\n', '\r'])
}

fn is_multiline_comment(node: &CstNode) -> bool {
  matches!(
    node,
    CstNode::Leaf(CstLeafNode::Comment(comment)) if comment_has_newline(comment)
  )
}

fn remove_comma_separated(node: CstNode) {
  fn first_non_trivia_same_line(start: &CstNode) -> Option<CstNode> {
    for sibling in start.next_siblings() {
      if sibling.is_newline() {
        return None;
      } else if !sibling.is_trivia() {
        return Some(sibling);
      }
    }

    None
  }

  let parent = node.parent();
  let trailing_comma = node.trailing_comma();
  let closing_token = parent
    .as_ref()
    .and_then(container_delimiter_tokens)
    .map(|(_, close)| close);
  let is_in_array_or_obj = closing_token.is_some();
  let has_next_element = is_in_array_or_obj
    && node
      .next_siblings()
      .find(|n| !n.is_trivia() && !n.is_comma())
      .is_some_and(|n| n.token_char() != closing_token);
  let comma_on_same_line = trailing_comma.is_none()
    || !node
      .next_siblings()
      .take_while(|n| !n.is_comma())
      .any(|n| n.is_newline());
  let after_node = trailing_comma
    .as_ref()
    .map(|c| CstNode::from(c.clone()))
    .unwrap_or_else(|| node.clone());
  let next_same_line = first_non_trivia_same_line(&after_node);
  let next_same_line_is_close =
    is_in_array_or_obj && next_same_line.as_ref().is_some_and(|n| n.token_char() == closing_token);
  let next_same_line_is_element = next_same_line.is_some() && !next_same_line_is_close;

  let mut prev_trivia = Vec::new();
  let mut prev_boundary = None;
  for previous in node.previous_siblings() {
    if previous.is_trivia()
      && !previous.is_newline()
      && !matches!(&previous, CstNode::Leaf(CstLeafNode::Comment(c)) if comment_has_newline(c))
    {
      prev_trivia.push(previous);
    } else {
      prev_boundary = Some(previous);
      break;
    }
  }
  let starts_own_line = match &prev_boundary {
    Some(boundary) => boundary.is_newline(),
    None => matches!(parent, Some(CstContainerNode::Root(_))),
  };
  let preserve_leading_indent = starts_own_line && comma_on_same_line && next_same_line_is_element;

  let keep_separator_before_node = is_in_array_or_obj
    && !preserve_leading_indent
    && prev_boundary.as_ref().is_some_and(|n| !n.is_trivia() && !n.is_token())
    && after_node
      .next_sibling()
      .is_some_and(|n| !n.is_trivia() && !n.is_token());

  if preserve_leading_indent || keep_separator_before_node {
    while prev_trivia.last().is_some_and(|n| n.is_whitespace()) {
      prev_trivia.pop();
    }
  }
  for previous in prev_trivia {
    previous.remove_raw();
  }

  let mut found_newline = false;

  // remove up to the trailing comma
  if trailing_comma.is_some() {
    let mut next_siblings = node.next_siblings();
    for next in next_siblings.by_ref() {
      let is_comma = next.is_comma();
      if next.is_newline() {
        found_newline = true;
      }
      next.remove_raw();
      if is_comma {
        break;
      }
    }
  } else if is_in_array_or_obj && !has_next_element {
    for previous in node.previous_siblings() {
      if previous.is_comma() {
        previous.remove();
        break;
      } else if !previous.is_trivia() {
        break;
      }
    }
  }

  if preserve_leading_indent {
    while let Some(next) = node.next_sibling()
      && next.is_whitespace()
    {
      next.remove_raw();
    }
  } else if !found_newline && !next_same_line_is_element {
    // remove owned trailing trivia on the line, and the newline only when the node started its own line
    let mut next_siblings = node.next_siblings().peekable();
    while let Some(sibling) = next_siblings.next() {
      if sibling.is_trivia() {
        if sibling.is_newline() {
          if starts_own_line {
            sibling.remove_raw();
          }
          break;
        } else if sibling.is_whitespace() && next_siblings.peek().is_some_and(|n| !n.is_trivia()) {
          break;
        }
        sibling.remove_raw();
      } else {
        break;
      }
    }
  }

  // prevent adjacent comma-less elements or properties from fusing into one token
  if is_in_array_or_obj
    && node.previous_sibling().is_some_and(|n| !n.is_trivia() && !n.is_token())
    && node.next_sibling().is_some_and(|n| !n.is_trivia() && !n.is_token())
    && let Some(parent) = &parent
  {
    let mut index = node.child_index();
    parent.raw_insert_child(Some(&mut index), CstWhitespace::new(" ".to_string()).into());
  }

  node.remove_raw();

  if let Some(parent) = parent {
    match parent {
      CstContainerNode::Root(n) => {
        if n.children().iter().all(|c| c.is_whitespace() || c.is_newline()) {
          n.clear_children();
        }
      }
      CstContainerNode::Object(_) | CstContainerNode::Array(_) => {
        let children = parent.children();
        if children.len() > 2
          && has_surrounding_tokens(&parent, &children)
          && children[1..children.len() - 1]
            .iter()
            .all(|c| c.is_whitespace() || c.is_newline())
        {
          parent.raw_set_children(vec![children[0].clone(), children[children.len() - 1].clone()]);
        }
      }
      CstContainerNode::ObjectProp(_) => {}
    }
  }
}

fn indent_text(node: &CstNode) -> Option<String> {
  indent_text_from_siblings(node.previous_siblings(), node.parent().is_none_or(|p| p.is_root()))
}

fn indent_text_from_siblings(
  previous_siblings: impl Iterator<Item = CstNode>,
  allow_start_of_file: bool,
) -> Option<String> {
  let mut last_whitespace: Option<String> = None;
  for previous_sibling in previous_siblings {
    match previous_sibling {
      CstNode::Container(_) => return None,
      CstNode::Leaf(leaf) => match leaf {
        CstLeafNode::Newline(_) => {
          return last_whitespace.filter(|s| !s.is_empty());
        }
        CstLeafNode::Whitespace(whitespace) => {
          last_whitespace = match last_whitespace {
            Some(last_whitespace) => Some(format!("{}{}", whitespace.value(), last_whitespace)),
            None => Some(whitespace.value()),
          };
        }
        CstLeafNode::Comment(_) => {
          last_whitespace = None;
        }
        _ => return None,
      },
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
    Some(trimmed.to_string())
  }
}

fn uses_trailing_commas(node: CstNode) -> bool {
  fn container_uses_trailing_commas(node: &CstContainerNode) -> Option<bool> {
    let last_element: CstNode = match node {
      CstContainerNode::Object(object) => object.properties().pop()?.into(),
      CstContainerNode::Array(array) => array.elements().pop()?,
      CstContainerNode::Root(_) | CstContainerNode::ObjectProp(_) => return None,
    };
    if last_element.trailing_comma().is_some() {
      Some(true)
    } else if node.children().iter().any(|c| c.is_newline()) {
      Some(false)
    } else {
      None
    }
  }

  if let CstNode::Container(container) = &node {
    let mut pending_nodes: VecDeque<CstContainerNode> = VecDeque::from([container.clone()]);
    while let Some(current) = pending_nodes.pop_front() {
      if let Some(result) = container_uses_trailing_commas(&current) {
        return result;
      }

      for child in current.children() {
        if let CstNode::Container(child) = child {
          pending_nodes.push_back(child);
        }
      }
    }
  }

  for ancestor in node.ancestors() {
    if let Some(result) = container_uses_trailing_commas(&ancestor) {
      return result;
    }
  }

  false // default to false
}

fn replace_with(node: CstNode, replacement: InsertValue) -> Option<CstNode> {
  let mut child_index = node.child_index();
  let parent = node.parent()?;
  let indents = if parent.is_object_prop() {
    compute_indents(&parent.clone().into())
  } else {
    compute_indents(&node)
  };
  let style_info = StyleInfo {
    newline_kind: parent.root_node().map(|r| r.newline_kind()).unwrap_or_default(),
    uses_trailing_commas: uses_trailing_commas(node),
  };
  parent.remove_child_set_no_parent(child_index);
  parent.raw_insert_value_with_internal_indent(Some(&mut child_index), replacement, &style_info, &indents);
  parent.child_at_index(child_index - 1)
}

enum InsertValue<'a> {
  Value(CstInputValue),
  Property(&'a str, CstInputValue),
}

fn insert_or_append_to_container(
  container: &CstContainerNode,
  elements: Vec<CstNode>,
  index: Option<usize>,
  value: InsertValue,
  uses_trailing_commas: bool,
) -> CstNode {
  fn has_separating_newline(siblings: impl Iterator<Item = CstNode>) -> bool {
    for sibling in siblings {
      if sibling.is_newline() {
        return true;
      } else if sibling.is_trivia() {
        continue;
      } else {
        break;
      }
    }
    false
  }

  fn trailing_owned_comment_end(anchor: &CstNode) -> usize {
    let mut current = anchor.clone();
    while let Some(last) = current.trailing_comments_same_line().last() {
      let multiline = comment_has_newline(&last);
      current = last.into();
      if !multiline {
        break;
      }
    }
    current.child_index() + 1
  }

  trim_inner_start_and_end_blanklines(container);

  let children = container.children();
  let index = index.unwrap_or(elements.len());
  let index = std::cmp::min(index, elements.len());
  let next_node = elements.get(index);
  let previous_node = if index == 0 { None } else { elements.get(index - 1) };
  let style_info = StyleInfo {
    newline_kind: container.root_node().map(|r| r.newline_kind()).unwrap_or_default(),
    uses_trailing_commas,
  };
  let indents = compute_indents(&container.clone().into());
  let child_indents = elements
    .first()
    .map(compute_indents)
    .unwrap_or_else(|| indents.indent());
  let has_newline = children.iter().any(|child| child.is_newline());
  let force_multiline = has_newline
    || match &value {
      InsertValue::Value(v) => v.force_multiline(),
      InsertValue::Property(..) => true,
    };
  let mut insert_index: usize;
  let inserted_node: CstNode;
  if let Some(previous_node) = previous_node {
    if previous_node.trailing_comma().is_none() {
      let mut index = previous_node.child_index() + 1;
      container.raw_insert_child(Some(&mut index), CstToken::new(',').into());
    }

    let trailing_comma: CstNode = previous_node.trailing_comma().unwrap().into();
    insert_index = trailing_owned_comment_end(&trailing_comma);
    if force_multiline {
      container.raw_insert_children(
        Some(&mut insert_index),
        newline_and_indent(style_info.newline_kind, &child_indents.current_indent),
      );
      container.raw_insert_value_with_internal_indent(Some(&mut insert_index), value, &style_info, &child_indents);
      inserted_node = container.child_at_index(insert_index - 1).unwrap();
    } else {
      container.raw_insert_child(Some(&mut insert_index), CstWhitespace::new(" ".to_string()).into());
      container.raw_insert_value_with_internal_indent(Some(&mut insert_index), value, &style_info, &child_indents);
      inserted_node = container.child_at_index(insert_index - 1).unwrap();
    }
  } else {
    let delimiters = container_delimiter_tokens(container);
    insert_index = if elements.is_empty() {
      let has_close = delimiters.is_some_and(|(_, close)| children.last().and_then(|c| c.token_char()) == Some(close));
      if has_close {
        children
          .iter()
          .rev()
          .skip(1)
          .take_while(|t| t.is_whitespace() || t.is_newline())
          .last()
          .or_else(|| children.last())
          .map(|n| n.child_index())
          .unwrap_or(0)
      } else {
        children
          .iter()
          .rev()
          .take_while(|t| t.is_whitespace() || t.is_newline())
          .last()
          .map(|n| n.child_index())
          .unwrap_or(children.len())
      }
    } else if delimiters.is_some_and(|(open, _)| children.first().and_then(|c| c.token_char()) == Some(open)) {
      trailing_owned_comment_end(&children[0])
    } else {
      0
    };
    if force_multiline {
      container.raw_insert_children(
        Some(&mut insert_index),
        newline_and_indent(style_info.newline_kind, &child_indents.current_indent),
      );
      container.raw_insert_value_with_internal_indent(Some(&mut insert_index), value, &style_info, &child_indents);
      inserted_node = container.child_at_index(insert_index - 1).unwrap();
    } else {
      container.raw_insert_value_with_internal_indent(Some(&mut insert_index), value, &style_info, &child_indents);
      inserted_node = container.child_at_index(insert_index - 1).unwrap();
    }
  }

  if next_node.is_some() {
    container.raw_insert_children(Some(&mut insert_index), vec![CstToken::new(',').into()]);

    if force_multiline {
      let comma_token = container.child_at_index(insert_index - 1).unwrap();
      if !has_separating_newline(comma_token.next_siblings()) {
        while let Some(next) = container.child_at_index(insert_index)
          && next.is_whitespace()
        {
          next.remove_raw();
        }
        container.raw_insert_children(
          Some(&mut insert_index),
          newline_and_indent(style_info.newline_kind, &child_indents.current_indent),
        );
      }
    } else if !container
      .child_at_index(insert_index)
      .is_some_and(|n| n.is_whitespace())
    {
      container.raw_insert_child(Some(&mut insert_index), CstWhitespace::new(" ".to_string()).into());
    }
  } else {
    if style_info.uses_trailing_commas && force_multiline {
      container.raw_insert_children(Some(&mut insert_index), vec![CstToken::new(',').into()]);
    }
    if elements.is_empty() && force_multiline {
      while let Some(next) = container.child_at_index(insert_index)
        && next.is_whitespace()
      {
        next.remove_raw();
      }
      if !has_separating_newline(container.child_at_index(insert_index - 1).unwrap().next_siblings()) {
        container.raw_insert_children(
          Some(&mut insert_index),
          newline_and_indent(style_info.newline_kind, &indents.current_indent),
        );
      }
    }
  }

  inserted_node
}

fn fmt_container_inner(root: &Rc<RefCell<CstChildrenInner>>, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
  let mut stack = vec![(Rc::clone(root), 0usize)];
  while let Some((container, index)) = stack.last_mut() {
    let next_container = {
      let borrowed = container.borrow();
      let children = &borrowed.value;
      let mut next = None;
      while *index < children.len() {
        let child = &children[*index];
        *index += 1;
        match child {
          CstNode::Leaf(leaf) => leaf.fmt(f)?,
          CstNode::Container(child_container) => {
            next = Some(Rc::clone(child_container.inner()));
            break;
          }
        }
      }
      next
    };
    if let Some(child_inner) = next_container {
      stack.push((child_inner, 0));
    } else {
      stack.pop();
    }
  }
  Ok(())
}

#[cfg(feature = "serde_json")]
fn cst_node_to_serde_value(node: CstNode) -> Option<serde_json::Value> {
  enum SerdeFrame {
    Object {
      map: serde_json::map::Map<String, serde_json::Value>,
      properties: std::vec::IntoIter<CstObjectProp>,
      pending_key: Option<String>,
    },
    Array {
      elements: Vec<serde_json::Value>,
      remaining: std::vec::IntoIter<CstNode>,
    },
  }

  fn resolve_node(mut node: CstNode) -> Option<Result<serde_json::Value, SerdeFrame>> {
    loop {
      match node {
        CstNode::Leaf(leaf) => return leaf.to_serde_value().map(Ok),
        CstNode::Container(CstContainerNode::Root(root)) => node = root.value()?,
        CstNode::Container(CstContainerNode::ObjectProp(prop)) => node = prop.value()?,
        CstNode::Container(CstContainerNode::Object(obj)) => {
          return Some(Err(SerdeFrame::Object {
            map: serde_json::map::Map::new(),
            properties: obj.properties().into_iter(),
            pending_key: None,
          }));
        }
        CstNode::Container(CstContainerNode::Array(arr)) => {
          let remaining = arr.elements();
          let capacity = remaining.len();
          return Some(Err(SerdeFrame::Array {
            elements: Vec::with_capacity(capacity),
            remaining: remaining.into_iter(),
          }));
        }
      }
    }
  }

  let mut stack = Vec::new();
  let mut completed: Option<Option<serde_json::Value>> = match resolve_node(node) {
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
        properties,
        pending_key,
      } => {
        let mut next_frame = None;
        for prop in properties.by_ref() {
          let Some(name) = prop.decoded_name() else {
            continue;
          };
          let Some(value_node) = prop.value() else {
            continue;
          };
          match resolve_node(value_node) {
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
      SerdeFrame::Array { elements, remaining } => {
        let mut next_frame = None;
        let mut failed = false;
        for elem in remaining.by_ref() {
          match resolve_node(elem) {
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

fn set_trailing_commas(mode: TrailingCommaMode, container: CstContainerNode) {
  let mut stack = vec![container];
  while let Some(parent) = stack.pop() {
    let elems_or_props: Vec<CstNode> = match &parent {
      CstContainerNode::Object(object) => object.properties().into_iter().map(Into::into).collect(),
      CstContainerNode::Array(array) => array.elements(),
      CstContainerNode::Root(_) | CstContainerNode::ObjectProp(_) => continue,
    };

    // handle last element
    if let Some(last) = elems_or_props.last() {
      let should_have_trailing_comma = match mode {
        TrailingCommaMode::Never => false,
        TrailingCommaMode::IfMultiline => parent.children().iter().any(|c| c.is_newline()),
      };
      if should_have_trailing_comma {
        if last.trailing_comma().is_none() {
          let mut insert_index = last.child_index() + 1;
          parent.raw_insert_child(Some(&mut insert_index), CstToken::new(',').into());
        }
      } else if let Some(trailing_comma) = last.trailing_comma() {
        trailing_comma.remove();
      }
    }

    // handle children
    for element in elems_or_props.into_iter().rev() {
      let maybe_prop_value = element.as_object_prop().and_then(|p| p.value());
      if let CstNode::Container(child @ (CstContainerNode::Array(_) | CstContainerNode::Object(_))) =
        maybe_prop_value.unwrap_or(element)
      {
        stack.push(child);
      }
    }
  }
}

fn trim_inner_start_and_end_blanklines(node: &CstContainerNode) {
  let children = node.children();
  if !has_surrounding_tokens(node, &children) {
    return;
  }

  let inner_end = children.len() - 1;
  let mut i = 1;

  // scan forward past the first newline, then mark immediately following blank lines
  let mut front_remove = 0..0;
  while i < inner_end && children[i].is_whitespace() {
    i += 1;
  }
  if i < inner_end {
    if children[i].is_newline() {
      i += 1;
      let start = i;
      let mut end = i;
      while i < inner_end {
        if children[i].is_whitespace() {
          i += 1;
        } else if children[i].is_newline() {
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
  while j > i && children[j - 1].is_whitespace() {
    j -= 1;
  }
  if j > i && children[j - 1].is_newline() {
    j -= 1;
    let end = j;
    let mut start = j;
    while j > i {
      if children[j - 1].is_whitespace() {
        j -= 1;
      } else if children[j - 1].is_newline() {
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

  let mut new_children = Vec::with_capacity(children.len() - front_remove.len() - back_remove.len());
  for (index, child) in children.into_iter().enumerate() {
    if !front_remove.contains(&index) && !back_remove.contains(&index) {
      new_children.push(child);
    }
  }
  node.raw_set_children(new_children);
}

fn ensure_multiline(container: &CstContainerNode) -> bool {
  let children = container.children();
  if !has_surrounding_tokens(container, &children) || children.iter().any(|c| c.is_newline()) {
    return false;
  }

  let indents = compute_indents(&container.clone().into());
  let child_indents = indents.indent();
  let newline_kind = container
    .root_node()
    .map(|r| r.newline_kind())
    .unwrap_or(CstNewlineKind::LineFeed);

  let mut new_children = Vec::with_capacity(children.len() * 2 + 2);
  let mut iter = children.into_iter();
  let (Some(open), Some(close)) = (iter.next(), iter.next_back()) else {
    return false;
  };
  new_children.push(open);

  // insert a newline at the start of every part
  while let Some(child) = iter.next() {
    if child.is_whitespace() {
      continue;
    }

    new_children.push(CstNewline::new(newline_kind).into());
    if !child_indents.current_indent.is_empty() {
      new_children.push(CstWhitespace::new(child_indents.current_indent.clone()).into());
    }
    new_children.push(child);

    // consume the next tokens until the next comma
    let mut trailing_whitespace = Vec::new();
    for next_child in iter.by_ref() {
      if next_child.is_whitespace() {
        trailing_whitespace.push(next_child);
      } else {
        new_children.append(&mut trailing_whitespace);
        let is_comma = next_child.token_char() == Some(',');
        new_children.push(next_child);
        if is_comma {
          break;
        }
      }
    }
  }

  // insert the last newline
  new_children.push(CstNewline::new(newline_kind).into());
  if !indents.current_indent.is_empty() {
    new_children.push(CstWhitespace::new(indents.current_indent).into());
  }
  new_children.push(close);

  container.raw_set_children(new_children);
  true
}

/// Whether an object or array starts and ends with its opening and closing delimiter tokens.
fn has_surrounding_tokens(container: &CstContainerNode, children: &[CstNode]) -> bool {
  let Some((open, close)) = container_delimiter_tokens(container) else {
    return false;
  };
  children.len() >= 2
    && children.first().and_then(|c| c.token_char()) == Some(open)
    && children.last().and_then(|c| c.token_char()) == Some(close)
}

fn container_delimiter_tokens(container: &CstContainerNode) -> Option<(char, char)> {
  match container {
    CstContainerNode::Object(_) => Some(('{', '}')),
    CstContainerNode::Array(_) => Some(('[', ']')),
    CstContainerNode::Root(_) | CstContainerNode::ObjectProp(_) => None,
  }
}

#[derive(Debug)]
struct Indents {
  current_indent: String,
  single_indent: String,
}

impl Indents {
  pub fn indent(&self) -> Indents {
    Indents {
      current_indent: format!("{}{}", self.current_indent, self.single_indent),
      single_indent: self.single_indent.clone(),
    }
  }
}

fn newline_and_indent(newline_kind: CstNewlineKind, indent: &str) -> Vec<CstNode> {
  if indent.is_empty() {
    vec![CstNewline::new(newline_kind).into()]
  } else {
    vec![
      CstNewline::new(newline_kind).into(),
      CstWhitespace::new(indent.to_string()).into(),
    ]
  }
}

fn compute_indents(node: &CstNode) -> Indents {
  let mut indent_level = 0;
  let effective_node_indent = node.indent_text().or_else(|| {
    node
      .parent()
      .filter(|p| p.is_object_prop())
      .and_then(|p| p.indent_text())
  });
  let mut stored_last_indent = effective_node_indent.clone();
  let mut ancestors = node.ancestors().peekable();

  while ancestors.peek().and_then(|p| p.as_object_prop()).is_some() {
    ancestors.next();
  }

  while let Some(ancestor) = ancestors.next() {
    if ancestor.is_root() {
      break;
    }

    if ancestors.peek().and_then(|p| p.as_object_prop()).is_some() {
      continue;
    }

    indent_level += 1;

    if let Some(indent_text) = ancestor.indent_text() {
      match stored_last_indent {
        Some(last_indent) => {
          if let Some(single_indent_text) = last_indent.strip_prefix(&indent_text)
            && !single_indent_text.is_empty()
          {
            return Indents {
              current_indent: format!("{}{}", last_indent, single_indent_text.repeat(indent_level - 1)),
              single_indent: single_indent_text.to_string(),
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

  let root_node = node.root_node();
  let root_indent = root_node
    .as_ref()
    .and_then(|r| r.value())
    .and_then(|v| v.indent_text())
    .unwrap_or_default();

  if indent_level == 1
    && let Some(indent_text) = effective_node_indent
  {
    let single_indent = indent_text
      .strip_prefix(&root_indent)
      .filter(|s| !s.is_empty())
      .map(|s| s.to_string())
      .or_else(|| discover_root_single_indent(root_node.as_ref(), &root_indent))
      .unwrap_or_else(|| "  ".to_string());
    return Indents {
      current_indent: indent_text,
      single_indent,
    };
  }

  // try to discover the single indent level by looking at the root node's children
  if let Some(single_indent) = discover_root_single_indent(root_node.as_ref(), &root_indent) {
    return Indents {
      current_indent: format!("{}{}", root_indent, single_indent.repeat(indent_level)),
      single_indent,
    };
  }

  // assume two space indentation
  let single_indent = "  ";
  Indents {
    current_indent: format!("{}{}", root_indent, single_indent.repeat(indent_level)),
    single_indent: single_indent.to_string(),
  }
}

fn discover_root_single_indent(root_node: Option<&CstRootNode>, root_indent: &str) -> Option<String> {
  let root_node = root_node?;
  if let Some(single_indent) = root_node.single_indent_text() {
    return Some(single_indent);
  }
  // fall back to indented comments in an otherwise empty root container
  let root_value = root_node.value()?;
  for child in root_value.children() {
    if child.is_comment()
      && let Some(child_indent) = child.indent_text()
      && let Some(single_indent) = child_indent.strip_prefix(root_indent)
      && !single_indent.is_empty()
    {
      return Some(single_indent.to_string());
    }
  }
  None
}

struct AncestorIterator {
  // pre-emptively store the next ancestor in case
  // the currently returned sibling is removed
  next: Option<CstContainerNode>,
}

impl AncestorIterator {
  pub fn new(node: CstNode) -> Self {
    Self {
      next: node.parent_info().map(|i| i.parent.as_container_node()),
    }
  }
}

impl Iterator for AncestorIterator {
  type Item = CstContainerNode;

  fn next(&mut self) -> Option<Self::Item> {
    let next = self.next.take()?;
    self.next = next.parent_info().map(|i| i.parent.as_container_node());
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
        container.raw_insert_child(Some(&mut insert_at), super::CstNumberLit::new(value.to_string()).into());
        container.raw_insert_child(Some(&mut insert_at), super::CstToken::new(',').into());
        container.raw_insert_child(Some(&mut insert_at), super::CstWhitespace::new(" ".to_string()).into());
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
      prop_container.raw_append_child(super::CstWordLit::new("word".to_string()).into());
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

        // dropping a root while retaining an inner subtree keeps that subtree intact
        {
          let json = format!("{}1{}", "{\"q\":".repeat(512), "}".repeat(512));
          let root = CstRootNode::parse(&json, &crate::ParseOptions::default()).unwrap();
          let inner = root.object_value().unwrap().object_value("q").unwrap();
          drop(root);
          assert_eq!(
            inner.to_string(),
            format!("{}1{}", "{\"q\":".repeat(511), "}".repeat(511))
          );
          drop(inner);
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
      super::trim_inner_start_and_end_blanklines(&cst.array_value().unwrap().into());
      assert_eq!(cst.to_string(), "[  \n  ]");
      cst.array_value().unwrap().append(json!(1));
      assert_eq!(cst.to_string(), "[\n  1\n  ]");
    }
    {
      let cst = build_cst("[ 1\n\n\n ]");
      super::trim_inner_start_and_end_blanklines(&cst.array_value().unwrap().into());
      assert_eq!(cst.to_string(), "[ 1\n ]");
      cst.array_value().unwrap().append(json!(2));
      assert_eq!(cst.to_string(), "[ 1,\n  2\n ]");
    }
    {
      let cst = build_cst("{\n  \n  \n  \"a\": 1\n  \n  \n}");
      cst.object_value().unwrap().append("b", json!(2));
      assert_eq!(cst.to_string(), "{\n  \"a\": 1,\n  \"b\": 2\n}");
    }
  }
}
