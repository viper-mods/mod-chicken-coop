//! Leonida Chicken Coop (`viper_chicken_coop`) — Cozy standalone backyard chicken farming mod
//! for GTA VI `1.0.2.1` built on VIper (`#![no_std]`, zero game-engine hooks).

#![cfg_attr(not(test), no_std)]
#![cfg_attr(test, allow(dead_code))]

extern crate alloc;

mod breeds;
mod config;
mod farm;
mod menu;
mod world_sync;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use core::cell::RefCell;

use viper::button_prompt::ButtonPrompt;
use viper::{Flow, Game, Key, Mod, PadButton, Result};

use crate::breeds::{Breed, CoopPreset};
use crate::config::{
    CoopConfig, SETTING_BIRD_CHATTER, SETTING_COOP_RADIUS, SETTING_EGG_SPEED, SETTING_HUD_TOASTS,
    SETTING_PROTECT_FLOCK, SETTING_SANDBOX_MODE, SETTING_SPAWN_PROPS, SETTING_STARTER_FLOCK,
};
use crate::farm::{
    flat_distance, FarmState, MarketDay, FARM_SAVE_FILE, FEED_REFILL_COST, INTERACT_RADIUS_M,
};
use crate::menu::CoopMenu;
use crate::world_sync::{charge_player_cash, pay_player_cash, resolve_ground_pos, WorldSync};

const MOD_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Low-overhead simulation & world-sync cadence (zero per-frame pool scans).
const TICK_INTERVAL_MS: u64 = 350;
/// Periodic autosave cadence when the farm state has changed.
const AUTOSAVE_INTERVAL_MS: u64 = 15_000;

pub(crate) struct AppState {
    pub config: CoopConfig,
    pub farm: FarmState,
    pub world: WorldSync,
    pub last_tick_ms: u64,
    pub last_save_ms: u64,
    pub dirty_save: bool,
}

impl AppState {
    fn new(config: CoopConfig) -> Self {
        Self {
            config,
            farm: FarmState::default(),
            world: WorldSync::default(),
            last_tick_ms: 0,
            last_save_ms: 0,
            dirty_save: false,
        }
    }
}

viper::register!(register);

fn register(m: &mut Mod) {
    m.author("VIper Community")
        .description("Cozy backyard chicken coop farming in GTA VI")
        .url("https://viper-mods.com");

    let mut cfg = CoopConfig::default();
    cfg.apply_lookup(|k| m.setting(k));

    let state = Rc::new(RefCell::new(AppState::new(cfg)));

    // Standardized VIper Mod Menu (auto-assigned F5-F12 in Key Bindings + VIper Root Menu).
    m.mod_menu(CoopMenu::new(Rc::clone(&state)));

    // Near-coop context prompt: `[E]` on Keyboard / `(Right)` on Controller.
    {
        let st = Rc::clone(&state);
        m.button_prompt(
            ButtonPrompt::new("coop_care", PadButton::Right, Key::E).priority(45),
            move |g| action_near_coop_care(g, &st),
        );
    }

    // Optional unbound quick actions (bindable in VIper Launcher UI / Key Bindings).
    {
        let st = Rc::clone(&state);
        m.unbound_action("quick_care", move |g| action_near_coop_care(g, &st));
    }
    {
        let st = Rc::clone(&state);
        m.unbound_action("quick_sell", move |g| action_sell_eggs(g, &st));
    }

    // Startup: load persistent `mods/viper-chicken-coop/farm.toml` and start 350 ms timer.
    {
        let st = Rc::clone(&state);
        m.on_start(move |g| {
            let loaded = match g.read_mod_text(FARM_SAVE_FILE) {
                Ok(text) => {
                    let f = FarmState::from_toml(&text);
                    viper::log!(
                        "chicken-coop v{MOD_VERSION}: loaded {FARM_SAVE_FILE} (coop={}, birds={}, cartons={}, golden={}, earnings=${})",
                        f.coop.is_some(),
                        f.birds.len(),
                        f.egg_cartons,
                        f.golden_eggs,
                        f.lifetime_earnings
                    );
                    Some(f)
                }
                Err(_) => {
                    viper::log!(
                        "chicken-coop v{MOD_VERSION}: fresh homestead ready (no {FARM_SAVE_FILE} yet)"
                    );
                    None
                }
            };

            let now = g.now_ms();
            {
                let mut s = st.borrow_mut();
                if let Some(f) = loaded {
                    s.farm = f;
                }
                s.last_tick_ms = now;
                s.last_save_ms = now;
            }

            let tick_st = Rc::clone(&st);
            g.every(TICK_INTERVAL_MS, move |g| {
                on_tick(g, &tick_st);
                Ok(Flow::Continue)
            });
            Ok(())
        });
    }

    // Clean hot-reload teardown: persist farm and remove every spawned bird, prop & blip.
    {
        let st = Rc::clone(&state);
        m.on_unload(move |g| {
            save_farm_now(g, &st);
            st.borrow_mut().world.cleanup_all(g);
            viper::log!("chicken-coop v{MOD_VERSION}: unloaded cleanly");
            Ok(())
        });
    }
}

