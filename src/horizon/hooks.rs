//! The hook handlers the crate root's `Hooks` impl delegates to.

use mod_api::{
    Command, CommandArgumentValue, CommandInvocation, CommandSource, Config, ConfigFile,
    ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, Flow, NodeDefault, PermissionNode,
    PermissionValue, PermissionValueType, RegisterCommandsEvent, RegisterConfigsEvent,
    RegisterNodeCommandsEvent, Registrar, RunModCommandEvent, ServerHost, Text,
};
use mod_api::text::{TextClick, TextStyle};

use super::args::{HomeArgument, KitArgument, UserArgument, WarpArgument};
use super::state::{self, CONFIG_FILE, MOD_ID};

// ----- registration ---------------------------------------------------------

pub(crate) fn register(r: &mut dyn Registrar, _cx: &mod_api::RegistrationContext) {
    r.register_command_argument("rueessentials:user", UserArgument);
    r.register_command_argument("rueessentials:home", HomeArgument);
    r.register_command_argument("rueessentials:warp", WarpArgument);
    r.register_command_argument("rueessentials:kit", KitArgument);
}

pub(crate) fn register_configs(_host: mod_api::HostSide<'_>, event: &mut RegisterConfigsEvent<'_>) {
    event.configs.push(
        Config::new(MOD_ID, ConfigKind::Common, state::default_config_toml()).file(CONFIG_FILE),
    );
}

pub(crate) fn config_loading(_host: mod_api::HostSide<'_>, event: &mut ConfigLoadingEvent<'_>) {
    apply_config(event.config);
}

pub(crate) fn config_reloading(_host: mod_api::HostSide<'_>, event: &mut ConfigReloadingEvent<'_>) {
    apply_config(event.config);
}

fn apply_config(config: &ConfigFile) {
    if config.mod_id != MOD_ID || config.file != CONFIG_FILE {
        return;
    }
    match crate::core::defaults::parse_config(&config.text) {
        Ok((settings, prefix)) => {
            state::write(|engine| {
                engine.config = settings;
                engine.prefix = prefix;
            });
            log("config.toml applied");
        }
        Err(e) => log(format!("config.toml refused, keeping the previous one: {}", e)),
    }
}

// ----- lifecycle ------------------------------------------------------------

pub(crate) fn server_started(host: &mut dyn ServerHost, _event: &mut mod_api::ServerStartedEvent) {
    for note in state::load_database(host) {
        log(note);
    }
    if let Some(note) = state::save_database(host) {
        log(note);
    }
}

pub(crate) fn server_stopping(host: &mut dyn ServerHost, _event: &mut mod_api::ServerStoppingEvent) {
    if let Some(note) = state::save_database(host) {
        log(note);
    }
}

pub(crate) fn player_logged_in(
    host: &mut dyn ServerHost,
    event: &mut mod_api::PlayerLoggedInEvent<'_>,
) {
    let key = state::uuid_key(event.player);
    let changed = state::write(|engine| {
        let known = engine
            .db
            .names
            .iter()
            .find(|(_, k)| k.as_str() == key)
            .map(|(name, _)| name.clone());
        if known.as_deref() == Some(event.name.to_lowercase().as_str()) {
            false
        } else {
            engine.db.name_set(event.name, &key);
            engine.dirty = true;
            true
        }
    });
    if changed {
        if let Some(note) = state::save_database(host) {
            log(note);
        }
    }
}

// ----- permission nodes -----------------------------------------------------

/// `(node name, default operator level)` pairs this mod declares. Boolean
/// nodes gate usages; the two integer nodes carry the homes/warps limits.
const BOOLEAN_NODES: &[(&str, u8)] = &[
    ("home", 0),
    ("sethome", 0),
    ("delhome", 0),
    ("othome", 3),
    ("spawn", 0),
    ("setspawn", 3),
    ("warp", 0),
    ("warp-others", 2),
    ("setwarp", 0),
    ("delwarp", 0),
    ("delothwarp", 3),
    ("addlimitwarp", 3),
    ("tp", 2),
    ("tpa", 0),
    ("tphere", 0),
    ("kit", 0),
    ("kit-create", 3),
    ("enderchest", 0),
];

