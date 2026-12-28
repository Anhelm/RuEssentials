//! JSON (de)serialization between the in-memory database and the world's
//! `rueessentials/database.json`. Item stacks live as SNBT strings, so the
//! codec stays dependency-free; the glue decodes SNBT with `item_from_snbt`.
//!
//! Wire format v1; unknown versions refuse.

use super::json::Json;
use super::model::{Database, Kit, Location};

/// The file format version this build writes.
pub const FORMAT_VERSION: i64 = 1;

/// Serializes the database.
pub fn to_json(db: &Database) -> Json {
    let mut homes = Vec::new();
    for (uuid, homes_of) in &db.homes {
        homes.push((uuid.clone(), locations_to_json(homes_of)));
    }
    let mut warps = Vec::new();
    for (uuid, warps_of) in &db.warps {
        warps.push((uuid.clone(), locations_to_json(warps_of)));
    }
    let mut kits = Vec::new();
    for (name, kit) in &db.kits {
        kits.push((
            name.clone(),
            Json::obj([
                ("cooldown", Json::i(kit.cooldown)),
                (
                    "stacks",
                    Json::Arr(kit.stacks.iter().map(|s| Json::s(s.clone())).collect()),
                ),
            ]),
        ));
    }
    let mut cooldowns = Vec::new();
    for (uuid, by_kit) in &db.cooldowns {
        let mut pairs = Vec::new();
        for (kit, stamp) in by_kit {
            pairs.push((kit.clone(), Json::i(*stamp)));
        }
        cooldowns.push((uuid.clone(), Json::Obj(pairs)));
    }
    let mut bonus = Vec::new();
    for (uuid, amount) in &db.warp_bonus {
        bonus.push((uuid.clone(), Json::i(*amount)));
    }
    let mut names = Vec::new();
    for (name, uuid) in &db.names {
        names.push((name.clone(), Json::s(uuid.clone())));
    }

    Json::obj([
        ("version", Json::i(FORMAT_VERSION)),
        ("spawn", match &db.spawn {
            Some(location) => location_to_json(location),
            None => Json::Null,
        }),
        ("homes", Json::Obj(homes)),
        ("warps", Json::Obj(warps)),
        ("warp-bonus", Json::Obj(bonus)),
        ("kits", Json::Obj(kits)),
        ("cooldowns", Json::Obj(cooldowns)),
        ("names", Json::Obj(names)),
    ])
}

fn locations_to_json(locations: &std::collections::BTreeMap<String, Location>) -> Json {
    Json::Obj(
        locations
            .iter()
            .map(|(name, location)| (name.clone(), location_to_json(location)))
            .collect(),
    )
}

fn location_to_json(location: &Location) -> Json {
    Json::obj([
        ("dimension", Json::s(location.dimension.clone())),
        ("x", Json::f(location.x)),
        ("y", Json::f(location.y)),
        ("z", Json::f(location.z)),
        ("yaw", Json::f(location.yaw as f64)),
        ("pitch", Json::f(location.pitch as f64)),
    ])
}

fn location_from_json(value: &Json) -> Result<Location, String> {
    Ok(Location {
        dimension: value
            .get("dimension")
            .and_then(|v| v.as_str())
            .ok_or("location needs 'dimension'")?
            .to_owned(),
        x: value.get("x").and_then(|v| v.as_float()).ok_or("location needs 'x'")?,
        y: value.get("y").and_then(|v| v.as_float()).ok_or("location needs 'y'")?,
        z: value.get("z").and_then(|v| v.as_float()).ok_or("location needs 'z'")?,
        yaw: value.get("yaw").and_then(|v| v.as_float()).unwrap_or(0.0) as f32,
        pitch: value.get("pitch").and_then(|v| v.as_float()).unwrap_or(0.0) as f32,
    })
}

fn locations_from_json(value: &Json) -> Result<std::collections::BTreeMap<String, Location>, String> {
    let mut out = std::collections::BTreeMap::new();
    let pairs = value.as_obj().ok_or("expected an object of names")?;
    for (name, body) in pairs {
        if !super::model::valid_name(name) {
            return Err(format!("invalid name '{}'", name));
        }
        out.insert(name.clone(), location_from_json(body)?);
    }
    Ok(out)
}

