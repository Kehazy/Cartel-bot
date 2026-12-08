//! Types partagés entre le bot, le backend et la base de données.

pub mod events;
pub mod guild_config;
pub mod settings;
pub mod snowflake;

pub use events::{EventBus, LiveEvent, LogCategory};
pub use guild_config::*;
pub use settings::Settings;
pub use snowflake::Sf;

/// Horodatage UNIX actuel en secondes.
pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Jour courant (UTC) au format AAAA-MM-JJ, utilisé pour les statistiques.
pub fn today() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

/// Analyse une durée humaine du type `1d2h30m10s` ou `45m`.
/// Un nombre seul est interprété en minutes.
pub fn parse_duration(input: &str) -> Option<u64> {
    let s = input.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }
    if let Ok(n) = s.parse::<u64>() {
        return n.checked_mul(60);
    }
    let mut total: u64 = 0;
    let mut num = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            num.push(c);
            continue;
        }
        if c.is_whitespace() {
            continue;
        }
        let n: u64 = num.parse().ok()?;
        num.clear();
        let mult = match c {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            'd' | 'j' => 86_400,
            'w' => 604_800,
            _ => return None,
        };
        total = total.checked_add(n.checked_mul(mult)?)?;
    }
    if !num.is_empty() {
        return None;
    }
    (total > 0).then_some(total)
}

/// Formatte une durée en secondes de manière lisible (FR).
pub fn format_duration(mut secs: u64) -> String {
    if secs == 0 {
        return "0s".into();
    }
    let mut out = Vec::new();
    for (unit, label) in [(86_400, "j"), (3600, "h"), (60, "min"), (1, "s")] {
        if secs >= unit {
            out.push(format!("{}{}", secs / unit, label));
            secs %= unit;
        }
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("90"), Some(5400));
        assert_eq!(parse_duration("1h30m"), Some(5400));
        assert_eq!(parse_duration("2d"), Some(172_800));
        assert_eq!(parse_duration("1j 2h"), Some(93_600));
        assert_eq!(parse_duration("abc"), None);
        assert_eq!(parse_duration("10x"), None);
        assert_eq!(parse_duration(""), None);
        assert_eq!(format_duration(5400), "1h 30min");
    }
}
