//! The argument types RuEssentials registers: users (online or known),
//! homes, warps, kits — all with completions from the engine.

use mod_api::{CommandArgumentError, CommandArgumentKind, CommandArgumentType, CommandSuggestion, Text};

use super::state;

/// `<user:rueessentials:user>`: a UUID or an account name we have seen.
pub(crate) struct UserArgument;

impl CommandArgumentType for UserArgument {
    fn kind(&self) -> CommandArgumentKind {
        CommandArgumentKind::Word
    }

    fn parse(&self, input: &str) -> Result<String, CommandArgumentError> {
        let found = state::read(|engine| engine.db.user_key(input));
        found.ok_or_else(|| {
            CommandArgumentError::new(Text::literal(format!(
                "'{}' is not a UUID and no player with that name is known yet",
                input.trim()
            )))
        })
    }

    fn suggest(
        &self,
        _sender: Option<&mod_api::CommandSender>,
        prefix: &str,
    ) -> Vec<CommandSuggestion> {
        let typed = prefix.trim().to_lowercase();
        if typed.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        state::read(|engine| {
            for (name, _key) in &engine.db.names {
                if name.starts_with(&typed) {
                    out.push(CommandSuggestion::new(name.clone()));
                }
            }
        });
        out
    }
}

/// `<name:rueessentials:home>`: the sender's own homes.
pub(crate) struct HomeArgument;

impl CommandArgumentType for HomeArgument {
    fn kind(&self) -> CommandArgumentKind {
        CommandArgumentKind::Word
    }

    fn parse(&self, input: &str) -> Result<String, CommandArgumentError> {
        Ok(input.trim().to_lowercase())
    }

    fn suggest(
        &self,
        sender: Option<&mod_api::CommandSender>,
        prefix: &str,
    ) -> Vec<CommandSuggestion> {
        suggest_owned(sender, prefix, |engine, key| engine.homes_of(key))
    }
}

/// `<name:rueessentials:warp>`: the sender's own warps.
pub(crate) struct WarpArgument;

impl CommandArgumentType for WarpArgument {
    fn kind(&self) -> CommandArgumentKind {
        CommandArgumentKind::Word
    }

    fn parse(&self, input: &str) -> Result<String, CommandArgumentError> {
        Ok(input.trim().to_lowercase())
    }

    fn suggest(
        &self,
        sender: Option<&mod_api::CommandSender>,
        prefix: &str,
    ) -> Vec<CommandSuggestion> {
        suggest_owned(sender, prefix, |engine, key| engine.warps_of(key))
    }
}

/// `<name:rueessentials:kit>`: the kit names.
pub(crate) struct KitArgument;

impl CommandArgumentType for KitArgument {
    fn kind(&self) -> CommandArgumentKind {
        CommandArgumentKind::Word
    }

    fn parse(&self, input: &str) -> Result<String, CommandArgumentError> {
        Ok(input.trim().to_lowercase())
    }

    fn suggest(
        &self,
        _sender: Option<&mod_api::CommandSender>,
        prefix: &str,
    ) -> Vec<CommandSuggestion> {
        let typed = prefix.trim().to_lowercase();
        if typed.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        state::read(|engine| {
            for name in engine.db.kit_names() {
                if name.starts_with(&typed) {
                    out.push(CommandSuggestion::new(name));
                }
            }
        });
        out
    }
}

fn suggest_owned(
    sender: Option<&mod_api::CommandSender>,
    prefix: &str,
    names_of: impl Fn(&crate::core::Database, &str) -> Vec<String>,
) -> Vec<CommandSuggestion> {
    let Some(sender) = sender else {
        return Vec::new();
    };
    let typed = prefix.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let key = state::uuid_key(sender.uuid());
    let mut out = Vec::new();
    state::read(|engine| {
        for name in names_of(&engine.db, &key) {
            if name.starts_with(&typed) {
                out.push(CommandSuggestion::new(name));
            }
        }
    });
    out
}
