use std::borrow::Borrow;
use std::fmt;
use std::hash::Hash;
use std::iter::FusedIterator;
use std::marker::PhantomData;
use std::ops::Index;
use std::panic::UnwindSafe;

/// The map used to store the properties of a [`JsonObject`](crate::JsonObject).
///
/// The backing implementation and hasher are selected by the `preserve_order`
/// and `fast_hash` cargo features, but this type exposes the same API
/// regardless of which are enabled. It's meant to be a drop-in replacement for
/// the standard library's `HashMap`.
pub struct Map<K, V>(MapInner<K, V>);

impl<K, V> Map<K, V> {
  /// Creates an empty map.
  pub fn new() -> Self {
    Map(MapInner::default())
  }

  /// Creates an empty map with at least the specified capacity.
  pub fn with_capacity(capacity: usize) -> Self {
    Map(MapInner::with_capacity_and_hasher(capacity, Default::default()))
  }

  /// Gets the number of entries.
  pub fn len(&self) -> usize {
    self.0.len()
  }

  /// Gets if there are no entries.
  pub fn is_empty(&self) -> bool {
    self.0.is_empty()
  }

  /// Gets the number of entries the map can hold without reallocating.
  pub fn capacity(&self) -> usize {
    self.0.capacity()
  }

  /// Removes all entries.
  pub fn clear(&mut self) {
    self.0.clear();
  }

  /// Retains only the entries for which the predicate returns `true`.
  ///
  /// Preserves the order of the remaining entries when the `preserve_order`
  /// feature is enabled.
  pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, f: F) {
    self.0.retain(f);
  }

  /// Iterates over the entries.
  pub fn iter(&self) -> Iter<'_, K, V> {
    Iter(self.0.iter())
  }

  /// Iterates over the entries with mutable references to the values.
  pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
    IterMut(self.0.iter_mut(), PhantomData)
  }

  /// Iterates over the keys.
  pub fn keys(&self) -> Keys<'_, K, V> {
    Keys(self.0.keys())
  }

  /// Iterates over the values.
  pub fn values(&self) -> Values<'_, K, V> {
    Values(self.0.values())
  }

  /// Iterates over mutable references to the values.
  pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
    ValuesMut(self.0.values_mut(), PhantomData)
  }

  /// Consumes the map, iterating over its keys.
  pub fn into_keys(self) -> IntoKeys<K, V> {
    IntoKeys(self.0.into_keys(), PhantomData)
  }

  /// Consumes the map, iterating over its values.
  pub fn into_values(self) -> IntoValues<K, V> {
    IntoValues(self.0.into_values(), PhantomData)
  }
}

impl<K: Hash + Eq, V> Map<K, V> {
  /// Inserts an entry, returning the previous value for the key if it existed.
  pub fn insert(&mut self, key: K, value: V) -> Option<V> {
    self.0.insert(key, value)
  }

  /// Gets the entry for the given key for in-place manipulation.
  pub fn entry(&mut self, key: K) -> Entry<'_, K, V> {
    #[cfg(feature = "preserve_order")]
    {
      match self.0.entry(key) {
        indexmap::map::Entry::Occupied(entry) => Entry::Occupied(OccupiedEntry(entry)),
        indexmap::map::Entry::Vacant(entry) => Entry::Vacant(VacantEntry(entry)),
      }
    }
    #[cfg(not(feature = "preserve_order"))]
    {
      match self.0.entry(key) {
        std::collections::hash_map::Entry::Occupied(entry) => Entry::Occupied(OccupiedEntry(entry)),
        std::collections::hash_map::Entry::Vacant(entry) => Entry::Vacant(VacantEntry(entry)),
      }
    }
  }

  /// Reserves capacity for at least `additional` more entries.
  pub fn reserve(&mut self, additional: usize) {
    self.0.reserve(additional);
  }

  /// Gets a reference to the value for the given key.
  pub fn get<Q>(&self, key: &Q) -> Option<&V>
  where
    K: Borrow<Q>,
    Q: Hash + Eq + ?Sized,
  {
    self.0.get(key)
  }

  /// Gets a mutable reference to the value for the given key.
  pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
  where
    K: Borrow<Q>,
    Q: Hash + Eq + ?Sized,
  {
    self.0.get_mut(key)
  }

  /// Gets the key and value for the given key.
  pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
  where
    K: Borrow<Q>,
    Q: Hash + Eq + ?Sized,
  {
    self.0.get_key_value(key)
  }

  /// Gets if the map contains the given key.
  pub fn contains_key<Q>(&self, key: &Q) -> bool
  where
    K: Borrow<Q>,
    Q: Hash + Eq + ?Sized,
  {
    self.0.contains_key(key)
  }

  /// Removes and returns the value for the given key.
  ///
  /// Preserves the order of the remaining entries when the `preserve_order`
  /// feature is enabled.
  pub fn remove<Q>(&mut self, key: &Q) -> Option<V>
  where
    K: Borrow<Q>,
    Q: Hash + Eq + ?Sized,
  {
    #[cfg(feature = "preserve_order")]
    {
      self.0.shift_remove(key)
    }
    #[cfg(not(feature = "preserve_order"))]
    {
      self.0.remove(key)
    }
  }

  /// Removes and returns the entry for the given key.
  ///
  /// Preserves the order of the remaining entries when the `preserve_order`
  /// feature is enabled.
  pub fn remove_entry<Q>(&mut self, key: &Q) -> Option<(K, V)>
  where
    K: Borrow<Q>,
    Q: Hash + Eq + ?Sized,
  {
    #[cfg(feature = "preserve_order")]
    {
      self.0.shift_remove_entry(key)
    }
    #[cfg(not(feature = "preserve_order"))]
    {
      self.0.remove_entry(key)
    }
  }

  pub(crate) fn remove_if<Q>(&mut self, key: &Q, predicate: impl FnOnce(&V) -> bool) -> Option<V>
  where
    K: Borrow<Q>,
    Q: Hash + Eq + ?Sized,
  {
    #[cfg(feature = "preserve_order")]
    {
      let (index, _, value) = self.0.get_full(key)?;
      if predicate(value) {
        self.0.shift_remove_index(index).map(|(_, v)| v)
      } else {
        None
      }
    }
    #[cfg(not(feature = "preserve_order"))]
    {
      if self.0.get(key).is_some_and(predicate) {
        self.0.remove(key)
      } else {
        None
      }
    }
  }
}

