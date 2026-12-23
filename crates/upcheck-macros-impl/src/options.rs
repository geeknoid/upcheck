//! Build-wide expansion options controlling contract code generation.

/// Build-wide options that control contract code generation.
#[expect(clippy::struct_excessive_bools, reason = "mirrors build-wide --cfg and feature flags")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ExpandOptions {
    /// Strips all contract checks (`--cfg upcheck_disable_contracts`).
    pub disable_contracts: bool,
    /// Converts `Always` contracts to `Debug` (`--cfg upcheck_override_debug`).
    pub override_debug: bool,
    /// Logs contract violations instead of a panic (`--cfg upcheck_override_log`).
    pub override_log: bool,
    /// Lowers contracts to Kani verification attributes and checks (`--cfg upcheck_kani`).
    pub kani: bool,
    /// Enables opt-in validating `serde` impls on `#[invariant(serde, ...)]` structs (`feature = "serde"`).
    pub serde: bool,
}

impl ExpandOptions {
    /// Builds options from the active build-wide `--cfg` and feature flags.
    #[must_use]
    pub const fn from_features() -> Self {
        Self {
            disable_contracts: cfg!(upcheck_disable_contracts),
            override_debug: cfg!(upcheck_override_debug),
            override_log: cfg!(upcheck_override_log),
            kani: cfg!(upcheck_kani),
            serde: cfg!(feature = "serde"),
        }
    }
}
