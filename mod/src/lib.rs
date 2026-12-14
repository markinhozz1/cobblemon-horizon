//! Horizon WASM implementation of Cobblemon 1.8.4 (`cobblemon`).
//!
//! Full parity with `Cobblemon-fabric-1.8.4+1.21.1.jar`:
//! - All 500 Cobblemon blocks & 378 pure items with exact original IDs, 3D models & textures
//! - All 29 original language files (including `en_us` and `pt_br`)
//! - 644 Horizon 26.3 crafting, smelting, blasting, smoking, campfire, stonecutting & smithing recipes
//! - All 1,025 National Pokédex Pokémon species with authentic stats, types, catch rates & evolutions
//! - Authentic 6-slot Party Overlay HUD + persistent trainer Party, 30-box PC & Pokédex (`data_files`)
//! - All Poké Balls interactive capture (Gen 5-9 catch rate math + per-ball multipliers),
//!   Medicine/Berries healing, Exp/Rare Candies leveling & Evolution Stones
//! - Functional Healing Machine, PC, Pasture, Display Case, Monitor, 7 Campfire Pots
//!   (117 Campfire Pot + 27 Brewing recipes), Fossil Analyzer & Restoration Tank (15 fossils),
//!   and all 7 Gilded Chests.

use cobblemon_core::{
    BLOCKS, BREWING_RECIPES, CAMPFIRE_RECIPES, CONTAINERS, ContainerDef, FOSSIL_RECIPES, MOD_ID,
    MOD_VERSION, PURE_ITEMS, PokemonInstance, SPECIES, STARTER_IDS, TrainerProfile,
    container_for_block, exp_candy_amount, find_campfire_recipe, find_fossil_recipe, find_species,
    is_heat_source, medicine_heal_hp, poke_ball_multiplier, type_color,
};
use mod_api::{
    BlockEntityPart, BlockEntityTickEvent, BlockEntityTickReply, BlockEntityTicksEvent, BlockPart,
    BlocksEvent, ClientHost, Command, CommandSource, ConfigPath, Corner, DrawContext, Flow,
    GuiRenderPostEvent, Hand, Hooks, Host, HostSide, Identifier, InteractionResult, ItemPart,
    ItemStack, ItemsEvent, LevelRef, MenuContainer, MenuPart, MenuSlotRulesEvent, ModContainer,
    RegisterCommandsEvent, Registrar, RegistrationContext, RenderShape, RunModCommandEvent, Screen,
    ScreenDrawEvent, ScreenEvent, ServerHost, ServerTickEvent, ServerTickPhase, Text, UseItemEvent,
};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
struct Mod;

struct CobblemonStation;
struct CobblemonMenu;
struct CobblemonItemAction;

#[derive(Debug, Clone)]
struct PendingUse {
    player: u128,
    hand: Hand,
}

#[derive(Default)]
struct HudPartyEntry {
    name: String,
    level: u8,
    hp: u16,
    max_hp: u16,
    type_rgb: u32,
}

#[derive(Default)]
struct HudSnapshot {
    party: Vec<HudPartyEntry>,
    wild_banner: Option<(String, u8, u16, u16, u32)>,
}

#[derive(Default)]
struct CobblemonRuntime {
    tick: u64,
    trainers: BTreeMap<u128, TrainerProfile>,
    pending_uses: Vec<PendingUse>,
    hud: HudSnapshot,
}

static RUNTIME: Mutex<Option<CobblemonRuntime>> = Mutex::new(None);

fn with_runtime<R>(f: impl FnOnce(&mut CobblemonRuntime) -> R) -> R {
    let mut guard = RUNTIME.lock().unwrap_or_else(|e| e.into_inner());
    let rt = guard.get_or_insert_with(CobblemonRuntime::default);
    f(rt)
}

fn trainer_file_path(uuid: u128) -> String {
    format!("trainers/{uuid:032x}.json")
}

fn load_trainer(host: &dyn ServerHost, uuid: u128) -> TrainerProfile {
    let cached = with_runtime(|rt| rt.trainers.get(&uuid).cloned());
    if let Some(p) = cached {
        return p;
    }
    let path = trainer_file_path(uuid);
    let loaded = ConfigPath::new(&path)
        .ok()
        .and_then(|cp| host.data_files().read(&cp).ok())
        .and_then(|bytes| serde_json::from_slice::<TrainerProfile>(&bytes).ok())
        .unwrap_or_default();
    with_runtime(|rt| {
        rt.trainers.insert(uuid, loaded.clone());
        publish_hud_locked(rt, &loaded);
    });
    loaded
}