pub(crate) fn permission_gather_nodes(event: &mut mod_api::PermissionGatherNodesEvent<'_>) {
    for (name, level) in BOOLEAN_NODES {
        let node =
            PermissionNode::new(format!("rueessentials.{name}"), PermissionValueType::Boolean);
        let _ = event
            .nodes
            .add(node, NodeDefault::Level(node_level(*level)));
    }
    let homes = PermissionNode::new("rueessentials.homes-limit", PermissionValueType::Integer);
    let _ = event
        .nodes
        .add(homes, NodeDefault::Value(PermissionValue::Integer(3)));
    let warps = PermissionNode::new("rueessentials.warps-limit", PermissionValueType::Integer);
    let _ = event
        .nodes
        .add(warps, NodeDefault::Value(PermissionValue::Integer(10)));
}

fn node_level(level: u8) -> mod_api::PermissionLevel {
    match level {
        0 => mod_api::PermissionLevel::All,
        1 => mod_api::PermissionLevel::Moderators,
        2 => mod_api::PermissionLevel::Gamemasters,
        3 => mod_api::PermissionLevel::Admins,
        _ => mod_api::PermissionLevel::Owners,
    }
}

// ----- commands -------------------------------------------------------------

/// `(usage, node name without the `rueessentials.` prefix)` pairs; every
/// usage is node-gated.
const USAGES: &[(&str, &str)] = &[
    ("home", "home"),
    ("home list", "home"),
    ("home [name:rueessentials:home]", "home"),
    ("sethome <name:word>", "sethome"),
    ("delhome <name:rueessentials:home>", "delhome"),
    ("othome <user:rueessentials:user>", "othome"),
    ("othome <user:rueessentials:user> <name:word>", "othome"),
    ("spawn", "spawn"),
    ("setspawn", "setspawn"),
    ("warp", "warp"),
    ("warp <name:rueessentials:warp>", "warp"),
    ("warp <user:rueessentials:user> <name:word>", "warp-others"),
    ("setwarp <name:word>", "setwarp"),
    ("delwarp <name:rueessentials:warp>", "delwarp"),
    ("delothwarp <user:rueessentials:user> <name:word>", "delothwarp"),
    (
        "addlimitwarp <user:rueessentials:user> <amount:integer(-1000,1000)>",
        "addlimitwarp",
    ),
    ("tp <coords:vec3>", "tp"),
    ("tp <who:rueessentials:user> <coords:vec3>", "tp"),
    ("tpa <user:rueessentials:user>", "tpa"),
    ("tphere <user:rueessentials:user>", "tphere"),
    ("kit", "kit"),
    ("kit list", "kit"),
    ("kit info <name:rueessentials:kit>", "kit"),
    ("kit <name:rueessentials:kit>", "kit"),
    ("kit create <name:word> [cooldown:integer(0,31536000)]", "kit-create"),
    ("kit delete <name:rueessentials:kit>", "kit-create"),
    ("enderchest", "enderchest"),
    ("ec", "enderchest"),
    ("rue tpa accept <id:word>", "tpa"),
    ("rue tpa deny <id:word>", "tpa"),
];

pub(crate) fn register_node_commands(
    _host: &mut dyn ServerHost,
    event: &mut RegisterNodeCommandsEvent<'_>,
) {
    for (usage, node_name) in USAGES {
        let node = PermissionNode::new(
            format!("rueessentials.{node_name}"),
            PermissionValueType::Boolean,
        );
        event.commands.push(Command::op(usage, 3).with_node(&node));
    }
}

pub(crate) fn register_commands(
    _host: &mut dyn ServerHost,
    _event: &mut RegisterCommandsEvent<'_>,
) {
    // Every usage of this mod is node-gated; nothing public to add.
}