fn on_tick(g: &Game<'_>, state: &Rc<RefCell<AppState>>) {
    let now = g.now_ms();
    let Ok(player) = g.player() else {
        return;
    };
    let Ok(player_pos) = player.position() else {
        return;
    };

    let (events, toasts, near_prompt, should_autosave) = {
        let mut s = state.borrow_mut();
        let prev = if s.last_tick_ms == 0 { now } else { s.last_tick_ms };
        s.last_tick_ms = now;
        let dt_secs = (now.saturating_sub(prev) as f32) / 1000.0;

        let egg_speed = s.config.egg_speed;
        let events = s.farm.tick(dt_secs, egg_speed);
        if events.any() {
            s.dirty_save = true;
        }

        let cfg = s.config.clone();
        // Split borrow cleanly for world sync.
        let AppState {
            ref mut farm,
            ref mut world,
            ..
        } = *s;
        world.tick(g, farm, &cfg, player_pos);

        // Offer context prompt when standing right by the coop.
        let near_prompt = s.farm.coop.as_ref().and_then(|c| {
            let d = flat_distance(player_pos, c.pos());
            if d <= INTERACT_RADIUS_M {
                let waiting = s.farm.uncollected_total();
                if waiting > 0 {
                    Some(format!("Feed & Collect ({waiting} eggs)"))
                } else {
                    Some(String::from("Feed & Water Flock"))
                }
            } else {
                None
            }
        });

        let should_autosave =
            s.dirty_save && now.saturating_sub(s.last_save_ms) >= AUTOSAVE_INTERVAL_MS;
        (events, s.config.hud_toasts, near_prompt, should_autosave)
    };

    if let Some(label) = near_prompt {
        let _ = g.offer_prompt("coop_care", &label);
    }

    // Celebrate special farm milestones!
    if let Some((_id, name, breed)) = events.hatched {
        save_farm_now(g, state);
        notify_if(
            g,
            toasts,
            &format!("A new {} hatched! Welcome {name} to your coop!", breed.display_name()),
        );
        let s = state.borrow();
        s.world
            .celebrate_flock(g, &s.farm, &s.config, Some("Peep peep! Welcome to the flock!"));
    } else if events.golden_laid > 0 {
        notify_if(
            g,
            toasts,
            "One of your happy hens laid a prized Golden Egg! Collect it at the coop.",
        );
    }

    if should_autosave {
        save_farm_now(g, state);
    }
}

pub(crate) fn current_market_day(g: &Game<'_>) -> MarketDay {
    let wd = g.weekday();
    let date = g.date();
    MarketDay::for_calendar(wd, date.day)
}

pub(crate) fn notify_if(g: &Game<'_>, enabled: bool, msg: &str) {
    if enabled {
        let _ = g.notify(msg);
    }
}

pub(crate) fn save_farm_now(g: &Game<'_>, state: &Rc<RefCell<AppState>>) {
    let toml = {
        let mut s = state.borrow_mut();
        s.dirty_save = false;
        s.last_save_ms = g.now_ms();
        s.farm.to_toml()
    };
    if let Err(e) = g.write_mod_file(FARM_SAVE_FILE, toml.as_bytes()) {
        viper::log!("chicken-coop: failed saving {FARM_SAVE_FILE}: {e}");
    }
}

