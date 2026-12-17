//! Zero-hook GTA VI `1.0.2.1` world synchronization for the Leonida Chicken Coop:
//! - Clean 120 m stream-in / 145 m stream-out of living flock peds (zero orphaned entities)
//! - Soft coop-yard tethering & gentle wandering so birds never run into traffic
//! - Protect Flock (invincible birds) with clean toggle-off
//! - Coop map blip + yard radius outline blip
//! - Optional hay-bale yard markers (`prop_haybale_03`, graceful fallback if unloaded)
//! - Adorable bird speech bubbles (`viper::speech`)
//! - Clean player wallet cash credit/debit helpers

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use viper::speech::{self, Mode, Priority, SayOpts, Style};
use viper::{
    Blip, BlipType, DamageType, Error, Gait, Game, Item, Model, Ped, Result, ScriptHandle, Vec3,
};

use crate::breeds::{Breed, PROP_HAYBALE_03};
use crate::config::CoopConfig;
use crate::farm::{
    compute_bird_spawn_offset, flat_distance, haybale_perimeter_spots, is_outside_tether,
    needs_hard_recall, should_stream_in, yard_wander_point, FarmState,
};

const COOP_SPEECH_STYLE: &str = "coop";
const MAX_SPAWNS_PER_TICK: usize = 2;
const WANDER_MIN_MS: u64 = 5_500;
const WANDER_SPAN_MS: u64 = 6_500;
const CHATTER_COOLDOWN_MS: u64 = 18_000;

#[derive(Clone, Debug)]
struct LiveBird {
    bird_id: u32,
    breed: Breed,
    handle: ScriptHandle,
    protected: bool,
    next_wander_ms: u64,
    next_chatter_ms: u64,
}

#[derive(Default)]
pub struct WorldSync {
    streamed_in: bool,
    live_birds: Vec<LiveBird>,
    live_props: Vec<ScriptHandle>,
    props_attempted: bool,
    coop_blip: Option<Blip>,
    radius_blip: Option<Blip>,
    blip_pos: Option<Vec3>,
    blip_radius: f32,
    speech_defined: bool,
}

impl WorldSync {
    pub fn ensure_speech_style(&mut self, g: &Game<'_>) {
        if !self.speech_defined {
            speech::define_style(
                g,
                COOP_SPEECH_STYLE,
                Style::new(0xF5B841).icon('♥').size(0.95),
            );
            self.speech_defined = true;
        }
    }

    /// Removes all spawned birds, props, and blips cleanly (hot reload / coop removal / relocation).
    pub fn cleanup_all(&mut self, g: &Game<'_>) {
        self.despawn_flock(g);
        self.remove_blips(g);
        let _ = speech::clear_mine(g);
    }

    /// Removes all spawned bird peds & optional props, keeping the coop blips intact.
    pub fn despawn_flock(&mut self, g: &Game<'_>) {
        for lb in self.live_birds.drain(..) {
            if let Ok(ent) = g.entity_from_handle(lb.handle) {
                let _ = ent.delete();
            }
        }
        for h in self.live_props.drain(..) {
            if let Ok(ent) = g.entity_from_handle(h) {
                let _ = ent.delete();
            }
        }
        self.streamed_in = false;
        self.props_attempted = false;
    }

    /// Deletes a single live bird entity when released or removed from the flock.
    pub fn despawn_bird(&mut self, g: &Game<'_>, bird_id: u32) {
        if let Some(idx) = self.live_birds.iter().position(|b| b.bird_id == bird_id) {
            let lb = self.live_birds.remove(idx);
            if let Ok(ent) = g.entity_from_handle(lb.handle) {
                let _ = ent.delete();
            }
        }
    }

    pub fn remove_blips(&mut self, g: &Game<'_>) {
        if let Some(b) = self.coop_blip.take() {
            let _ = g.remove_blip(b);
        }
        if let Some(b) = self.radius_blip.take() {
            let _ = g.remove_blip(b);
        }
        self.blip_pos = None;
        self.blip_radius = 0.0;
    }

