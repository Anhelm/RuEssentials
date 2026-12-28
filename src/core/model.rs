//! The database: spawn, homes, per-owner warps, kits, cooldowns and limits.
//! Pure data — no host types — so everything is unit-testable without the game.

use std::collections::BTreeMap;

/// Why a mutation was refused; the text goes straight to command feedback.
pub type Refused = String;

/// A stored teleport target: dimension, position, rotation.
#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    /// The dimension's identifier (`minecraft:overworld`).
    pub dimension: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

/// A kit: items as SNBT strings plus a reuse cooldown in seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kit {
    /// Cooldown between takes, seconds (0 = none).
    pub cooldown: i64,
    /// The kit's stacks as SNBT item compounds, in slot order.
    pub stacks: Vec<String>,
}

/// Whether a name is a valid home/warp/kit name.
pub fn valid_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.len() <= 32
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The whole permission state of one server.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Database {
    /// The spawn `/spawn` teleports to.
    pub spawn: Option<Location>,
    /// Homes by owner UUID: name → location.
    pub homes: BTreeMap<String, BTreeMap<String, Location>>,
    /// Warps by owner UUID: name → location (per-owner, like homes).
    pub warps: BTreeMap<String, BTreeMap<String, Location>>,
    /// Bonus warps `/addlimitwarp` granted, by UUID.
    pub warp_bonus: BTreeMap<String, i64>,
    /// Kits by name.
    pub kits: BTreeMap<String, Kit>,
    /// Last kit takes, by UUID: kit → unix seconds.
    pub cooldowns: BTreeMap<String, BTreeMap<String, i64>>,
    /// Lowercased account name → UUID key, as logins taught us.
    pub names: BTreeMap<String, String>,
}

impl Database {
    // ----- homes --------------------------------------------------------

    /// Sets (or replaces) a home.
    pub fn home_set(&mut self, uuid: &str, name: &str, location: Location) -> Result<(bool, String), Refused> {
        let name = name.trim().to_lowercase();
        if !valid_name(&name) {
            return Err("home names use 1-32 letters, digits, '_' or '-'".to_owned());
        }
        let homes = self.homes.entry(uuid.to_owned()).or_default();
        let replaced = homes.insert(name.clone(), location).is_some();
        let verb = if replaced { "moved" } else { "set" };
        Ok((replaced, format!("home '{}' {}", name, verb)))
    }

    /// Deletes a home; the text says whether it existed.
    pub fn home_del(&mut self, uuid: &str, name: &str) -> Result<String, Refused> {
        let name = name.trim().to_lowercase();
        match self.homes.get_mut(uuid).and_then(|homes| homes.remove(&name)) {
            Some(_) => Ok(format!("home '{}' deleted", name)),
            None => Err(format!("you have no home '{}'", name)),
        }
    }

    /// A home's location.
    pub fn home_get(&self, uuid: &str, name: &str) -> Option<&Location> {
        self.homes.get(uuid)?.get(&name.trim().to_lowercase())
    }

    /// The owner's homes, sorted.
    pub fn homes_of(&self, uuid: &str) -> Vec<String> {
        self.homes
            .get(uuid)
            .map(|homes| homes.keys().cloned().collect())
            .unwrap_or_default()
    }

    // ----- warps --------------------------------------------------------

    /// Sets (or replaces) the owner's warp.
    pub fn warp_set(&mut self, uuid: &str, name: &str, location: Location) -> Result<(bool, String), Refused> {
        let name = name.trim().to_lowercase();
        if !valid_name(&name) {
            return Err("warp names use 1-32 letters, digits, '_' or '-'".to_owned());
        }
        let warps = self.warps.entry(uuid.to_owned()).or_default();
        let replaced = warps.insert(name.clone(), location).is_some();
        let verb = if replaced { "moved" } else { "set" };
        Ok((replaced, format!("warp '{}' {}", name, verb)))
    }