impl<K, V> Default for Map<K, V> {
  fn default() -> Self {
    Map::new()
  }
}

impl<K: Clone, V: Clone> Clone for Map<K, V> {
  fn clone(&self) -> Self {
    Map(self.0.clone())
  }

  fn clone_from(&mut self, source: &Self) {
    self.0.clone_from(&source.0);
  }
}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Map<K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    // format directly so `indexmap`'s `test_debug` feature cannot change the output
    f.debug_map().entries(self.iter()).finish()
  }
}

impl<K: Hash + Eq, V: PartialEq> PartialEq for Map<K, V> {
  fn eq(&self, other: &Self) -> bool {
    self.0 == other.0
  }
}

impl<K: Hash + Eq, V: Eq> Eq for Map<K, V> {}

impl<K: Hash + Eq, V, const N: usize> From<[(K, V); N]> for Map<K, V> {
  fn from(arr: [(K, V); N]) -> Self {
    Self::from_iter(arr)
  }
}

impl<K: Hash + Eq, V> FromIterator<(K, V)> for Map<K, V> {
  fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
    Map(MapInner::from_iter(iter))
  }
}

impl<K: Hash + Eq, V> Extend<(K, V)> for Map<K, V> {
  fn extend<T: IntoIterator<Item = (K, V)>>(&mut self, iter: T) {
    self.0.extend(iter);
  }
}

impl<'a, K: Hash + Eq + Copy, V: Copy> Extend<(&'a K, &'a V)> for Map<K, V> {
  fn extend<T: IntoIterator<Item = (&'a K, &'a V)>>(&mut self, iter: T) {
    self.0.extend(iter);
  }
}

impl<K: Hash + Eq + Borrow<Q>, Q: Hash + Eq + ?Sized, V> Index<&Q> for Map<K, V> {
  type Output = V;

  fn index(&self, key: &Q) -> &V {
    &self.0[key]
  }
}

impl<K, V> IntoIterator for Map<K, V> {
  type Item = (K, V);
  type IntoIter = IntoIter<K, V>;

  fn into_iter(self) -> Self::IntoIter {
    IntoIter(self.0.into_iter())
  }
}

impl<'a, K, V> IntoIterator for &'a Map<K, V> {
  type Item = (&'a K, &'a V);
  type IntoIter = Iter<'a, K, V>;

  fn into_iter(self) -> Self::IntoIter {
    self.iter()
  }
}

impl<'a, K, V> IntoIterator for &'a mut Map<K, V> {
  type Item = (&'a K, &'a mut V);
  type IntoIter = IterMut<'a, K, V>;

  fn into_iter(self) -> Self::IntoIter {
    self.iter_mut()
  }
}

/// A view into a single entry in a [`Map`], which may either be vacant or occupied.
pub enum Entry<'a, K, V> {
  /// An occupied entry.
  Occupied(OccupiedEntry<'a, K, V>),
  /// A vacant entry.
  Vacant(VacantEntry<'a, K, V>),
}

impl<'a, K, V> Entry<'a, K, V> {
  /// Ensures a value is in the entry by inserting the default if empty, and
  /// returns a mutable reference to the value in the entry.
  pub fn or_insert(self, default: V) -> &'a mut V {
    match self {
      Entry::Occupied(entry) => entry.into_mut(),
      Entry::Vacant(entry) => entry.insert(default),
    }
  }

  /// Ensures a value is in the entry by inserting the result of the default
  /// function if empty, and returns a mutable reference to the value in the entry.
  pub fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &'a mut V {
    match self {
      Entry::Occupied(entry) => entry.into_mut(),
      Entry::Vacant(entry) => entry.insert(default()),
    }
  }

  /// Ensures a value is in the entry by inserting, if empty, the result of the
  /// default function, which is passed a reference to the entry's key.
  pub fn or_insert_with_key<F: FnOnce(&K) -> V>(self, default: F) -> &'a mut V {
    match self {
      Entry::Occupied(entry) => entry.into_mut(),
      Entry::Vacant(entry) => {
        let value = default(entry.key());
        entry.insert(value)
      }
    }
  }

  /// Returns a reference to this entry's key.
  pub fn key(&self) -> &K {
    match self {
      Entry::Occupied(entry) => entry.key(),
      Entry::Vacant(entry) => entry.key(),
    }
  }

  /// Provides in-place mutable access to an occupied entry before any potential
  /// inserts into the map.
  pub fn and_modify<F: FnOnce(&mut V)>(mut self, f: F) -> Self {
    if let Entry::Occupied(entry) = &mut self {
      f(entry.get_mut());
    }
    self
  }

  /// Ensures a value is in the entry by inserting the default value if empty,
  /// and returns a mutable reference to the value in the entry.
  pub fn or_default(self) -> &'a mut V
  where
    V: Default,
  {
    match self {
      Entry::Occupied(entry) => entry.into_mut(),
      Entry::Vacant(entry) => entry.insert(V::default()),
    }
  }
}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Entry<'_, K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Entry::Vacant(entry) => f.debug_tuple("Entry").field(entry).finish(),
      Entry::Occupied(entry) => f.debug_tuple("Entry").field(entry).finish(),
    }
  }
}

/// A view into an occupied entry in a [`Map`].
pub struct OccupiedEntry<'a, K, V>(OccupiedEntryInner<'a, K, V>);

impl<'a, K, V> OccupiedEntry<'a, K, V> {
  /// Gets a reference to the key in the entry.
  pub fn key(&self) -> &K {
    self.0.key()
  }

