//! Runs the `GammaBackend` contract against the real displays of the machine.
//! Opt-in (`cargo test -p sundown-platform -- --ignored`): it rewrites each
//! display's current ramp unchanged, which is invisible but touches hardware.

#[test]
#[ignore = "touches real display hardware"]
fn real_displays_satisfy_backend_contract() {
    let mut backend = sundown_platform::gamma_backend();
    sundown_core::display::contract_tests::verify(backend.as_mut()).unwrap();
}

#[test]
fn services_construct() {
    let _ = sundown_platform::foreground();
    let _ = sundown_platform::activity();
    let _ = sundown_platform::theme();
    let _ = sundown_platform::cursor();
    let _ = sundown_platform::color_range_limited();
    // Any IANA name is fine, including single-word ones like "GMT" or "UTC".
    let zone = sundown_platform::timezone_name();
    assert!(
        zone.as_deref()
            .is_none_or(|z| !z.is_empty() && !z.contains(char::is_whitespace)),
        "unexpected time zone name {zone:?}"
    );
}
