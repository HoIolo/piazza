/// Formats milliseconds into React's short Chinese duration: `1天2时3分4秒` / `17秒` / `0秒`.
pub fn format_duration(ms: u64) -> String {
    let mut seconds = ms / 1000;
    let units = [(86_400, "天"), (3_600, "时"), (60, "分"), (1, "秒")];
    let mut out = String::new();
    for (size, suffix) in units {
        let value = seconds / size;
        seconds %= size;
        if value > 0 {
            out.push_str(&format!("{value}{suffix}"));
        }
    }
    if out.is_empty() { "0秒".into() } else { out }
}

/// Formats epoch milliseconds as local `M月D日 HH:MM` matching React `formatTimestamp`.
pub fn format_timestamp(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let (month, day, hour, min) = local_mdhm(secs);
    format!("{month}月{day}日 {hour:02}:{min:02}")
}

/// Parses an ISO-8601 UTC timestamp like `2026-12-01T12:34:56.789Z` into epoch milliseconds.
pub fn parse_iso_ms(raw: &str) -> Option<u64> {
    let s = raw.trim();
    let (date, rest) = s.split_once('T')?;
    let mut dp = date.split('-');
    let y: i64 = dp.next()?.parse().ok()?;
    let m: u32 = dp.next()?.parse().ok()?;
    let d: u32 = dp.next()?.parse().ok()?;
    let time_part = rest.trim_end_matches('Z');
    let (hms, frac) = time_part
        .split_once('.')
        .map_or((time_part, "0"), |(a, b)| (a, b));
    let mut tp = hms.split(':');
    let hh: u64 = tp.next()?.parse().ok()?;
    let mm: u64 = tp.next()?.parse().ok()?;
    let ss: u64 = tp.next()?.split(['+', '-']).next()?.parse().ok()?;
    let days = days_from_civil(y, m, d);
    let secs = days * 86_400 + (hh * 3600 + mm * 60 + ss) as i64;
    if secs < 0 {
        return None;
    }
    let ms_digits: String = frac
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .take(3)
        .collect();
    let ms_pad = format!("{ms_digits:0<3}");
    let millis: u64 = ms_pad.parse().unwrap_or(0);
    Some(secs as u64 * 1000 + millis)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + u64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (y + i64::from(m <= 2), m, d)
}

#[cfg(windows)]
fn local_mdhm(secs: i64) -> (u32, u32, u32, u32) {
    #[repr(C)]
    #[derive(Default)]
    struct Tm {
        sec: i32,
        min: i32,
        hour: i32,
        mday: i32,
        mon: i32,
        year: i32,
        wday: i32,
        yday: i32,
        isdst: i32,
    }
    unsafe extern "C" {
        fn _localtime64_s(tm: *mut Tm, time: *const i64) -> i32;
    }
    let mut tm = Tm::default();
    let ok = unsafe { _localtime64_s(&mut tm, &secs) == 0 };
    if ok {
        return (
            (tm.mon + 1).max(1) as u32,
            tm.mday.max(1) as u32,
            tm.hour.max(0) as u32,
            tm.min.max(0) as u32,
        );
    }
    utc_mdhm(secs)
}

#[cfg(unix)]
fn local_mdhm(secs: i64) -> (u32, u32, u32, u32) {
    #[repr(C)]
    #[derive(Default)]
    struct Tm {
        sec: i32,
        min: i32,
        hour: i32,
        mday: i32,
        mon: i32,
        year: i32,
        wday: i32,
        yday: i32,
        isdst: i32,
        gmtoff: isize,
        zone: usize,
    }
    unsafe extern "C" {
        fn localtime_r(time: *const i64, tm: *mut Tm) -> *mut Tm;
    }
    let mut tm = Tm::default();
    let ptr = unsafe { localtime_r(&secs, &mut tm) };
    if !ptr.is_null() {
        return (
            (tm.mon + 1).max(1) as u32,
            tm.mday.max(1) as u32,
            tm.hour.max(0) as u32,
            tm.min.max(0) as u32,
        );
    }
    utc_mdhm(secs)
}

#[cfg(not(any(windows, unix)))]
fn local_mdhm(secs: i64) -> (u32, u32, u32, u32) {
    utc_mdhm(secs)
}

fn utc_mdhm(secs: i64) -> (u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400) as u32;
    let (_, m, d) = civil_from_days(days);
    (m, d, rem / 3600, (rem % 3600) / 60)
}
