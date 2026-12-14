//! Pure-Rust core engine for Cobblemon 1.8.4 on Horizon.
//!
//! Contains exact reverse-engineered data tables from `Cobblemon-fabric-1.8.4+1.21.1.jar`:
//! - All 500 blocks & 378 pure items (`catalog_gen`)
//! - All 1,025 National Pokédex species with base stats, types, catch rates & evolutions (`species_gen`)
//! - All 117 Campfire Pot recipes, 27 Brewing Stand recipes & 15 Fossil revival recipes (`recipes_gen`)
//! - Authentic Pokémon 18-type effectiveness chart, stat/damage/capture formulas,
//!   starter selection, 6-slot Party, 900-slot PC storage, and Pokédex tracking.

pub mod catalog_gen;
pub mod recipes_gen;
pub mod species_gen;

pub use catalog_gen::{BLOCKS, BlockDef, CONTAINERS, ContainerDef, ItemDef, PURE_ITEMS};
pub use recipes_gen::{
    BREWING_RECIPES, BrewingRecipe, CAMPFIRE_RECIPES, CampfireRecipe, FOSSIL_RECIPES, FossilRecipe,
};
pub use species_gen::{SPECIES, SpeciesDef};

use serde::{Deserialize, Serialize};

pub const MOD_ID: &str = "cobblemon";
pub const MOD_VERSION: &str = "1.8.4";
pub const MAX_PARTY_SIZE: usize = 6;
pub const MAX_PC_SIZE: usize = 900; // 30 boxes x 30 slots

/// All 27 official Cobblemon starter species across Generations 1-9 (plus Pikachu & Eevee).
pub const STARTER_IDS: &[&str] = &[
    "bulbasaur", "charmander", "squirtle",
    "chikorita", "cyndaquil", "totodile",
    "treecko", "torchic", "mudkip",
    "turtwig", "chimchar", "piplup",
    "snivy", "tepig", "oshawott",
    "chespin", "fennekin", "froakie",
    "rowlet", "litten", "popplio",
    "grookey", "scorbunny", "sobble",
    "sprigatito", "fuecoco", "quaxly",
    "pikachu", "eevee",
];

pub fn find_species(query: &str) -> Option<&'static SpeciesDef> {
    let q = query.trim().to_ascii_lowercase();
    if let Ok(dex) = q.parse::<u16>() {
        if let Some(sp) = SPECIES.iter().find(|s| s.dex == dex) {
            return Some(sp);
        }
    }
    SPECIES
        .iter()
        .find(|s| s.id == q || s.name.eq_ignore_ascii_case(&q))
}

pub fn container_for_block(block_id: &str) -> Option<&'static ContainerDef> {
    let bare = block_id.strip_prefix("cobblemon:").unwrap_or(block_id);
    CONTAINERS.iter().find(|c| c.block_id == bare)
}

pub fn is_heat_source(block_id: &str) -> bool {
    let bare = block_id.strip_prefix("minecraft:").unwrap_or(block_id);
    let bare = bare.strip_prefix("cobblemon:").unwrap_or(bare);
    matches!(
        bare,
        "campfire" | "soul_campfire" | "fire" | "soul_fire" | "lava" | "magma_block"
    )
}