pub(crate) fn save_config(g: &Game<'_>, cfg: &CoopConfig) {
    let st = g.settings();
    let _ = st.set(SETTING_EGG_SPEED, format!("{:.2}", cfg.egg_speed));
    let _ = st.set(SETTING_PROTECT_FLOCK, cfg.protect_flock);
    let _ = st.set(SETTING_SANDBOX_MODE, cfg.sandbox_mode);
    let _ = st.set(SETTING_STARTER_FLOCK, cfg.starter_flock);
    let _ = st.set(SETTING_COOP_RADIUS, cfg.coop_radius as i64);
    let _ = st.set(SETTING_HUD_TOASTS, cfg.hud_toasts);
    let _ = st.set(SETTING_BIRD_CHATTER, cfg.bird_chatter);
    let _ = st.set(SETTING_SPAWN_PROPS, cfg.spawn_props);
    let _ = st.save();
}

/// Combined cozy care action triggered by `[E]` / `(D-Pad Right)` near the coop (or quick_care).
pub(crate) fn action_near_coop_care(g: &Game<'_>, state: &Rc<RefCell<AppState>>) -> Result<()> {
    let (has_coop, sandbox, toasts, needs_feed, waiting_eggs) = {
        let s = state.borrow();
        (
            s.farm.coop.is_some(),
            s.config.sandbox_mode,
            s.config.hud_toasts,
            s.farm.feed_level < 95.0 || s.farm.water_level < 95.0,
            s.farm.uncollected_total(),
        )
    };

    if !has_coop {
        notify_if(
            g,
            toasts,
            "No chicken coop placed yet — open the Leonida Chicken Coop menu to place one!",
        );
        return Ok(());
    }

    let mut paid_feed = false;
    if needs_feed {
        if charge_player_cash(g, FEED_REFILL_COST, sandbox).is_ok() {
            paid_feed = true;
        }
    }

    let (care, col) = {
        let mut s = state.borrow_mut();
        let care = if paid_feed || !needs_feed {
            Some(s.farm.feed_and_water())
        } else {
            None
        };
        let col = if waiting_eggs > 0 {
            Some(s.farm.collect_eggs())
        } else {
            None
        };
        (care, col)
    };

    save_farm_now(g, state);
    {
        let s = state.borrow();
        s.world
            .celebrate_flock(g, &s.farm, &s.config, Some("Bawk bawk! *happy pecking*"));
    }

    let msg = match (care, col) {
        (Some(c), Some(col)) if col.total_collected() > 0 => {
            let mut m = format!(
                "Fed {} birds & gathered {} eggs",
                c.birds_fed, col.fresh_collected
            );
            if col.golden_collected > 0 {
                m.push_str(&format!(" + {} Golden!", col.golden_collected));
            }
            if col.new_cartons_packed > 0 {
                m.push_str(&format!(" (Packed {} dozen carton!)", col.new_cartons_packed));
            }
            m
        }
        (Some(c), _) => format!(
            "Refilled feed & water for {} happy birds!",
            c.birds_fed
        ),
        (None, Some(col)) if col.total_collected() > 0 => format!(
            "Gathered {} fresh eggs (+{} Golden). Need ${FEED_REFILL_COST} for feed refill.",
            col.fresh_collected, col.golden_collected
        ),
        _ => String::from("Troughs checked! Your flock is doing great."),
    };
    notify_if(g, toasts, &msg);
    Ok(())
}

pub(crate) fn action_collect_eggs(g: &Game<'_>, state: &Rc<RefCell<AppState>>) -> Result<()> {
    let (summary, toasts) = {
        let mut s = state.borrow_mut();
        let summary = s.farm.collect_eggs();
        (summary, s.config.hud_toasts)
    };
    if summary.total_collected() == 0 {
        notify_if(
            g,
            toasts,
            "Nesting boxes are empty right now — keep your hens fed & happy!",
        );
        return Ok(());
    }
    save_farm_now(g, state);
    {
        let s = state.borrow();
        s.world
            .celebrate_flock(g, &s.farm, &s.config, Some("Cluck cluck! Fresh eggs!"));
    }
    let mut msg = format!("Collected {} fresh eggs", summary.fresh_collected);
    if summary.golden_collected > 0 {
        msg.push_str(&format!(" & {} prized Golden Eggs!", summary.golden_collected));
    }
    if summary.new_cartons_packed > 0 {
        msg.push_str(&format!(
            " Packed {} new 12-Egg Carton(s) (Total: {}).",
            summary.new_cartons_packed, summary.total_cartons
        ));
    } else {
        msg.push_str(&format!(
            " ({}/12 toward next carton).",
            summary.loose_remainder
        ));
    }
    notify_if(g, toasts, &msg);
    Ok(())
}