  /// Removes the entry from the map and returns its key and value.
  ///
  /// Preserves the order of the remaining entries when the `preserve_order`
  /// feature is enabled.
  pub fn remove_entry(self) -> (K, V) {
    #[cfg(feature = "preserve_order")]
    {
      self.0.shift_remove_entry()
    }
    #[cfg(not(feature = "preserve_order"))]
    {
      self.0.remove_entry()
    }
  }

  /// Gets a reference to the value in the entry.
  pub fn get(&self) -> &V {
    self.0.get()
  }

  /// Gets a mutable reference to the value in the entry.
  pub fn get_mut(&mut self) -> &mut V {
    self.0.get_mut()
  }

  /// Converts the entry into a mutable reference to its value.
  pub fn into_mut(self) -> &'a mut V {
    self.0.into_mut()
  }

  /// Sets the value of the entry and returns the entry's old value.
  pub fn insert(&mut self, value: V) -> V {
    self.0.insert(value)
  }

  /// Removes the entry from the map and returns its value.
  ///
  /// Preserves the order of the remaining entries when the `preserve_order`
  /// feature is enabled.
  pub fn remove(self) -> V {
    #[cfg(feature = "preserve_order")]
    {
      self.0.shift_remove()
    }
    #[cfg(not(feature = "preserve_order"))]
    {
      self.0.remove()
    }
  }
}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for OccupiedEntry<'_, K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("OccupiedEntry")
      .field("key", self.key())
      .field("value", self.get())
      .finish()
  }
}

/// A view into a vacant entry in a [`Map`].
pub struct VacantEntry<'a, K, V>(VacantEntryInner<'a, K, V>);

impl<'a, K, V> VacantEntry<'a, K, V> {
  /// Gets a reference to the key that would be used when inserting a value
  /// through the `VacantEntry`.
  pub fn key(&self) -> &K {
    self.0.key()
  }

  /// Takes ownership of the key.
  pub fn into_key(self) -> K {
    self.0.into_key()
  }

  /// Sets the value of the entry with the `VacantEntry`'s key, and returns a
  /// mutable reference to it.
  pub fn insert(self, value: V) -> &'a mut V {
    self.0.insert(value)
  }
}

impl<K: fmt::Debug, V> fmt::Debug for VacantEntry<'_, K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_tuple("VacantEntry").field(self.key()).finish()
  }
}

/// An iterator over the entries of a [`Map`].
pub struct Iter<'a, K, V>(IterInner<'a, K, V>);

impl<K, V> Clone for Iter<'_, K, V> {
  fn clone(&self) -> Self {
    Iter(self.0.clone())
  }
}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Iter<'_, K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

/// A mutable iterator over the entries of a [`Map`].
// keep `K` invariant across both backends (`IndexMap` is invariant in `K`)
pub struct IterMut<'a, K, V>(IterMutInner<'a, K, V>, PhantomData<fn(K) -> K>);

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for IterMut<'_, K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

/// An owning iterator over the entries of a [`Map`].
pub struct IntoIter<K, V>(IntoIterInner<K, V>);

// match `IndexMap`'s `UnwindSafe` bounds (`HashMap`'s owning iterators require `RefUnwindSafe`)
impl<K: UnwindSafe, V: UnwindSafe> UnwindSafe for IntoIter<K, V> {}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for IntoIter<K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

/// An iterator over the keys of a [`Map`].
pub struct Keys<'a, K, V>(KeysInner<'a, K, V>);

impl<K, V> Clone for Keys<'_, K, V> {
  fn clone(&self) -> Self {
    Keys(self.0.clone())
  }
}

impl<K: fmt::Debug, V> fmt::Debug for Keys<'_, K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

/// An iterator over the values of a [`Map`].
pub struct Values<'a, K, V>(ValuesInner<'a, K, V>);

impl<K, V> Clone for Values<'_, K, V> {
  fn clone(&self) -> Self {
    Values(self.0.clone())
  }
}

impl<K, V: fmt::Debug> fmt::Debug for Values<'_, K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

/// A mutable iterator over the values of a [`Map`].
// keep `K` invariant across both backends (`IndexMap` is invariant in `K`)
pub struct ValuesMut<'a, K, V>(ValuesMutInner<'a, K, V>, PhantomData<fn(K) -> K>);

impl<K, V: fmt::Debug> fmt::Debug for ValuesMut<'_, K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

/// An owning iterator over the keys of a [`Map`].
// match `HashMap`'s dropck across both backends (`IndexMap` stores `MaybeUninit<V>`)
pub struct IntoKeys<K, V>(IntoKeysInner<K, V>, PhantomData<V>);

// match `IndexMap`'s `UnwindSafe` bounds (`HashMap`'s owning iterators require `RefUnwindSafe`)
impl<K: UnwindSafe, V: UnwindSafe> UnwindSafe for IntoKeys<K, V> {}

impl<K: fmt::Debug, V> fmt::Debug for IntoKeys<K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

/// An owning iterator over the values of a [`Map`].
// match `HashMap`'s dropck across both backends (`IndexMap` stores `MaybeUninit<K>`)
pub struct IntoValues<K, V>(IntoValuesInner<K, V>, PhantomData<K>);

// match `IndexMap`'s `UnwindSafe` bounds (`HashMap`'s owning iterators require `RefUnwindSafe`)
impl<K: UnwindSafe, V: UnwindSafe> UnwindSafe for IntoValues<K, V> {}

impl<K, V: fmt::Debug> fmt::Debug for IntoValues<K, V> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

