//! Local time without a date library: the C library knows the time zone.
pub fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

pub fn hour() -> u32 {
    let t = (now_ms() / 1000.0) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are to live locals; localtime_r writes only `tm`.
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm.tm_hour as u32
}
