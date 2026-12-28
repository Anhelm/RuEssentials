# RuEssentials — design

Essential commands for **Horizon** (MC Java 26.4.1 in Rust): homes, spawn, warps,
teleports, kits with a GUI wizard, and a remote ender chest. Third mod in the Ru*
family: permissions come from the Horizon permission service (RuPerms-compatible),
persistence goes through the mod's checked file roots, zero registry dependencies.

## Platform pins (same build as RuPerms/RuChat)

| Item | Value |
|---|---|
| API contract | `api = "0.2"` |
| Game pin | `horizon = "32847fd831fbc510add5a2596e3350a8df2d0790"` |
| Mixins pin | `mixins = "4b21053b491513f3991272cca1898e39889de06c"` |
| Mod id | `rueessentials` |
| Crate dep | `horizon-mod-api = { path = ".horizon/sdk/api/crates/horizon-mod-api" }` |

## Commands and permission nodes

Every usage is node-gated (`register_node_commands`, `Command::op(usage, 3).with_node(&node)`).
Sources without a player (console, command blocks) run at usage level 3 as usual.

### Homes

| Command | Usage | Node (Boolean) |
|---|---|---|
| `/home <name>` | teleport to your named home | `rueessentials.home` |
| `/home list` | list your homes | `rueessentials.home` |
| `/sethome <name>` | create/replace your home | `rueessentials.sethome` |
| `/delhome <name>` | delete your home | `rueessentials.delhome` |
| `/othome <player> [name]` | visit (and list) another player's homes | `rueessentials.othome` |

**Limit node (Integer):** `rueessentials.homes-limit`, declared with
`NodeDefault::Value(Integer(3))`. `/sethome` refuses past
`permission_query("rueessentials.homes-limit")` — so with RuPerms installed an admin
sets it per player (`/rup user <u> permission set rueessentials.homes-limit 10`),
without RuPerms everyone gets the declared default.

### Spawn

| Command | Usage | Node |
|---|---|---|
| `/spawn` | teleport to the stored spawn | `rueessentials.spawn` |
| `/setspawn` | set spawn to the current spot | `rueessentials.setspawn` |

### Warps (per-owner, like homes)

| Command | Usage | Node |
|---|---|---|
| `/warp <name>` | teleport to your warp | `rueessentials.warp` |
| `/warp <player> <name>` | teleport to another player's warp | `rueessentials.warp-others` |
| `/warp list [player]` | list (another player's) warps | `rueessentials.warp` (+`warp-others` for the other form) |
| `/setwarp <name>` | create/replace your warp | `rueessentials.setwarp` |
| `/delwarp <name>` | delete your warp | `rueessentials.delwarp` |
| `/delothwarp <player> <name>` | delete another player's warp | `rueessentials.delothwarp` |
| `/addlimitwarp <player> <amount>` | grant bonus warps (stacks with the node limit) | `rueessentials.addlimitwarp` |

**Limit node (Integer):** `rueessentials.warps-limit`, default 10. Effective limit =
integer-node answer + stored `addlimitwarp` bonus for that player.

### Teleports

| Command | Usage | Node |
|---|---|---|
| `/tp <x y z> [player]` | teleport self (or the named player) to coordinates | `rueessentials.tp` |
| `/tpa <player>` | ask to teleport to a player | `rueessentials.tpa` |
| `/tphere <player>` | ask a player to teleport to you | `rueessentials.tphere` |
| `/rue tpa accept <id>` | accept (the chat button runs this) | `rueessentials.tpa` |
| `/rue tpa deny <id>` | deny (the chat button runs this) | `rueessentials.tpa` |

Requests live in memory for `tpa-timeout-secs` (config, default 60) and carry a short
id. The target gets a clickable line: `[✔ Accept] [✘ Deny]` built from
`TextClick::RunCommand("/rue tpa accept <id>")` / `... deny ...`. A stale or foreign
id answers "request expired".

### Kits

| Command | Usage | Node |
|---|---|---|
| `/kit <name>` | take a kit (cooldown per player per kit) | `rueessentials.kit` |
| `/kit list` | list kits | `rueessentials.kit` |
| `/kit info <name>` | cooldown, item count, contents summary | `rueessentials.kit` |
| `/kit create <name> [cooldown]` | open the GUI wizard | `rueessentials.kit-create` |
| `/kit delete <name>` | delete a kit | `rueessentials.kit-create` |

**GUI wizard** (`/kit create <name> [cooldown]`) — a 6-row chest menu
(`host.open_menu`), server-side state per player:

* rows 1–4 (slots 0..36): empty — the player puts the kit's items here (vanilla
  container clicks; stacks keep their components);
