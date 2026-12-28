//! The shipped config default and the settings it parses into.

use super::commands::Settings;
use super::toml_lite::{self, Document};

/// The default `config/rueessentials/config.toml` the game writes when missing.
pub const DEFAULT_CONFIG_TOML: &str = r#"# RuEssentials settings. See https://github.com/Anhelm/RuEssentials.
# The prefix put in front of every RuEssentials feedback line.
chat-prefix = "[RuEssentials] "

# Seconds a /tpa or /tphere request stays open.
tpa-timeout-secs = 60

# Limits the integer permission nodes fall back to when the handler has no
# stored rule for a player (rueessentials.homes-limit / .warps-limit).
default-homes-limit = 3
default-warps-limit = 10
"#;

/// Parses `config.toml` into the runtime settings and the chat prefix.
pub fn parse_config(text: &str) -> Result<(Settings, String), String> {
    let doc = toml_lite::parse(text)?;
    Ok(config_from_document(&doc))
}

/// Applies a parsed document (shared by parse and reload).
pub fn config_from_document(doc: &Document) -> (Settings, String) {
    let mut settings = Settings::default();
    let mut prefix = "[RuEssentials] ".to_owned();
    if let Some(text) = doc.str("", "chat-prefix") {
        prefix = text.to_owned();
    }
    if let Some(secs) = doc.int("", "tpa-timeout-secs") {
        settings.tpa_timeout = secs.clamp(5, 3600);
    }
    if let Some(limit) = doc.int("", "default-homes-limit") {
        settings.default_homes_limit = limit.clamp(0, 10_000);
    }
    if let Some(limit) = doc.int("", "default-warps-limit") {
        settings.default_warps_limit = limit.clamp(0, 10_000);
    }
    (settings, prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_parses() {
        let (settings, prefix) = parse_config(DEFAULT_CONFIG_TOML).unwrap();
        assert_eq!(prefix, "[RuEssentials] ");
        assert_eq!(settings.tpa_timeout, 60);
        assert_eq!(settings.default_homes_limit, 3);
        assert_eq!(settings.default_warps_limit, 10);
    }

    #[test]
    fn values_are_clamped() {
        let (settings, _) = parse_config("tpa-timeout-secs = 1\ndefault-homes-limit = -5\n").unwrap();
        assert_eq!(settings.tpa_timeout, 5);
        assert_eq!(settings.default_homes_limit, 0);
    }

    #[test]
    fn broken_config_reports_the_line() {
        assert_eq!(
            parse_config("chat-prefix =\n"),
            Err("line 1: missing value".to_owned())
        );
    }
}