macro_rules! impl_iter {
  ($name:ident < $($lt:lifetime,)? K, V >, $item:ty $(, $marker:expr)?) => {
    impl<$($lt,)? K, V> Iterator for $name<$($lt,)? K, V> {
      type Item = $item;

      fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
      }

      fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
      }

      fn count(self) -> usize {
        self.0.count()
      }

      fn fold<B, F>(self, init: B, f: F) -> B
      where
        F: FnMut(B, Self::Item) -> B,
      {
        self.0.fold(init, f)
      }
    }

    impl<$($lt,)? K, V> ExactSizeIterator for $name<$($lt,)? K, V> {
      fn len(&self) -> usize {
        self.0.len()
      }
    }

    impl<$($lt,)? K, V> FusedIterator for $name<$($lt,)? K, V> {}

    impl<$($lt,)? K, V> Default for $name<$($lt,)? K, V> {
      fn default() -> Self {
        Self(Default::default() $(, $marker)?)
      }
    }
  };
}

impl_iter!(Iter<'a, K, V>, (&'a K, &'a V));
impl_iter!(IterMut<'a, K, V>, (&'a K, &'a mut V), PhantomData);
impl_iter!(IntoIter<K, V>, (K, V));
impl_iter!(Keys<'a, K, V>, &'a K);
impl_iter!(Values<'a, K, V>, &'a V);
impl_iter!(ValuesMut<'a, K, V>, &'a mut V, PhantomData);
impl_iter!(IntoKeys<K, V>, K, PhantomData);
impl_iter!(IntoValues<K, V>, V, PhantomData);

// zero-sized BuildHasher backed by a single process-wide RandomState so Map doesn't
// embed 16 bytes of RandomState or re-seed on every parsed object
#[cfg(not(feature = "fast_hash"))]
#[derive(Clone, Copy, Default)]
struct ProcessRandomState;

#[cfg(not(feature = "fast_hash"))]
impl std::hash::BuildHasher for ProcessRandomState {
  type Hasher = std::collections::hash_map::DefaultHasher;

  #[inline]
  fn build_hasher(&self) -> Self::Hasher {
    static STATE: std::sync::OnceLock<std::collections::hash_map::RandomState> = std::sync::OnceLock::new();
    STATE
      .get_or_init(std::collections::hash_map::RandomState::new)
      .build_hasher()
  }
}

// the concrete backing map, selected by the enabled cargo features
#[cfg(all(not(feature = "preserve_order"), not(feature = "fast_hash")))]
type MapInner<K, V> = std::collections::HashMap<K, V, ProcessRandomState>;
#[cfg(all(not(feature = "preserve_order"), feature = "fast_hash"))]
type MapInner<K, V> = std::collections::HashMap<K, V, rustc_hash::FxBuildHasher>;
#[cfg(all(feature = "preserve_order", not(feature = "fast_hash")))]
type MapInner<K, V> = indexmap::IndexMap<K, V, ProcessRandomState>;
#[cfg(all(feature = "preserve_order", feature = "fast_hash"))]
type MapInner<K, V> = indexmap::IndexMap<K, V, rustc_hash::FxBuildHasher>;

#[cfg(not(feature = "preserve_order"))]
type OccupiedEntryInner<'a, K, V> = std::collections::hash_map::OccupiedEntry<'a, K, V>;
#[cfg(feature = "preserve_order")]
type OccupiedEntryInner<'a, K, V> = indexmap::map::OccupiedEntry<'a, K, V>;

#[cfg(not(feature = "preserve_order"))]
type VacantEntryInner<'a, K, V> = std::collections::hash_map::VacantEntry<'a, K, V>;
#[cfg(feature = "preserve_order")]
type VacantEntryInner<'a, K, V> = indexmap::map::VacantEntry<'a, K, V>;

#[cfg(not(feature = "preserve_order"))]
type IterInner<'a, K, V> = std::collections::hash_map::Iter<'a, K, V>;
#[cfg(feature = "preserve_order")]
type IterInner<'a, K, V> = indexmap::map::Iter<'a, K, V>;

#[cfg(not(feature = "preserve_order"))]
type IterMutInner<'a, K, V> = std::collections::hash_map::IterMut<'a, K, V>;
#[cfg(feature = "preserve_order")]
type IterMutInner<'a, K, V> = indexmap::map::IterMut<'a, K, V>;

#[cfg(not(feature = "preserve_order"))]
type IntoIterInner<K, V> = std::collections::hash_map::IntoIter<K, V>;
#[cfg(feature = "preserve_order")]
type IntoIterInner<K, V> = indexmap::map::IntoIter<K, V>;

#[cfg(not(feature = "preserve_order"))]
type KeysInner<'a, K, V> = std::collections::hash_map::Keys<'a, K, V>;
#[cfg(feature = "preserve_order")]
type KeysInner<'a, K, V> = indexmap::map::Keys<'a, K, V>;

#[cfg(not(feature = "preserve_order"))]
type ValuesInner<'a, K, V> = std::collections::hash_map::Values<'a, K, V>;
#[cfg(feature = "preserve_order")]
type ValuesInner<'a, K, V> = indexmap::map::Values<'a, K, V>;

#[cfg(not(feature = "preserve_order"))]
type ValuesMutInner<'a, K, V> = std::collections::hash_map::ValuesMut<'a, K, V>;
#[cfg(feature = "preserve_order")]
type ValuesMutInner<'a, K, V> = indexmap::map::ValuesMut<'a, K, V>;

#[cfg(not(feature = "preserve_order"))]
type IntoKeysInner<K, V> = std::collections::hash_map::IntoKeys<K, V>;
#[cfg(feature = "preserve_order")]
type IntoKeysInner<K, V> = indexmap::map::IntoKeys<K, V>;

#[cfg(not(feature = "preserve_order"))]
type IntoValuesInner<K, V> = std::collections::hash_map::IntoValues<K, V>;
#[cfg(feature = "preserve_order")]
type IntoValuesInner<K, V> = indexmap::map::IntoValues<K, V>;

#[cfg(test)]
mod test {
  use std::cell::Cell;

  use super::*;

  #[test]
  fn drop_in_api() {
    let mut map: Map<String, i32> = Map::new();
    assert!(map.is_empty());

    map.insert("a".to_string(), 1);
    map.insert("b".to_string(), 2);
    *map.entry("c".to_string()).or_insert(0) += 3;
    *map.entry("a".to_string()).or_insert(0) += 10;
    assert_eq!(map.len(), 3);

    // lookups, including the `Index` impl
    assert_eq!(map.get("a"), Some(&11));
    assert_eq!(map["b"], 2);
    assert!(map.contains_key("c"));
    assert_eq!(map.get("missing"), None);

    // mutation
    if let Some(v) = map.get_mut("b") {
      *v = 20;
    }
    assert_eq!(map.get("b"), Some(&20));

    // removal
    assert_eq!(map.remove("c"), Some(3));
    assert_eq!(map.remove("c"), None);
    assert_eq!(map.remove_entry("a"), Some(("a".to_string(), 11)));

    // retain
    map.retain(|_, v| *v > 15);
    assert_eq!(map.len(), 1);
    assert!(map.contains_key("b"));

    // iteration by reference
    let mut count = 0;
    for (_k, _v) in &map {
      count += 1;
    }
    assert_eq!(count, 1);

    // FromIterator + Extend
    let mut other: Map<String, i32> = [("x".to_string(), 1)].into_iter().collect();
    other.extend([("y".to_string(), 2)]);
    assert_eq!(other.len(), 2);
  }

  #[test]
  fn borrowed_key_lookups_and_removals() {
    fn generic_get<'a, K, Q, V>(map: &'a Map<K, V>, key: &Q) -> Option<&'a V>
    where
      K: Hash + Eq + Borrow<Q>,
      Q: Hash + Eq + ?Sized,
    {
      map.get(key)
    }

    fn generic_get_mut<'a, K, Q, V>(map: &'a mut Map<K, V>, key: &Q) -> Option<&'a mut V>
    where
      K: Hash + Eq + Borrow<Q>,
      Q: Hash + Eq + ?Sized,
    {
      map.get_mut(key)
    }

    fn generic_get_key_value<'a, K, Q, V>(map: &'a Map<K, V>, key: &Q) -> Option<(&'a K, &'a V)>
    where
      K: Hash + Eq + Borrow<Q>,
      Q: Hash + Eq + ?Sized,
    {
      map.get_key_value(key)
    }

    fn generic_contains_key<K, Q, V>(map: &Map<K, V>, key: &Q) -> bool
    where
      K: Hash + Eq + Borrow<Q>,
      Q: Hash + Eq + ?Sized,
    {
      map.contains_key(key)
    }

    fn generic_remove<K, Q, V>(map: &mut Map<K, V>, key: &Q) -> Option<V>
    where
      K: Hash + Eq + Borrow<Q>,
      Q: Hash + Eq + ?Sized,
    {
      map.remove(key)
    }

    fn generic_remove_entry<K, Q, V>(map: &mut Map<K, V>, key: &Q) -> Option<(K, V)>
    where
      K: Hash + Eq + Borrow<Q>,
      Q: Hash + Eq + ?Sized,
    {
      map.remove_entry(key)
    }

    fn generic_index<'a, K, Q, V>(map: &'a Map<K, V>, key: &Q) -> &'a V
    where
      K: Hash + Eq + Borrow<Q>,
      Q: Hash + Eq + ?Sized,
    {
      &map[key]
    }

    let mut map: Map<String, i32> = Map::new();
    map.insert("a".to_string(), 1);
    map.insert("b".to_string(), 2);
    map.insert("c".to_string(), 3);

    assert_eq!(map.get("a"), Some(&1));
    assert_eq!(generic_get(&map, "b"), Some(&2));
    assert_eq!(map.get("missing"), None);
    assert_eq!(generic_get_key_value(&map, "a"), Some((&"a".to_string(), &1)));
    assert_eq!(map.get_key_value("missing"), None);
    assert!(generic_contains_key(&map, "c"));
    assert!(!map.contains_key("missing"));
    assert_eq!(map["a"], 1);
    assert_eq!(*generic_index(&map, "c"), 3);

    *generic_get_mut(&mut map, "b").unwrap() = 20;
    assert_eq!(map.get("b"), Some(&20));
    assert_eq!(map.get_mut("missing"), None);

    assert_eq!(generic_remove(&mut map, "a"), Some(1));
    assert_eq!(map.remove("a"), None);
    #[cfg(feature = "preserve_order")]
    assert_eq!(map.keys().map(String::as_str).collect::<Vec<_>>(), vec!["b", "c"]);

    let mut map2: Map<String, i32> = [("a".to_string(), 1), ("b".to_string(), 2), ("c".to_string(), 3)]
      .into_iter()
      .collect();
    assert_eq!(generic_remove_entry(&mut map2, "a"), Some(("a".to_string(), 1)));
    assert_eq!(map2.remove_entry("a"), None);
    #[cfg(feature = "preserve_order")]
    assert_eq!(map2.keys().map(String::as_str).collect::<Vec<_>>(), vec!["b", "c"]);
  }

  #[test]
  fn entry_occupied_api() {
    let mut map: Map<String, i32> = [("a".to_string(), 1), ("b".to_string(), 2), ("c".to_string(), 3)]
      .into_iter()
      .collect();

    {
      let entry: Entry<'_, String, i32> = map.entry("a".to_string());
      assert_eq!(entry.key(), "a");
      assert_eq!(format!("{entry:?}"), r#"Entry(OccupiedEntry { key: "a", value: 1 })"#);
      let mut occupied: OccupiedEntry<'_, String, i32> = match entry {
        Entry::Occupied(e) => e,
        Entry::Vacant(_) => panic!("expected occupied entry"),
      };
      assert_eq!(occupied.key(), "a");
      assert_eq!(occupied.get(), &1);
      assert_eq!(format!("{occupied:?}"), r#"OccupiedEntry { key: "a", value: 1 }"#);

      *occupied.get_mut() = 10;
      assert_eq!(occupied.get(), &10);
      assert_eq!(occupied.insert(100), 10);
      assert_eq!(occupied.get(), &100);

      let val_ref = occupied.into_mut();
      *val_ref += 5;
    }
    assert_eq!(map.get("a"), Some(&105));

    // must use shift_remove under `preserve_order` so remaining keys stay ["b", "c"], not ["c", "b"]
    let removed = match map.entry("a".to_string()) {
      Entry::Occupied(e) => e.remove(),
      Entry::Vacant(_) => panic!("expected occupied entry"),
    };
    assert_eq!(removed, 105);
    assert_eq!(map.len(), 2);
    assert!(!map.contains_key("a"));
    #[cfg(feature = "preserve_order")]
    assert_eq!(map.keys().map(String::as_str).collect::<Vec<_>>(), vec!["b", "c"]);

    // must use shift_remove_entry under `preserve_order` so remaining keys stay ["b", "c"], not ["c", "b"]
    let mut map2: Map<String, i32> = [("a".to_string(), 1), ("b".to_string(), 2), ("c".to_string(), 3)]
      .into_iter()
      .collect();
    let removed_entry = match map2.entry("a".to_string()) {
      Entry::Occupied(e) => e.remove_entry(),
      Entry::Vacant(_) => panic!("expected occupied entry"),
    };
    assert_eq!(removed_entry, ("a".to_string(), 1));
    assert_eq!(map2.len(), 2);
    assert!(!map2.contains_key("a"));
    #[cfg(feature = "preserve_order")]
    assert_eq!(map2.keys().map(String::as_str).collect::<Vec<_>>(), vec!["b", "c"]);
  }

  #[test]
  fn entry_vacant_and_convenience_methods() {
    let mut map: Map<String, i32> = Map::new();

    {
      let entry = map.entry("first".to_string());
      assert_eq!(entry.key(), "first");
      assert_eq!(format!("{entry:?}"), r#"Entry(VacantEntry("first"))"#);
      let vacant: VacantEntry<'_, String, i32> = match entry {
        Entry::Vacant(e) => e,
        Entry::Occupied(_) => panic!("expected vacant entry"),
      };
      assert_eq!(vacant.key(), "first");
      assert_eq!(format!("{vacant:?}"), r#"VacantEntry("first")"#);
      assert_eq!(vacant.into_key(), "first");
    }
    assert!(map.is_empty());

    {
      let vacant = match map.entry("first".to_string()) {
        Entry::Vacant(e) => e,
        Entry::Occupied(_) => panic!("expected vacant entry"),
      };
      let v = vacant.insert(1);
      *v += 1;
    }
    assert_eq!(map.get("first"), Some(&2));

    assert_eq!(*map.entry("first".to_string()).or_insert(99), 2);
    assert_eq!(*map.entry("second".to_string()).or_insert(20), 20);

    let mut called = false;
    assert_eq!(
      *map.entry("first".to_string()).or_insert_with(|| {
        called = true;
        99
      }),
      2
    );
    assert!(!called);
    assert_eq!(
      *map.entry("third".to_string()).or_insert_with(|| {
        called = true;
        30
      }),
      30
    );
    assert!(called);

    let mut key_called = false;
    assert_eq!(
      *map.entry("first".to_string()).or_insert_with_key(|_| {
        key_called = true;
        99
      }),
      2
    );
    assert!(!key_called);
    assert_eq!(
      *map.entry("fourth".to_string()).or_insert_with_key(|k| {
        key_called = true;
        k.len() as i32
      }),
      6
    );
    assert!(key_called);

    let mut modified_vacant = false;
    assert_eq!(
      *map.entry("first".to_string()).and_modify(|v| *v += 100).or_insert(0),
      102
    );
    assert_eq!(
      *map
        .entry("fifth".to_string())
        .and_modify(|_| {
          modified_vacant = true;
        })
        .or_insert(50),
      50
    );
    assert!(!modified_vacant);

    assert_eq!(*map.entry("first".to_string()).or_default(), 102);
    assert_eq!(*map.entry("sixth".to_string()).or_default(), 0);

    // `VacantEntry`'s `Debug` impl only requires `K: Debug`
    struct NoDebug;
    let mut no_debug_map: Map<String, NoDebug> = Map::new();
    if let Entry::Vacant(v) = no_debug_map.entry("k".to_string()) {
      assert_eq!(format!("{v:?}"), r#"VacantEntry("k")"#);
    } else {
      panic!("expected vacant entry");
    }
  }

  #[test]
  fn iterators_api() {
    let mut map: Map<String, i32> = [("a".to_string(), 1), ("b".to_string(), 2), ("c".to_string(), 3)]
      .into_iter()
      .collect();

    let mut iter: Iter<'_, String, i32> = map.iter();
    assert_eq!(iter.len(), 3);
    assert_eq!(iter.size_hint(), (3, Some(3)));
    let iter_clone = iter.clone();
    assert_eq!(iter_clone.len(), 3);
    let debug_str = format!("{iter:?}");
    assert!(debug_str.contains(r#"("a", 1)"#));
    assert!(debug_str.contains(r#"("b", 2)"#));
    assert!(debug_str.contains(r#"("c", 3)"#));

    let mut pairs: Vec<(&str, i32)> = Vec::new();
    let (first_k, first_v) = iter.next().unwrap();
    pairs.push((first_k.as_str(), *first_v));
    assert_eq!(iter.len(), 2);
    assert_eq!(iter.size_hint(), (2, Some(2)));
    assert_eq!(iter_clone.len(), 3);
    for (k, v) in iter.by_ref() {
      pairs.push((k.as_str(), *v));
    }
    assert_eq!(iter.len(), 0);
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next(), None);
    #[cfg(feature = "preserve_order")]
    assert_eq!(pairs, vec![("a", 1), ("b", 2), ("c", 3)]);
    pairs.sort_unstable();
    assert_eq!(pairs, vec![("a", 1), ("b", 2), ("c", 3)]);
    assert_eq!(iter_clone.clone().count(), 3);
    assert_eq!(iter_clone.fold(0, |acc, (_, v)| acc + *v), 6);

    let mut keys: Keys<'_, String, i32> = map.keys();
    assert_eq!(keys.len(), 3);
    let keys_clone = keys.clone();
    assert!(format!("{keys:?}").contains(r#""a""#));
    let mut key_vec: Vec<&str> = keys.by_ref().map(String::as_str).collect();
    assert_eq!(keys.len(), 0);
    assert_eq!(keys.next(), None);
    #[cfg(feature = "preserve_order")]
    assert_eq!(key_vec, vec!["a", "b", "c"]);
    key_vec.sort_unstable();
    assert_eq!(key_vec, vec!["a", "b", "c"]);
    assert_eq!(keys_clone.len(), 3);

    let mut values: Values<'_, String, i32> = map.values();
    assert_eq!(values.len(), 3);
    let values_clone = values.clone();
    assert!(format!("{values:?}").contains('1'));
    let mut val_vec: Vec<i32> = values.by_ref().copied().collect();
    assert_eq!(values.len(), 0);
    assert_eq!(values.next(), None);
    #[cfg(feature = "preserve_order")]
    assert_eq!(val_vec, vec![1, 2, 3]);
    val_vec.sort_unstable();
    assert_eq!(val_vec, vec![1, 2, 3]);
    assert_eq!(values_clone.len(), 3);

    {
      let mut iter_mut: IterMut<'_, String, i32> = map.iter_mut();
      assert_eq!(iter_mut.len(), 3);
      assert!(format!("{iter_mut:?}").contains(r#"("a", 1)"#));
      for (_, v) in &mut iter_mut {
        *v *= 10;
      }
      assert_eq!(iter_mut.len(), 0);
      assert_eq!(iter_mut.next(), None);
    }
    assert_eq!(map["a"], 10);

    {
      let mut values_mut: ValuesMut<'_, String, i32> = map.values_mut();
      assert_eq!(values_mut.len(), 3);
      assert!(format!("{values_mut:?}").contains("10"));
      for v in &mut values_mut {
        *v += 1;
      }
      assert_eq!(values_mut.len(), 0);
      assert_eq!(values_mut.next(), None);
    }
    assert_eq!(map["a"], 11);

    for (_, v) in &mut map {
      *v -= 1;
    }
    assert_eq!(map["a"], 10);

    {
      let mut into_keys: IntoKeys<String, i32> = map.clone().into_keys();
      assert_eq!(into_keys.len(), 3);
      assert!(format!("{into_keys:?}").contains(r#""a""#));
      let mut collected: Vec<String> = into_keys.by_ref().collect();
      assert_eq!(into_keys.len(), 0);
      assert_eq!(into_keys.next(), None);
      #[cfg(feature = "preserve_order")]
      assert_eq!(collected, vec!["a", "b", "c"]);
      collected.sort_unstable();
      assert_eq!(collected, vec!["a", "b", "c"]);
    }

    {
      let mut into_values: IntoValues<String, i32> = map.clone().into_values();
      assert_eq!(into_values.len(), 3);
      assert!(format!("{into_values:?}").contains("10"));
      let mut collected: Vec<i32> = into_values.by_ref().collect();
      assert_eq!(into_values.len(), 0);
      assert_eq!(into_values.next(), None);
      #[cfg(feature = "preserve_order")]
      assert_eq!(collected, vec![10, 20, 30]);
      collected.sort_unstable();
      assert_eq!(collected, vec![10, 20, 30]);
    }

    {
      let mut into_iter: IntoIter<String, i32> = map.into_iter();
      assert_eq!(into_iter.len(), 3);
      assert!(format!("{into_iter:?}").contains(r#"("a", 10)"#));
      let mut collected: Vec<(String, i32)> = into_iter.by_ref().collect();
      assert_eq!(into_iter.len(), 0);
      assert_eq!(into_iter.next(), None);
      #[cfg(feature = "preserve_order")]
      assert_eq!(
        collected,
        vec![("a".to_string(), 10), ("b".to_string(), 20), ("c".to_string(), 30)]
      );
      collected.sort_unstable();
      assert_eq!(
        collected,
        vec![("a".to_string(), 10), ("b".to_string(), 20), ("c".to_string(), 30)]
      );
    }

    assert_eq!(Iter::<String, i32>::default().len(), 0);
    assert_eq!(IterMut::<String, i32>::default().len(), 0);
    assert_eq!(IntoIter::<String, i32>::default().len(), 0);
    assert_eq!(Keys::<String, i32>::default().len(), 0);
    assert_eq!(Values::<String, i32>::default().len(), 0);
    assert_eq!(ValuesMut::<String, i32>::default().len(), 0);
    assert_eq!(IntoKeys::<String, i32>::default().len(), 0);
    assert_eq!(IntoValues::<String, i32>::default().len(), 0);
  }

  #[test]
  fn iterator_trait_bounds() {
    fn assert_iter_traits<I: ExactSizeIterator + FusedIterator + Default>() {}
    fn assert_send_sync<T: Send + Sync>() {}
    fn assert_unwind_safe<T: UnwindSafe>() {}

    assert_send_sync::<Map<String, i32>>();
    assert_send_sync::<Entry<'_, String, i32>>();
    assert_send_sync::<OccupiedEntry<'_, String, i32>>();
    assert_send_sync::<VacantEntry<'_, String, i32>>();
    assert_send_sync::<Iter<'_, String, i32>>();
    assert_send_sync::<IterMut<'_, String, i32>>();
    assert_send_sync::<IntoIter<String, i32>>();
    assert_send_sync::<Keys<'_, String, i32>>();
    assert_send_sync::<Values<'_, String, i32>>();
    assert_send_sync::<ValuesMut<'_, String, i32>>();
    assert_send_sync::<IntoKeys<String, i32>>();
    assert_send_sync::<IntoValues<String, i32>>();

    assert_unwind_safe::<IntoIter<Cell<u32>, Cell<u32>>>();
    assert_unwind_safe::<IntoKeys<Cell<u32>, Cell<u32>>>();
    assert_unwind_safe::<IntoValues<Cell<u32>, Cell<u32>>>();

    #[derive(Hash, Eq, PartialEq)]
    struct NonCloneNonDebug(i32);

    assert_iter_traits::<Iter<'_, NonCloneNonDebug, NonCloneNonDebug>>();
    assert_iter_traits::<IterMut<'_, NonCloneNonDebug, NonCloneNonDebug>>();
    assert_iter_traits::<IntoIter<NonCloneNonDebug, NonCloneNonDebug>>();
    assert_iter_traits::<Keys<'_, NonCloneNonDebug, NonCloneNonDebug>>();
    assert_iter_traits::<Values<'_, NonCloneNonDebug, NonCloneNonDebug>>();
    assert_iter_traits::<ValuesMut<'_, NonCloneNonDebug, NonCloneNonDebug>>();
    assert_iter_traits::<IntoKeys<NonCloneNonDebug, NonCloneNonDebug>>();
    assert_iter_traits::<IntoValues<NonCloneNonDebug, NonCloneNonDebug>>();

    // `Iter`, `Keys`, and `Values` implement `Clone` without requiring `K: Clone` or `V: Clone`
    let mut map: Map<NonCloneNonDebug, NonCloneNonDebug> = Map::new();
    map.insert(NonCloneNonDebug(1), NonCloneNonDebug(2));
    assert_eq!(map.iter().clone().len(), 1);
    assert_eq!(map.keys().clone().len(), 1);
    assert_eq!(map.values().clone().len(), 1);

    // `Keys` and `IntoKeys` `Debug` impls only require `K: Debug`
    let mut key_debug_map: Map<String, NonCloneNonDebug> = Map::new();
    key_debug_map.insert("k".to_string(), NonCloneNonDebug(1));
    assert_eq!(format!("{:?}", key_debug_map.keys()), r#"["k"]"#);
    assert_eq!(format!("{:?}", key_debug_map.into_keys()), r#"["k"]"#);

    // `Values`, `ValuesMut`, and `IntoValues` `Debug` impls only require `V: Debug`
    let mut val_debug_map: Map<NonCloneNonDebug, i32> = Map::new();
    val_debug_map.insert(NonCloneNonDebug(1), 42);
    assert_eq!(format!("{:?}", val_debug_map.values()), "[42]");
    assert_eq!(format!("{:?}", val_debug_map.values_mut()), "[42]");
    assert_eq!(format!("{:?}", val_debug_map.into_values()), "[42]");
  }

  #[test]
  fn retain_without_hash_eq_and_order() {
    struct NoHash(u32);

    let mut empty: Map<NoHash, u32> = Map::new();
    empty.retain(|k, v| k.0 == *v);
    assert!(empty.is_empty());

    let mut map: Map<String, i32> = Map::from([
      ("a".to_string(), 1),
      ("b".to_string(), 2),
      ("c".to_string(), 3),
      ("d".to_string(), 4),
    ]);
    map.retain(|_, v| {
      *v *= 10;
      *v != 20
    });
    assert_eq!(map.len(), 3);
    assert_eq!(map.get("a"), Some(&10));
    assert_eq!(map.get("b"), None);
    assert_eq!(map.get("c"), Some(&30));
    assert_eq!(map.get("d"), Some(&40));
    #[cfg(feature = "preserve_order")]
    assert_eq!(map.keys().map(String::as_str).collect::<Vec<_>>(), vec!["a", "c", "d"]);
  }

  #[test]
  fn debug_formatting() {
    let empty: Map<&str, i32> = Map::new();
    assert_eq!(format!("{empty:?}"), "{}");

    let single = Map::from([("a", 1)]);
    assert_eq!(format!("{single:?}"), r#"{"a": 1}"#);

    let pair = Map::from([("a", 1), ("b", 2)]);
    let pair_debug = format!("{pair:?}");
    #[cfg(feature = "preserve_order")]
    assert_eq!(pair_debug, r#"{"a": 1, "b": 2}"#);
    #[cfg(not(feature = "preserve_order"))]
    assert!(pair_debug == r#"{"a": 1, "b": 2}"# || pair_debug == r#"{"b": 2, "a": 1}"#);
  }

  #[test]
  fn clone_from() {
    let source = Map::from([("a", 1), ("b", 2), ("c", 3)]);
    let mut dest = Map::from([("b", 99), ("z", 100)]);
    dest.clone_from(&source);
    assert_eq!(dest, source);
    assert!(!dest.contains_key("z"));
    #[cfg(feature = "preserve_order")]
    assert_eq!(
      dest.iter().map(|(k, v)| (*k, *v)).collect::<Vec<_>>(),
      vec![("a", 1), ("b", 2), ("c", 3)]
    );

    let empty: Map<&str, i32> = Map::new();
    dest.clone_from(&empty);
    assert!(dest.is_empty());
  }

  #[test]
  fn from_array_and_extend_refs() {
    let from_empty: Map<&str, i32> = Map::from([]);
    assert!(from_empty.is_empty());

    let from_dup = Map::from([("a", 1), ("b", 2), ("a", 10)]);
    assert_eq!(from_dup.len(), 2);
    assert_eq!(from_dup["a"], 10);
    assert_eq!(from_dup["b"], 2);
    #[cfg(feature = "preserve_order")]
    assert_eq!(from_dup.keys().copied().collect::<Vec<_>>(), vec!["a", "b"]);

    let mut extended = Map::from([("a", 1), ("b", 2)]);
    let extra = Map::from([("b", 20), ("c", 3)]);
    extended.extend(&extra);
    extended.extend([(&"d", &4)]);
    assert_eq!(extended.len(), 4);
    assert_eq!(extended["a"], 1);
    assert_eq!(extended["b"], 20);
    assert_eq!(extended["c"], 3);
    assert_eq!(extended["d"], 4);
    #[cfg(feature = "preserve_order")]
    assert_eq!(extended.keys().copied().collect::<Vec<_>>(), vec!["a", "b", "c", "d"]);
  }
}