* row 6 (slots 45..54): controls — cooldown presets (paper icons whose drawn count
  equals the seconds: 0, 60, 300, 3600, 86400, 604800), **Save** (lime wool) and
  **Cancel** (red wool), an info book naming the kit and current cooldown;
* `menu_clicked` on a control slot switches cooldown / saves / cancels; Save reads
  slots 0..36 with `menu_slot`, encodes every stack with `item_to_snbt` and stores
  the kit, then closes the menu;
* a wizard that closes without saving discards nothing but its own state.

Limitations documented: menu clicks cannot be cancelled with this API, so a player
may pocket one control icon (cosmetic); the mod refreshes control slots after each
control click.

**Taking a kit:** checks the stored `last-use` timestamp, gives every stack with
`PlayerRef::give_stack` (a full inventory refuses the whole kit with a message),
then stamps the cooldown. `/kit info` shows the remaining time via the shared
time formatter.

### Ender chest

| Command | Usage | Node |
|---|---|---|
| `/enderchest` (`/ec` alias) | open your ender chest remotely | `rueessentials.enderchest` |

Implemented with `PlayerRef::open_ender_chest(host)` (no block, no risk).

## Storage (world mod data, `rueessentials/database.json`, version 1)

```json
{
  "version": 1,
  "spawn": {"dimension": "minecraft:overworld", "x": 0.0, "y": 64.0, "z": 0.0, "yaw": 0.0, "pitch": 0.0},
  "homes": {"<uuid-hex>": {"name": {"dimension": "...", "x": .., "yaw": ..}}},
  "warps": {"<uuid-hex>": {"shop": {..}}},
  "warp-bonus": {"<uuid-hex>": 5},
  "kits": {"starter": {"cooldown": 86400, "stacks": ["{id:\"minecraft:bread\",count:16}", ...]}},
  "cooldowns": {"<uuid-hex>": {"starter": 1766900000}}
}
```

Locations carry `dimension` (identifier string), `x`, `y`, `z`, `yaw`, `pitch`.
Item stacks persist as SNBT strings (`item_to_snbt` / `item_from_snbt` — vanilla
`ItemStack.CODEC` shape, full components kept). Write-through on every mutation,
same as RuChat.

Config (`config/rueessentials/config.toml`): `chat-prefix`, `tpa-timeout-secs`,
`default-homes-limit`, `default-warps-limit`, `kit-drop-overflow` (v2; v1 refuses a
full inventory).

## Crate layout

```text
src/lib.rs        — mod entry (Hooks impl at crate root)
src/core/         — pure engine: model (locations, homes, warps, kits, cooldowns,
                    limits), commands table, time parser (RuChat's), json/toml_lite
src/core/packless — no resources here; kits store SNBT strings
src/horizon/      — glue: hooks (server_started/stopping load/save, all command
                    registration, menu wizard, tpa state), state, args (user/home/
                    warp/kit argument types with completions), text helpers
```

## Test plan (unit, no game)

Location round-trips, home/warp CRUD + limits arithmetic, kit cooldown expiry,
SNBT-shaped kit storage round-trip (JSON), tpa request lifecycle (create/accept/
deny/expire), the whole command table, config parsing, time parsing.