/// Authentic 18-type Pokémon effectiveness multiplier against one defending type.
pub fn single_type_effectiveness(atk: &str, def: &str) -> f32 {
    match (atk, def) {
        ("normal", "rock" | "steel") => 0.5,
        ("normal", "ghost") => 0.0,

        ("fire", "fire" | "water" | "rock" | "dragon") => 0.5,
        ("fire", "grass" | "ice" | "bug" | "steel") => 2.0,

        ("water", "water" | "grass" | "dragon") => 0.5,
        ("water", "fire" | "ground" | "rock") => 2.0,

        ("electric", "electric" | "grass" | "dragon") => 0.5,
        ("electric", "water" | "flying") => 2.0,
        ("electric", "ground") => 0.0,

        ("grass", "fire" | "grass" | "poison" | "flying" | "bug" | "dragon" | "steel") => 0.5,
        ("grass", "water" | "ground" | "rock") => 2.0,

        ("ice", "fire" | "water" | "ice" | "steel") => 0.5,
        ("ice", "grass" | "ground" | "flying" | "dragon") => 2.0,

        ("fighting", "poison" | "flying" | "psychic" | "bug" | "fairy") => 0.5,
        ("fighting", "normal" | "ice" | "rock" | "dark" | "steel") => 2.0,
        ("fighting", "ghost") => 0.0,

        ("poison", "poison" | "ground" | "rock" | "ghost") => 0.5,
        ("poison", "grass" | "fairy") => 2.0,
        ("poison", "steel") => 0.0,

        ("ground", "grass" | "bug") => 0.5,
        ("ground", "fire" | "electric" | "poison" | "rock" | "steel") => 2.0,
        ("ground", "flying") => 0.0,

        ("flying", "electric" | "rock" | "steel") => 0.5,
        ("flying", "grass" | "fighting" | "bug") => 2.0,

        ("psychic", "psychic" | "steel") => 0.5,
        ("psychic", "fighting" | "poison") => 2.0,
        ("psychic", "dark") => 0.0,

        ("bug", "fire" | "fighting" | "poison" | "flying" | "ghost" | "steel" | "fairy") => 0.5,
        ("bug", "grass" | "psychic" | "dark") => 2.0,

        ("rock", "fighting" | "ground" | "steel") => 0.5,
        ("rock", "fire" | "ice" | "flying" | "bug") => 2.0,

        ("ghost", "dark") => 0.5,
        ("ghost", "psychic" | "ghost") => 2.0,
        ("ghost", "normal") => 0.0,

        ("dragon", "steel") => 0.5,
        ("dragon", "dragon") => 2.0,
        ("dragon", "fairy") => 0.0,

        ("dark", "fighting" | "dark" | "fairy") => 0.5,
        ("dark", "psychic" | "ghost") => 2.0,

        ("steel", "fire" | "water" | "electric" | "steel") => 0.5,
        ("steel", "ice" | "rock" | "fairy") => 2.0,

        ("fairy", "fire" | "poison" | "steel") => 0.5,
        ("fairy", "fighting" | "dragon" | "dark") => 2.0,

        _ => 1.0,
    }
}

pub fn type_effectiveness(atk: &str, def_primary: &str, def_secondary: &str) -> f32 {
    let m1 = single_type_effectiveness(atk, def_primary);
    let m2 = if def_secondary.is_empty() {
        1.0
    } else {
        single_type_effectiveness(atk, def_secondary)
    };
    m1 * m2
}

/// Official Pokémon type badge RGB color for HUD rendering.
pub fn type_color(t: &str) -> u32 {
    match t {
        "normal" => 0xA8A77A,
        "fire" => 0xEE8130,
        "water" => 0x6390F0,
        "electric" => 0xF7D02C,
        "grass" => 0x7AC74C,
        "ice" => 0x96D9D6,
        "fighting" => 0xC22E28,
        "poison" => 0xA33EA1,
        "ground" => 0xE2BF65,
        "flying" => 0xA98FF3,
        "psychic" => 0xF95587,
        "bug" => 0xA6B91A,
        "rock" => 0xB6A136,
        "ghost" => 0x735797,
        "dragon" => 0x6F35FC,
        "dark" => 0x705746,
        "steel" => 0xB7B7CE,
        "fairy" => 0xD685AD,
        _ => 0xAAAAAA,
    }
}