pub(crate) fn run_mod_command(
    host: &mut dyn ServerHost,
    event: &mut RunModCommandEvent<'_>,
) -> Flow {
    let invocation: &CommandInvocation = event.command;
    let literals = invocation.literals.clone();
    if literals
        .first()
        .is_none_or(|root| !crate::core::commands::is_ours(root))
    {
        return Flow::Continue;
    }

    // The sender's key, account name and live location (players only).
    let (sender_key, from_name, location) = match event.source {
        CommandSource::Player { player, .. } => {
            let key = state::uuid_key(player.uuid());
            let name = player
                .profile(host)
                .map(|profile| profile.name)
                .unwrap_or_default();
            let location = Some(state::location_of(host, *player));
            (key, name, location)
        }
        _ => (String::new(), String::new(), None),
    };

    let owned = owned_args(invocation);
    let args = crate::core::commands::Args {
        user: owned.user.as_deref(),
        name: owned.name.as_deref(),
        from_name: Some(from_name.as_str()),
        amount: owned.amount,
        pos: owned.pos,
        location: location.clone(),
    };
    let sender = crate::core::commands::Sender {
        uuid: sender_key.clone(),
    };
    let uuid_u128 = state::uuid_of(&sender_key);

    // Limits: integer-node answers (falling back to config) plus bonuses.
    let homes_default = state::read(|engine| engine.config.default_homes_limit);
    let warps_default = state::read(|engine| engine.config.default_warps_limit);
    let bonus = state::read(|engine| engine.db.warp_bonus_of(&sender_key));
    let limits = crate::core::commands::Limits {
        homes: integer_limit(host, uuid_u128, "rueessentials.homes-limit", 0, homes_default),
        warps: integer_limit(host, uuid_u128, "rueessentials.warps-limit", bonus, warps_default),
    };

    let outcome = state::write(|engine| {
        crate::core::commands::run(
            &mut engine.db,
            &mut engine.board,
            &engine.config,
            &limits,
            sender,
            &literals,
            &args,
            state::now(),
        )
    })
    .unwrap_or_else(|o| o);

    apply_effects(host, event, &outcome, &location);

    if outcome.save {
        if let Some(note) = state::save_database(host) {
            log(note);
        }
    }
    Flow::Cancel
}

/// The integer-node answer for `uuid` (falling back to the default), plus a
/// stored bonus.
fn integer_limit(
    host: &mut dyn ServerHost,
    uuid: Option<u128>,
    node_name: &str,
    bonus: i64,
    default: i64,
) -> i64 {
    let node = PermissionNode::new(node_name, PermissionValueType::Integer);
    let answer = uuid.and_then(|uuid| {
        host.permission_query(&node, uuid, &[])
            .ok()
            .and_then(|value| match value {
                PermissionValue::Integer(n) => Some(n),
                _ => None,
            })
    });
    answer.unwrap_or(default).max(0) + bonus.max(0)
}