    /// Keeps the coop's map blip & yard radius outline in sync with `farm.coop`.
    pub fn sync_blips(&mut self, g: &Game<'_>, farm: &FarmState, cfg: &CoopConfig) {
        let Some(coop) = &farm.coop else {
            self.remove_blips(g);
            return;
        };
        let pos = coop.pos();
        let radius = cfg.coop_radius;
        let moved = self
            .blip_pos
            .map_or(true, |p| p.distance(pos) > 0.5)
            || (self.blip_radius - radius).abs() > 0.5;
        let missing = self.coop_blip.map_or(true, |b| !g.blip_exists(b));

        if !moved && !missing {
            return;
        }

        self.remove_blips(g);
        if let Ok(b) = g.add_blip(BlipType::LOCATION, pos) {
            let _ = g.set_blip_style(b, BlipType::YELLOW, true);
            self.coop_blip = Some(b);
        }
        if let Ok(rb) = g.add_radius_blip(BlipType::RADIUS_OUTLINE, pos, radius) {
            let _ = g.set_blip_style(rb, BlipType::FRIENDLY, true);
            self.radius_blip = Some(rb);
        }
        self.blip_pos = Some(pos);
        self.blip_radius = radius;
    }

    /// Main periodic world tick (called every ~350 ms).
    pub fn tick(
        &mut self,
        g: &Game<'_>,
        farm: &mut FarmState,
        cfg: &CoopConfig,
        player_pos: Vec3,
    ) {
        self.ensure_speech_style(g);
        self.sync_blips(g, farm, cfg);

        let Some(coop_pos) = farm.coop.as_ref().map(|c| c.pos()) else {
            if !self.live_birds.is_empty() || !self.live_props.is_empty() {
                self.despawn_flock(g);
            }
            return;
        };

        let dist = flat_distance(player_pos, coop_pos);
        let want_in = should_stream_in(dist, self.streamed_in);
        if !want_in {
            if self.streamed_in || !self.live_birds.is_empty() || !self.live_props.is_empty() {
                self.despawn_flock(g);
            }
            return;
        }
        self.streamed_in = true;
        let now = g.now_ms();

        // 1. Optional hay-bale yard markers (tried once per stream-in, silently skipped if unloaded).
        if cfg.spawn_props && !self.props_attempted && dist < 80.0 {
            self.props_attempted = true;
            self.try_spawn_haybales(g, coop_pos, cfg.coop_radius);
        } else if !cfg.spawn_props && !self.live_props.is_empty() {
            for h in self.live_props.drain(..) {
                if let Ok(ent) = g.entity_from_handle(h) {
                    let _ = ent.delete();
                }
            }
        }

        // 2. Prune dead/stale handles or birds removed from farm.birds.
        let mut stale_handles: Vec<ScriptHandle> = Vec::new();
        self.live_birds.retain(|lb| {
            let in_roster = farm.birds.iter().any(|b| b.id == lb.bird_id);
            if !in_roster {
                stale_handles.push(lb.handle);
                return false;
            }
            g.entity_from_handle(lb.handle)
                .ok()
                .and_then(|e| e.as_ped())
                .is_some()
        });
        for h in stale_handles {
            if let Ok(ent) = g.entity_from_handle(h) {
                let _ = ent.delete();
            }
        }

        // 3. Spawn missing flock birds (up to MAX_SPAWNS_PER_TICK to avoid frame hiccups).
        let total = farm.birds.len();
        let mut spawned_this_tick = 0usize;
        for idx in 0..total {
            if spawned_this_tick >= MAX_SPAWNS_PER_TICK {
                break;
            }
            let (bird_id, breed) = (farm.birds[idx].id, farm.birds[idx].breed);
            if self.live_birds.iter().any(|lb| lb.bird_id == bird_id) {
                continue;
            }
            let (dx, dy) = compute_bird_spawn_offset(idx, total, cfg.coop_radius);
            let raw_pos = Vec3::new(coop_pos.x + dx, coop_pos.y + dy, coop_pos.z);
            let spawn_pos = resolve_ground_pos(raw_pos);
            let heading = viper_rt::math::wrap_angle((idx as f32) * 1.618_034);

            match g.spawn_ped(breed.model(), spawn_pos, heading) {
                Ok(ped) => {
                    if let Ok(handle) = ped.handle() {
                        if cfg.protect_flock {
                            apply_bird_protection(&ped, true);
                        }
                        let jitter = (farm.next_rand_u64() % WANDER_SPAN_MS) + 1_500;
                        let chatter_wait = (farm.next_rand_u64() % CHATTER_COOLDOWN_MS) + 4_000;
                        self.live_birds.push(LiveBird {
                            bird_id,
                            breed,
                            handle,
                            protected: cfg.protect_flock,
                            next_wander_ms: now.saturating_add(jitter),
                            next_chatter_ms: now.saturating_add(chatter_wait),
                        });
                        spawned_this_tick += 1;
                    }
                }
                Err(Error::ModelStreaming) => {
                    // Async streaming requested by VIper; next 350ms tick will spawn smoothly.
                }
                Err(_) => {
                    // Pool busy or transient error; retry naturally on next tick.
                }
            }
        }

        // 4. Maintain protection, yard tether, gentle wandering, and cozy chatter.
        let player_near_yard = dist <= (cfg.coop_radius + 14.0);
        for i in 0..self.live_birds.len() {
            let (bird_id, breed, handle, was_protected, next_wander_ms, next_chatter_ms) = {
                let lb = &self.live_birds[i];
                (
                    lb.bird_id,
                    lb.breed,
                    lb.handle,
                    lb.protected,
                    lb.next_wander_ms,
                    lb.next_chatter_ms,
                )
            };

            let Some(ped) = g
                .entity_from_handle(handle)
                .ok()
                .and_then(|e| e.as_ped())
            else {
                continue;
            };

            // Sync invincibility toggle cleanly.
            if was_protected != cfg.protect_flock {
                apply_bird_protection(&ped, cfg.protect_flock);
                self.live_birds[i].protected = cfg.protect_flock;
            }
            if cfg.protect_flock {
                if let Ok(state) = ped.death_state() {
                    if state.is_dead() {
                        let _ = ped.resurrect();
                        apply_bird_protection(&ped, true);
                    }
                }
            }

            // Soft yard tether + natural pecking wander.
            if let Ok(pos) = ped.position() {
                if needs_hard_recall(pos, coop_pos, cfg.coop_radius) {
                    let seed = farm.next_rand_u64();
                    let back = resolve_ground_pos(yard_wander_point(coop_pos, seed, cfg.coop_radius * 0.7));
                    let _ = ped.set_position(back);
                    let _ = ped.stand_still(Some(2_000));
                    self.live_birds[i].next_wander_ms = now.saturating_add(2_500);
                } else if is_outside_tether(pos, coop_pos, cfg.coop_radius) {
                    let seed = farm.next_rand_u64();
                    let back = resolve_ground_pos(yard_wander_point(coop_pos, seed, cfg.coop_radius * 0.65));
                    let _ = ped.go_to(back, Gait::Run);
                    self.live_birds[i].next_wander_ms = now.saturating_add(4_000);
                } else if now >= next_wander_ms {
                    let seed = farm.next_rand_u64();
                    if seed % 4 == 0 {
                        let _ = ped.stand_still(Some(3_500));
                    } else {
                        let target = resolve_ground_pos(yard_wander_point(coop_pos, seed, cfg.coop_radius));
                        let _ = ped.go_to(target, Gait::Walk);
                    }
                    let delay = WANDER_MIN_MS + (farm.next_rand_u64() % WANDER_SPAN_MS);
                    self.live_birds[i].next_wander_ms = now.saturating_add(delay);
                }
            }

            // Occasional adorable speech bubble when player visits the yard.
            if cfg.bird_chatter && player_near_yard && now >= next_chatter_ms {
                let lines = breed.chatter_lines();
                if !lines.is_empty() {
                    let line = lines[(farm.next_rand_u64() as usize) % lines.len()];
                    let bird_name = farm
                        .birds
                        .iter()
                        .find(|b| b.id == bird_id)
                        .map(|b| b.name.as_str())
                        .unwrap_or(breed.short_name());
                    let _ = speech::say(
                        g,
                        &ped,
                        line,
                        SayOpts::new()
                            .name(bird_name)
                            .style(COOP_SPEECH_STYLE)
                            .mode(Mode::Bubble)
                            .priority(Priority::Ambient)
                            .secs(3.2),
                    );
                }
                let wait = CHATTER_COOLDOWN_MS + (farm.next_rand_u64() % 20_000);
                self.live_birds[i].next_chatter_ms = now.saturating_add(wait);
            }
        }
    }