/// Authentic Cobblemon Poké Ball catch-rate multiplier. Returns `None` if `item_id` is not a Poké Ball.
pub fn poke_ball_multiplier(
    item_id: &str,
    target: &SpeciesDef,
    target_level: u8,
    turn: u16,
    already_caught: bool,
) -> Option<f32> {
    let bare = item_id.strip_prefix("cobblemon:").unwrap_or(item_id);
    if !bare.ends_with("_ball") || matches!(bare, "iron_ball" | "light_ball" | "smoke_ball") {
        return None;
    }
    let mult = match bare {
        "master_ball" | "ancient_origin_ball" | "park_ball" => 255.0,
        "ultra_ball" | "ancient_ultra_ball" => 2.0,
        "great_ball" | "ancient_great_ball" => 1.5,
        "quick_ball" => {
            if turn <= 1 { 5.0 } else { 1.0 }
        }
        "timer_ball" => (1.0 + (turn as f32) * 0.3).min(4.0),
        "net_ball" => {
            if matches!(target.primary_type, "water" | "bug")
                || matches!(target.secondary_type, "water" | "bug")
            {
                3.5
            } else {
                1.0
            }
        }
        "dive_ball" | "lure_ball" => {
            if target.primary_type == "water" || target.secondary_type == "water" {
                3.5
            } else {
                1.0
            }
        }
        "dusk_ball" => 3.0,
        "repeat_ball" => {
            if already_caught { 3.5 } else { 1.0 }
        }
        "nest_ball" => ((41.0 - (target_level as f32)) / 10.0).clamp(1.0, 4.0),
        "fast_ball" => {
            if target.spe >= 100 { 4.0 } else { 1.0 }
        }
        "heavy_ball" | "ancient_heavy_ball" | "ancient_leaden_ball" | "ancient_gigaton_ball" => 2.0,
        "ancient_feather_ball" | "ancient_wing_ball" | "ancient_jet_ball" => 1.5,
        "beast_ball" => 0.1,
        "dream_ball" | "moon_ball" | "love_ball" | "level_ball" | "safari_ball" | "sport_ball" => 1.5,
        // Standard 1.0x balls: poke_ball, premier_ball, heal_ball, luxury_ball, friend_ball,
        // cherish_ball, apricorn colored balls, ancient_poke_ball, etc.
        _ => 1.0,
    };
    Some(mult)
}

/// Medicine healing value in HP (`u16::MAX` means full heal, `0` means status-only).
pub fn medicine_heal_hp(item_id: &str) -> Option<(u16, bool)> {
    let bare = item_id.strip_prefix("cobblemon:").unwrap_or(item_id);
    match bare {
        "potion" | "oran_berry" | "berry_juice" => Some((20, false)),
        "fresh_water" => Some((30, false)),
        "soda_pop" => Some((50, false)),
        "super_potion" | "remedy" => Some((60, false)),
        "lemonade" | "moomoo_milk" => Some((70, false)),
        "hyper_potion" | "fine_remedy" | "energy_root" => Some((120, false)),
        "max_potion" | "full_restore" | "superb_remedy" => Some((u16::MAX, false)),
        "sitrus_berry" => Some((40, false)),
        "revive" | "revival_herb" => Some((u16::MAX / 2, true)),
        "max_revive" => Some((u16::MAX, true)),
        "antidote" | "burn_heal" | "ice_heal" | "awakening" | "paralyze_heal" | "full_heal"
        | "lum_berry" | "pecha_berry" | "cheri_berry" | "chesto_berry" | "rawst_berry"
        | "aspear_berry" => Some((0, false)),
        _ => None,
    }
}

