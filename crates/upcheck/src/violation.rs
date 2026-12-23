//! Invariant violation error types: [`ViolationDetail`] and [`Violation`].

use core::any;
use core::error::Error;
use core::fmt::{self, Debug, Display, Formatter};
use core::hash::{Hash, Hasher};

#[derive(Clone, Copy)]
enum TypeName {
    Literal(&'static str),
    Fn(fn() -> &'static str),
}

/// Static metadata for a failed [`Invariant`](crate::Invariant) check.
#[derive(Clone, Copy)]
pub struct ViolationDetail {
    type_name: TypeName,
    condition: &'static str,
    message: Option<&'static str>,
}

impl ViolationDetail {
    /// Creates a new static invariant violation descriptor with a literal type name.
    #[inline]
    #[must_use]
    pub const fn new(type_name: &'static str, condition: &'static str, message: Option<&'static str>) -> Self {
        Self {
            type_name: TypeName::Literal(type_name),
            condition,
            message,
        }
    }

    /// Creates a static invariant violation descriptor that resolves its type name with
    /// [`core::any::type_name::<T>`].
    #[inline]
    #[must_use]
    pub const fn for_type<T>(condition: &'static str, message: Option<&'static str>) -> Self {
        Self {
            type_name: TypeName::Fn(any::type_name::<T>),
            condition,
            message,
        }
    }

    #[inline]
    fn type_name(&self) -> &'static str {
        match self.type_name {
            TypeName::Literal(name) => name,
            TypeName::Fn(f) => f(),
        }
    }
}

impl Debug for ViolationDetail {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViolationDetail")
            .field("type_name", &self.type_name())
            .field("condition", &self.condition)
            .field("message", &self.message)
            .finish()
    }
}

impl PartialEq for ViolationDetail {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.type_name() == other.type_name() && self.condition == other.condition && self.message == other.message
    }
}

impl Eq for ViolationDetail {}

impl Hash for ViolationDetail {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.type_name().hash(state);
        self.condition.hash(state);
        self.message.hash(state);
    }
}

/// Error returned when a value fails its [`Invariant`](crate::Invariant) check.
///
/// Wraps a `&'static ViolationDetail` pointer (8 bytes on 64-bit targets) so `Result<T, Violation>`
/// stays small enough to return in registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Violation(&'static ViolationDetail);

impl Violation {
    /// Creates a new invariant violation record from a static descriptor.
    #[inline]
    #[must_use]
    pub const fn from_static(detail: &'static ViolationDetail) -> Self {
        Self(detail)
    }

    /// Returns the name of the type whose invariant was violated.
    #[inline]
    #[must_use]
    pub fn type_name(self) -> &'static str {
        self.0.type_name()
    }

    /// Returns the stringified invariant expression that evaluated to `false`.
    #[inline]
    #[must_use]
    pub const fn condition(self) -> &'static str {
        self.0.condition
    }

    /// Returns the optional human-readable failure message.
    #[inline]
    #[must_use]
    pub const fn message(self) -> Option<&'static str> {
        self.0.message
    }
}

impl Display for Violation {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if let Some(msg) = self.0.message {
            write!(f, "invariant of `{}` violated: {msg}", self.type_name())
        } else {
            write!(f, "invariant of `{}` violated: {}", self.type_name(), self.0.condition)
        }
    }
}

impl Error for Violation {}
