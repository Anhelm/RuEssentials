//! The command surface, game-agnostic: routing for every root word of the
//! mod, argument shaping, feedback lines, and the effects the glue layer
//! applies (teleports, kit giving, menus, saves).
//!
//! The game gates every usage by its permission node before `run` sees it;
//! commands that need a player's position refuse non-player sources.

use super::model::{valid_name, Database, Kit, Location};
use super::tpa::{TpaBoard, TpaKind};

/// The named argument values the glue layer resolved for one run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args<'a> {
    /// The `<user:rueessentials:user>` argument (UUID key).
    pub user: Option<&'a str>,
    /// A home/warp/kit name argument (shared `name` slot of the usages), or
    /// the request id of `/rue tpa accept|deny <id>`.
    pub name: Option<&'a str>,
    /// The running player's account name (for request messages).
    pub from_name: Option<&'a str>,
    /// The `[amount:integer]` argument.
    pub amount: Option<i64>,
    /// The `<x> <y> <z>` triple of `/tp`.
    pub pos: Option<[f64; 3]>,
    /// The sender's live location (dimension, position, rotation), which
    /// `sethome`/`setwarp`/`setspawn` store.
    pub location: Option<Location>,
}

/// Whether the command came from a player (their UUID key) or elsewhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sender {
    /// The running player's UUID key (empty for non-player sources).
    pub uuid: String,
}

/// The runtime settings the command table reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Seconds a `/tpa` request stays open.
    pub tpa_timeout: i64,
    /// The default homes limit (the integer node overrides per player).
    pub default_homes_limit: i64,
    /// The default warps limit (the integer node overrides per player).
    pub default_warps_limit: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tpa_timeout: 60,
            default_homes_limit: 3,
            default_warps_limit: 10,
        }
    }
}

/// The per-player limits the glue resolved from the permission service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// How many homes this player may keep.
    pub homes: i64,
    /// How many warps this player may keep.
    pub warps: i64,
}

/// A whole-command effect the glue layer performs after the core ran.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub lines: Vec<String>,
    pub save: bool,
    /// Teleport the UUID key's player to the stored location.
    pub tp: Option<(String, Location)>,
    /// Teleport the first player to the second one's live position
    /// (accepted `/tpa` requests).
    pub tp_to_player: Option<(String, String)>,
    /// Give the UUID key's player the named kit.
    pub give: Option<(String, String)>,
    /// Open the UUID key player's ender chest.
    pub open_ec: Option<String>,
    /// Open the kit wizard: player, kit name, cooldown.
    pub wizard: Option<(String, String, i64)>,
    /// A newly opened teleport request: its button id and the target.
    pub request: Option<(String, String)>,
}

impl Outcome {
    fn say(mut self, line: impl Into<String>) -> Outcome {
        self.lines.push(line.into());
        self
    }

    fn refuse(mut self, line: impl Into<String>) -> Outcome {
        self.lines.push(line.into());
        self
    }

    fn saved(mut self) -> Outcome {
        self.save = true;
        self
    }

    fn tp(mut self, uuid: impl Into<String>, location: Location) -> Outcome {
        self.tp = Some((uuid.into(), location));
        self
    }

    fn tp_to_player(mut self, mover: impl Into<String>, target: impl Into<String>) -> Outcome {
        self.tp = None;
        self.tp_to_player = Some((mover.into(), target.into()));
        self
    }

    fn give(mut self, uuid: impl Into<String>, kit: impl Into<String>) -> Outcome {
        self.give = Some((uuid.into(), kit.into()));
        self
    }

    fn open_ec(mut self, uuid: impl Into<String>) -> Outcome {
        self.open_ec = Some(uuid.into());
        self
    }

    fn wizard(mut self, uuid: impl Into<String>, kit: impl Into<String>, cooldown: i64) -> Outcome {
        self.wizard = Some((uuid.into(), kit.into(), cooldown));
        self
    }

