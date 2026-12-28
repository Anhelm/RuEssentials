//! The Horizon glue: shared engine state behind a lock, file IO, and the
//! per-player runtime maps (wizards, pending requests' buttons).

use std::sync::{Mutex, OnceLock, RwLock};

use crate::core::{self, Database, TpaBoard};
use mod_api::{ConfigPath, ServerHost};

/// The mod id; also the checked file roots' folder (`rueessentials/…`).
pub(crate) const MOD_ID: &str = "rueessentials";
/// The server's database, under the world's mod data root.
pub(crate) const DATABASE_FILE: &str = "rueessentials/database.json";
/// The config file path as the config hooks name it.
pub(crate) const CONFIG_FILE: &str = "rueessentials/config.toml";

/// The engine state one server holds.
pub(crate) struct Engine {
    pub db: Database,
    pub board: TpaBoard,
    pub config: core::Settings,
    /// Chat prefix the glue prepends (from config.toml).
    pub prefix: String,
    pub loaded: bool,
    pub dirty: bool,
}

impl Engine {
    fn fresh() -> Self {
        Self {
            db: Database::default(),
            board: TpaBoard::default(),
            config: core::Settings::default(),
            prefix: "[RuEssentials] ".to_owned(),
            loaded: false,
            dirty: false,
        }
    }
}

pub(crate) fn engine() -> &'static RwLock<Engine> {
    static ENGINE: OnceLock<RwLock<Engine>> = OnceLock::new();
    ENGINE.get_or_init(|| RwLock::new(Engine::fresh()))
}

pub(crate) fn read<R>(f: impl FnOnce(&Engine) -> R) -> R {
    let guard = engine().read().unwrap_or_else(|e| e.into_inner());
    f(&guard)
}

pub(crate) fn write<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    let mut guard = engine().write().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// A UUID as our storage key: plain lowercase hex (32 digits).
pub(crate) fn uuid_key(uuid: u128) -> String {
    format!("{:032x}", uuid)
}

/// The storage key back as a UUID.
pub(crate) fn uuid_of(key: &str) -> Option<u128> {
    if key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
        u128::from_str_radix(key, 16).ok()
    } else {
        None
    }
}

/// Unix seconds now (the core takes `now` explicitly to stay testable).
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The shipped `config.toml` text (used when the file is missing).
pub(crate) fn default_config_toml() -> &'static str {
    crate::core::defaults::DEFAULT_CONFIG_TOML
}

pub(crate) fn read_data_text(host: &dyn ServerHost, file: &str) -> Option<String> {
    let path = ConfigPath::new(file).ok()?;
    let bytes = host.world_data_files().read(&path).ok()?;
    String::from_utf8(bytes).ok()
}

pub(crate) fn write_data_text(host: &dyn ServerHost, file: &str, text: &str) -> Result<(), String> {
    let path =
        ConfigPath::new(file).map_err(|_| format!("invalid data file path '{}'", file))?;
    host.world_data_files()
        .write(&path, text.as_bytes())
        .map_err(|e| format!("cannot write '{}': {}", file, e))
}

/// Loads (or re-reads) the database from `database.json`.
pub(crate) fn load_database(host: &dyn ServerHost) -> Vec<String> {
    let mut notes: Vec<String> = Vec::new();
    write(|state| {
        let text = read_data_text(host, DATABASE_FILE);
        let db = match text.as_deref() {
            Some(text) if !text.trim().is_empty() => {
                match core::json::parse(text).and_then(|value| core::store::from_json(&value)) {
                    Ok(db) => {
                        notes.push(format!("loaded {} from the world data", DATABASE_FILE));
                        db
                    }
                    Err(e) => {
                        notes.push(format!(
                            "'{}' does not parse ({}); keeping the in-memory state",
                            DATABASE_FILE, e
                        ));
                        state.db.clone()
                    }
                }
            }
            _ => {
                notes.push(format!("no '{}' yet; starting fresh", DATABASE_FILE));
                state.dirty = true;
                Database::default()
            }
        };
        state.db = db;
        state.loaded = true;
    });
    notes
}

/// Saves the database when it changed; returns the line worth logging.
pub(crate) fn save_database(host: &dyn ServerHost) -> Option<String> {
    let text = read(|state| {
        if !state.dirty {
            return None;
        }
        Some(core::store::to_json(&state.db).to_string_compact())
    })?;
    match write_data_text(host, DATABASE_FILE, &text) {
        Ok(()) => {
            write(|state| state.dirty = false);
            Some(format!("saved {}", DATABASE_FILE))
        }
        Err(e) => Some(e),
    }
}

/// The per-player kit wizard state (server side of the GUI).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wizard {
    pub kit: String,
    pub cooldown: i64,
    /// The window id `open_menu` returned.
    pub window: i32,
}

/// The wizards one player may run (one at a time).
pub(crate) fn wizards() -> &'static Mutex<std::collections::BTreeMap<String, Wizard>> {
    static WIZARDS: OnceLock<Mutex<std::collections::BTreeMap<String, Wizard>>> = OnceLock::new();
    WIZARDS.get_or_init(|| Mutex::new(std::collections::BTreeMap::new()))
}

pub(crate) fn put_wizard(key: &str, wizard: Wizard) {
    wizards()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key.to_owned(), wizard);
}

pub(crate) fn wizard_of(key: &str) -> Option<Wizard> {
    wizards()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(key)
        .cloned()
}

pub(crate) fn set_wizard_cooldown(key: &str, cooldown: i64) {
    let mut map = wizards().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(wizard) = map.get_mut(key) {
        wizard.cooldown = cooldown;
    }
}

pub(crate) fn drop_wizard(key: &str) {
    wizards().lock().unwrap_or_else(|e| e.into_inner()).remove(key);
}

/// A player's live position as the stored shape.
pub(crate) fn location_of(host: &dyn ServerHost, player: mod_api::PlayerRef) -> crate::core::Location {
    let position = player.entity().position(host).unwrap_or([0.0; 3]);
    let rotation = player.entity().rotation(host).unwrap_or([0.0; 2]);
    let dimension = player
        .dimension(host)
        .map(|d| d.to_string())
        .unwrap_or_else(|| "minecraft:overworld".to_owned());
    crate::core::Location {
        dimension,
        x: position[0],
        y: position[1],
        z: position[2],
        yaw: rotation[0],
        pitch: rotation[1],
    }
}