/// Applies the outcome's effects: feedback, teleports, kit giving, menus.
fn apply_effects(
    host: &mut dyn ServerHost,
    event: &RunModCommandEvent<'_>,
    outcome: &crate::core::commands::Outcome,
    location: &Option<crate::core::Location>,
) {
    let prefix = state::read(|engine| engine.prefix.clone());
    for line in &outcome.lines {
        let text = Text::literal(format!("{}{}", prefix, line));
        match event.source {
            CommandSource::Player { player, .. } => {
                let _ = player.tell(host, text);
            }
            _ => {
                let _ = host.commands().feedback(text);
            }
        }
    }

    // A new request: tell the TARGET with clickable buttons.
    if let Some((id, to_key)) = &outcome.request {
        let from_name = state::read(|engine| {
            engine
                .board
                .pending_for(to_key, state::now())
                .into_iter()
                .find(|r| r.id == *id)
                .map(|r| r.from_name.clone())
        })
        .unwrap_or_default();
        if let Some(target) = state::uuid_of(to_key) {
            if let Some(player) = host.player(target) {
                let from = if from_name.is_empty() { "someone" } else { &from_name };
                let mut accept_style = TextStyle::default();
                accept_style.color = Some("#55FF55".to_owned());
                accept_style.click = Some(TextClick::RunCommand(format!("/rue tpa accept {id}")));
                accept_style.bold = Some(true);
                let mut deny_style = TextStyle::default();
                deny_style.color = Some("#FF5555".to_owned());
                deny_style.click = Some(TextClick::RunCommand(format!("/rue tpa deny {id}")));
                deny_style.bold = Some(true);
                let line = Text::literal(format!("{}{} wants to teleport to you  ", prefix, from))
                    .append(Text::literal("[✔ Accept]").with_style(accept_style))
                    .append(Text::literal("  "))
                    .append(Text::literal("[✘ Deny]").with_style(deny_style));
                let _ = player.tell(host, line);
            }
        }
    }

    // Teleports: to a player's live position or to a stored location.
    if let Some((mover, target)) = &outcome.tp_to_player {
        if let (Some(mover), Some(target)) = (state::uuid_of(mover), state::uuid_of(target)) {
            let (dimension, position, rotation) = match host.player(target) {
                Some(player) => (
                    player.dimension(host).map(|d| d.to_string()),
                    player.entity().position(host),
                    player.entity().rotation(host),
                ),
                None => (None, None, None),
            };
            if let (Some(dimension), Some(position), Some(mover_ref)) =
                (dimension, position, host.player(mover))
            {
                let _ = mover_ref
                    .entity()
                    .teleport_to_level(host, &dimension, position, rotation);
            }
        }
    }
    if let Some((mover, stored)) = &outcome.tp {
        if let Some(mover_ref) = state::uuid_of(mover).and_then(|u| host.player(u)) {
            // An empty dimension means "where the mover already is".
            let dimension = if stored.dimension.is_empty() {
                location.as_ref().map(|l| l.dimension.clone()).unwrap_or_default()
            } else {
                stored.dimension.clone()
            };
            let entity = mover_ref.entity();
            if dimension.is_empty() {
                let _ = entity.teleport_to(
                    host,
                    [stored.x, stored.y, stored.z],
                    Some([stored.yaw, stored.pitch]),
                );
            } else {
                let _ = entity.teleport_to_level(
                    host,
                    &dimension,
                    [stored.x, stored.y, stored.z],
                    Some([stored.yaw, stored.pitch]),
                );
            }
        }
    }

    // Kit giving: decode every SNBT stack, give them, stamp the cooldown.
    if let Some((user, kit)) = &outcome.give {
        if let Some(user) = state::uuid_of(user) {
            let stacks = state::read(|engine| {
                engine
                    .db
                    .kit_get(kit)
                    .map(|kit| kit.stacks.clone())
                    .unwrap_or_default()
            });
            let mut failure: Option<String> = None;
            for snbt in &stacks {
                match host.item_from_snbt(snbt) {
                    Some(stack) => {
                        if let Some(player) = host.player(user) {
                            if let Err(e) = player.give_stack(host, stack) {
                                failure = Some(format!("cannot give an item: {:?}", e));
                                break;
                            }
                        }
                    }
                    None => {
                        failure = Some("an item of this kit no longer decodes".to_owned());
                        break;
                    }
                }
            }
            if let Some(e) = failure {
                if let Some(player) = host.player(user) {
                    let _ = player.tell(host, Text::literal(format!("{}{}", prefix, e)));
                }
            } else {
                state::write(|engine| {
                    engine.db.cooldown_stamp(&state::uuid_key(user), kit, state::now());
                    engine.dirty = true;
                });
            }
        }
    }

    // Remote ender chest.
    if let Some(user) = &outcome.open_ec {
        if let Some(user) = state::uuid_of(user) {
            if let Some(player) = host.player(user) {
                let _ = player.open_ender_chest(host);
            }
        }
    }

    // The kit wizard.
    if let Some((user, kit, cooldown)) = &outcome.wizard {
        if let Some(user_uuid) = state::uuid_of(user) {
            super::wizard::open(host, user_uuid, kit.clone(), *cooldown);
        }
    }
}

// ----- the kit wizard (chest menu) ------------------------------------------

