//! The [`Invariant`] trait for types with checkable domain invariants.

/// A type with a checkable domain invariant.
///
/// Implement this trait directly, with [`#[invariant(...)]`](macro@crate::invariant) on a struct,
/// or with generated protobuf bindings from `upcheck-prost`. Wrap values in
/// [`Validated<T>`](crate::Validated) to prove at the type level that the invariant passed at a
/// boundary.
pub trait Invariant {
    /// Returns `true` when `self` satisfies its domain invariant.
    fn is_valid(&self) -> bool;
}
