//! Durations and times: the `/ruc mute` time argument and the remaining-time
//! formatter. Wall-clock comes from the glue layer (`SystemTime`), the core
//! stays pure by taking `now` explicitly.

/// Parses a duration argument: `45s`, `30m`, `2h`, `7d`, or `perm`/`forever`
/// (permanent). Returns `None` for permanent, `Some(seconds)` otherwise,
/// `Err` for anything it cannot read.
pub fn parse_duration(text: &str) -> Result<Option<i64>, String> {
    let text = text.trim().to_lowercase();
    if matches!(text.as_str(), "perm" | "permanent" | "forever" | "навсегда") {
        return Ok(None);
    }
    let (digits, unit) = text.split_at(text.len().saturating_sub(1));
    if digits.is_empty() || digits.bytes().any(|b| !b.is_ascii_digit()) {
        return Err(format!(
            "'{}' is not a duration (30m, 2h, 7d, perm)",
            text
        ));
    }
    let seconds = match unit {
        "s" | "с" => 1,
        "m" | "м" => 60,
        "h" | "ч" => 3600,
        "d" | "д" => 86_400,
        "w" | "н" => 604_800,
        _ => return Err(format!("'{}' is not a duration (30m, 2h, 7d, perm)", text)),
    };
    let value: i64 = digits
        .parse()
        .map_err(|_| format!("'{}' is not a duration (30m, 2h, 7d, perm)", text))?;
    if value <= 0 {
        return Err("the duration must be positive".to_owned());
    }
    Ok(Some(value.saturating_mul(seconds)))
}

/// The remaining time as a human string (`2h 5m`, `45s`, `0s` when over).
pub fn format_remaining(until: i64, now: i64) -> String {
    let left = (until - now).max(0);
    let days = left / 86_400;
    let hours = (left % 86_400) / 3_600;
    let minutes = (left % 3_600) / 60;
    let seconds = left % 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{}d", days));
    }
    if hours > 0 {
        parts.push(format!("{}h", hours));
    }
    if minutes > 0 {
        parts.push(format!("{}m", minutes));
    }
    if parts.is_empty() || (days == 0 && hours == 0 && seconds > 0 && parts.len() < 2) {
        parts.push(format!("{}s", seconds));
    }
    parts.join(" ")
}

/// A duration length as a human string (`90` → `1m 30s`).
pub fn format_seconds(total: i64) -> String {
    format_remaining(total, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_units_and_perm() {
        assert_eq!(parse_duration("30m").unwrap(), Some(1800));
        assert_eq!(parse_duration("2h").unwrap(), Some(7200));
        assert_eq!(parse_duration("7d").unwrap(), Some(604_800));
        assert_eq!(parse_duration("45s").unwrap(), Some(45));
        assert_eq!(parse_duration("2w").unwrap(), Some(1_209_600));
        assert_eq!(parse_duration("perm").unwrap(), None);
        assert_eq!(parse_duration("навсегда").unwrap(), None);
        assert_eq!(parse_duration("PERM").unwrap(), None);
    }

    #[test]
    fn refuses_garbage() {
        assert!(parse_duration("30").is_err());
        assert!(parse_duration("m30").is_err());
        assert!(parse_duration("0m").is_err());
        assert!(parse_duration("30x").is_err());
        assert!(parse_duration("").is_err());
    }

    #[test]
    fn formats_remaining() {
        assert_eq!(format_remaining(7200, 3600), "1h");
        assert_eq!(format_remaining(3665, 0), "1h 1m");
        assert_eq!(format_remaining(61, 0), "1m 1s");
        assert_eq!(format_remaining(900_610, 10), "10d 10h 10m");
        assert_eq!(format_remaining(0, 100), "0s");
    }
}