pub(crate) fn menu_clicked(host: &mut dyn ServerHost, event: &mut mod_api::MenuClickedEvent) {
    let key = state::uuid_key(event.uuid);
    let slot = event.slot;
    if !(45..=53).contains(&slot) {
        return; // rows 1–4 are the item placement area
    }
    let Some(wizard) = state::wizard_of(&key) else {
        return;
    };
    if event.window != wizard.window {
        return;
    }
    match slot {
        // 45 is the info book; 46..51 are the cooldown presets.
        46..=51 => {
            let presets = [0i64, 60, 300, 3600, 86_400, 604_800];
            let cooldown = presets[(slot - 46) as usize];
            state::set_wizard_cooldown(&key, cooldown);
            super::wizard::refresh(host, event.uuid, &wizard.kit, cooldown, wizard.window);
            if let Some(player) = host.player(event.uuid) {
                let prefix = state::read(|engine| engine.prefix.clone());
                let text = Text::literal(format!(
                    "{}wizard cooldown set to {}",
                    prefix,
                    crate::core::time::format_seconds(cooldown)
                ));
                let _ = player.tell(host, text);
            }
        }
        // Save.
        52 => {
            let items = super::wizard::collect(host, event.uuid, wizard.window);
            let kit = crate::core::model::Kit {
                cooldown: wizard.cooldown,
                stacks: items,
            };
            let line = state::write(|engine| match engine.db.kit_put(&wizard.kit.clone(), kit) {
                Ok(line) => {
                    engine.dirty = true;
                    line
                }
                Err(e) => e,
            });
            if let Some(player) = host.player(event.uuid) {
                let prefix = state::read(|engine| engine.prefix.clone());
                let _ = player.tell(host, Text::literal(format!("{}{}", prefix, line)));
            }
            super::wizard::finish(host, event.uuid, wizard.window);
        }
        // Cancel.
        53 => {
            super::wizard::finish(host, event.uuid, wizard.window);
        }
        _ => {}
    }
}

pub(crate) fn menu_closed(_host: &mut dyn ServerHost, event: &mut mod_api::MenuClosedEvent) {
    let key = state::uuid_key(event.uuid);
    if let Some(wizard) = state::wizard_of(&key) {
        if wizard.window == event.window {
            state::drop_wizard(&key);
        }
    }
}

fn owned_args(invocation: &CommandInvocation) -> OwnedArgs {
    let mut out = OwnedArgs::default();
    for argument in &invocation.arguments {
        match argument.name.as_str() {
            "user" | "player" | "who" => match &argument.value {
                CommandArgumentValue::Player(player) => {
                    out.user = Some(state::uuid_key(player.uuid()))
                }
                CommandArgumentValue::String(text) => out.user = Some(text.clone()),
                CommandArgumentValue::Custom { value, .. } => out.user = Some(value.clone()),
                _ => {}
            },
            "name" | "id" => match &argument.value {
                CommandArgumentValue::String(text) => out.name = Some(text.clone()),
                CommandArgumentValue::Custom { value, .. } => out.name = Some(value.clone()),
                _ => {}
            },
            "amount" => {
                if let CommandArgumentValue::Integer(value) = argument.value {
                    out.amount = Some(value as i64);
                }
            }
            "coords" => {
                if let CommandArgumentValue::Vec3([x, y, z]) = argument.value {
                    out.x = Some(x);
                    out.y = Some(y);
                    out.z = Some(z);
                }
            }
            _ => {}
        }
    }
    out.pos = match (out.x, out.y, out.z) {
        (Some(x), Some(y), Some(z)) => Some([x, y, z]),
        _ => None,
    };
    out
}

fn number_of(value: &CommandArgumentValue) -> Option<f64> {
    match value {
        CommandArgumentValue::Number(n) => Some(*n),
        CommandArgumentValue::Integer(n) => Some(*n as f64),
        CommandArgumentValue::String(text) => text.parse().ok(),
        _ => None,
    }
}

#[derive(Default)]
struct OwnedArgs {
    user: Option<String>,
    name: Option<String>,
    amount: Option<i64>,
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    pos: Option<[f64; 3]>,
}

fn log(line: impl std::fmt::Display) {
    println!("rueessentials: {}", line);
}