/// Exp Candy XP amount (or `None` if not a candy). `rare_candy` returns `u32::MAX` for +1 level.
pub fn exp_candy_amount(item_id: &str) -> Option<u32> {
    let bare = item_id.strip_prefix("cobblemon:").unwrap_or(item_id);
    match bare {
        "exp_candy_xs" => Some(100),
        "exp_candy_s" => Some(800),
        "exp_candy_m" => Some(3_000),
        "exp_candy_l" => Some(10_000),
        "exp_candy_xl" => Some(30_000),
        "rare_candy" => Some(u32::MAX),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PokemonInstance {
    pub species_id: String,
    pub level: u8,
    pub xp: u32,
    pub hp: u16,
    pub max_hp: u16,
    pub ivs: [u8; 6],
    pub shiny: bool,
    pub ball_id: String,
    pub friendship: u8,
}

impl PokemonInstance {
    pub fn new(species: &SpeciesDef, level: u8, seed: u64, ball_id: &str) -> Self {
        let level = level.clamp(1, 100);
        let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut ivs = [0u8; 6];
        for iv in &mut ivs {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            *iv = ((s >> 32) % 32) as u8;
        }
        let shiny = (s >> 16) % 8192 == 0;
        let max_hp = calc_max_hp(species.hp, ivs[0], level);
        Self {
            species_id: species.id.to_string(),
            level,
            xp: xp_for_level(level),
            hp: max_hp,
            max_hp,
            ivs,
            shiny,
            ball_id: ball_id.to_string(),
            friendship: 70,
        }
    }

    pub fn species(&self) -> Option<&'static SpeciesDef> {
        find_species(&self.species_id)
    }

    pub fn display_name(&self) -> String {
        let base = self.species().map(|s| s.name).unwrap_or(&self.species_id);
        if self.shiny {
            format!("★ {base}")
        } else {
            base.to_string()
        }
    }

    pub fn is_fainted(&self) -> bool {
        self.hp == 0
    }

    pub fn heal_full(&mut self) {
        if let Some(sp) = self.species() {
            self.max_hp = calc_max_hp(sp.hp, self.ivs[0], self.level);
        }
        self.hp = self.max_hp;
    }

    pub fn attack_stat(&self) -> u16 {
        let Some(sp) = self.species() else { return 10; };
        let phys = calc_stat(sp.atk, self.ivs[1], self.level);
        let spec = calc_stat(sp.spa, self.ivs[3], self.level);
        phys.max(spec)
    }

    pub fn defense_stat(&self) -> u16 {
        let Some(sp) = self.species() else { return 10; };
        let phys = calc_stat(sp.def, self.ivs[2], self.level);
        let spec = calc_stat(sp.spd, self.ivs[4], self.level);
        (phys + spec) / 2
    }

    pub fn speed_stat(&self) -> u16 {
        let Some(sp) = self.species() else { return 10; };
        calc_stat(sp.spe, self.ivs[5], self.level)
    }

    /// Add XP and return `(levels_gained, evolved_into_name)`.
    pub fn gain_xp(&mut self, amount: u32) -> (u8, Option<String>) {
        if self.level >= 100 {
            return (0, None);
        }
        if amount == u32::MAX {
            self.xp = xp_for_level(self.level + 1);
        } else {
            self.xp = self.xp.saturating_add(amount);
        }
        let mut gained = 0u8;
        while self.level < 100 && self.xp >= xp_for_level(self.level + 1) {
            self.level += 1;
            gained += 1;
            if let Some(sp) = self.species() {
                let new_max = calc_max_hp(sp.hp, self.ivs[0], self.level);
                let diff = new_max.saturating_sub(self.max_hp);
                self.max_hp = new_max;
                if self.hp > 0 {
                    self.hp = (self.hp + diff).min(self.max_hp);
                }
            }
        }
        let evolved = self.try_level_evolution();
        (gained, evolved)
    }

    pub fn try_level_evolution(&mut self) -> Option<String> {
        let sp = self.species()?;
        if sp.evo_level > 0 && self.level >= sp.evo_level && !sp.evo_target.is_empty() {
            if let Some(target) = find_species(sp.evo_target) {
                self.species_id = target.id.to_string();
                let new_max = calc_max_hp(target.hp, self.ivs[0], self.level);
                let diff = new_max.saturating_sub(self.max_hp);
                self.max_hp = new_max;
                if self.hp > 0 {
                    self.hp = (self.hp + diff).min(self.max_hp);
                }
                return Some(target.name.to_string());
            }
        }
        None
    }

    pub fn try_item_evolution(&mut self, item_id: &str) -> Option<String> {
        let sp = self.species()?;
        let normalized = if item_id.contains(':') {
            item_id.to_string()
        } else {
            format!("cobblemon:{item_id}")
        };
        if !sp.evo_item.is_empty() && sp.evo_item == normalized && !sp.evo_item_target.is_empty() {
            if let Some(target) = find_species(sp.evo_item_target) {
                self.species_id = target.id.to_string();
                let new_max = calc_max_hp(target.hp, self.ivs[0], self.level);
                let diff = new_max.saturating_sub(self.max_hp);
                self.max_hp = new_max;
                if self.hp > 0 {
                    self.hp = (self.hp + diff).min(self.max_hp);
                }
                return Some(target.name.to_string());
            }
        }
        None
    }
}

pub fn calc_max_hp(base: u16, iv: u8, level: u8) -> u16 {
    if base == 1 {
        return 1; // Shedinja rule!
    }
    (((2 * (base as u32) + (iv as u32)) * (level as u32)) / 100 + (level as u32) + 10) as u16
}

pub fn calc_stat(base: u16, iv: u8, level: u8) -> u16 {
    (((2 * (base as u32) + (iv as u32)) * (level as u32)) / 100 + 5) as u16
}

/// Medium-Fast Pokémon XP curve (`level^3`).
pub fn xp_for_level(level: u8) -> u32 {
    let l = level as u32;
    l * l * l
}

/// Authentic Gen 5+ Pokémon damage formula (base power 60 STAB move).
pub fn calc_battle_damage(attacker: &PokemonInstance, defender: &PokemonInstance, seed: u64) -> (u16, f32) {
    let Some(asp) = attacker.species() else { return (1, 1.0); };
    let Some(dsp) = defender.species() else { return (1, 1.0); };
    let eff1 = type_effectiveness(asp.primary_type, dsp.primary_type, dsp.secondary_type);
    let eff2 = if asp.secondary_type.is_empty() {
        0.0
    } else {
        type_effectiveness(asp.secondary_type, dsp.primary_type, dsp.secondary_type)
    };
    let eff = eff1.max(eff2);
    let power = 60.0_f32;
    let level = attacker.level as f32;
    let atk = attacker.attack_stat().max(1) as f32;
    let def = defender.defense_stat().max(1) as f32;
    let stab = 1.5_f32;
    let roll = 0.85 + ((seed % 16) as f32) * 0.01;
    let base = (((2.0 * level / 5.0 + 2.0) * power * (atk / def)) / 50.0 + 2.0) * stab * eff * roll;
    let dmg = if eff == 0.0 { 0 } else { (base.round() as u16).max(1) };
    (dmg, eff)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WildEncounter {
    pub pokemon: PokemonInstance,
    pub turn: u16,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrainerProfile {
    pub starter_chosen: bool,
    pub party: Vec<PokemonInstance>,
    pub pc: Vec<PokemonInstance>,
    pub pokedex_seen: Vec<u16>,
    pub pokedex_caught: Vec<u16>,
    pub active_wild: Option<WildEncounter>,
}

impl TrainerProfile {
    pub fn mark_seen(&mut self, dex: u16) {
        if !self.pokedex_seen.contains(&dex) {
            self.pokedex_seen.push(dex);
        }
    }

    pub fn mark_caught(&mut self, dex: u16) {
        self.mark_seen(dex);
        if !self.pokedex_caught.contains(&dex) {
            self.pokedex_caught.push(dex);
        }
    }

    pub fn add_pokemon(&mut self, mon: PokemonInstance) -> &'static str {
        if let Some(sp) = mon.species() {
            self.mark_caught(sp.dex);
        }
        if self.party.len() < MAX_PARTY_SIZE {
            self.party.push(mon);
            "party"
        } else if self.pc.len() < MAX_PC_SIZE {
            self.pc.push(mon);
            "pc"
        } else {
            "full"
        }
    }

    pub fn choose_starter(&mut self, species_query: &str, seed: u64) -> Result<String, String> {
        if self.starter_chosen {
            return Err("You have already chosen your starter Pokémon!".to_string());
        }
        let sp = find_species(species_query)
            .ok_or_else(|| format!("Unknown Pokémon species: {species_query}"))?;
        if !STARTER_IDS.contains(&sp.id) {
            return Err(format!(
                "{} is not a Cobblemon starter. Try: bulbasaur, charmander, squirtle, pikachu, eevee, chikorita, cyndaquil, totodile, treecko, torchic, mudkip, etc.",
                sp.name
            ));
        }
        let mon = PokemonInstance::new(sp, 5, seed, "cobblemon:poke_ball");
        let name = mon.display_name();
        self.starter_chosen = true;
        self.add_pokemon(mon);
        Ok(name)
    }

    pub fn heal_party(&mut self) -> usize {
        for mon in &mut self.party {
            mon.heal_full();
        }
        self.party.len()
    }

    pub fn active_party_index(&self) -> Option<usize> {
        self.party.iter().position(|m| !m.is_fainted())
    }

    pub fn spawn_wild(&mut self, species_query: Option<&str>, level_opt: Option<u8>, seed: u64) -> Result<String, String> {
        let sp = if let Some(q) = species_query {
            find_species(q).ok_or_else(|| format!("Unknown species: {q}"))?
        } else {
            let idx = (seed as usize) % SPECIES.len();
            &SPECIES[idx]
        };
        let avg_lvl = if self.party.is_empty() {
            5u8
        } else {
            let sum: u32 = self.party.iter().map(|m| m.level as u32).sum();
            ((sum / (self.party.len() as u32)) as u8).clamp(2, 95)
        };
        let level = level_opt.unwrap_or_else(|| {
            let jitter = ((seed >> 8) % 5) as i16 - 2;
            (avg_lvl as i16 + jitter).clamp(2, 100) as u8
        });
        let mon = PokemonInstance::new(sp, level, seed, "cobblemon:poke_ball");
        self.mark_seen(sp.dex);
        let desc = format!(
            "A wild {} (Lv.{}, {}/{}) appeared!",
            mon.display_name(),
            mon.level,
            sp.primary_type,
            if sp.secondary_type.is_empty() { "-" } else { sp.secondary_type }
        );
        self.active_wild = Some(WildEncounter { pokemon: mon, turn: 1 });
        Ok(desc)
    }

    /// Execute one turn of battle: player's lead attacks wild, then wild counterattacks if alive.
    pub fn battle_attack(&mut self, seed: u64) -> Result<String, String> {
        let Some(lead_idx) = self.active_party_index() else {
            return Err("All your Pokémon have fainted! Heal at a Healing Machine or `/cobblemon heal`.".to_string());
        };
        let Some(mut wild) = self.active_wild.take() else {
            return Err("No active wild Pokémon! Use `/cobblemon wild` or throw a Poké Ball.".to_string());
        };

        let lead = &self.party[lead_idx];
        let (dmg_to_wild, eff_wild) = calc_battle_damage(lead, &wild.pokemon, seed);
        wild.pokemon.hp = wild.pokemon.hp.saturating_sub(dmg_to_wild);
        wild.turn = wild.turn.saturating_add(1);

        let eff_note = if eff_wild >= 2.0 {
            " (Super effective!)"
        } else if eff_wild == 0.0 {
            " (No effect!)"
        } else if eff_wild < 1.0 {
            " (Not very effective...)"
        } else {
            ""
        };

        if wild.pokemon.is_fainted() {
            let base_exp = wild.pokemon.species().map(|s| s.base_exp as u32).unwrap_or(64);
            let xp_gain = ((base_exp * (wild.pokemon.level as u32)) / 5).max(10);
            let lead_mut = &mut self.party[lead_idx];
            let lead_name = lead_mut.display_name();
            let (lvls, evo) = lead_mut.gain_xp(xp_gain);
            let mut msg = format!(
                "{lead_name} dealt {dmg_to_wild} dmg{eff_note}! Wild {} fainted! +{xp_gain} XP",
                wild.pokemon.display_name()
            );
            if lvls > 0 {
                msg.push_str(&format!(" -> Lv.{}", lead_mut.level));
            }
            if let Some(evo_name) = evo {
                if let Some(sp) = lead_mut.species() {
                    self.mark_caught(sp.dex);
                }
                msg.push_str(&format!(" — Evolved into {evo_name}!"));
            }
            return Ok(msg);
        }

        // Wild counterattacks
        let (dmg_to_lead, _) = calc_battle_damage(&wild.pokemon, &self.party[lead_idx], seed.wrapping_add(17));
        let lead_mut = &mut self.party[lead_idx];
        lead_mut.hp = lead_mut.hp.saturating_sub(dmg_to_lead);
        let lead_name = lead_mut.display_name();
        let lead_hp = lead_mut.hp;
        let lead_max = lead_mut.max_hp;
        let wild_name = wild.pokemon.display_name();
        let wild_hp = wild.pokemon.hp;
        let wild_max = wild.pokemon.max_hp;
        self.active_wild = Some(wild);

        Ok(format!(
            "{lead_name} dealt {dmg_to_wild}{eff_note} (Wild {wild_name}: {wild_hp}/{wild_max} HP) | Wild hit for {dmg_to_lead} ({lead_name}: {lead_hp}/{lead_max} HP)"
        ))
    }

    /// Attempt to capture the active wild Pokémon with `ball_item_id`.
    /// Returns `Ok((caught, message))`.
    pub fn attempt_capture(&mut self, ball_item_id: &str, seed: u64) -> Result<(bool, String), String> {
        let Some(wild) = self.active_wild.clone() else {
            return Err("No wild Pokémon to capture!".to_string());
        };
        let Some(sp) = wild.pokemon.species() else {
            return Err("Invalid wild species.".to_string());
        };
        let already = self.pokedex_caught.contains(&sp.dex);
        let Some(ball_mult) = poke_ball_multiplier(ball_item_id, sp, wild.pokemon.level, wild.turn, already) else {
            return Err(format!("{ball_item_id} is not a Poké Ball."));
        };

        // Official Gen 5-9 catch rate formula:
        // a = ((3 * maxHP - 2 * curHP) * catchRate * ballMult) / (3 * maxHP)
        let max_hp = wild.pokemon.max_hp.max(1) as f32;
        let cur_hp = wild.pokemon.hp.max(1) as f32;
        let a = ((3.0 * max_hp - 2.0 * cur_hp) * (sp.catch_rate as f32) * ball_mult) / (3.0 * max_hp);
        let caught = ball_mult >= 255.0 || a >= 255.0 || ((seed % 256) as f32) < a;

        if caught {
            let mut captured = wild.pokemon;
            captured.ball_id = ball_item_id.to_string();
            if ball_item_id.ends_with("heal_ball") {
                captured.heal_full();
            }
            let name = captured.display_name();
            let lvl = captured.level;
            self.active_wild = None;
            let dest = self.add_pokemon(captured);
            Ok((
                true,
                format!("Gotcha! {name} (Lv.{lvl}) was caught and sent to your {dest}!"),
            ))
        } else {
            if let Some(w) = self.active_wild.as_mut() {
                w.turn = w.turn.saturating_add(1);
            }
            Ok((
                false,
                format!(
                    "Oh no! Wild {} broke free! (HP {}/{})",
                    wild.pokemon.display_name(),
                    wild.pokemon.hp,
                    wild.pokemon.max_hp
                ),
            ))
        }
    }
}

/// Match a Campfire Pot or Brewing Stand recipe against input slots (`0..9`).
pub fn find_campfire_recipe(slot_items: &[Option<&str>]) -> Option<(&'static str, u8, Vec<usize>)> {
    // Try Campfire Pot recipes first (match multiset of required inputs)
    for rec in CAMPFIRE_RECIPES {
        let mut used = vec![false; slot_items.len()];
        let mut matched_slots = Vec::with_capacity(rec.inputs.len());
        let mut ok = true;
        for req in rec.inputs {
            if let Some((idx, _)) = slot_items
                .iter()
                .enumerate()
                .find(|(i, s)| !used[*i] && s.as_deref() == Some(*req))
            {
                used[idx] = true;
                matched_slots.push(idx);
            } else {
                ok = false;
                break;
            }
        }
        if ok {
            return Some((rec.output, rec.count, matched_slots));
        }
    }
    // Also support Cobblemon Brewing Stand recipes inside Campfire Pot
    for rec in BREWING_RECIPES {
        let mut bottle_idx = None;
        let mut reagent_idx = None;
        for (i, s) in slot_items.iter().enumerate() {
            if bottle_idx.is_none() && s.as_deref() == Some(rec.bottle) {
                bottle_idx = Some(i);
            } else if reagent_idx.is_none() && s.as_deref() == Some(rec.reagent) {
                reagent_idx = Some(i);
            }
        }
        if let (Some(bi), Some(ri)) = (bottle_idx, reagent_idx) {
            return Some((rec.output, rec.count, vec![bi, ri]));
        }
    }
    None
}

/// Match a Fossil revival recipe against Fossil Analyzer / Restoration Tank input slots.
pub fn find_fossil_recipe(slot_items: &[Option<&str>]) -> Option<(&'static str, Vec<usize>)> {
    for rec in FOSSIL_RECIPES {
        let mut used = vec![false; slot_items.len()];
        let mut matched = Vec::with_capacity(rec.fossils.len());
        let mut ok = true;
        for req in rec.fossils {
            if let Some((idx, _)) = slot_items
                .iter()
                .enumerate()
                .find(|(i, s)| !used[*i] && s.as_deref() == Some(*req))
            {
                used[idx] = true;
                matched.push(idx);
            } else {
                ok = false;
                break;
            }
        }
        if ok {
            return Some((rec.species_id, matched));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authentic_catalog_and_species_counts() {
        assert_eq!(BLOCKS.len(), 500);
        assert!(PURE_ITEMS.len() >= 350);
        assert_eq!(SPECIES.len(), 1025);
        assert_eq!(FOSSIL_RECIPES.len(), 15);
        assert!(CAMPFIRE_RECIPES.len() >= 100);
        assert_eq!(BREWING_RECIPES.len(), 27);
        assert!(BLOCKS.iter().any(|b| b.id == "healing_machine"));
        assert!(BLOCKS.iter().any(|b| b.id == "pc"));
        assert!(BLOCKS.iter().any(|b| b.id == "fossil_analyzer"));
        assert!(PURE_ITEMS.iter().any(|i| i.id == "poke_ball"));
        assert!(PURE_ITEMS.iter().any(|i| i.id == "master_ball"));
        assert!(PURE_ITEMS.iter().any(|i| i.id == "pokedex_red"));
    }

    #[test]
    fn type_chart_authenticity() {
        assert_eq!(type_effectiveness("electric", "water", ""), 2.0);
        assert_eq!(type_effectiveness("electric", "ground", ""), 0.0);
        assert_eq!(type_effectiveness("fire", "grass", "bug"), 4.0);
        assert_eq!(type_effectiveness("fighting", "ghost", ""), 0.0);
        assert_eq!(type_effectiveness("dragon", "fairy", ""), 0.0);
    }

    #[test]
    fn starter_leveling_and_evolution() {
        let mut trainer = TrainerProfile::default();
        let name = trainer.choose_starter("charmander", 42).unwrap();
        assert_eq!(name, "Charmander");
        assert_eq!(trainer.party.len(), 1);
        assert_eq!(trainer.party[0].level, 5);

        // Level up to 16 -> evolves to Charmeleon!
        let needed = xp_for_level(16) - trainer.party[0].xp;
        let (lvls, evo) = trainer.party[0].gain_xp(needed);
        assert_eq!(lvls, 11);
        assert_eq!(evo.as_deref(), Some("Charmeleon"));
        assert_eq!(trainer.party[0].species_id, "charmeleon");

        // Pikachu + Thunder Stone -> Raichu!
        let pika = find_species("pikachu").unwrap();
        let mut p = PokemonInstance::new(pika, 15, 7, "cobblemon:poke_ball");
        assert_eq!(
            p.try_item_evolution("cobblemon:thunder_stone").as_deref(),
            Some("Raichu")
        );
    }

    #[test]
    fn battle_and_master_ball_capture() {
        let mut trainer = TrainerProfile::default();
        trainer.choose_starter("bulbasaur", 10).unwrap();
        trainer.spawn_wild(Some("squirtle"), Some(12), 99).unwrap();
        let turn = trainer.battle_attack(55).unwrap();
        assert!(turn.contains("Super effective"));
        let (caught, msg) = trainer.attempt_capture("cobblemon:master_ball", 123).unwrap();
        assert!(caught);
        assert!(msg.contains("Gotcha!"));
        assert_eq!(trainer.party.len(), 2);
    }

    #[test]
    fn fossil_and_campfire_matching() {
        let (sp, slots) = find_fossil_recipe(&[Some("cobblemon:helix_fossil"), None]).unwrap();
        assert_eq!(sp, "omanyte");
        assert_eq!(slots, vec![0]);

        let (sp2, slots2) = find_fossil_recipe(&[
            Some("cobblemon:fossilized_fish"),
            Some("cobblemon:fossilized_drake"),
        ])
        .unwrap();
        assert_eq!(sp2, "dracovish");
        assert_eq!(slots2, vec![0, 1]);

        let (out, cnt, used) = find_campfire_recipe(&[
            Some("minecraft:glass_bottle"),
            Some("cobblemon:pecha_berry"),
        ])
        .unwrap();
        assert_eq!(out, "cobblemon:antidote");
        assert_eq!(cnt, 1);
        assert_eq!(used.len(), 2);
    }
}