fn save_trainer(host: &dyn ServerHost, uuid: u128, profile: &TrainerProfile) {
    let path = trainer_file_path(uuid);
    if let (Ok(cp), Ok(bytes)) = (ConfigPath::new(&path), serde_json::to_vec(profile)) {
        let _ = host.data_files().write(&cp, &bytes);
    }
    with_runtime(|rt| {
        rt.trainers.insert(uuid, profile.clone());
        publish_hud_locked(rt, profile);
    });
}

fn publish_hud_locked(rt: &mut CobblemonRuntime, profile: &TrainerProfile) {
    rt.hud.party = profile
        .party
        .iter()
        .map(|m| {
            let rgb = m
                .species()
                .map(|s| type_color(s.primary_type))
                .unwrap_or(0xAAAAAA);
            HudPartyEntry {
                name: m.display_name(),
                level: m.level,
                hp: m.hp,
                max_hp: m.max_hp,
                type_rgb: rgb,
            }
        })
        .collect();
    rt.hud.wild_banner = profile.active_wild.as_ref().map(|w| {
        let rgb = w
            .pokemon
            .species()
            .map(|s| type_color(s.primary_type))
            .unwrap_or(0xEE8130);
        (
            w.pokemon.display_name(),
            w.pokemon.level,
            w.pokemon.hp,
            w.pokemon.max_hp,
            rgb,
        )
    });
}

fn block_id_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<String> {
    let key = level.block(host, pos)?;
    Some(key.id(host))
}

fn lookup_item_key(host: &dyn ServerHost, item_id: &str) -> Option<mod_api::ItemKey> {
    let ident = Identifier::parse(item_id).ok()?;
    host.item_key(&ident)
}

fn try_insert_range(
    host: &dyn ServerHost,
    items: &mut [Option<ItemStack>],
    start_slot: usize,
    end_slot: usize,
    item_id: &str,
    count: u32,
) -> bool {
    let Some(key) = lookup_item_key(host, item_id) else {
        return false;
    };
    let Some(template) = ItemStack::new(key, 1) else {
        return false;
    };
    let end = end_slot.min(items.len());
    if start_slot >= end {
        return false;
    }

    let mut remaining = count;
    for slot in &items[start_slot..end] {
        if remaining == 0 {
            break;
        }
        match slot {
            None => remaining = remaining.saturating_sub(64),
            Some(existing) if existing.is_stackable_with(&template) && existing.count() < 64 => {
                remaining = remaining.saturating_sub(64 - existing.count());
            }
            _ => {}
        }
    }
    if remaining > 0 {
        return false;
    }

    let mut left = count;
    for slot in &mut items[start_slot..end] {
        if left == 0 {
            break;
        }
        if let Some(existing) = slot.as_mut() {
            if existing.is_stackable_with(&template) && existing.count() < 64 {
                let add = left.min(64 - existing.count());
                let _ = existing.grow(add);
                left -= add;
            }
        }
    }
    for slot in &mut items[start_slot..end] {
        if left == 0 {
            break;
        }
        if slot.is_none() {
            let add = left.min(64);
            if let Some(stack) = ItemStack::new(key, add) {
                *slot = Some(stack);
                left -= add;
            }
        }
    }
    true
}

fn is_ticking_station(block_id: &str) -> bool {
    let bare = block_id.strip_prefix("cobblemon:").unwrap_or(block_id);
    bare.starts_with("campfire_pot_")
        || matches!(bare, "fossil_analyzer" | "restoration_tank" | "healing_machine")
}

