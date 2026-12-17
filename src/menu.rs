//! Standardized VIper Mod Menu (`MenuHandler`) for Leonida Chicken Coop.
//!
//! Pages:
//! - Main: Coop Status & Quick Actions (Collect Eggs, Feed & Water, Sell Cartons, Hatch Chick)
//! - Flock & Poultry Shop (Buy 9 verified GTA VI bird breeds, Inspect/Pet/Rename/Release Birds)
//! - Coop Placement & Travel (Place Here, Teleport to Coop, 4 Scenic Presets, Remove Coop)
//! - Coop Settings (Egg Speed, Protect Flock, Sandbox Mode, Yard Radius, Starter Flock, Chatter, Props, Toasts)

use alloc::format;
use alloc::rc::Rc;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::menu::{Event, Input, Menu, MenuHandler, Page, Row};
use viper::{Game, Result};

use crate::breeds::{ALL_BREEDS, COOP_PRESETS};
use crate::farm::{flat_distance, EGGS_PER_CARTON, FEED_REFILL_COST, MAX_FLOCK};
use crate::{
    action_buy_bird, action_collect_eggs, action_feed_and_water, action_place_coop_here,
    action_place_preset, action_release_bird, action_remove_coop, action_sell_eggs,
    action_start_incubation, action_teleport_to_coop, current_market_day, notify_if, save_config,
    save_farm_now, AppState,
};

const PAGE_MAIN: u32 = 0;
const PAGE_FLOCK_HUB: u32 = 1;
const PAGE_SHOP: u32 = 2;
const PAGE_ROSTER: u32 = 3;
const PAGE_BIRD_DETAIL: u32 = 4;
const PAGE_PLACEMENT: u32 = 5;
const PAGE_SETTINGS: u32 = 6;

const EGG_SPEED_PRESETS: [f32; 7] = [0.5, 1.0, 1.5, 2.0, 3.0, 5.0, 10.0];
const RADIUS_PRESETS: [f32; 6] = [8.0, 12.0, 14.0, 18.0, 24.0, 30.0];

const MENU_REFRESH_MS: u64 = 500;

pub struct CoopMenu {
    state: Rc<RefCell<AppState>>,
    selected_bird_id: Option<u32>,
    last_refresh_ms: u64,
}

impl CoopMenu {
    pub fn new(state: Rc<RefCell<AppState>>) -> Self {
        Self {
            state,
            selected_bird_id: None,
            last_refresh_ms: 0,
        }
    }