/// Parses the database JSON.
pub fn from_json(value: &Json) -> Result<Database, String> {
    let version = value
        .get("version")
        .and_then(|v| v.as_int())
        .ok_or("missing 'version'")?;
    if version != FORMAT_VERSION {
        return Err(format!(
            "unsupported format version {} (this build writes {})",
            version, FORMAT_VERSION
        ));
    }
    let mut db = Database::default();
    match value.get("spawn") {
        Some(Json::Null) | None => {}
        Some(spawn) => db.spawn = Some(location_from_json(spawn)?),
    }
    if let Some(homes) = value.get("homes") {
        for (uuid, homes_of) in homes
            .as_obj()
            .ok_or("'homes' must be an object")?
        {
            db.homes.insert(uuid.clone(), locations_from_json(homes_of)?);
        }
    }
    if let Some(warps) = value.get("warps") {
        for (uuid, warps_of) in warps.as_obj().ok_or("'warps' must be an object")? {
            db.warps.insert(uuid.clone(), locations_from_json(warps_of)?);
        }
    }
    if let Some(bonus) = value.get("warp-bonus") {
        for (uuid, amount) in bonus.as_obj().ok_or("'warp-bonus' must be an object")? {
            db.warp_bonus
                .insert(uuid.clone(), amount.as_int().ok_or("bonus must be an integer")?);
        }
    }
    if let Some(kits) = value.get("kits") {
        for (name, body) in kits.as_obj().ok_or("'kits' must be an object")? {
            if !super::model::valid_name(name) {
                return Err(format!("kit '{}': invalid name", name));
            }
            let stacks = body
                .get("stacks")
                .and_then(|v| v.as_arr())
                .ok_or("kit needs 'stacks' array")?;
            let mut snbt = Vec::new();
            for stack in stacks {
                snbt.push(
                    stack
                        .as_str()
                        .ok_or("kit stacks must be SNBT strings")?
                        .to_owned(),
                );
            }
            db.kits.insert(
                name.clone(),
                Kit {
                    cooldown: body.get("cooldown").and_then(|v| v.as_int()).unwrap_or(0).max(0),
                    stacks: snbt,
                },
            );
        }
    }
    if let Some(cooldowns) = value.get("cooldowns") {
        for (uuid, by_kit) in cooldowns.as_obj().ok_or("'cooldowns' must be an object")? {
            let mut map = std::collections::BTreeMap::new();
            for (kit, stamp) in by_kit.as_obj().ok_or("cooldown rows must be objects")? {
                map.insert(kit.clone(), stamp.as_int().ok_or("stamp must be an integer")?);
            }
            db.cooldowns.insert(uuid.clone(), map);
        }
    }
    if let Some(names) = value.get("names") {
        for (name, uuid) in names.as_obj().ok_or("'names' must be an object")? {
            let key = uuid
                .as_str()
                .ok_or("names must map to UUID keys")?
                .to_owned();
            db.names.insert(name.clone(), key);
        }
    }
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_database() {
        let mut db = Database::default();
        db.spawn = Some(Location {
            dimension: "minecraft:overworld".to_owned(),
            x: 1.5,
            y: 64.0,
            z: -3.0,
            yaw: 90.0,
            pitch: -10.0,
        });
        db.home_set("u1", "base", Location {
            dimension: "minecraft:the_nether".to_owned(),
            x: 2.0,
            y: 32.0,
            z: 3.0,
            yaw: 0.0,
            pitch: 0.0,
        })
        .unwrap();
        db.warp_set("u1", "shop", Location {
            dimension: "minecraft:overworld".to_owned(),
            x: 0.0,
            y: 70.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
        })
        .unwrap();
        db.warp_bonus_add("u2", 5);
        db.kit_put("starter", Kit { cooldown: 3600, stacks: vec!["{id:\"minecraft:bread\",count:16}".to_owned()] })
            .unwrap();
        db.cooldown_stamp("u1", "starter", 1234);

        let text = to_json(&db).to_string_compact();
        let db2 = from_json(&crate::core::json::parse(&text).unwrap()).unwrap();
        assert_eq!(db.spawn, db2.spawn);
        assert_eq!(db.homes, db2.homes);
        assert_eq!(db.warps, db2.warps);
        assert_eq!(db.warp_bonus, db2.warp_bonus);
        assert_eq!(db.kits, db2.kits);
        assert_eq!(db.cooldowns, db2.cooldowns);
    }

    #[test]
    fn refuses_unknown_versions_and_bad_names() {
        let bad = crate::core::json::parse("{\"version\": 9}").unwrap();
        assert!(from_json(&bad).is_err());
        let bad = crate::core::json::parse(
            "{\"version\":1,\"homes\":{\"u1\":{\"bad name!\":{\"dimension\":\"d\",\"x\":0,\"y\":0,\"z\":0}}}}",
        )
        .unwrap();
        assert!(from_json(&bad).is_err());
    }

    #[test]
    fn empty_document_is_a_fresh_database() {
        let text = "{\"version\":1}";
        let db = from_json(&crate::core::json::parse(text).unwrap()).unwrap();
        assert_eq!(db, Database::default());
    }
}