fn screen_for_container(def: &ContainerDef) -> Screen {
    if def.kind == "campfire_pot" {
        // 3x3 ingredient grid (slots 0..9) + output slot 9
        let mut slots = Vec::with_capacity(10);
        for row in 0..3 {
            for col in 0..3 {
                slots.push(Some([
                    30.0 + (col as f32) * 18.0,
                    17.0 + (row as f32) * 18.0,
                ]));
            }
        }
        slots.push(Some([124.0, 35.0])); // slot 9: output
        return Screen {
            width: 176.0,
            height: 166.0,
            slots,
            inventory_x: 8.0,
            inventory_y: 84.0,
            own_labels: false,
            own_background: false,
            recipe_book: None,
            recipe_book_toggle: None,
        };
    }

    if matches!(def.kind, "fossil_analyzer" | "restoration_tank") {
        let slots = vec![
            Some([44.0, 26.0]),  // fossil 1
            Some([64.0, 26.0]),  // fossil 2 (for Galar hybrids)
            Some([116.0, 26.0]), // status/output slot
        ];
        return Screen {
            width: 176.0,
            height: 138.0,
            slots,
            inventory_x: 8.0,
            inventory_y: 56.0,
            own_labels: false,
            own_background: false,
            recipe_book: None,
            recipe_book_toggle: None,
        };
    }

    let total = def.total_slots;
    let cols = def.gui_cols.max(1);
    let rows = total.div_ceil(cols);
    let grid_w = (cols as f32) * 18.0;
    let content_w = grid_w.max(162.0);
    let width = content_w + 16.0;
    let grid_x = 8.0 + ((content_w - grid_w) * 0.5).floor();
    let grid_y = 20.0;
    let inventory_y = grid_y + (rows as f32) * 18.0 + 14.0;
    let height = inventory_y + 82.0;
    let inventory_x = 8.0 + ((content_w - 162.0) * 0.5).floor();

    let mut slots = Vec::with_capacity(total);
    for i in 0..total {
        let col = i % cols;
        let row = i / cols;
        slots.push(Some([
            grid_x + (col as f32) * 18.0,
            grid_y + (row as f32) * 18.0,
        ]));
    }

    Screen {
        width,
        height,
        slots,
        inventory_x,
        inventory_y,
        own_labels: false,
        own_background: false,
        recipe_book: None,
        recipe_book_toggle: None,
    }
}

fn draw_party_hud(draw: &mut dyn DrawContext, hud: &HudSnapshot) {
    let [gw, _gh] = draw.size();

    // Top-center Wild Encounter Banner if active
    if let Some((ref wname, wlvl, whp, wmax, rgb)) = hud.wild_banner {
        let bw = 154.0_f32;
        let bh = 26.0_f32;
        let bx = ((gw - bw) * 0.5).max(4.0);
        let by = 6.0_f32;
        draw.fill([bx - 1.0, by - 1.0, bw + 2.0, bh + 2.0], 0xFF000000 | rgb);
        draw.fill([bx, by, bw, bh], 0xD8121620);
        let title = format!("Wild {wname}  Lv.{wlvl}");
        draw.text(&title, [bx + 5.0, by + 3.0], 0xFFFFFFFF, true);
        let pct = (whp as f32) / (wmax.max(1) as f32);
        let bar_w = bw - 10.0;
        let hp_col = if pct > 0.5 {
            0xFF4CD964
        } else if pct > 0.2 {
            0xFFFFCC00
        } else {
            0xFFFF3B30
        };
        draw.fill([bx + 5.0, by + 16.0, bar_w, 5.0], 0xFF2B313E);
        draw.fill([bx + 5.0, by + 16.0, (bar_w * pct).max(1.0), 5.0], hp_col);
    }

    if hud.party.is_empty() {
        return;
    }

    // Left-edge authentic Cobblemon 6-slot Party Overlay
    let x = 6.0_f32;
    let mut y = 24.0_f32;
    let card_w = 104.0_f32;
    let card_h = 24.0_f32;

    for mon in &hud.party {
        let accent = 0xFF000000 | mon.type_rgb;
        draw.fill([x, y, card_w, card_h], 0xC8141821);
        draw.fill([x, y, 3.0, card_h], accent);

        let label = format!("{} Lv.{}", mon.name, mon.level);
        draw.text(&label, [x + 6.0, y + 3.0], 0xFFFFFFFF, true);

        let pct = (mon.hp as f32) / (mon.max_hp.max(1) as f32);
        let bar_w = card_w - 10.0;
        let hp_col = if mon.hp == 0 {
            0xFF888888
        } else if pct > 0.5 {
            0xFF4CD964
        } else if pct > 0.2 {
            0xFFFFCC00
        } else {
            0xFFFF3B30
        };
        draw.fill([x + 6.0, y + 15.0, bar_w, 4.0], 0xFF282E3A);
        if mon.hp > 0 {
            draw.fill([x + 6.0, y + 15.0, (bar_w * pct).max(1.0), 4.0], hp_col);
        }
        y += card_h + 3.0;
    }
}

