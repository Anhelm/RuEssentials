//! The kit wizard's chest menu: server-built icons, player-placed items,
//! and the Save/Cancel controls.

use mod_api::{Identifier, ItemStack, MenuReplace, ServerHost, Text};

use super::state;

/// The cooldown presets the wizard offers, slots 46..51.
const PRESETS: [i64; 6] = [0, 60, 300, 3600, 86_400, 604_800];

/// Opens the wizard: rows 1–4 for items, row 6 for controls.
pub(crate) fn open(host: &mut dyn ServerHost, uuid: u128, kit: String, cooldown: i64) {
    let title = Text::literal(format!("Kit wizard: {}", kit));
    let items = menu_items(host, &kit, cooldown);
    match host.open_menu(uuid, 6, title, items, MenuReplace::CloseFirst) {
        Ok(Some(window)) => {
            state::put_wizard(
                &state::uuid_key(uuid),
                state::Wizard {
                    kit,
                    cooldown,
                    window,
                },
            );
        }
        _ => {
            if let Some(player) = host.player(uuid) {
                let _ = player.tell(host, Text::literal("the kit wizard could not open"));
            }
        }
    }
}

/// Rebuilds the menu after a control change (a cooldown preset click).
pub(crate) fn refresh(host: &mut dyn ServerHost, uuid: u128, kit: &str, cooldown: i64, window: i32) {
    let items = menu_items(host, kit, cooldown);
    let _ = host.menu_set_items(uuid, window, items);
}

/// Reads the item rows back as SNBT strings, in slot order.
pub(crate) fn collect(host: &dyn ServerHost, uuid: u128, window: i32) -> Vec<String> {
    let mut stacks = Vec::new();
    let Some(menu) = host.menu(uuid, window) else {
        return stacks;
    };
    for slot in 0..36usize {
        if let Some(Some(stack)) = menu.slot(host, slot) {
            if let Some(snbt) = host.item_to_snbt(&stack) {
                stacks.push(snbt);
            }
        }
    }
    stacks
}

/// Closes the wizard's menu and drops its state.
pub(crate) fn finish(host: &mut dyn ServerHost, uuid: u128, _window: i32) {
    host.close_menu(uuid);
    state::drop_wizard(&state::uuid_key(uuid));
}

/// The 54-slot layout: the items area empty, controls in the last row.
fn menu_items(host: &dyn ServerHost, kit: &str, cooldown: i64) -> Vec<Option<ItemStack>> {
    let mut items: Vec<Option<ItemStack>> = vec![None; 54];
    // 45: the info book.
    items[45] = icon(
        host,
        &format!(
            "{{id:\"minecraft:written_book\",count:1,components:{{\"minecraft:custom_name\":'\"Kit: {kit}\"'}}}}"
        ),
    );
    // 46..51: the cooldown presets, lime when selected, paper otherwise.
    for (index, preset) in PRESETS.iter().enumerate() {
        let selected = *preset == cooldown;
        let item = if selected {
            "minecraft:lime_stained_glass_pane"
        } else {
            "minecraft:paper"
        };
        items[46 + index] = icon(
            host,
            &format!(
                "{{id:\"{item}\",count:1,components:{{\"minecraft:custom_name\":'\"{}\"'}}}}",
                preset_label(*preset)
            ),
        );
    }
    // 52: Save, 53: Cancel.
    items[52] = icon(
        host,
        "{{id:\"minecraft:lime_wool\",count:1,components:{\"minecraft:custom_name\":'\"SAVE\"'}}}",
    );
    items[53] = icon(
        host,
        "{{id:\"minecraft:red_wool\",count:1,components:{\"minecraft:custom_name\":'\"CANCEL\"'}}}",
    );
    items
}

fn preset_label(seconds: i64) -> String {
    if seconds == 0 {
        "Cooldown: none".to_owned()
    } else {
        format!("Cooldown: {}", crate::core::time::format_seconds(seconds))
    }
}

/// Decodes an icon SNBT, falling back to a plain paper stack.
fn icon(host: &dyn ServerHost, snbt: &str) -> Option<ItemStack> {
    host.item_from_snbt(snbt).or_else(|| {
        let key = host.item_key(&Identifier::parse("minecraft:paper").expect("paper is vanilla"))?;
        ItemStack::new(key, 1)
    })
}