    fn build_main_page(&self, g: &Game<'_>) -> Page {
        let s = self.state.borrow();
        let market = current_market_day(g);
        let quote = s.farm.quote_sale(market);

        let collect_detail = if s.farm.uncollected_golden > 0 {
            format!(
                "{} fresh + {} Golden!",
                s.farm.uncollected_eggs, s.farm.uncollected_golden
            )
        } else if s.farm.uncollected_eggs > 0 {
            format!("{} ready in nests", s.farm.uncollected_eggs)
        } else {
            format!(
                "{} cartons, {}/{} loose",
                s.farm.egg_cartons, s.farm.loose_eggs, EGGS_PER_CARTON
            )
        };

        let feed_detail = format!(
            "Feed {}% | Water {}%",
            s.farm.feed_level as u32, s.farm.water_level as u32
        );

        let sell_detail = if quote.has_items() {
            format!("${} ({})", quote.total_payout, market.short_tag())
        } else {
            format!("Empty ({})", market.short_tag())
        };

        let hatch_detail = if let Some(inc) = &s.farm.incubation {
            format!("Hatching {}s", (inc.remaining_secs.max(0.0) + 0.999) as u32)
        } else if s.farm.fertilized_eggs > 0 {
            format!("{} fert. ready", s.farm.fertilized_eggs)
        } else if s.farm.has_rooster() {
            "0 fert. eggs".to_string()
        } else {
            "Need Rooster".to_string()
        };

        let flock_detail = format!(
            "{}/{} birds (Avg {}%)",
            s.farm.birds.len(),
            MAX_FLOCK,
            s.farm.average_happiness() as u32
        );

        let place_detail = match &s.farm.coop {
            Some(c) => {
                let dist = g
                    .player()
                    .ok()
                    .and_then(|p| p.position().ok())
                    .map(|p| flat_distance(p, c.pos()) as u32);
                match dist {
                    Some(d) => format!("{} ({d}m)", c.label),
                    None => c.label.clone(),
                }
            }
            None => "Not Placed".to_string(),
        };

        let settings_detail = format!(
            "{:.2}x | {}",
            s.config.egg_speed,
            if s.config.sandbox_mode {
                "Sandbox"
            } else if s.config.protect_flock {
                "Protected"
            } else {
                "Normal"
            }
        );

        let rows = vec![
            // Row 0: Collect
            Row::action("Collect Fresh Eggs")
                .detail(collect_detail)
                .description(format!(
                    "Gather nest eggs and pack every 12 fresh eggs into a Dozen Carton. Inventory: {} cartons, {} loose, {} Golden Eggs.",
                    s.farm.egg_cartons, s.farm.loose_eggs, s.farm.golden_eggs
                )),
            // Row 1: Feed & Water
            Row::action("Feed & Water Flock")
                .detail(feed_detail)
                .description(if s.config.sandbox_mode {
                    "Refill feed trough & waterer for FREE (Sandbox Mode) to boost happiness and egg laying.".to_string()
                } else {
                    format!(
                        "Refill feed trough & waterer (${FEED_REFILL_COST}) to boost flock happiness, laying speed, and Golden Egg odds."
                    )
                }),
            // Row 2: Sell
            Row::action("Sell at Farmers Market")
                .detail(sell_detail)
                .description(format!(
                    "{} — Cartons: {} | Loose: {} | Golden: {} | Lifetime earnings: ${}.",
                    market.label(),
                    s.farm.egg_cartons,
                    s.farm.loose_eggs,
                    s.farm.golden_eggs,
                    s.farm.lifetime_earnings
                )),
            // Row 3: Hatch
            Row::action("Hatch New Chick")
                .detail(hatch_detail)
                .description(
                    "Incubate 1 fertilized egg (produced when a Rooster is in your flock) to hatch a newly named chicken straight into your coop.",
                ),
            // Row 4: Flock Hub
            Row::submenu("Flock & Poultry Shop")
                .detail(flock_detail)
                .description("Buy Leghorn/Cubalaya hens & roosters, ducks, geese, and wild turkeys, or pet, rename & release your birds."),
            // Row 5: Placement
            Row::submenu("Coop Placement & Travel")
                .detail(place_detail)
                .description("Place your chicken coop at your current spot, pick a scenic Leonida preset, or teleport back to your coop."),
            // Row 6: Settings
            Row::submenu("Coop Settings")
                .detail(settings_detail)
                .description("Adjust egg production speed, Protect Flock invincibility, Sandbox/Free Mode, yard radius, chatter bubbles & props."),
        ];

        let title = if s.farm.coop.is_some() {
            format!("Leonida Chicken Coop (${} earned)", s.farm.lifetime_earnings)
        } else {
            "Leonida Chicken Coop".to_string()
        };
        Page::new(PAGE_MAIN, title, rows)
    }

    fn build_flock_hub_page(&self) -> Page {
        let s = self.state.borrow();
        let morale_pct = (s.farm.flock_morale_bonus() * 100.0) as u32;
        let rooster_txt = if s.farm.has_rooster() {
            "Rooster Active"
        } else {
            "No Rooster"
        };
        let rows = vec![
            // Row 0: Shop
            Row::submenu("Buy Poultry (Shop)")
                .detail(if s.config.sandbox_mode {
                    "FREE (Sandbox)".to_string()
                } else {
                    "9 Breeds".to_string()
                })
                .description(
                    "Purchase Leghorn & Cubalaya hens and roosters, plus bonus Pekin Ducks, Mottled Ducks, Canada Geese & Wild Turkeys.",
                ),
            // Row 1: Roster
            Row::submenu("Inspect & Manage Flock")
                .detail(format!("{}/{} birds", s.farm.birds.len(), MAX_FLOCK))
                .description(format!(
                    "{} laying birds | +{morale_pct}% morale bonus | {rooster_txt}. Pet, rename, or release individual birds.",
                    s.farm.layer_count()
                )),
        ];
        Page::new(
            PAGE_FLOCK_HUB,
            format!("Flock ({}/{MAX_FLOCK} Birds)", s.farm.birds.len()),
            rows,
        )
    }

