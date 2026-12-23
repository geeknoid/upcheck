//! End-to-end tests for build-wide contract override `--cfg` flags and feature isolation.

#![cfg_attr(
    upcheck_disable_contracts,
    expect(
        clippy::missing_const_for_fn,
        reason = "functions appear const-eligible only when upcheck_disable_contracts strips checks"
    )
)]

use upcheck::requires;

#[requires(x > 0, "x must be positive")]
fn must_be_positive(x: i32) -> i32 {
    x
}

#[cfg(all(not(upcheck_disable_contracts), not(upcheck_override_log)))]
#[test]
#[should_panic(expected = "x must be positive")]
fn contracts_panic_even_when_override_log_feature_is_enabled_without_cfg() {
    // Enabling Cargo features (including `--features override_log` / `--all-features`)
    // without the explicit build-wide `--cfg` flag cannot silently disable or downgrade contracts.
    let _ = must_be_positive(-1);
}

#[cfg(upcheck_disable_contracts)]
#[test]
fn disable_contracts_cfg_strips_checks() {
    assert_eq!(must_be_positive(-5), -5);
}

#[cfg(all(upcheck_override_debug, not(upcheck_disable_contracts), not(upcheck_override_log)))]
#[test]
#[should_panic(expected = "x must be positive")]
fn override_debug_cfg_still_panics_in_debug_builds() {
    assert_eq!(must_be_positive(1), 1);
    let _ = must_be_positive(-1);
}

#[cfg(all(upcheck_override_log, feature = "override_log", not(upcheck_disable_contracts)))]
#[test]
fn override_log_cfg_logs_violation_without_panicking() {
    use std::sync::Mutex;

    struct RecordingLogger;

    static MESSAGES: Mutex<Vec<String>> = Mutex::new(Vec::new());

    impl log::Log for RecordingLogger {
        fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
            true
        }

        fn log(&self, record: &log::Record<'_>) {
            if let Ok(mut guard) = MESSAGES.lock() {
                guard.push(format!("{}: {}", record.level(), record.args()));
            }
        }

        fn flush(&self) {}
    }

    static LOGGER: RecordingLogger = RecordingLogger;
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(log::LevelFilter::Error);

    assert_eq!(must_be_positive(-7), -7);

    let recorded = MESSAGES.lock().expect("lock recorded log messages");
    assert!(
        recorded.iter().any(|msg| msg.contains("ERROR: x must be positive")),
        "expected logged violation, got: {recorded:?}"
    );
}