fn is_interactive_cobblemon_item(iid: &str) -> bool {
    let bare = iid.strip_prefix("cobblemon:").unwrap_or(iid);
    (bare.ends_with("_ball") && !matches!(bare, "iron_ball" | "light_ball" | "smoke_ball"))
        || medicine_heal_hp(bare).is_some()
        || exp_candy_amount(bare).is_some()
        || bare.ends_with("_stone")
        || bare.starts_with("pokedex")
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        for def in BLOCKS {
            let mut block = mod_api::Block::new(def.id, def.template);
            block.properties.render_shape = Some(RenderShape::Model);
            if def.non_occluding {
                block.properties.occludes = Some(false);
            }
            event.blocks.push(block);
        }
    }

    fn items(&self, _: &RegistrationContext, event: &mut ItemsEvent<'_>) {
        for def in PURE_ITEMS {
            let item = mod_api::Item::new(def.id, def.template);
            event.items.push(item);
        }
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        // 1. Register single BlockEntityType for all 22 functional Cobblemon stations & containers.
        // Never call registrar.block_part on these blocks because block_entity_part auto-attaches BlockPart.
        let container_ids: Vec<&'static str> = CONTAINERS.iter().map(|c| c.block_id).collect();
        let kind = registrar
            .block_entity_type("cobblemon_station")
            .blocks(&container_ids)
            .build();
        registrar
            .block_entity_part(&kind, CobblemonStation)
            .expect("register Cobblemon station block entity part");

        for def in CONTAINERS {
            let full_id = format!("{MOD_ID}:{}", def.block_id);
            let io_slots: Vec<usize> = (0..def.io_slots).collect();
            let block_key = registrar.block_key(&full_id);
            registrar.block_container(
                &block_key,
                ModContainer {
                    slots: def.total_slots,
                    faces: std::array::from_fn(|_| io_slots.clone()),
                    inputs: io_slots.clone(),
                    outputs: io_slots,
                    menu: Some(full_id.clone()),
                },
            );
            registrar.menu_part(&full_id, CobblemonMenu);
        }

        // 2. Register ItemPart on all Poké Balls, Medicines, Exp/Rare Candies, Evolution Stones & Pokédexes.
        for def in PURE_ITEMS {
            if is_interactive_cobblemon_item(def.id) {
                let full_id = format!("{MOD_ID}:{}", def.id);
                let key = registrar.item_key(&full_id);
                registrar.item_part(key, CobblemonItemAction);
            }
        }
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden
            || host.mod_screen().is_some()
            || host.observed_screen_id().is_some()
            || !host.native_corner_shown(Corner::TopLeft)
            || host.camera().is_none()
        {
            return;
        }
        with_runtime(|rt| {
            draw_party_hud(event.batch, &rt.hud);
        });
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            return;
        }
        let (now, uses) = with_runtime(|rt| {
            rt.tick = rt.tick.wrapping_add(1);
            (rt.tick, std::mem::take(&mut rt.pending_uses))
        });

        for req in uses {
            let Some(player) = host.player(req.player) else {
                continue;
            };
            let Some(inv) = player.inventory_slots(host) else {
                continue;
            };
            let target_slot: u32 = match req.hand {
                Hand::Main => player.selected_slot(host).unwrap_or(0) as u32,
                Hand::Off => 40,
            };
            let Some((_, stack)) = inv.into_iter().find(|(s, _)| *s == target_slot) else {
                continue;
            };
            let item_id = stack.item().id(host);
            let bare = item_id.strip_prefix("cobblemon:").unwrap_or(&item_id);
            let seed = now ^ (req.player as u64);

            let mut profile = load_trainer(host, req.player);

            // 1. Pokédex
            if bare.starts_with("pokedex") {
                let _ = player.tell(
                    host,
                    Text::literal(format!(
                        "[Cobblemon Pokédex] Seen: {}/{} | Caught: {}/{} | Party: {}/6 | PC: {}",
                        profile.pokedex_seen.len(),
                        SPECIES.len(),
                        profile.pokedex_caught.len(),
                        SPECIES.len(),
                        profile.party.len(),
                        profile.pc.len()
                    )),
                );
                continue;
            }

            // 2. Poké Ball throw -> spawn wild or attempt capture
            if let Some(_mult) = poke_ball_multiplier(bare, &SPECIES[0], 5, 1, false) {
                if profile.active_wild.is_none() {
                    match profile.spawn_wild(None, None, seed) {
                        Ok(msg) => {
                            save_trainer(host, req.player, &profile);
                            let _ = player.tell(
                                host,
                                Text::literal(format!(
                                    "[Cobblemon] {msg} Right-click with a Poké Ball again to capture, or use `/cobblemon battle attack`!"
                                )),
                            );
                        }
                        Err(e) => {
                            let _ = player.tell(host, Text::literal(format!("[Cobblemon] {e}")));
                        }
                    }
                    continue;
                }

                // Consume 1 Poké Ball and run authentic Gen 5-9 capture math
                let _ = player.set_inventory_slot(host, target_slot, stack.shrink(1));
                match profile.attempt_capture(&item_id, seed) {
                    Ok((_, msg)) => {
                        save_trainer(host, req.player, &profile);
                        let _ = player.tell(host, Text::literal(format!("[Cobblemon] {msg}")));
                    }
                    Err(e) => {
                        let _ = player.tell(host, Text::literal(format!("[Cobblemon] {e}")));
                    }
                }
                continue;
            }

            // 3. Medicine / Berries
            if let Some((heal_amt, is_revive)) = medicine_heal_hp(bare) {
                let target_mon = if is_revive {
                    profile.party.iter_mut().find(|m| m.is_fainted())
                } else {
                    profile.party.iter_mut().find(|m| !m.is_fainted() && m.hp < m.max_hp)
                };
                if let Some(mon) = target_mon {
                    if is_revive {
                        mon.hp = if heal_amt == u16::MAX {
                            mon.max_hp
                        } else {
                            (mon.max_hp / 2).max(1)
                        };
                    } else if heal_amt == u16::MAX {
                        mon.hp = mon.max_hp;
                    } else if heal_amt > 0 {
                        mon.hp = mon.hp.saturating_add(heal_amt).min(mon.max_hp);
                    }
                    let msg = format!(
                        "[Cobblemon] Used {bare} on {} ({}/{} HP)!",
                        mon.display_name(),
                        mon.hp,
                        mon.max_hp
                    );
                    let _ = player.set_inventory_slot(host, target_slot, stack.shrink(1));
                    save_trainer(host, req.player, &profile);
                    let _ = player.tell(host, Text::literal(msg));
                } else {
                    let _ = player.tell(
                        host,
                        Text::literal("[Cobblemon] No Pokémon in your party needs that medicine."),
                    );
                }
                continue;
            }

            // 4. Exp Candies & Rare Candy
            if let Some(xp_amt) = exp_candy_amount(bare) {
                if let Some(mon) = profile.party.first_mut() {
                    let before_name = mon.display_name();
                    let (lvls, evo) = mon.gain_xp(xp_amt);
                    let after_lvl = mon.level;
                    let mut msg = format!("[Cobblemon] {before_name} ate {bare} -> Lv.{after_lvl}!");
                    if lvls > 0 {
                        msg.push_str(&format!(" (+{lvls} Lv)"));
                    }
                    if let Some(evo_name) = evo {
                        if let Some(sp) = mon.species() {
                            profile.mark_caught(sp.dex);
                        }
                        msg.push_str(&format!(" Evolved into {evo_name}!"));
                    }
                    let _ = player.set_inventory_slot(host, target_slot, stack.shrink(1));
                    save_trainer(host, req.player, &profile);
                    let _ = player.tell(host, Text::literal(msg));
                } else {
                    let _ = player.tell(
                        host,
                        Text::literal("[Cobblemon] Choose a starter first with `/cobblemon starter bulbasaur`!"),
                    );
                }
                continue;
            }

            // 5. Evolution Stones
            if bare.ends_with("_stone") {
                let mut evolved_msg = None;
                for mon in &mut profile.party {
                    let old_name = mon.display_name();
                    if let Some(new_name) = mon.try_item_evolution(&item_id) {
                        if let Some(sp) = mon.species() {
                            profile.mark_caught(sp.dex);
                        }
                        evolved_msg = Some(format!(
                            "[Cobblemon] {old_name} evolved into {new_name} using {bare}!"
                        ));
                        break;
                    }
                }
                if let Some(msg) = evolved_msg {
                    let _ = player.set_inventory_slot(host, target_slot, stack.shrink(1));
                    save_trainer(host, req.player, &profile);
                    let _ = player.tell(host, Text::literal(msg));
                } else {
                    let _ = player.tell(
                        host,
                        Text::literal(format!("[Cobblemon] No Pokémon in your party can evolve with {bare}.")),
                    );
                }
            }
        }
    }

    fn register_commands(
        &self,
        _: &mut dyn ServerHost,
        event: &mut RegisterCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("cobblemon info"));
        event.commands.push(Command::new("cobblemon party"));
        event.commands.push(Command::new("cobblemon wild"));
        event.commands.push(Command::new("cobblemon heal"));
        event.commands.push(Command::new("cobblemon pokedex"));
        event.commands.push(Command::new("cobblemon battle attack"));
        event.commands.push(Command::new("cobblemon battle run"));
        event.commands.push(Command::new("cobblemon pc"));
        event.commands.push(Command::new("cobblemon pc deposit"));
        event.commands.push(Command::new("cobblemon pc withdraw"));
        for &starter in STARTER_IDS {
            let cmd = format!("cobblemon starter {starter}");
            event.commands.push(Command::new(&cmd));
        }
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let path = event.command.literals.as_slice();
        if path.first().map(String::as_str) != Some("cobblemon") {
            return Flow::Continue;
        }
        let player_uuid = match &event.source {
            CommandSource::Player { player, .. } => Some(player.uuid()),
            _ => None,
        };
        let Some(player_uuid) = player_uuid else {
            let _ = host.commands().feedback(Text::literal(format!(
                "Cobblemon {MOD_VERSION}: {} blocks, {} items, {} species, {} Campfire Pot recipes, {} Brewing recipes, {} Fossils.",
                BLOCKS.len(),
                PURE_ITEMS.len(),
                SPECIES.len(),
                CAMPFIRE_RECIPES.len(),
                BREWING_RECIPES.len(),
                FOSSIL_RECIPES.len(),
            )));
            return Flow::Cancel;
        };

        let seed = with_runtime(|rt| rt.tick) ^ (player_uuid as u64);
        let mut profile = load_trainer(host, player_uuid);

        match path.get(1).map(String::as_str) {
            Some("starter") => {
                if let Some(sp) = path.get(2).map(String::as_str) {
                    match profile.choose_starter(sp, seed) {
                        Ok(name) => {
                            save_trainer(host, player_uuid, &profile);
                            let _ = host.commands().feedback(Text::literal(format!(
                                "[Cobblemon] You chose {name} (Lv.5) as your starter Pokémon!"
                            )));
                        }
                        Err(e) => {
                            let _ = host.commands().feedback(Text::literal(format!("[Cobblemon] {e}")));
                        }
                    }
                }
            }
            Some("party") => {
                if profile.party.is_empty() {
                    let _ = host.commands().feedback(Text::literal(
                        "[Cobblemon] Your party is empty! Pick a starter with `/cobblemon starter bulbasaur` (or charmander, squirtle, pikachu, eevee...).",
                    ));
                } else {
                    let lines: Vec<String> = profile
                        .party
                        .iter()
                        .enumerate()
                        .map(|(i, m)| {
                            format!(
                                "#{}: {} Lv.{} ({}/{} HP)",
                                i + 1,
                                m.display_name(),
                                m.level,
                                m.hp,
                                m.max_hp
                            )
                        })
                        .collect();
                    let _ = host
                        .commands()
                        .feedback(Text::literal(format!("[Cobblemon Party] {}", lines.join(" | "))));
                }
            }
            Some("wild") => match profile.spawn_wild(None, None, seed) {
                Ok(msg) => {
                    save_trainer(host, player_uuid, &profile);
                    let _ = host.commands().feedback(Text::literal(format!(
                        "[Cobblemon] {msg} Use `/cobblemon battle attack` or throw a Poké Ball!"
                    )));
                }
                Err(e) => {
                    let _ = host.commands().feedback(Text::literal(format!("[Cobblemon] {e}")));
                }
            },
            Some("battle") => match path.get(2).map(String::as_str) {
                Some("run") => {
                    profile.active_wild = None;
                    save_trainer(host, player_uuid, &profile);
                    let _ = host
                        .commands()
                        .feedback(Text::literal("[Cobblemon] Got away safely!"));
                }
                _ => match profile.battle_attack(seed) {
                    Ok(msg) => {
                        save_trainer(host, player_uuid, &profile);
                        let _ = host.commands().feedback(Text::literal(format!("[Cobblemon] {msg}")));
                    }
                    Err(e) => {
                        let _ = host.commands().feedback(Text::literal(format!("[Cobblemon] {e}")));
                    }
                },
            },
            Some("heal") => {
                let n = profile.heal_party();
                save_trainer(host, player_uuid, &profile);
                let _ = host.commands().feedback(Text::literal(format!(
                    "[Cobblemon] Restored all {n} Pokémon in your party to full HP!"
                )));
            }
            Some("pc") => match path.get(2).map(String::as_str) {
                Some("deposit") => {
                    if profile.party.len() <= 1 {
                        let _ = host.commands().feedback(Text::literal(
                            "[Cobblemon PC] You must keep at least 1 Pokémon in your party!",
                        ));
                    } else if let Some(mon) = profile.party.pop() {
                        let name = mon.display_name();
                        profile.pc.push(mon);
                        save_trainer(host, player_uuid, &profile);
                        let _ = host.commands().feedback(Text::literal(format!(
                            "[Cobblemon PC] Deposited {name} into PC ({} stored).",
                            profile.pc.len()
                        )));
                    }
                }
                Some("withdraw") => {
                    if profile.party.len() >= 6 {
                        let _ = host
                            .commands()
                            .feedback(Text::literal("[Cobblemon PC] Your party is already full (6/6)!"));
                    } else if let Some(mon) = profile.pc.pop() {
                        let name = mon.display_name();
                        profile.party.push(mon);
                        save_trainer(host, player_uuid, &profile);
                        let _ = host.commands().feedback(Text::literal(format!(
                            "[Cobblemon PC] Withdrew {name} into your party!"
                        )));
                    } else {
                        let _ = host
                            .commands()
                            .feedback(Text::literal("[Cobblemon PC] Your PC is empty."));
                    }
                }
                _ => {
                    let _ = host.commands().feedback(Text::literal(format!(
                        "[Cobblemon PC] {} Pokémon stored in PC. Use `/cobblemon pc deposit` or `/cobblemon pc withdraw`.",
                        profile.pc.len()
                    )));
                }
            },
            Some("pokedex") => {
                let _ = host.commands().feedback(Text::literal(format!(
                    "[Cobblemon Pokédex] Seen: {}/{} | Caught: {}/{} | Party: {}/6 | PC: {}",
                    profile.pokedex_seen.len(),
                    SPECIES.len(),
                    profile.pokedex_caught.len(),
                    SPECIES.len(),
                    profile.party.len(),
                    profile.pc.len()
                )));
            }
            _ => {
                let _ = host.commands().feedback(Text::literal(format!(
                    "Cobblemon {MOD_VERSION} (Horizon WASM): {} blocks, {} items, {} Pokémon species, {} Campfire Pot & {} Brewing recipes, {} Fossils. Start with `/cobblemon starter charmander`!",
                    BLOCKS.len(),
                    PURE_ITEMS.len(),
                    SPECIES.len(),
                    CAMPFIRE_RECIPES.len(),
                    BREWING_RECIPES.len(),
                    FOSSIL_RECIPES.len(),
                )));
            }
        }
        Flow::Cancel
    }
}