    fn build_shop_page(&self, g: &Game<'_>) -> Page {
        let s = self.state.borrow();
        let cash = g.player().ok().and_then(|p| p.cash().ok()).unwrap_or(0);
        let sandbox = s.config.sandbox_mode;

        let rows: Vec<Row> = ALL_BREEDS
            .iter()
            .map(|&breed| {
                let price_label = if sandbox {
                    "FREE".to_string()
                } else {
                    format!("${}", breed.price())
                };
                Row::action(breed.display_name())
                    .detail(price_label)
                    .description(breed.info().description)
            })
            .collect();

        let title = if sandbox {
            "Poultry Shop (Sandbox — FREE)".to_string()
        } else {
            format!("Poultry Shop (Cash: ${cash})")
        };
        Page::new(PAGE_SHOP, title, rows)
    }

    fn build_roster_page(&self) -> Page {
        let s = self.state.borrow();
        let rows: Vec<Row> = if s.farm.birds.is_empty() {
            vec![Row::action("No birds in your coop yet")
                .detail("0 birds")
                .description("Place a coop or visit Buy Poultry to start your flock!")]
        } else {
            s.farm
                .birds
                .iter()
                .map(|b| {
                    let detail = if b.breed.lay_rate() > 0.0 {
                        format!(
                            "{} | {}% | {} eggs",
                            b.breed.short_name(),
                            b.happiness as u32,
                            b.eggs_laid
                        )
                    } else {
                        format!("{} | {}%", b.breed.short_name(), b.happiness as u32)
                    };
                    Row::submenu(b.name.clone())
                        .detail(detail)
                        .description(format!(
                            "{} — Happiness: {}% | Fullness: {}% | Laying: {}% | Total laid: {}",
                            b.breed.display_name(),
                            b.happiness as u32,
                            b.hunger as u32,
                            (b.lay_progress * 100.0) as u32,
                            b.eggs_laid
                        ))
                })
                .collect()
        };
        Page::new(
            PAGE_ROSTER,
            format!("Flock Roster ({}/{MAX_FLOCK})", s.farm.birds.len()),
            rows,
        )
    }

    fn build_bird_detail_page(&self, bird_id: u32) -> Option<Page> {
        let s = self.state.borrow();
        let bird = s.farm.birds.iter().find(|b| b.id == bird_id)?;
        let rows = vec![
            // Row 0: Pet
            Row::action("Pet & Give Treat")
                .detail(format!("{}% Happy", bird.happiness as u32))
                .description("Give this bird some attention and corn to boost its happiness (+18%)!"),
            // Row 1: Rename
            Row::action("Rename Bird...")
                .detail(bird.name.clone())
                .description("Open the text prompt to give this bird a custom name."),
            // Row 2: Release
            Row::action("Release Bird")
                .detail(bird.breed.short_name().to_string())
                .description("Rehome this bird to a neighbor's pasture and free up a coop slot."),
        ];
        Some(Page::new(
            PAGE_BIRD_DETAIL,
            format!("{} ({})", bird.name, bird.breed.short_name()),
            rows,
        ))
    }