    /// Makes a couple of live flock birds celebrate with happy speech bubbles!
    pub fn celebrate_flock(
        &self,
        g: &Game<'_>,
        farm: &FarmState,
        cfg: &CoopConfig,
        line_override: Option<&str>,
    ) {
        if !cfg.bird_chatter {
            return;
        }
        let mut spoken = 0usize;
        for lb in &self.live_birds {
            if spoken >= 2 {
                break;
            }
            let Some(ped) = g
                .entity_from_handle(lb.handle)
                .ok()
                .and_then(|e| e.as_ped())
            else {
                continue;
            };
            let bird_name = farm
                .birds
                .iter()
                .find(|b| b.id == lb.bird_id)
                .map(|b| b.name.as_str())
                .unwrap_or(lb.breed.short_name());
            let line = line_override.unwrap_or_else(|| {
                let lines = lb.breed.chatter_lines();
                lines.first().copied().unwrap_or("Bawk bawk!")
            });
            let _ = speech::say(
                g,
                &ped,
                line,
                SayOpts::new()
                    .name(bird_name)
                    .style(COOP_SPEECH_STYLE)
                    .mode(Mode::Bubble)
                    .priority(Priority::Normal)
                    .secs(3.5),
            );
            spoken += 1;
        }
    }

    /// Makes one specific bird say a happy greeting (e.g. when petted).
    pub fn bird_say(&self, g: &Game<'_>, bird_id: u32, bird_name: &str, text: &str) {
        let Some(lb) = self.live_birds.iter().find(|b| b.bird_id == bird_id) else {
            return;
        };
        if let Some(ped) = g
            .entity_from_handle(lb.handle)
            .ok()
            .and_then(|e| e.as_ped())
        {
            let _ = speech::say(
                g,
                &ped,
                text,
                SayOpts::new()
                    .name(bird_name)
                    .style(COOP_SPEECH_STYLE)
                    .mode(Mode::Bubble)
                    .priority(Priority::Normal)
                    .secs(3.5),
            );
        }
    }