    fn request(mut self, id: impl Into<String>, to: impl Into<String>) -> Outcome {
        self.request = Some((id.into(), to.into()));
        self
    }
}

/// Runs one parsed command. `literals` is the full literal path; `args` holds
/// the named values; `limits` is the sender's resolved limits.
#[allow(clippy::too_many_lines)]
pub fn run(
    db: &mut Database,
    board: &mut TpaBoard,
    settings: &Settings,
    limits: &Limits,
    sender: Sender,
    literals: &[String],
    args: &Args<'_>,
    now: i64,
) -> Result<Outcome, Outcome> {
    let lit = |i: usize| -> Option<&str> { literals.get(i).map(|s| s.as_str()) };
    // `/rue tpa accept|deny <id>` (the chat buttons) route like `/tpa`.
    let (lit0, lit1) = if lit(0) == Some("rue") && lit(1) == Some("tpa") {
        (Some("tpa"), lit(2))
    } else {
        (lit(0), lit(1))
    };
    let player = || -> Result<String, Outcome> {
        if sender.uuid.is_empty() {
            Err(Outcome::default().refuse("only a player can run this"))
        } else {
            Ok(sender.uuid.clone())
        }
    };
    let name_of = || -> Result<&str, Outcome> {
        args.name
            .filter(|n| valid_name(n))
            .ok_or_else(|| Outcome::default().refuse("usage: pass a name of 1-32 letters, digits, '_' or '-'"))
    };

    Ok(match (lit0, lit1, lit(2)) {
        // ----- homes ----------------------------------------------------
        (Some("home"), None, _) => {
            let uuid = player()?;
            let homes = db.homes_of(&uuid);
            if homes.is_empty() {
                Outcome::default().refuse("you have no homes yet; use /sethome <name>")
            } else {
                Outcome::default().say(format!("your homes: {}", homes.join(", ")))
            }
        }
        (Some("home"), Some("list"), _) => {
            let uuid = player()?;
            let homes = db.homes_of(&uuid);
            Outcome::default().say(format!(
                "your homes ({} of {}): {}",
                homes.len(),
                limits.homes,
                if homes.is_empty() { "(none)".to_owned() } else { homes.join(", ") }
            ))
        }
        (Some("home"), Some(name), _) => {
            let uuid = player()?;
            match db.home_get(&uuid, name) {
                Some(location) => Outcome::default()
                    .say(format!("warping to home '{}'", name))
                    .tp(uuid, location.clone()),
                None => Outcome::default().refuse(format!("you have no home '{}'", name)),
            }
        }
        (Some("sethome"), _, _) => {
            let uuid = player()?;
            let name = name_of()?;
            let mine = db.homes_of(&uuid);
            if !mine.iter().any(|h| h == name) && mine.len() as i64 >= limits.homes {
                return Err(Outcome::default().refuse(format!(
                    "your home limit is {} (rueessentials.homes-limit); delete one first",
                    limits.homes
               )));
            }
            let location = args.location.clone().ok_or_else(|| {
                Outcome::default().refuse("only a player can run this")
            })?;
            match db.home_set(&uuid, name, location) {
                Ok((_, line)) => Outcome::default().say(line).saved(),
                Err(e) => Outcome::default().refuse(e),
            }
        }
        (Some("delhome"), _, _) => {
            let uuid = player()?;
            let name = name_of()?;
            match db.home_del(&uuid, name) {
                Ok(line) => Outcome::default().say(line).saved(),
                Err(e) => Outcome::default().refuse(e),
            }
        }
        (Some("othome"), _, _) => {
            let uuid = player()?;
            let Some(user) = args.user else {
                return Err(usage("othome <player> [name]"));
            };
            match args.name {
                None => {
                    let homes = db.homes_of(user);
                    if homes.is_empty() {
                        Outcome::default().refuse(format!("'{}' has no homes", user))
                    } else {
                        Outcome::default().say(format!("'{}' homes: {}", user, homes.join(", ")))
                    }
                }
                Some(name) => match db.home_get(user, name) {
                    Some(location) => Outcome::default()
                        .say(format!("warping to '{}' home '{}'", user, name))
                        .tp(uuid, location.clone()),
                    None => Outcome::default().refuse(format!("'{}' has no home '{}'", user, name)),
                },
            }
        }

        // ----- spawn ----------------------------------------------------
        (Some("spawn"), None, _) => {
            let uuid = player()?;
            match &db.spawn {
                Some(location) => Outcome::default()
                    .say("warping to spawn")
                    .tp(uuid, location.clone()),
                None => Outcome::default()
                    .refuse("the spawn is not set yet; an admin runs /setspawn"),
            }
        }
        (Some("setspawn"), _, _) => {
            player()?;
            let location =
                args.location.clone().ok_or_else(|| Outcome::default().refuse("only a player can run this"))?;
            db.spawn = Some(location);
            Outcome::default().say("spawn set to your current spot").saved()
        }

        // ----- warps ----------------------------------------------------
        (Some("warp"), _, _) => {
            let uuid = player()?;
            match (args.user, args.name) {
                // `/warp <player> <name>`: another player's warp.
                (Some(user), Some(name)) => match db.warp_get(user, name) {
                    Some(location) => Outcome::default()
                        .say(format!("warping to '{}' warp '{}'", user, name))
                        .tp(uuid, location.clone()),
                    None => Outcome::default().refuse(format!("'{}' has no warp '{}'", user, name)),
                },
                // `/warp <name>`: your own warp.
                (None, Some(name)) => match db.warp_get(&uuid, name) {
                    Some(location) => Outcome::default()
                        .say(format!("warping to warp '{}'", name))
                        .tp(uuid, location.clone()),
                    None => Outcome::default().refuse(format!(
                        "you have no warp '{}'; another player's warp: /warp <player> <name>",
                        name
                    )),
                },
                // `/warp`: list your own warps.
                _ => {
                    let warps = db.warps_of(&uuid);
                    Outcome::default().say(format!(
                        "your warps ({} of {}): {}",
                        warps.len(),
                        limits.warps,
                        if warps.is_empty() { "(none)".to_owned() } else { warps.join(", ") }
                    ))
                }
            }
        }
        (Some("setwarp"), _, _) => {
            let uuid = player()?;
            let name = name_of()?;
            let mine = db.warps_of(&uuid);
            if !mine.iter().any(|w| w == name) && mine.len() as i64 >= limits.warps {
                return Err(Outcome::default().refuse(format!(
                    "your warp limit is {} (rueessentials.warps-limit + /addlimitwarp); delete one first",
                    limits.warps
               )));
            }
            let location =
                args.location.clone().ok_or_else(|| Outcome::default().refuse("only a player can run this"))?;
            match db.warp_set(&uuid, name, location) {
                Ok((_, line)) => Outcome::default().say(line).saved(),
                Err(e) => Outcome::default().refuse(e),
            }
        }
        (Some("delwarp"), _, _) => {
            let uuid = player()?;
            let name = name_of()?;
            match db.warp_del(&uuid, name) {
                Ok(line) => Outcome::default().say(line).saved(),
                Err(e) => Outcome::default().refuse(e),
            }
        }
        (Some("delothwarp"), _, _) => {
            player()?;
            let (Some(user), Some(name)) = (args.user, args.name) else {
                return Err(usage("delothwarp <player> <name>"));
            };
            match db.warp_del(user, name) {
                Ok(line) => Outcome::default().say(line).saved(),
                Err(e) => Outcome::default().refuse(e),
            }
        }
        (Some("addlimitwarp"), _, _) => {
            player()?;
            let (Some(user), Some(amount)) = (args.user, args.amount) else {
                return Err(usage("addlimitwarp <player> <amount>"));
            };
            let bonus = db.warp_bonus_add(user, amount);
            Outcome::default()
                .say(format!("'{}' bonus warps now {}", user, bonus))
                .saved()
        }

        // ----- teleports ------------------------------------------------
        (Some("tp"), _, _) => {
            let mover = match args.user {
                Some(user) => {
                    player()?;
                    user.to_owned()
                }
                None => player()?,
            };
            match args.pos {
                Some([x, y, z]) => Outcome::default()
                    .say(format!("teleported to {} {} {}", x, y, z))
                    .tp(mover, Location {
                        dimension: args.location.as_ref().map(|l| l.dimension.clone()).unwrap_or_default(),
                        x,
                        y,
                        z,
                        yaw: 0.0,
                        pitch: 0.0,
                    }),
                None => usage("tp [player] <x> <y> <z>"),
            }
        }
        (Some("tpa"), Some("accept"), _) => {
            let uuid = player()?;
            let Some(id) = args.name else {
                return Err(usage("tpa accept <id>"));
            };
            match board.accept(id, &uuid, now) {
                Some(request) => {
                    let mover = request.mover().to_owned();
                    let target = if request.kind == TpaKind::ToTarget {
                        request.to.clone()
                    } else {
                        request.from.clone()
                    };
                    Outcome::default()
                        .say(format!(
                            "request accepted: {} teleports to {}",
                            request.from_name, request.to_name
                        ))
                        .tp_to_player(mover, target)
                }
                None => Outcome::default().refuse("no such request (or it expired)"),
            }
        }
        (Some("tpa"), Some("deny"), _) => {
            let uuid = player()?;
            let Some(id) = args.name else {
                return Err(usage("tpa deny <id>"));
            };
            match board.deny(id, &uuid, now) {
                Some(request) => Outcome::default()
                    .say(format!("request from {} denied", request.from_name)),
                None => Outcome::default().refuse("no such request (or it expired)"),
            }
        }
        (Some("tpa"), None, _) => {
            let uuid = player()?;
            let Some(user) = args.user else {
                return Err(usage("tpa <player>"));
            };
            match open_request(board, TpaKind::ToTarget, &uuid, args.from_name.unwrap_or(""), user, settings, now) {
                Ok((id, target)) => Outcome::default()
                    .say(format!("request sent (expires in {}s)", settings.tpa_timeout))
                    .request(id, target),
                Err(e) => Outcome::default().refuse(e),
            }
        }
        (Some("tpa"), _, _) => usage("tpa <player>"),
        (Some("tphere"), None, _) => {
            let uuid = player()?;
            let Some(user) = args.user else {
                return Err(usage("tphere <player>"));
            };
            match open_request(board, TpaKind::Here, &uuid, args.from_name.unwrap_or(""), user, settings, now) {
                Ok((id, target)) => Outcome::default()
                    .say(format!("request sent (expires in {}s)", settings.tpa_timeout))
                    .request(id, target),
                Err(e) => Outcome::default().refuse(e),
            }
        }
        (Some("tphere"), _, _) => usage("tphere <player>"),

        // ----- kits -----------------------------------------------------
        (Some("kit"), None, _) | (Some("kit"), Some("list"), _) => {
            let names = db.kit_names();
            Outcome::default().say(format!(
                "kits: {}",
                if names.is_empty() { "(none)".to_owned() } else { names.join(", ") }
            ))
        }
        (Some("kit"), Some("info"), Some(name)) => match db.kit_get(name) {
            Some(kit) => {
                let mut out = Outcome::default().say(format!(
                    "kit '{}': {} item(s), cooldown {}",
                    name,
                    kit.stacks.len(),
                    super::time::format_seconds(kit.cooldown)
                ));
                if kit.stacks.is_empty() {
                    out.lines.push("  contents: (empty)".to_owned());
                } else {
                    out.lines.push("  contents:".to_owned());
                    for stack in kit.stacks.iter().take(9) {
                        out.lines.push(format!("    {}", stack));
                    }
                }
                out
            }
            None => Outcome::default().refuse(format!("kit '{}' does not exist", name)),
        },
        (Some("kit"), Some("create"), _) => {
            let uuid = player()?;
            let name = name_of()?;
            if db.kits.contains_key(name) {
                return Err(Outcome::default().refuse(format!("kit '{}' already exists", name)));
            }
            let cooldown = args.amount.unwrap_or(0).max(0);
            Outcome::default()
                .say(format!(
                    "kit wizard for '{}' opened; put the items in, pick a cooldown, then Save",
                    name
                ))
                .wizard(uuid, name.to_string(), cooldown)
        }
        (Some("kit"), Some("delete"), Some(name)) => match db.kit_del(name) {
            Ok(line) => Outcome::default().say(line).saved(),
            Err(e) => Outcome::default().refuse(e),
        },
        (Some("kit"), Some(name), _) => {
            let uuid = player()?;
            let key = name.trim().to_lowercase();
            let Some(kit) = db.kits.get(&key).cloned() else {
                return Err(Outcome::default().refuse(format!("kit '{}' does not exist", name)));
            };
            let remaining = db.cooldown_remaining(&uuid, name, now);
            if remaining > 0 {
                return Err(Outcome::default().refuse(format!(
                    "kit '{}' is on cooldown for {}",
                    name,
                    super::time::format_seconds(remaining)
               )));
            }
            if kit.stacks.is_empty() {
                return Err(Outcome::default().refuse(format!("kit '{}' is empty", name)));
            }
            Outcome::default()
                .say(format!("took kit '{}'", name))
                .give(uuid, key)
                .saved()
        }

        // ----- ender chest ----------------------------------------------
        (Some("enderchest") | Some("ec"), None, _) => {
            let uuid = player()?;
            Outcome::default().say("ender chest opened").open_ec(uuid)
        }

        _ => Outcome::default().refuse(
            "unknown command; try /home, /spawn, /warp, /tp, /tpa, /tphere, /kit, /enderchest",
        ),
    })
}