pub(crate) fn action_feed_and_water(g: &Game<'_>, state: &Rc<RefCell<AppState>>) -> Result<()> {
    let (sandbox, toasts) = {
        let s = state.borrow();
        (s.config.sandbox_mode, s.config.hud_toasts)
    };
    if let Err(err) = charge_player_cash(g, FEED_REFILL_COST, sandbox) {
        notify_if(g, toasts, &err);
        return Ok(());
    }
    let care = {
        let mut s = state.borrow_mut();
        s.farm.feed_and_water()
    };
    save_farm_now(g, state);
    {
        let s = state.borrow();
        s.world
            .celebrate_flock(g, &s.farm, &s.config, Some("Bawk! Delicious feed!"));
    }
    let cost_txt = if sandbox {
        String::from("FREE (Sandbox)")
    } else {
        format!("${FEED_REFILL_COST}")
    };
    notify_if(
        g,
        toasts,
        &format!(
            "Refilled feed & water ({cost_txt})! {} birds fed & happier.",
            care.birds_fed
        ),
    );
    Ok(())
}

pub(crate) fn action_sell_eggs(g: &Game<'_>, state: &Rc<RefCell<AppState>>) -> Result<()> {
    let market = current_market_day(g);
    let (quote, toasts) = {
        let mut s = state.borrow_mut();
        // Auto-collect any waiting eggs if player sells directly while holding 0 collected!
        if !s.farm.quote_sale(market).has_items() && s.farm.uncollected_total() > 0 {
            s.farm.collect_eggs();
        }
        let quote = s.farm.sell_all_eggs(market);
        (quote, s.config.hud_toasts)
    };
    if !quote.has_items() {
        notify_if(
            g,
            toasts,
            "No eggs or cartons to sell yet — gather fresh eggs from your coop first!",
        );
        return Ok(());
    }

    save_farm_now(g, state);
    let cap_note = pay_player_cash(g, quote.total_payout).ok().flatten();
    let mut msg = format!(
        "Sold {} carton(s), {} loose & {} Golden Eggs for ${} ({})!",
        quote.cartons,
        quote.loose_eggs,
        quote.golden_eggs,
        quote.total_payout,
        market.short_tag()
    );
    if let Some(note) = cap_note {
        msg.push(' ');
        msg.push_str(&note);
    }
    notify_if(g, toasts, &msg);
    Ok(())
}

pub(crate) fn action_start_incubation(g: &Game<'_>, state: &Rc<RefCell<AppState>>) -> Result<()> {
    let (res, toasts) = {
        let mut s = state.borrow_mut();
        (s.farm.start_incubation(), s.config.hud_toasts)
    };
    match res {
        Ok(breed) => {
            save_farm_now(g, state);
            notify_if(
                g,
                toasts,
                &format!(
                    "Incubation started! A {} chick will hatch soon in your coop.",
                    breed.display_name()
                ),
            );
        }
        Err(reason) => notify_if(g, toasts, reason),
    }
    Ok(())
}

pub(crate) fn action_buy_bird(
    g: &Game<'_>,
    state: &Rc<RefCell<AppState>>,
    breed: Breed,
) -> Result<()> {
    let (has_coop, flock_len, sandbox, toasts) = {
        let s = state.borrow();
        (
            s.farm.coop.is_some(),
            s.farm.birds.len(),
            s.config.sandbox_mode,
            s.config.hud_toasts,
        )
    };

    if !has_coop {
        notify_if(g, toasts, "Place your chicken coop first before buying poultry!");
        return Ok(());
    }
    if flock_len >= crate::farm::MAX_FLOCK {
        notify_if(g, toasts, "Your coop is full (16/16 birds). Release a bird to make room.");
        return Ok(());
    }

    if let Err(err) = charge_player_cash(g, breed.price(), sandbox) {
        notify_if(g, toasts, &err);
        return Ok(());
    }

    let bird_name = {
        let mut s = state.borrow_mut();
        match s.farm.add_bird(breed, None) {
            Ok(id) => s
                .farm
                .birds
                .iter()
                .find(|b| b.id == id)
                .map(|b| b.name.clone())
                .unwrap_or_else(|| String::from(breed.short_name())),
            Err(reason) => {
                notify_if(g, toasts, reason);
                return Ok(());
            }
        }
    };

    save_farm_now(g, state);
    let cost_txt = if sandbox {
        String::from("FREE")
    } else {
        format!("${}", breed.price())
    };
    notify_if(
        g,
        toasts,
        &format!(
            "Welcomed {bird_name} ({}) to your coop ({cost_txt})!",
            breed.display_name()
        ),
    );
    Ok(())
}