    /// Deletes the owner's warp.
    pub fn warp_del(&mut self, uuid: &str, name: &str) -> Result<String, Refused> {
        let name = name.trim().to_lowercase();
        match self.warps.get_mut(uuid).and_then(|warps| warps.remove(&name)) {
            Some(_) => Ok(format!("warp '{}' deleted", name)),
            None => Err(format!("'{}' has no warp '{}'", uuid, name)),
        }
    }

    /// A warp's location (owner, name).
    pub fn warp_get(&self, uuid: &str, name: &str) -> Option<&Location> {
        self.warps.get(uuid)?.get(&name.trim().to_lowercase())
    }

    /// The owner's warps, sorted.
    pub fn warps_of(&self, uuid: &str) -> Vec<String> {
        self.warps
            .get(uuid)
            .map(|warps| warps.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Grants bonus warps (negative amounts shrink, never below zero).
    pub fn warp_bonus_add(&mut self, uuid: &str, amount: i64) -> i64 {
        let bonus = self.warp_bonus.entry(uuid.to_owned()).or_insert(0);
        *bonus = (*bonus + amount).max(0);
        *bonus
    }

    /// The stored bonus for a player.
    pub fn warp_bonus_of(&self, uuid: &str) -> i64 {
        self.warp_bonus.get(uuid).copied().unwrap_or(0)
    }

    /// Records an account name → UUID key (lowercased).
    pub fn name_set(&mut self, name: &str, uuid: &str) {
        self.names.insert(name.trim().to_lowercase(), uuid.to_owned());
    }

    /// Resolves an account name (or a plain hex key) to the UUID key.
    pub fn user_key(&self, input: &str) -> Option<String> {
        let input = input.trim();
        if input.len() == 32 && input.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(input.to_lowercase());
        }
        self.names.get(&input.to_lowercase()).cloned()
    }

    // ----- kits ---------------------------------------------------------

    /// Stores (or replaces) a kit.
    pub fn kit_put(&mut self, name: &str, kit: Kit) -> Result<String, Refused> {
        let name = name.trim().to_lowercase();
        if !valid_name(&name) {
            return Err("kit names use 1-32 letters, digits, '_' or '-'".to_owned());
        }
        let replaced = self.kits.insert(name.clone(), kit).is_some();
        let verb = if replaced { "replaced" } else { "created" };
        Ok(format!("kit '{}' {}", name, verb))
    }

    /// Deletes a kit.
    pub fn kit_del(&mut self, name: &str) -> Result<String, Refused> {
        let name = name.trim().to_lowercase();
        match self.kits.remove(&name) {
            Some(_) => {
                for cooldowns in self.cooldowns.values_mut() {
                    cooldowns.remove(&name);
                }
                Ok(format!("kit '{}' deleted", name))
            }
            None => Err(format!("kit '{}' does not exist", name)),
        }
    }

    /// A kit's definition.
    pub fn kit_get(&self, name: &str) -> Option<&Kit> {
        self.kits.get(&name.trim().to_lowercase())
    }

    /// Kit names, sorted.
    pub fn kit_names(&self) -> Vec<String> {
        self.kits.keys().cloned().collect()
    }

    /// Stamps a kit take: the player may take it again after `cooldown` seconds.
    pub fn cooldown_stamp(&mut self, uuid: &str, kit: &str, now: i64) {
        self.cooldowns
            .entry(uuid.to_owned())
            .or_default()
            .insert(kit.trim().to_lowercase(), now);
    }

    /// Seconds until the player may take the kit again (0 = now).
    pub fn cooldown_remaining(&self, uuid: &str, kit: &str, now: i64) -> i64 {
        let key = kit.trim().to_lowercase();
        let cooldown = self.kits.get(&key).map(|kit| kit.cooldown).unwrap_or(0);
        let last = self
            .cooldowns
            .get(uuid)
            .and_then(|by_kit| by_kit.get(&key))
            .copied();
        match last {
            None => 0,
            Some(last) => (last + cooldown - now).max(0),
        }
    }
}

/// The limit arithmetic the glue applies: the integer-node answer (or the
/// config default when the handler has none) plus a stored bonus.
pub fn effective_limit(node_limit: Option<i64>, default_limit: i64, bonus: i64) -> i64 {
    node_limit.unwrap_or(default_limit).max(0) + bonus.max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc(x: f64) -> Location {
        Location {
            dimension: "minecraft:overworld".to_owned(),
            x,
            y: 64.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
        }
    }

    #[test]
    fn homes_crud_and_count() {
        let mut db = Database::default();
        db.home_set("u1", "Base", loc(1.0)).unwrap();
        db.home_set("u1", "mine", loc(2.0)).unwrap();
        assert_eq!(db.homes_of("u1"), vec!["base".to_owned(), "mine".to_owned()]);
        assert!(db.home_get("u1", "Base").is_some());
        // Replacing does not add a second entry.
        let (replaced, _) = db.home_set("u1", "base", loc(3.0)).unwrap();
        assert!(replaced);
        assert_eq!(db.homes_of("u1").len(), 2);
        assert_eq!(db.home_get("u1", "base").unwrap().x, 3.0);
        db.home_del("u1", "MINE").unwrap();
        assert!(db.home_get("u1", "mine").is_none());
        assert!(db.home_del("u1", "mine").is_err());
    }

    #[test]
    fn homes_names_are_validated() {
        let mut db = Database::default();
        assert!(db.home_set("u1", "", loc(0.0)).is_err());
        assert!(db.home_set("u1", "bad name!", loc(0.0)).is_err());
        assert!(db.home_set("u1", "ok", loc(0.0)).is_ok());
    }

    #[test]
    fn warps_are_per_owner_with_bonus() {
        let mut db = Database::default();
        db.warp_set("u1", "shop", loc(5.0)).unwrap();
        db.warp_set("u2", "shop", loc(6.0)).unwrap();
        assert_ne!(db.warp_get("u1", "shop").unwrap(), db.warp_get("u2", "shop").unwrap());
        assert_eq!(db.warp_bonus_add("u1", 3), 3);
        assert_eq!(db.warp_bonus_add("u1", 2), 5);
        assert_eq!(db.warp_bonus_add("u1", -10), 0);
        assert_eq!(db.warp_bonus_of("u1"), 0);
        db.warp_del("u2", "shop").unwrap();
        assert!(db.warp_get("u2", "shop").is_none());
        assert!(db.warp_get("u1", "shop").is_some());
    }

    #[test]
    fn kits_store_and_cooldowns_expire() {
        let mut db = Database::default();
        db.kit_put("starter", Kit { cooldown: 60, stacks: vec!["{id:\"x\"}".to_owned()] }).unwrap();
        assert!(db.kit_get("starter").is_some());
        assert_eq!(db.cooldown_remaining("u1", "starter", 1000), 0);
        db.cooldown_stamp("u1", "starter", 1000);
        assert_eq!(db.cooldown_remaining("u1", "starter", 1030), 30);
        assert_eq!(db.cooldown_remaining("u1", "starter", 2000), 0);
        assert_eq!(db.cooldown_remaining("u2", "starter", 1000), 0);
        db.kit_del("starter").unwrap();
        assert!(db.kit_get("starter").is_none());
        // The cooldown rows went with the kit.
        assert!(db.cooldowns.values().all(|by_kit| by_kit.is_empty()));
    }

    #[test]
    fn limits_combine_node_and_bonus() {
        assert_eq!(effective_limit(Some(5), 3, 0), 5);
        assert_eq!(effective_limit(None, 3, 2), 5);
        assert_eq!(effective_limit(Some(2), 3, 4), 6);
        assert_eq!(effective_limit(Some(-1), 3, 0), 0);
    }
}
