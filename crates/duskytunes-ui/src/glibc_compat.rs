//! glibc 2.43 and 2.44 moved these to new symbol versions, so a window built on current Arch would
//! refuse to start on older glibc (Void ships 2.41). Defined here, they are never imported from
//! libm. The daemon does the same (`crates/duskytunesd/src/glibc_compat.rs`).

macro_rules! own {
    ($($name:ident($($arg:ident),+) -> $t:ty;)+) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name($($arg: $t),+) -> $t {
            libm::$name($($arg),+)
        }
    )+};
}

own! {
    sinh(x) -> f64;
    cosh(x) -> f64;
    sinhf(x) -> f32;
    coshf(x) -> f32;
    acoshf(x) -> f32;
    asinf(x) -> f32;
    acosf(x) -> f32;
    atan2f(y, x) -> f32;
}
