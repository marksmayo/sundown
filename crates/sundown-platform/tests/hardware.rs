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
    assert!(sundown_platform::timezone_name().is_none_or(|z| z.contains('/') || z == "UTC"));
}