    fn try_spawn_haybales(&mut self, g: &Game<'_>, coop_pos: Vec3, coop_radius: f32) {
        let model = Model::from_hash(PROP_HAYBALE_03);
        for (spot, heading) in haybale_perimeter_spots(coop_pos, coop_radius) {
            match g.spawn_object_on_ground(model, spot, heading) {
                Ok(obj) => {
                    if let Ok(h) = obj.handle() {
                        self.live_props.push(h);
                    }
                }
                Err(_) => {
                    // ModelNotLoaded is expected when no haybale is streamed in nearby — never fail!
                    break;
                }
            }
        }
    }
}

/// Resolves ground height cleanly via collision first, then terrain height map, then fallback Z.
pub fn resolve_ground_pos(at: Vec3) -> Vec3 {
    let probe = Vec3::new(at.x, at.y, at.z + 2.5);
    let z = viper_rt::engine::ground_z(probe)
        .or_else(|| viper_rt::engine::terrain_height(at.x, at.y))
        .unwrap_or(at.z);
    Vec3::new(at.x, at.y, z)
}

fn apply_bird_protection(ped: &Ped<'_>, protect: bool) {
    for kind in DamageType::all() {
        let _ = ped.set_proof(kind, protect);
    }
    let _ = ped.set_can_ragdoll(!protect);
    if protect {
        if let Ok(max_hp) = ped.max_health() {
            if max_hp > 0 {
                let _ = ped.set_health(max_hp);
            }
        }
    }
}

/// Credits cash cleanly to the player's GTA VI wallet. Returns a note if the wallet was capped.
pub fn pay_player_cash(g: &Game<'_>, amount: u32) -> Result<Option<String>> {
    if amount == 0 {
        return Ok(None);
    }
    let me = g.player()?;
    match me.give_cash(amount) {
        Ok(()) => Ok(None),
        Err(Error::Refused(_)) => Ok(Some(String::from(
            "(Wallet at $20,000 cap — deposit cash at an ATM or bank!)",
        ))),
        Err(e) => Err(e),
    }
}

/// Charges cash from the player's GTA VI wallet unless `sandbox_mode` is enabled.
pub fn charge_player_cash(g: &Game<'_>, cost: u32, sandbox_mode: bool) -> core::result::Result<(), String> {
    if sandbox_mode || cost == 0 {
        return Ok(());
    }
    let me = g.player().map_err(|_| String::from("Player unavailable"))?;
    let have = me.cash().unwrap_or(0);
    if have < cost {
        return Err(format!(
            "Need ${cost} cash (you have ${have}). Enable Sandbox Mode in Settings for free birds!"
        ));
    }
    // `remove_item` caps at 10,000 per call; loop safely for any cost.
    let mut rem = cost;
    while rem > 0 {
        let chunk = rem.min(10_000);
        me.remove_item(Item::CURRENCY_CASH, chunk)
            .map_err(|_| String::from("Could not deduct cash from wallet"))?;
        rem -= chunk;
    }
    Ok(())
}
