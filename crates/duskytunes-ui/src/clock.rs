//! Local time without a date library, using the C library's time zone.
pub fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

fn local(ms: f64) -> libc::tm {
    let t = (ms / 1000.0) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are to live locals; localtime_r writes only `tm`.
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm
}

pub fn hour() -> u32 {
    local(now_ms()).tm_hour as u32
}

/// The hour and the minute.
pub fn now() -> (u32, u32) {
    let t = local(now_ms());
    (t.tm_hour as u32, t.tm_min as u32)
}

/// The time of day as `21:47`.
pub fn of_day() -> String {
    let t = local(now_ms());
    format!("{:02}:{:02}", t.tm_hour, t.tm_min)
}

/// This month as `2026-12`.
pub fn month() -> String {
    let t = local(now_ms());
    format!("{:04}-{:02}", t.tm_year + 1900, t.tm_mon + 1)
}

pub fn stamp(ms: f64) -> String {
    let t = local(ms);
    format!("{:02}-{:02} {:02}:{:02}:{:02}", t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec)
}