pub(crate) fn action_release_bird(
    g: &Game<'_>,
    state: &Rc<RefCell<AppState>>,
    bird_id: u32,
) -> Result<()> {
    let (released, toasts) = {
        let mut s = state.borrow_mut();
        let released = s.farm.release_bird(bird_id);
        if released.is_some() {
            s.world.despawn_bird(g, bird_id);
        }
        (released, s.config.hud_toasts)
    };
    if let Some(bird) = released {
        save_farm_now(g, state);
        notify_if(
            g,
            toasts,
            &format!("{} ({}) was happily rehomed to a neighboring farm.", bird.name, bird.breed.short_name()),
        );
    }
    Ok(())
}

pub(crate) fn action_place_coop_here(g: &Game<'_>, state: &Rc<RefCell<AppState>>) -> Result<()> {
    let me = g.player()?;
    let pos = resolve_ground_pos(me.position()?);
    let (stocked, toasts) = {
        let mut s = state.borrow_mut();
        s.world.despawn_flock(g);
        let starter = s.config.starter_flock;
        let stocked = s.farm.place_coop(pos, "Backyard Coop", starter);
        let cfg = s.config.clone();
        let AppState {
            ref farm,
            ref mut world,
            ..
        } = *s;
        world.sync_blips(g, farm, &cfg);
        (stocked, s.config.hud_toasts)
    };
    save_farm_now(g, state);
    let msg = if stocked {
        "Chicken Coop placed here with 4 starter chickens! Press E / D-Pad Right nearby to care for them."
    } else {
        "Chicken Coop relocated to your current position!"
    };
    notify_if(g, toasts, msg);
    Ok(())
}

pub(crate) fn action_place_preset(
    g: &Game<'_>,
    state: &Rc<RefCell<AppState>>,
    preset: CoopPreset,
) -> Result<()> {
    let pos = preset.vec3();
    let (stocked, toasts) = {
        let mut s = state.borrow_mut();
        s.world.despawn_flock(g);
        let starter = s.config.starter_flock;
        let stocked = s.farm.place_coop(pos, preset.name, starter);
        let cfg = s.config.clone();
        let AppState {
            ref farm,
            ref mut world,
            ..
        } = *s;
        world.sync_blips(g, farm, &cfg);
        (stocked, s.config.hud_toasts)
    };
    save_farm_now(g, state);
    let msg = if stocked {
        format!(
            "Placed coop at {} with 4 starter chickens! Use Teleport to Coop to visit.",
            preset.name
        )
    } else {
        format!("Coop moved to {}! Use Teleport to Coop to visit.", preset.name)
    };
    notify_if(g, toasts, &msg);
    Ok(())
}

pub(crate) fn action_teleport_to_coop(g: &Game<'_>, state: &Rc<RefCell<AppState>>) -> Result<()> {
    let (coop_opt, toasts) = {
        let s = state.borrow();
        (s.farm.coop.clone(), s.config.hud_toasts)
    };
    let Some(coop) = coop_opt else {
        notify_if(g, toasts, "Place a chicken coop first!");
        return Ok(());
    };
    let dest = coop.pos();
    let _ = g.request_collision_at(dest);
    let me = g.player()?;
    me.teleport(dest)?;
    notify_if(g, toasts, &format!("Welcome back to {}!", coop.label));
    Ok(())
}

pub(crate) fn action_remove_coop(g: &Game<'_>, state: &Rc<RefCell<AppState>>) -> Result<()> {
    let toasts = {
        let mut s = state.borrow_mut();
        s.farm.remove_coop();
        s.world.cleanup_all(g);
        s.config.hud_toasts
    };
    save_farm_now(g, state);
    notify_if(
        g,
        toasts,
        "Coop packed up cleanly. Your flock roster, eggs, and earnings remain saved.",
    );
    Ok(())
}