    fn build_placement_page(&self) -> Page {
        let s = self.state.borrow();
        let has_coop = s.farm.coop.is_some();
        let current_label = s
            .farm
            .coop
            .as_ref()
            .map(|c| c.label.clone())
            .unwrap_or_else(|| "None".to_string());

        let mut rows = vec![
            // Row 0: Place Here
            Row::action("Place Coop at My Position")
                .detail("Here")
                .description("Set up (or relocate) your persistent chicken coop right where you are standing."),
            // Row 1: Teleport
            Row::action("Teleport to My Coop")
                .detail(current_label)
                .description("Fast-travel cleanly to your chicken coop yard."),
        ];

        // Rows 2..2+COOP_PRESETS.len(): Scenic Presets
        for preset in COOP_PRESETS {
            rows.push(
                Row::action(format!("Preset: {}", preset.name))
                    .detail(preset.region)
                    .description(preset.description),
            );
        }

        // Last row (when placed): Remove Coop
        if has_coop {
            rows.push(
                Row::action("Remove Coop from Map")
                    .detail("Pack Up")
                    .description(
                        "Despawns birds and removes map blips cleanly. Your saved eggs, flock roster, and earnings stay safe!",
                    ),
            );
        }

        Page::new(PAGE_PLACEMENT, "Coop Placement & Travel", rows)
    }

    fn build_settings_page(&self) -> Page {
        let s = self.state.borrow();
        let c = &s.config;
        let rows = vec![
            // Row 0: Egg Production Speed (cycles presets)
            Row::action("Egg Production Speed")
                .detail(format!("{:.2}x", c.egg_speed))
                .description("Press Select to cycle egg-laying & incubation speed (0.5x to 10.0x; fine slider in Launcher UI)."),
            // Row 1: Protect Flock
            Row::toggle("Protect Flock (Invincible)", c.protect_flock)
                .description("Keep all coop birds immune to damage and ragdolling (default ON)."),
            // Row 2: Sandbox Mode
            Row::toggle("Sandbox / Free Mode", c.sandbox_mode)
                .description("Make all poultry shop birds and feed/water refills free so you can build your dream coop anytime."),
            // Row 3: Coop Yard Radius (cycles presets)
            Row::action("Coop Yard Radius")
                .detail(format!("{} m", c.coop_radius as u32))
                .description("Press Select to cycle soft yard tether radius (8 m to 30 m) keeping birds away from traffic."),
            // Row 4: Starter Flock
            Row::toggle("Auto-Stock Starter Flock", c.starter_flock)
                .description("Include 2 Leghorn Hens, 1 Cubalaya Hen & 1 Leghorn Rooster when placing a brand-new coop."),
            // Row 5: Bird Chatter
            Row::toggle("Bird Chatter Bubbles", c.bird_chatter)
                .description("Show charming speech bubbles above chickens when fed, petted, or greeting you nearby."),
            // Row 6: Hay Bale Props
            Row::toggle("Hay Bale Yard Props", c.spawn_props)
                .description("Spawn decorative hay bales around your coop when the prop model is loaded in world memory."),
            // Row 7: HUD Toasts
            Row::toggle("HUD Status Toasts", c.hud_toasts)
                .description("Show brief notifications when collecting eggs, hatching chicks, or selling cartons."),
        ];
        Page::new(PAGE_SETTINGS, "Coop Settings", rows)
    }

    fn refresh_current_page(&self, g: &Game<'_>, menu: &mut Menu) {
        let Some(page_id) = menu.page().map(|p| p.id) else {
            return;
        };
        let rebuilt = match page_id {
            PAGE_MAIN => Some(self.build_main_page(g)),
            PAGE_FLOCK_HUB => Some(self.build_flock_hub_page()),
            PAGE_SHOP => Some(self.build_shop_page(g)),
            PAGE_ROSTER => Some(self.build_roster_page()),
            PAGE_BIRD_DETAIL => self
                .selected_bird_id
                .and_then(|id| self.build_bird_detail_page(id)),
            PAGE_PLACEMENT => Some(self.build_placement_page()),
            PAGE_SETTINGS => Some(self.build_settings_page()),
            _ => None,
        };
        if let Some(new_page) = rebuilt {
            if let Some(cur) = menu.page_mut() {
                cur.title = new_page.title;
                cur.set_rows(new_page.rows);
            }
        }
    }
}

