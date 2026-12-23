//! The [`Validated<T>`] read-only wrapper for values that passed their [`Invariant`] check.

use core::any;
use core::ops::Deref;

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::{Invariant, Violation, ViolationDetail};

/// A read-only wrapper that proves `T` satisfied its [`Invariant`] at construction time.
///
/// `Validated<T>` does not implement `DerefMut`. Callers cannot mutate the inner value into an
/// invalid state while wrapped:
///
/// ```compile_fail
/// use upcheck::{Invariant, Validated};
///
/// struct Positive(i32);
/// impl Invariant for Positive {
///     fn is_valid(&self) -> bool { self.0 > 0 }
/// }
///
/// let mut v = Validated::new(Positive(5));
/// v.0 = -1;
/// ```
///
/// Similarly, `#[invariant]` structs do not allow mutating inner fields, and invalid macro forms
/// produce compile-time diagnostics:
///
/// ```compile_fail,E0594
/// use upcheck::invariant;
///
/// #[invariant(self.0 > 0)]
/// struct Port(u16);
///
/// let mut p = Port::new(80);
/// *p = 0;
/// ```
///
/// ```compile_fail
/// use upcheck::invariant;
///
/// #[invariant(self.0 > 0)]
/// struct Pair(u8, u8);
/// ```
///
/// ```compile_fail
/// use upcheck::contract_trait;
///
/// struct Foo;
///
/// #[contract_trait]
/// impl Foo {
///     fn bar(&self) {}
/// }
/// ```
///
/// ```compile_fail
/// use upcheck::ensures;
///
/// #[ensures(ret == old(a, b))]
/// fn bad_old(a: i32, b: i32) -> i32 { a + b }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Validated<T>(T);

impl<T: Invariant> Validated<T> {
    /// Validates `value` with [`Invariant::is_valid`] and wraps it in [`Validated<T>`].
    ///
    /// # Errors
    ///
    /// Returns [`Violation`] if `value.is_valid()` returns `false`.
    #[inline(always)]
    #[expect(
        clippy::inline_always,
        reason = "hoists invariant check into the call site for optimizer elimination"
    )]
    pub fn try_new(value: T) -> Result<Self, Violation> {
        if value.is_valid() {
            Ok(Self(value))
        } else {
            Err(Violation::from_static(
                const { &ViolationDetail::for_type::<T>("Invariant::is_valid", None) },
            ))
        }
    }

    /// Validates `value` at the call site and wraps it in [`Validated<T>`].
    ///
    /// # Panics
    ///
    /// Panics if `value.is_valid()` returns `false`.
    #[inline(always)]
    #[must_use]
    #[expect(
        clippy::inline_always,
        reason = "hoists invariant check into the call site for optimizer elimination"
    )]
    pub fn new(value: T) -> Self {
        assert!(value.is_valid(), "Invariant of `{}` violated", any::type_name::<T>());
        Self(value)
    }
}

impl<T> Validated<T> {
    /// Returns a shared reference to the validated inner value.
    ///
    /// This is an associated function so it does not shadow a `get` method on `T` through
    /// [`Deref`].
    #[inline]
    #[must_use]
    pub const fn get(this: &Self) -> &T {
        &this.0
    }

    /// Consumes the wrapper and returns the inner value.
    ///
    /// This is an associated function so it does not shadow an `into_inner` method on `T` through
    /// [`Deref`].
    #[inline]
    #[must_use]
    pub fn into_inner(this: Self) -> T {
        this.0
    }
}

impl<T> Deref for Validated<T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> AsRef<T> for Validated<T> {
    #[inline]
    fn as_ref(&self) -> &T {
        &self.0
    }
}

#[cfg(feature = "serde")]
impl<T: Serialize> Serialize for Validated<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.0.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de, T: Deserialize<'de> + Invariant> Deserialize<'de> for Validated<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = T::deserialize(deserializer)?;
        Self::try_new(value).map_err(de::Error::custom)
    }
}
