# RuEssentials

[English](#english) · [Русский](#русский)

---

## English

Essential commands for **Horizon** (Minecraft: Java Edition 26.4.1 rewritten in
Rust, [playhorizon.dev](https://playhorizon.dev/)): homes, spawn, warps,
teleports with chat-button requests, kits with a chest-menu wizard, and a
remote ender chest. Third mod in the Ru* family — every command is gated by a
permission node of the Horizon permission service, so [RuPerms](https://github.com/Anhelm/RuPerms)
(or any handler) controls who may run what and how many homes/warps a player
may keep.

- Native mod, API `0.2`, game pin `32847fd8…`, mixins pin `4b21053…`
- No source mixins, no registry dependencies — builds with the launcher-owned SDK
- MIT licensed

### Installation

1. Drop the built `.hnmod` into the server's `mods/`.
2. Add `permission-handler=ruperms:handler` to `server.properties` if you run
   RuPerms (recommended: the per-command nodes and the integer limit nodes then
   become editable per player via `/rup`).
3. Start the server. The mod writes `config/rueessentials/config.toml` and
   creates `rueessentials/database.json` in the world's mod-data folder on
   first use.

### Commands

**Homes** — `/sethome <name>` sets your spot, `/home [name]` teleports (bare
`/home` lists them), `/delhome <name>` deletes, `/othome <player> [name]`
visits another player's homes.

**Spawn** — `/spawn` warps to the stored spawn, `/setspawn` stores your current
spot.

**Warps** (per-owner, like homes) — `/setwarp <name>`, `/warp [name]`,
`/warp <player> <name>` to visit another player's warp, `/delwarp <name>`,
`/delothwarp <player> <name>`, and `/addlimitwarp <player> <amount>` to grant
bonus warps.

**Teleports** — `/tp [player] <x> <y> <z>` teleports by coordinates,
`/tpa <player>` sends a "teleport to you" request, `/tphere <player>` sends a
"come to me" request. The target gets a chat line with **[✔ Accept]** /
**[✘ Deny]** buttons (60 s expiry by default).

**Kits** — `/kit <name>` takes a kit (per-player cooldown), `/kit list`,
`/kit info <name>`, `/kit delete <name>`, and the GUI wizard:
`/kit create <name> [cooldown]` opens a 6-row chest menu — put the kit's items
into rows 1–4, click a cooldown preset (none / 1m / 5m / 1h / 1d / 7d), then
**SAVE**. Kits keep full item components (enchantments, names, damage — stored
as vanilla SNBT).

**Ender chest** — `/enderchest` or `/ec` opens your ender chest from anywhere.

### Permission nodes

Boolean nodes (usage gates, `NodeDefault::Level` is the op level granted by
default without a custom handler):

| Node | Default |
|---|---|
| `rueessentials.home` / `.sethome` / `.delhome` | everyone |
| `rueessentials.spawn` | everyone |
| `rueessentials.warp` / `.setwarp` / `.delwarp` | everyone |
| `rueessentials.tpa` / `.tphere` / `.kit` / `.enderchest` | everyone |
| `rueessentials.tp` | gamemasters (2) |
| `rueessentials.warp-others` | gamemasters (2) |
| `rueessentials.othome` / `.setspawn` / `.delothwarp` / `.addlimitwarp` / `.kit-create` | admins (3) |

Integer nodes (the limits; `NodeDefault::Value` applies without a handler):

| Node | Default |
|---|---|
| `rueessentials.homes-limit` | 3 |
| `rueessentials.warps-limit` | 10 (+ stored `/addlimitwarp` bonus) |

With RuPerms: `/rup user <player> permission set rueessentials.homes-limit 10`
— the number is whatever the handler answers.

### Config

`config/rueessentials/config.toml`: `chat-prefix`, `tpa-timeout-secs`,
`default-homes-limit`, `default-warps-limit`.

### Building from source

```sh
node tools/fetch-sdk.js     # downloads the pinned SDK into .horizon/sdk/
cargo test                  # 35 unit tests, no game needed
```

The CI does exactly this on every push.

### Credits

Modelled after the classic *essentials* command sets of Bukkit/Spigot servers
(EssentialsX & friends: [essentialsx.net](https://essentialsx.net/)).

## Русский

Основные команды для **Horizon** (Minecraft: Java Edition 26.4.1 на Rust,
[playhorizon.dev](https://playhorizon.dev/)): дома, спавн, варпы, телепорты с
кнопками в чате, наборы с GUI-мастером и дистанционный эндер-сундук. Третий
мод семейства Ru* — каждая команда закрыта нодой пермишенов сервиса
разрешений Horizon, поэтому [RuPerms](https://github.com/Anhelm/RuPerms)
(или любой другой handler) решает, кому что доступно и сколько домов/варпов
можно держать.

- Нативный мод, API `0.2`, пины игры и mixins те же, что у RuPerms
- Без исходных миксинов и внешних зависимостей — собирается SDK лаунчера
- Лицензия MIT

### Установка

1. Положите собранный `.hnmod` в `mods/` сервера.
2. Если стоит RuPerms — добавьте `permission-handler=ruperms:handler` в
   `server.properties` (рекомендуется: ноды команд и числовые лимиты станут
   настраиваемыми per-player через `/rup`).
3. Запустите сервер. Мод создаст `config/rueessentials/config.toml`, а при
   первом использовании — `rueessentials/database.json` в папке мира.

### Команды

**Дома** — `/sethome <имя>` ставит точку, `/home [имя]` телепортирует (без
аргумента — список), `/delhome <имя>` удаляет, `/othome <игрок> [имя]` — домой
к другому игроку.

**Спавн** — `/spawn` на сохранённый спавн, `/setspawn` сохранить текущее место.

**Варпы** (личные, как дома) — `/setwarp <имя>`, `/warp [имя]`,
`/warp <игрок> <имя>` к чужому варпу, `/delwarp <имя>`,
`/delothwarp <игрок> <имя>`, `/addlimitwarp <игрок> <кол-во>` — выдать бонусные
варпы.

**Телепорты** — `/tp [игрок] <x> <y> <z>` по координатам, `/tpa <игрок>` —
запрос «телепортироваться к нему», `/tphere <игрок>` — «пусть придёт ко мне».
Цель получает строку с кнопками **[✔ Accept]** / **[✘ Deny]** (по умолчанию
запрос живёт 60 секунд).

**Наборы** — `/kit <имя>` взять набор (кулдаун на игрока), `/kit list`,
`/kit info <имя>`, `/kit delete <имя>` и GUI-мастер: `/kit create <имя>
[кулдаун]` открывает сундук на 6 рядов — положите предметы набора в ряды 1–4,
кликните пресет кулдауна (нет / 1м / 5м / 1ч / 1д / 7д), затем **SAVE**.
Наборы хранят все компоненты предметов (зачарования, имена, прочность — в
vanilla-SNBT).

**Эндер-сундук** — `/enderchest` или `/ec` открывает ваш эндер-сундук откуда
угодно.

### Ноды пермишенов

Логические ноды (гейты команд; `NodeDefault::Level` — уровень опа, который
получает доступ без кастомного handler'а):

| Нода | Дефолт |
|---|---|
| `rueessentials.home` / `.sethome` / `.delhome` | все |
| `rueessentials.spawn` | все |
| `rueessentials.warp` / `.setwarp` / `.delwarp` | все |
| `rueessentials.tpa` / `.tphere` / `.kit` / `.enderchest` | все |
| `rueessentials.tp` | гейм-мастера (2) |
| `rueessentials.warp-others` | гейм-мастера (2) |
| `rueessentials.othome` / `.setspawn` / `.delothwarp` / `.addlimitwarp` / `.kit-create` | админы (3) |

Числовые ноды (лимиты; без handler'а действует `NodeDefault::Value`):

| Нода | Дефолт |
|---|---|
| `rueessentials.homes-limit` | 3 |
| `rueessentials.warps-limit` | 10 (+ бонус из `/addlimitwarp`) |

С RuPerms: `/rup user <игрок> permission set rueessentials.homes-limit 10` —
число будет тем, что ответит handler.

### Конфиг

`config/rueessentials/config.toml`: `chat-prefix`, `tpa-timeout-secs`,
`default-homes-limit`, `default-warps-limit`.

### Сборка из исходников

```sh
node tools/fetch-sdk.js     # скачивает пиннед SDK в .horizon/sdk/
cargo test                  # 35 юнит-тестов, игра не нужна
```

CI делает ровно это на каждый пуш.

### Благодарности

Модель команд следует классическим *essentials*-наборам серверов
Bukkit/Spigot (EssentialsX и подобные: [essentialsx.net](https://essentialsx.net/)).