impl MenuHandler for CoopMenu {
    fn open(&mut self, g: &Game<'_>) -> Result<Page> {
        self.last_refresh_ms = g.now_ms();
        Ok(self.build_main_page(g))
    }

    fn tick(&mut self, g: &Game<'_>, menu: &mut Menu) {
        let now = g.now_ms();
        if now.saturating_sub(self.last_refresh_ms) >= MENU_REFRESH_MS {
            self.last_refresh_ms = now;
            if let Some(id) = menu.page().map(|p| p.id) {
                if matches!(id, PAGE_MAIN | PAGE_FLOCK_HUB | PAGE_ROSTER | PAGE_BIRD_DETAIL) {
                    self.refresh_current_page(g, menu);
                }
            }
        }
    }

    fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: Event) -> Result<()> {
        match event {
            Event::Selected { page, row } => match (page, row) {
                // Main page
                (PAGE_MAIN, 0) => {
                    action_collect_eggs(g, &self.state)?;
                    self.refresh_current_page(g, menu);
                }
                (PAGE_MAIN, 1) => {
                    action_feed_and_water(g, &self.state)?;
                    self.refresh_current_page(g, menu);
                }
                (PAGE_MAIN, 2) => {
                    action_sell_eggs(g, &self.state)?;
                    self.refresh_current_page(g, menu);
                }
                (PAGE_MAIN, 3) => {
                    action_start_incubation(g, &self.state)?;
                    self.refresh_current_page(g, menu);
                }
                (PAGE_MAIN, 4) => menu.push(self.build_flock_hub_page()),
                (PAGE_MAIN, 5) => menu.push(self.build_placement_page()),
                (PAGE_MAIN, 6) => menu.push(self.build_settings_page()),

                // Flock hub
                (PAGE_FLOCK_HUB, 0) => menu.push(self.build_shop_page(g)),
                (PAGE_FLOCK_HUB, 1) => menu.push(self.build_roster_page()),

                // Poultry shop
                (PAGE_SHOP, idx) => {
                    if let Some(&breed) = ALL_BREEDS.get(idx) {
                        action_buy_bird(g, &self.state, breed)?;
                        self.refresh_current_page(g, menu);
                    }
                }

                // Flock roster
                (PAGE_ROSTER, idx) => {
                    let bird_id = self.state.borrow().farm.birds.get(idx).map(|b| b.id);
                    if let Some(id) = bird_id {
                        self.selected_bird_id = Some(id);
                        if let Some(p) = self.build_bird_detail_page(id) {
                            menu.push(p);
                        }
                    }
                }

                // Individual bird actions
                (PAGE_BIRD_DETAIL, 0) => {
                    if let Some(id) = self.selected_bird_id {
                        let (toasts, msg, name_opt) = {
                            let mut s = self.state.borrow_mut();
                            let toasts = s.config.hud_toasts;
                            if let Some((name, happy)) = s.farm.pet_bird(id) {
                                let name_owned = name.to_string();
                                let msg = format!(
                                    "You petted {name_owned}! Happiness is now {}%.",
                                    happy as u32
                                );
                                s.dirty_save = true;
                                (toasts, Some(msg), Some(name_owned))
                            } else {
                                (toasts, None, None)
                            }
                        };
                        if let Some(name) = name_opt {
                            let s = self.state.borrow();
                            if s.config.bird_chatter {
                                s.world.bird_say(g, id, &name, "Bawk! *happy feathers* ♥");
                            }
                        }
                        if let Some(m) = msg {
                            notify_if(g, toasts, &m);
                        }
                        self.refresh_current_page(g, menu);
                    }
                }
                (PAGE_BIRD_DETAIL, 1) => {
                    if let Some(id) = self.selected_bird_id {
                        let current_name = {
                            let s = self.state.borrow();
                            s.farm
                                .birds
                                .iter()
                                .find(|b| b.id == id)
                                .map(|b| b.name.clone())
                                .unwrap_or_default()
                        };
                        let st = Rc::clone(&self.state);
                        menu.close();
                        let _ = g.ask_text("Rename Bird", &current_name, move |g, answer| {
                            if let Some(new_name) = answer {
                                let (ok, toasts) = {
                                    let mut s = st.borrow_mut();
                                    let ok = s.farm.rename_bird(id, &new_name);
                                    (ok, s.config.hud_toasts)
                                };
                                if ok {
                                    save_farm_now(g, &st);
                                    notify_if(g, toasts, &format!("Bird renamed to {new_name}!"));
                                }
                            }
                            Ok(())
                        });
                    }
                }
                (PAGE_BIRD_DETAIL, 2) => {
                    if let Some(id) = self.selected_bird_id.take() {
                        action_release_bird(g, &self.state, id)?;
                        let _ = menu.input(Input::Back);
                        self.refresh_current_page(g, menu);
                    }
                }

                // Placement & travel
                (PAGE_PLACEMENT, 0) => {
                    action_place_coop_here(g, &self.state)?;
                    self.refresh_current_page(g, menu);
                }
                (PAGE_PLACEMENT, 1) => {
                    action_teleport_to_coop(g, &self.state)?;
                    menu.close();
                }
                (PAGE_PLACEMENT, idx) if idx >= 2 && idx < 2 + COOP_PRESETS.len() => {
                    action_place_preset(g, &self.state, COOP_PRESETS[idx - 2])?;
                    self.refresh_current_page(g, menu);
                }
                (PAGE_PLACEMENT, idx) if idx == 2 + COOP_PRESETS.len() => {
                    action_remove_coop(g, &self.state)?;
                    self.refresh_current_page(g, menu);
                }

                // Settings action rows (cycle presets)
                (PAGE_SETTINGS, 0) => {
                    let cfg_copy = {
                        let mut s = self.state.borrow_mut();
                        let next = next_preset(s.config.egg_speed, &EGG_SPEED_PRESETS);
                        s.config.egg_speed = next;
                        s.config.clone()
                    };
                    save_config(g, &cfg_copy);
                    self.refresh_current_page(g, menu);
                }
                (PAGE_SETTINGS, 3) => {
                    let cfg_copy = {
                        let mut s = self.state.borrow_mut();
                        let next = next_preset(s.config.coop_radius, &RADIUS_PRESETS);
                        s.config.coop_radius = next;
                        s.config.clone()
                    };
                    save_config(g, &cfg_copy);
                    self.refresh_current_page(g, menu);
                }

                _ => {}
            },

            Event::Toggled {
                page: PAGE_SETTINGS,
                row,
                on,
            } => {
                let cfg_copy = {
                    let mut s = self.state.borrow_mut();
                    match row {
                        1 => s.config.protect_flock = on,
                        2 => s.config.sandbox_mode = on,
                        4 => s.config.starter_flock = on,
                        5 => s.config.bird_chatter = on,
                        6 => s.config.spawn_props = on,
                        7 => s.config.hud_toasts = on,
                        _ => {}
                    }
                    s.config.clone()
                };
                save_config(g, &cfg_copy);
            }

            _ => {}
        }
        Ok(())
    }
}

fn next_preset(current: f32, presets: &[f32]) -> f32 {
    for &p in presets {
        if p > current + 0.01 {
            return p;
        }
    }
    presets[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_cycling_wraps_cleanly() {
        assert!((next_preset(0.5, &EGG_SPEED_PRESETS) - 1.0).abs() < 1e-6);
        assert!((next_preset(1.0, &EGG_SPEED_PRESETS) - 1.5).abs() < 1e-6);
        assert!((next_preset(10.0, &EGG_SPEED_PRESETS) - 0.5).abs() < 1e-6);
        assert!((next_preset(14.0, &RADIUS_PRESETS) - 18.0).abs() < 1e-6);
        assert!((next_preset(30.0, &RADIUS_PRESETS) - 8.0).abs() < 1e-6);
    }
}