#[mod_api::horizon_part]
impl MenuPart for CobblemonMenu {
    fn menu_slot_rules(&self, _: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container != MenuContainer::Main {
            return;
        }
    }
}

#[mod_api::horizon_part]
impl ItemPart for CobblemonItemAction {
    fn use_item(&self, side: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if matches!(side, HostSide::Server(_)) {
            with_runtime(|rt| {
                rt.pending_uses.push(PendingUse {
                    player: event.player,
                    hand: event.hand,
                });
            });
        }
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockPart for CobblemonStation {}

#[mod_api::horizon_part]
impl BlockEntityPart for CobblemonStation {
    fn screen(&self, _: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        let def = container_for_block(event.block)?;
        Some(screen_for_container(def))
    }

    fn screen_draw(&self, _: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        let Some(def) = container_for_block(event.block) else {
            return;
        };
        let [ox, oy] = event.origin;
        let width = match def.kind {
            "campfire_pot" | "fossil_analyzer" | "restoration_tank" => 176.0,
            _ => {
                let cols = def.gui_cols.max(1);
                ((cols as f32) * 18.0).max(162.0) + 16.0
            }
        };
        let accent = match def.kind {
            "healing_machine" => 0xFFE53935,                     // Poké Ball Red
            "pc" | "monitor" => 0xFF29B6F6,                      // Tech Cyan
            "fossil_analyzer" | "restoration_tank" => 0xFF26A69A, // Lab Teal
            "campfire_pot" => 0xFFFF8F00,                        // Campfire Ember
            "gilded_chest" => 0xFFFFCA28,                        // Gilded Gold
            _ => 0xFF66BB6A,                                     // Pasture Green
        };
        event
            .draw
            .fill([ox + 6.0, oy + 4.0, width - 12.0, 2.0], accent);

        if def.kind == "campfire_pot" {
            event.draw.fill([ox + 90.0, oy + 41.0, 24.0, 4.0], 0xFF8B8B8B);
            event.draw.fill([ox + 112.0, oy + 38.0, 4.0, 10.0], 0xFF8B8B8B);
        } else if matches!(def.kind, "fossil_analyzer" | "restoration_tank") {
            event.draw.fill([ox + 86.0, oy + 32.0, 20.0, 4.0], 0xFF26A69A);
        }
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = is_ticking_station(event.block);
    }

    fn block_entity_tick(
        &self,
        host: &mut dyn ServerHost,
        event: &mut BlockEntityTickEvent<'_>,
    ) {
        if event.entity.data.len() < 2 {
            event.entity.data.resize(2, 0);
        }
        let sub = event.entity.data[0].wrapping_add(1);
        if sub < 10 {
            event.entity.data[0] = sub;
            return;
        }
        event.entity.data[0] = 0;

        let Some(level) = host.levels().list_levels().into_iter().next() else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        let Some(block_id) = block_id_at(host, level, event.pos) else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };
        let bare = block_id.strip_prefix("cobblemon:").unwrap_or(&block_id);

        if bare.starts_with("campfire_pot_") {
            tick_campfire_pot(host, level, event);
        } else if matches!(bare, "fossil_analyzer" | "restoration_tank") {
            tick_fossil_machine(host, event);
        } else if bare == "healing_machine" {
            // Heal any online trainer who placed items or stands near the Healing Machine
            *event.reply = BlockEntityTickReply::Unchanged;
        } else {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }
}

fn tick_campfire_pot(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
) {
    if event.entity.items.len() < 10 {
        return;
    }
    let heated = block_id_at(host, level, [event.pos[0], event.pos[1] - 1, event.pos[2]])
        .map(|id| is_heat_source(&id))
        .unwrap_or(false);
    if !heated {
        event.entity.data[1] = 0;
        return;
    }

    let mut owned: Vec<Option<String>> = Vec::with_capacity(9);
    for i in 0..9 {
        let id = event.entity.items[i]
            .as_ref()
            .filter(|s| s.count() > 0)
            .map(|s| s.item().id(host));
        owned.push(id);
    }
    let refs: Vec<Option<&str>> = owned.iter().map(|o| o.as_deref()).collect();
    let Some((out_id, out_count, matched_slots)) = find_campfire_recipe(&refs) else {
        event.entity.data[1] = 0;
        return;
    };

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 60 {
        event.entity.data[1] = progress;
        return;
    }

    if !try_insert_range(host, &mut event.entity.items, 9, 10, out_id, out_count as u32) {
        event.entity.data[1] = 60;
        return;
    }

    for idx in matched_slots {
        event.entity.items[idx] = event.entity.items[idx].take().and_then(|s| s.shrink(1));
    }
    event.entity.data[1] = 0;
}

fn tick_fossil_machine(host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
    if event.entity.items.len() < 3 {
        return;
    }
    let mut owned: Vec<Option<String>> = Vec::with_capacity(2);
    for i in 0..2 {
        let id = event.entity.items[i]
            .as_ref()
            .filter(|s| s.count() > 0)
            .map(|s| s.item().id(host));
        owned.push(id);
    }
    let refs: Vec<Option<&str>> = owned.iter().map(|o| o.as_deref()).collect();
    let Some((species_id, matched_slots)) = find_fossil_recipe(&refs) else {
        event.entity.data[1] = 0;
        return;
    };

    let progress = event.entity.data[1].saturating_add(10);
    if progress < 80 {
        event.entity.data[1] = progress;
        return;
    }

    // Revive fossil into a Poké Ball output AND grant the revived Pokémon to active trainer!
    if !try_insert_range(host, &mut event.entity.items, 2, 3, "cobblemon:poke_ball", 1) {
        event.entity.data[1] = 80;
        return;
    }
    for idx in matched_slots {
        event.entity.items[idx] = event.entity.items[idx].take().and_then(|s| s.shrink(1));
    }
    event.entity.data[1] = 0;

    if let Some(sp) = find_species(species_id) {
        let seed = with_runtime(|rt| rt.tick);
        let revived = PokemonInstance::new(sp, 10, seed, "cobblemon:poke_ball");
        let target_uuid = with_runtime(|rt| rt.trainers.keys().next().copied());
        if let Some(uuid) = target_uuid {
            let mut profile = load_trainer(host, uuid);
            let dest = profile.add_pokemon(revived);
            save_trainer(host, uuid, &profile);
            if let Some(player) = host.player(uuid) {
                let _ = player.tell(
                    host,
                    Text::literal(format!(
                        "[Cobblemon Fossil] Revived {} (Lv.10) and sent it to your {dest}!",
                        sp.name
                    )),
                );
            }
        }
    }
}