fn open_request(
    board: &mut TpaBoard,
    kind: TpaKind,
    from: &str,
    from_name: &str,
    to: &str,
    settings: &Settings,
    now: i64,
) -> Result<(String, String), String> {
    let from_name = if from_name.is_empty() { from } else { from_name };
    let id = board.open(kind, from, from_name, to, to, now, settings.tpa_timeout)?;
    Ok((id, to.to_owned()))
}


fn usage(line: &str) -> Outcome {
    Outcome::default().refuse(format!("usage: {}", line))
}

/// Whether a root word belongs to this mod's command family.
pub fn is_ours(root: &str) -> bool {
    matches!(
        root,
        "home" | "sethome" | "delhome" | "othome" | "spawn" | "setspawn" | "warp" | "setwarp"
            | "delwarp" | "delothwarp" | "addlimitwarp" | "tp" | "tpa" | "tphere" | "kit"
            | "enderchest" | "ec" | "rue"
    )
}

/// An empty kit shape the wizard starts from.
pub fn blank_kit(cooldown: i64) -> Kit {
    Kit {
        cooldown: cooldown.max(0),
        stacks: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sender(uuid: &str) -> Sender {
        Sender {
            uuid: uuid.to_owned(),
        }
    }

    fn args<'a>(name: Option<&'a str>, user: Option<&'a str>) -> Args<'a> {
        Args {
            user,
            name,
            from_name: None,
            amount: None,
            pos: None,
            location: Some(Location {
                dimension: "minecraft:overworld".to_owned(),
                x: 1.0,
                y: 64.0,
                z: 2.0,
                yaw: 0.0,
                pitch: 0.0,
            }),
        }
    }

    fn run_line(
        db: &mut Database,
        board: &mut TpaBoard,
        sender: Sender,
        line: &str,
        a: &Args<'_>,
        now: i64,
    ) -> Outcome {
        let literals: Vec<String> = line.split_whitespace().map(String::from).collect();
        let settings = Settings::default();
        let limits = Limits { homes: 3, warps: 10 };
        run(db, board, &settings, &limits, sender, &literals, a, now).unwrap_or_else(|o| o)
    }

    #[test]
    fn sethome_respects_the_limit() {
        let mut db = Database::default();
        let mut board = TpaBoard::default();
        for i in 0..3 {
            let out = run_line(
                &mut db,
                &mut board,
                sender("u1"),
                &format!("sethome h{i}"),
                &args(Some(&format!("h{i}")), None),
                0,
            );
            assert!(out.save);
        }
        let out = run_line(&mut db, &mut board, sender("u1"), "sethome h3", &args(Some("h3"), None), 0);
        assert!(out.lines.iter().any(|l| l.contains("home limit")));
        assert!(!out.save);
        // Replacing an existing home does not hit the limit.
        let out = run_line(&mut db, &mut board, sender("u1"), "sethome h0", &args(Some("h0"), None), 0);
        assert!(out.save);
    }

    #[test]
    fn home_tp_and_delete() {
        let mut db = Database::default();
        let mut board = TpaBoard::default();
        run_line(&mut db, &mut board, sender("u1"), "sethome base", &args(Some("base"), None), 0);
        let out = run_line(&mut db, &mut board, sender("u1"), "home base", &args(Some("base"), None), 0);
        let (mover, location) = out.tp.expect("teleports");
        assert_eq!(mover, "u1");
        assert_eq!(location.dimension, "minecraft:overworld");
        let out = run_line(&mut db, &mut board, sender("u1"), "delhome base", &args(Some("base"), None), 0);
        assert!(out.lines.iter().any(|l| l.contains("deleted")));
        let out = run_line(&mut db, &mut board, sender("u1"), "home base", &args(Some("base"), None), 0);
        assert!(out.lines.iter().any(|l| l.contains("no home")));
    }

    #[test]
    fn spawn_flow() {
        let mut db = Database::default();
        let mut board = TpaBoard::default();
        let out = run_line(&mut db, &mut board, sender("u1"), "spawn", &args(None, None), 0);
        assert!(out.lines.iter().any(|l| l.contains("not set")));
        let out = run_line(&mut db, &mut board, sender("admin"), "setspawn", &args(None, None), 0);
        assert!(out.save);
        let out = run_line(&mut db, &mut board, sender("u1"), "spawn", &args(None, None), 0);
        assert!(out.tp.is_some());
    }

    #[test]
    fn warps_limits_and_bonus() {
        let mut db = Database::default();
        let mut board = TpaBoard::default();
        // addlimitwarp with an amount via args.
        let mut a = args(None, Some("u1"));
        a.amount = Some(5);
        let out = run_line(&mut db, &mut board, sender("admin"), "addlimitwarp", &a, 0);
        assert!(out.lines.iter().any(|l| l.contains("bonus warps now 5")));
        assert_eq!(db.warp_bonus_of("u1"), 5);
        // setwarp checks the limit: fill 10 warps then refuse the 11th.
        for i in 0..10 {
            let name = format!("w{i}");
            let mut a = args(Some(&name), None);
            a.location = Some(Location {
                dimension: "d".to_owned(),
                x: 0.0,
                y: 0.0,
                z: 0.0,
                yaw: 0.0,
                pitch: 0.0,
            });
            let out = run_line(&mut db, &mut board, sender("u1"), &format!("setwarp w{i}"), &a, 0);
            assert!(out.save, "warp {i}");
        }
        let out = run_line(&mut db, &mut board, sender("u1"), "setwarp w10", &args(Some("w10"), None), 0);
        assert!(out.lines.iter().any(|l| l.contains("warp limit")));
        // A raised limit (the glue recomputes node + bonus each run) lets the
        // eleventh warp through.
        let literals: Vec<String> = "setwarp w10".split_whitespace().map(String::from).collect();
        let settings = Settings::default();
        let raised = Limits { homes: 3, warps: 15 };
        let out = run(
            &mut db,
            &mut board,
            &settings,
            &raised,
            sender("u1"),
            &literals,
            &args(Some("w10"), None),
            0,
        )
        .unwrap_or_else(|o| o);
        assert!(out.save);
    }

    #[test]
    fn tpa_buttons_flow_through_ids() {
        let mut db = Database::default();
        let mut board = TpaBoard::default();
        let out = run_line(
            &mut db,
            &mut board,
            sender("u1"),
            "tpa",
            &args(None, Some("u2")),
            1000,
        );
        let (id, target) = out.request.expect("request opened");
        assert_eq!(target, "u2");
        let a = args(Some(&id), None);
        let out = run_line(
            &mut db,
            &mut board,
            sender("u2"),
            "tpa accept",
            &a,
            1010,
        );
        let (mover, to) = out.tp_to_player.expect("teleports to player");
        assert_eq!(mover, "u1");
        assert_eq!(to, "u2");
    }

    #[test]
    fn tpa_deny_and_expiry() {
        let mut db = Database::default();
        let mut board = TpaBoard::default();
        let out = run_line(&mut db, &mut board, sender("u1"), "tphere", &args(None, Some("u2")), 1000);
        let (id, _) = out.request.unwrap();
        let a = args(Some(&id), None);
        let out = run_line(
            &mut db,
            &mut board,
            sender("u2"),
            "tpa deny",
            &a,
            1010,
        );
        assert!(out.lines.iter().any(|l| l.contains("denied")));
        let out = run_line(&mut db, &mut board, sender("u1"), "tpa", &args(None, Some("u2")), 2000);
        let (id, _) = out.request.unwrap();
        let a = args(Some(&id), None);
        let out = run_line(
            &mut db,
            &mut board,
            sender("u2"),
            "tpa accept",
            &a,
            3000,
        );
        assert!(out.lines.iter().any(|l| l.contains("expired")));
    }

    #[test]
    fn kit_take_cooldown_and_wizard() {
        let mut db = Database::default();
        let mut board = TpaBoard::default();
        db.kit_put("starter", Kit { cooldown: 60, stacks: vec!["{id:\"x\"}".to_owned()] })
            .unwrap();
        let out = run_line(&mut db, &mut board, sender("u1"), "kit starter", &args(Some("starter"), None), 0);
        let (user, kit) = out.give.expect("gives");
        assert_eq!((user.as_str(), kit.as_str()), ("u1", "starter"));
        // The glue stamps the cooldown after a successful give; mirror that.
        db.cooldown_stamp("u1", "starter", 0);
        let out = run_line(&mut db, &mut board, sender("u1"), "kit starter", &args(Some("starter"), None), 30);
        assert!(out.lines.iter().any(|l| l.contains("cooldown")));
        let out = run_line(&mut db, &mut board, sender("u1"), "kit starter", &args(Some("starter"), None), 61);
        assert!(out.give.is_some());
        let out = run_line(&mut db, &mut board, sender("u1"), "kit create vip", &args(Some("vip"), None), 0);
        let (user, kit, cooldown) = out.wizard.expect("wizard");
        assert_eq!((user.as_str(), kit.as_str(), cooldown), ("u1", "vip", 0));
    }

    #[test]
    fn enderchest_and_player_only_guards() {
        let mut db = Database::default();
        let mut board = TpaBoard::default();
        let out = run_line(&mut db, &mut board, sender("u1"), "enderchest", &args(None, None), 0);
        assert_eq!(out.open_ec.as_deref(), Some("u1"));
        // Non-player sources cannot open an ender chest.
        let out = run_line(&mut db, &mut board, sender(""), "ec", &args(None, None), 0);
        assert_eq!(out.open_ec, None);
        assert!(out.lines.iter().any(|l| l.contains("only a player")));
        let out = run_line(&mut db, &mut board, sender(""), "sethome x", &args(Some("x"), None), 0);
        assert!(out.lines.iter().any(|l| l.contains("only a player")));
    }
}