//! Pure, deterministic chicken coop simulation, persistence (`farm.toml`), egg carton packing,
//! Golden Egg odds, rooster fertilization & chick hatching, Farmers Market pricing, and yard
//! streaming/tether math.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::f32::consts::TAU;

use viper::Vec3;

use crate::breeds::{default_name_for, Breed};

/// Maximum living birds allowed in the coop at once (keeps entity pools light & cozy).
pub const MAX_FLOCK: usize = 16;

/// Number of fresh eggs packed into one Dozen Egg Carton.
pub const EGGS_PER_CARTON: u32 = 12;

/// Maximum fertilized eggs stored in the coop's hatching basket at one time.
pub const MAX_FERTILIZED_EGGS: u32 = 6;

/// Maximum uncollected eggs held in the nesting boxes before hens wait for collection.
pub const MAX_NEST_EGGS: u32 = 48;

/// Base real-world seconds for a 1.0x-rate happy fed hen to lay 1 egg (at `egg_speed = 1.0`).
/// Fast enough to feel rewarding during a GTA VI play session (~55s per hen, ~18-20s with 3 hens).
pub const BASE_LAY_CYCLE_SECS: f32 = 55.0;

/// Base real-world seconds to incubate and hatch a fertilized egg (scaled by `egg_speed`).
pub const BASE_INCUBATION_SECS: f32 = 45.0;

/// Maximum cumulative laying-speed bonus from roosters / protectors in the flock (+30%).
pub const MAX_MORALE_BONUS: f32 = 0.30;

/// Cost to refill feed & water when not in Sandbox Mode (cheap & cozy!).
pub const FEED_REFILL_COST: u32 = 25;

/// Base Farmers Market prices (in dollars).
pub const BASE_LOOSE_EGG_PRICE: u32 = 8;
/// Full 12-egg carton pays a $39 dozen-pack bonus over 12 × $8 = $96!
pub const BASE_CARTON_PRICE: u32 = 135;
/// Rare Golden Eggs fetch top dollar at Leonida's gourmet markets.
pub const BASE_GOLDEN_EGG_PRICE: u32 = 275;

/// Distance at which the flock streams in around the coop.
pub const SPAWN_RADIUS_M: f32 = 120.0;
/// Distance at which the flock despawns cleanly (hysteresis prevents thrashing).
pub const DESPAWN_RADIUS_M: f32 = 145.0;
/// Proximity radius for the `[E]` / `(D-Pad Right)` quick care prompt.
pub const INTERACT_RADIUS_M: f32 = 10.0;

/// Persistence filename under `mods/viper-chicken-coop/`.
pub const FARM_SAVE_FILE: &str = "farm.toml";

/// Persistent world coordinates and label of the player's chicken coop.
#[derive(Clone, Debug, PartialEq)]
pub struct CoopLocation {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub label: String,
}

impl CoopLocation {
    pub fn new(pos: Vec3, label: impl Into<String>) -> Self {
        Self {
            x: pos.x,
            y: pos.y,
            z: pos.z,
            label: sanitize_name(&label.into(), "Backyard Coop"),
        }
    }

    pub fn pos(&self) -> Vec3 {
        Vec3::new(self.x, self.y, self.z)
    }
}

/// One living bird in the player's flock.
#[derive(Clone, Debug, PartialEq)]
pub struct Bird {
    pub id: u32,
    pub name: String,
    pub breed: Breed,
    /// `0.0..=100.0` — high happiness boosts laying rate and Golden Egg odds.
    pub happiness: f32,
    /// `0.0..=100.0` — `100.0` = full, `0.0` = hungry. Birds never starve to death.
    pub hunger: f32,
    /// `0.0..=1.0` — lays an egg each time this reaches `1.0`.
    pub lay_progress: f32,
    /// Total eggs this individual bird has laid.
    pub eggs_laid: u32,
}

impl Bird {
    pub fn new(id: u32, name: impl Into<String>, breed: Breed) -> Self {
        Self {
            id,
            name: sanitize_name(&name.into(), default_name_for(breed, id as usize)),
            breed,
            happiness: 80.0,
            hunger: 90.0,
            lay_progress: 0.0,
            eggs_laid: 0,
        }
    }
}

/// Active egg incubation state.
#[derive(Clone, Debug, PartialEq)]
pub struct Incubation {
    pub remaining_secs: f32,
    pub breed: Breed,
}

/// Rotating Farmers Market pricing condition (tied to GTA VI's in-game weekday/date).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarketDay {
    Standard,
    LocalMarket,
    WeekendBrunch,
    LeonidaChefSpecial,
}

impl MarketDay {
    /// Deterministic market tier for a given in-game weekday (`0..=6`) and day of month (`1..=31`).
    pub fn for_calendar(weekday: u32, day_of_month: u32) -> Self {
        let idx = (weekday.wrapping_add(day_of_month / 3)) % 7;
        match idx {
            5 | 6 => MarketDay::WeekendBrunch,
            2 => MarketDay::LocalMarket,
            4 if day_of_month % 2 == 0 => MarketDay::LeonidaChefSpecial,
            _ => MarketDay::Standard,
        }
    }

    pub const fn multiplier(self) -> f32 {
        match self {
            MarketDay::Standard => 1.00,
            MarketDay::LocalMarket => 1.25,
            MarketDay::WeekendBrunch => 1.40,
            MarketDay::LeonidaChefSpecial => 1.60,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            MarketDay::Standard => "Standard Market (1.0x)",
            MarketDay::LocalMarket => "Farmers Market Bonus (1.25x)",
            MarketDay::WeekendBrunch => "Weekend Brunch Rush (1.4x!)",
            MarketDay::LeonidaChefSpecial => "Vice Chef Special (1.6x!)",
        }
    }

    pub const fn short_tag(self) -> &'static str {
        match self {
            MarketDay::Standard => "1.0x",
            MarketDay::LocalMarket => "1.25x Bonus",
            MarketDay::WeekendBrunch => "1.4x Rush!",
            MarketDay::LeonidaChefSpecial => "1.6x Special!",
        }
    }
}

/// Events emitted by a single [`FarmState::tick`] simulation step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickEvents {
    pub eggs_laid: u32,
    pub golden_laid: u32,
    pub fertilized_laid: u32,
    pub hatched: Option<(u32, String, Breed)>,
}

impl TickEvents {
    pub fn any(&self) -> bool {
        self.eggs_laid > 0 || self.golden_laid > 0 || self.fertilized_laid > 0 || self.hatched.is_some()
    }
}

/// Result of calling [`FarmState::feed_and_water`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CareSummary {
    pub birds_fed: usize,
    pub was_low: bool,
}

/// Result of calling [`FarmState::collect_eggs`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CollectSummary {
    pub fresh_collected: u32,
    pub golden_collected: u32,
    pub new_cartons_packed: u32,
    pub total_cartons: u32,
    pub loose_remainder: u32,
}

impl CollectSummary {
    pub fn total_collected(&self) -> u32 {
        self.fresh_collected + self.golden_collected
    }
}

/// Price breakdown for selling collected eggs at the Farmers Market.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaleQuote {
    pub cartons: u32,
    pub loose_eggs: u32,
    pub golden_eggs: u32,
    pub total_payout: u32,
}

impl SaleQuote {
    pub fn has_items(&self) -> bool {
        self.cartons > 0 || self.loose_eggs > 0 || self.golden_eggs > 0
    }
}

/// Complete persistent state of the player's Leonida Chicken Coop.
#[derive(Clone, Debug, PartialEq)]
pub struct FarmState {
    pub coop: Option<CoopLocation>,
    pub birds: Vec<Bird>,
    pub next_bird_id: u32,
    /// `0.0..=100.0`
    pub feed_level: f32,
    /// `0.0..=100.0`
    pub water_level: f32,
    /// Regular fresh eggs currently sitting in the nesting boxes.
    pub uncollected_eggs: u32,
    /// Prized Golden Eggs currently sitting in the nesting boxes.
    pub uncollected_golden: u32,
    /// Collected regular eggs waiting to make a full 12-egg carton (`0..12`).
    pub loose_eggs: u32,
    /// Full 12-egg cartons packed and ready to sell.
    pub egg_cartons: u32,
    /// Collected Golden Eggs ready to sell.
    pub golden_eggs: u32,
    /// Fertilized hatching eggs produced when a rooster is in the flock.
    pub fertilized_eggs: u32,
    /// Active chick incubation timer, if any.
    pub incubation: Option<Incubation>,
    pub total_eggs_collected: u64,
    pub total_cartons_sold: u64,
    pub total_golden_sold: u64,
    pub lifetime_earnings: u64,
    pub rng_state: u64,
}

impl Default for FarmState {
    fn default() -> Self {
        Self {
            coop: None,
            birds: Vec::new(),
            next_bird_id: 1,
            feed_level: 100.0,
            water_level: 100.0,
            uncollected_eggs: 0,
            uncollected_golden: 0,
            loose_eggs: 0,
            egg_cartons: 0,
            golden_eggs: 0,
            fertilized_eggs: 0,
            incubation: None,
            total_eggs_collected: 0,
            total_cartons_sold: 0,
            total_golden_sold: 0,
            lifetime_earnings: 0,
            rng_state: 0xC00B_1E04_D1DA_5EED,
        }
    }
}

impl FarmState {
    /// Deterministic xorshift64* PRNG (`0.0..1.0`).
    pub fn next_rand_u64(&mut self) -> u64 {
        let mut x = if self.rng_state == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            self.rng_state
        };
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn next_rand_f32(&mut self) -> f32 {
        // Use top 24 bits for uniform [0.0, 1.0)
        let bits = (self.next_rand_u64() >> 40) as u32;
        (bits as f32) / ((1u32 << 24) as f32)
    }

    /// Places or moves the coop. Optionally stocks a welcoming starter flock if the coop has 0 birds.
    pub fn place_coop(&mut self, pos: Vec3, label: &str, add_starter_flock: bool) -> bool {
        let was_empty = self.birds.is_empty();
        self.coop = Some(CoopLocation::new(pos, label));
        if self.feed_level < 40.0 {
            self.feed_level = 100.0;
        }
        if self.water_level < 40.0 {
            self.water_level = 100.0;
        }
        if add_starter_flock && was_empty {
            let _ = self.add_bird(Breed::LeghornHen, Some("Henrietta"));
            let _ = self.add_bird(Breed::LeghornHen, Some("Biscuit"));
            let _ = self.add_bird(Breed::CubalayaHen, Some("Peaches"));
            let _ = self.add_bird(Breed::LeghornRooster, Some("Foghorn"));
            return true;
        }
        false
    }

    /// Removes the coop location while preserving saved inventory & lifetime stats.
    pub fn remove_coop(&mut self) {
        self.coop = None;
    }

    pub fn has_rooster(&self) -> bool {
        self.birds.iter().any(|b| b.breed.is_rooster())
    }

    pub fn layer_count(&self) -> usize {
        self.birds.iter().filter(|b| b.breed.lay_rate() > 0.0).count()
    }

    /// Cumulative morale bonus (`0.0..=MAX_MORALE_BONUS`) from roosters, geese, and turkey toms.
    pub fn flock_morale_bonus(&self) -> f32 {
        let sum: f32 = self.birds.iter().map(|b| b.breed.morale_bonus()).sum();
        sum.clamp(0.0, MAX_MORALE_BONUS)
    }

    pub fn average_happiness(&self) -> f32 {
        if self.birds.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.birds.iter().map(|b| b.happiness).sum();
        sum / (self.birds.len() as f32)
    }

    pub fn uncollected_total(&self) -> u32 {
        self.uncollected_eggs + self.uncollected_golden
    }

    /// Adds a bird to the flock (up to [`MAX_FLOCK`]). Returns the new bird's ID.
    pub fn add_bird(&mut self, breed: Breed, custom_name: Option<&str>) -> Result<u32, &'static str> {
        if self.birds.len() >= MAX_FLOCK {
            return Err("Coop is at max capacity (16 birds)");
        }
        let id = self.next_bird_id.max(1);
        self.next_bird_id = id.saturating_add(1);
        let fallback = self.pick_unique_name(breed, id as usize);
        let name = match custom_name {
            Some(n) if !n.trim().is_empty() => sanitize_name(n, &fallback),
            _ => fallback,
        };
        self.birds.push(Bird::new(id, name, breed));
        Ok(id)
    }

    fn pick_unique_name(&self, breed: Breed, seed: usize) -> String {
        for offset in 0..24 {
            let candidate = default_name_for(breed, seed + offset);
            if !self.birds.iter().any(|b| b.name.eq_ignore_ascii_case(candidate)) {
                return candidate.to_string();
            }
        }
        format!("{} #{}", default_name_for(breed, seed), seed)
    }

    pub fn rename_bird(&mut self, id: u32, new_name: &str) -> bool {
        let Some(bird) = self.birds.iter_mut().find(|b| b.id == id) else {
            return false;
        };
        let cleaned = sanitize_name(new_name, "");
        if cleaned.is_empty() {
            return false;
        }
        bird.name = cleaned;
        true
    }

    pub fn pet_bird(&mut self, id: u32) -> Option<(&str, f32)> {
        let bird = self.birds.iter_mut().find(|b| b.id == id)?;
        bird.happiness = (bird.happiness + 18.0).clamp(0.0, 100.0);
        Some((bird.name.as_str(), bird.happiness))
    }

    pub fn release_bird(&mut self, id: u32) -> Option<Bird> {
        let idx = self.birds.iter().position(|b| b.id == id)?;
        Some(self.birds.remove(idx))
    }

    /// Refills feed & water troughs to 100% and cheers up the entire flock.
    pub fn feed_and_water(&mut self) -> CareSummary {
        let was_low = self.feed_level < 70.0 || self.water_level < 70.0;
        self.feed_level = 100.0;
        self.water_level = 100.0;
        for bird in &mut self.birds {
            bird.hunger = (bird.hunger + 35.0).clamp(0.0, 100.0);
            bird.happiness = (bird.happiness + 18.0).clamp(0.0, 100.0);
        }
        CareSummary {
            birds_fed: self.birds.len(),
            was_low,
        }
    }

    /// Gathers all waiting nest eggs and automatically packs every 12 regular eggs into a carton.
    pub fn collect_eggs(&mut self) -> CollectSummary {
        let fresh = self.uncollected_eggs;
        let golden = self.uncollected_golden;
        self.uncollected_eggs = 0;
        self.uncollected_golden = 0;

        self.loose_eggs = self.loose_eggs.saturating_add(fresh);
        let new_cartons = self.loose_eggs / EGGS_PER_CARTON;
        self.loose_eggs %= EGGS_PER_CARTON;
        self.egg_cartons = self.egg_cartons.saturating_add(new_cartons);
        self.golden_eggs = self.golden_eggs.saturating_add(golden);
        self.total_eggs_collected = self
            .total_eggs_collected
            .saturating_add(u64::from(fresh) + u64::from(golden));

        CollectSummary {
            fresh_collected: fresh,
            golden_collected: golden,
            new_cartons_packed: new_cartons,
            total_cartons: self.egg_cartons,
            loose_remainder: self.loose_eggs,
        }
    }

    /// Starts incubating 1 fertilized egg into a newly hatched chick.
    pub fn start_incubation(&mut self) -> Result<Breed, &'static str> {
        if self.coop.is_none() {
            return Err("Place a chicken coop first");
        }
        if self.incubation.is_some() {
            return Err("An egg is already incubating in the coop");
        }
        if self.birds.len() >= MAX_FLOCK {
            return Err("Coop is already full (16/16 birds)");
        }
        if self.fertilized_eggs == 0 {
            if !self.has_rooster() {
                return Err("Buy a Rooster so your hens produce fertilized hatching eggs");
            }
            return Err("No fertilized eggs yet — wait for your hens to lay a few more eggs");
        }

        self.fertilized_eggs -= 1;
        let breed = self.roll_chick_breed();
        self.incubation = Some(Incubation {
            remaining_secs: BASE_INCUBATION_SECS,
            breed,
        });
        Ok(breed)
    }

    fn roll_chick_breed(&mut self) -> Breed {
        let has_cubalaya = self
            .birds
            .iter()
            .any(|b| matches!(b.breed, Breed::CubalayaHen | Breed::CubalayaRooster));
        let r1 = self.next_rand_f32();
        let r2 = self.next_rand_f32();
        let is_rooster = r1 < 0.22; // 78% hens, 22% roosters
        let prefer_cubalaya = if has_cubalaya { r2 < 0.50 } else { r2 < 0.20 };
        match (prefer_cubalaya, is_rooster) {
            (true, false) => Breed::CubalayaHen,
            (true, true) => Breed::CubalayaRooster,
            (false, false) => Breed::LeghornHen,
            (false, true) => Breed::LeghornRooster,
        }
    }

    /// Computes what selling all collected cartons, loose eggs, and Golden Eggs would pay right now.
    pub fn quote_sale(&self, market: MarketDay) -> SaleQuote {
        let mult = market.multiplier();
        let cartons_pay = ((self.egg_cartons as f32) * (BASE_CARTON_PRICE as f32) * mult) as u32;
        let loose_pay = ((self.loose_eggs as f32) * (BASE_LOOSE_EGG_PRICE as f32) * mult) as u32;
        let golden_pay = ((self.golden_eggs as f32) * (BASE_GOLDEN_EGG_PRICE as f32) * mult) as u32;
        let total = cartons_pay
            .saturating_add(loose_pay)
            .saturating_add(golden_pay);
        SaleQuote {
            cartons: self.egg_cartons,
            loose_eggs: self.loose_eggs,
            golden_eggs: self.golden_eggs,
            total_payout: total,
        }
    }

    /// Clears collected eggs/cartons/Golden Eggs and records lifetime earnings.
    pub fn sell_all_eggs(&mut self, market: MarketDay) -> SaleQuote {
        let quote = self.quote_sale(market);
        if !quote.has_items() {
            return quote;
        }
        self.egg_cartons = 0;
        self.loose_eggs = 0;
        self.golden_eggs = 0;
        self.total_cartons_sold = self.total_cartons_sold.saturating_add(u64::from(quote.cartons));
        self.total_golden_sold = self.total_golden_sold.saturating_add(u64::from(quote.golden_eggs));
        self.lifetime_earnings = self.lifetime_earnings.saturating_add(u64::from(quote.total_payout));
        quote
    }

    /// Advances the cozy farm simulation by `dt_secs` real seconds.
    pub fn tick(&mut self, dt_secs: f32, egg_speed: f32) -> TickEvents {
        let mut events = TickEvents::default();
        if self.coop.is_none() || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return events;
        }
        let dt = dt_secs.min(10.0);
        let speed = if egg_speed.is_finite() {
            egg_speed.clamp(0.25, 10.0)
        } else {
            1.0
        };

        let bird_count = self.birds.len() as f32;
        let has_rooster = self.has_rooster();
        let morale_mult = 1.0 + self.flock_morale_bonus();

        // Gentle trough consumption scaled by flock size (takes ~15-25 min to run dry for 4 birds).
        if bird_count > 0.0 {
            let feed_drain = dt * (0.018 + 0.005 * bird_count);
            let water_drain = dt * (0.022 + 0.006 * bird_count);
            self.feed_level = (self.feed_level - feed_drain).clamp(0.0, 100.0);
            self.water_level = (self.water_level - water_drain).clamp(0.0, 100.0);
        }

        let trough_ok = self.feed_level > 5.0 && self.water_level > 5.0;

        // Advance each bird's hunger, happiness, and egg-laying cycle.
        let mut pending_lays: Vec<(usize, Breed, f32)> = Vec::new();
        for (idx, bird) in self.birds.iter_mut().enumerate() {
            if trough_ok {
                // Eating from the trough keeps birds content & happy.
                bird.hunger = (bird.hunger + dt * 0.25).clamp(0.0, 100.0);
                bird.happiness = (bird.happiness + dt * 0.14).clamp(0.0, 100.0);
            } else {
                // Trough is empty: birds get peckish and slow down, but NEVER suffer harm.
                bird.hunger = (bird.hunger - dt * 0.18).clamp(10.0, 100.0);
                bird.happiness = (bird.happiness - dt * 0.12).clamp(20.0, 100.0);
            }

            let base_rate = bird.breed.lay_rate();
            if base_rate <= 0.0 {
                continue;
            }
            if self.uncollected_eggs + self.uncollected_golden >= MAX_NEST_EGGS {
                continue;
            }

            let hunger_factor = 0.25 + 0.75 * (bird.hunger / 100.0);
            let happy_factor = 0.40 + 0.60 * (bird.happiness / 100.0);
            let progress_delta =
                (dt / BASE_LAY_CYCLE_SECS) * base_rate * hunger_factor * happy_factor * morale_mult * speed;
            bird.lay_progress += progress_delta;
            if bird.lay_progress >= 1.0 {
                bird.lay_progress -= 1.0;
                if bird.lay_progress > 0.99 {
                    bird.lay_progress = 0.0;
                }
                bird.eggs_laid = bird.eggs_laid.saturating_add(1);
                pending_lays.push((idx, bird.breed, bird.happiness));
            }
        }

        for (_idx, breed, happiness) in pending_lays {
            if self.uncollected_eggs + self.uncollected_golden >= MAX_NEST_EGGS {
                break;
            }
            let golden_odds = effective_golden_chance(breed, happiness);
            let roll = self.next_rand_f32();
            if roll < golden_odds {
                self.uncollected_golden = self.uncollected_golden.saturating_add(1);
                events.golden_laid += 1;
            } else {
                self.uncollected_eggs = self.uncollected_eggs.saturating_add(1);
                events.eggs_laid += 1;
            }

            // Fertilized hatching egg chance when a rooster is in the flock and a hen lays.
            if has_rooster && breed.is_chicken() && self.fertilized_eggs < MAX_FERTILIZED_EGGS {
                if self.next_rand_f32() < 0.35 {
                    self.fertilized_eggs += 1;
                    events.fertilized_laid += 1;
                }
            }
        }

        // Advance active chick incubation.
        if let Some(mut inc) = self.incubation.clone() {
            inc.remaining_secs -= dt * speed;
            if inc.remaining_secs <= 0.0 {
                if self.birds.len() < MAX_FLOCK {
                    if let Ok(id) = self.add_bird(inc.breed, None) {
                        let name = self
                            .birds
                            .iter()
                            .find(|b| b.id == id)
                            .map(|b| b.name.clone())
                            .unwrap_or_else(|| "Chick".to_string());
                        events.hatched = Some((id, name, inc.breed));
                    }
                    self.incubation = None;
                } else {
                    // Hold at 0.0 until a spot opens up.
                    inc.remaining_secs = 0.0;
                    self.incubation = Some(inc);
                }
            } else {
                self.incubation = Some(inc);
            }
        }

        events
    }

    /// Serializes the entire farm into clean human-readable TOML for `mods/viper-chicken-coop/farm.toml`.
    pub fn to_toml(&self) -> String {
        let mut out = String::from("# Leonida Chicken Coop persistent save (auto-saved)\nversion = 1\n\n");

        if let Some(c) = &self.coop {
            out.push_str("[coop]\n");
            out.push_str(&format!("x = {:.3}\n", c.x));
            out.push_str(&format!("y = {:.3}\n", c.y));
            out.push_str(&format!("z = {:.3}\n", c.z));
            out.push_str(&format!("label = \"{}\"\n\n", escape_toml_str(&c.label)));
        }

        out.push_str("[inventory]\n");
        out.push_str(&format!("feed_level = {:.2}\n", self.feed_level));
        out.push_str(&format!("water_level = {:.2}\n", self.water_level));
        out.push_str(&format!("uncollected_eggs = {}\n", self.uncollected_eggs));
        out.push_str(&format!("uncollected_golden = {}\n", self.uncollected_golden));
        out.push_str(&format!("loose_eggs = {}\n", self.loose_eggs));
        out.push_str(&format!("egg_cartons = {}\n", self.egg_cartons));
        out.push_str(&format!("golden_eggs = {}\n", self.golden_eggs));
        out.push_str(&format!("fertilized_eggs = {}\n\n", self.fertilized_eggs));

        out.push_str("[stats]\n");
        out.push_str(&format!("next_bird_id = {}\n", self.next_bird_id));
        out.push_str(&format!("total_eggs_collected = {}\n", self.total_eggs_collected));
        out.push_str(&format!("total_cartons_sold = {}\n", self.total_cartons_sold));
        out.push_str(&format!("total_golden_sold = {}\n", self.total_golden_sold));
        out.push_str(&format!("lifetime_earnings = {}\n", self.lifetime_earnings));
        out.push_str(&format!("rng_state = {}\n\n", self.rng_state));

        if let Some(inc) = &self.incubation {
            out.push_str("[incubation]\n");
            out.push_str(&format!("remaining_secs = {:.2}\n", inc.remaining_secs.max(0.0)));
            out.push_str(&format!("breed = \"{}\"\n\n", inc.breed.key()));
        }

        for bird in &self.birds {
            out.push_str("[[bird]]\n");
            out.push_str(&format!("id = {}\n", bird.id));
            out.push_str(&format!("name = \"{}\"\n", escape_toml_str(&bird.name)));
            out.push_str(&format!("breed = \"{}\"\n", bird.breed.key()));
            out.push_str(&format!("happiness = {:.2}\n", bird.happiness));
            out.push_str(&format!("hunger = {:.2}\n", bird.hunger));
            out.push_str(&format!("lay_progress = {:.4}\n", bird.lay_progress));
            out.push_str(&format!("eggs_laid = {}\n\n", bird.eggs_laid));
        }

        out
    }

    /// Parses `farm.toml` cleanly, clamping out-of-range values and ignoring unknown fields.
    pub fn from_toml(text: &str) -> Self {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Sec {
            None,
            Coop,
            Inventory,
            Stats,
            Incubation,
            Bird,
        }

        let mut farm = FarmState::default();
        let mut sec = Sec::None;

        let mut coop_x: Option<f32> = None;
        let mut coop_y: Option<f32> = None;
        let mut coop_z: Option<f32> = None;
        let mut coop_label = String::from("Backyard Coop");

        let mut inc_secs: Option<f32> = None;
        let mut inc_breed: Option<Breed> = None;

        let mut cur_bird: Option<Bird> = None;

        let flush_bird = |cur: &mut Option<Bird>, birds: &mut Vec<Bird>| {
            if let Some(mut b) = cur.take() {
                if birds.len() < MAX_FLOCK {
                    b.happiness = b.happiness.clamp(0.0, 100.0);
                    b.hunger = b.hunger.clamp(0.0, 100.0);
                    b.lay_progress = b.lay_progress.clamp(0.0, 0.9999);
                    if b.name.is_empty() {
                        b.name = default_name_for(b.breed, b.id as usize).to_string();
                    }
                    birds.push(b);
                }
            }
        };

        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line == "[[bird]]" {
                flush_bird(&mut cur_bird, &mut farm.birds);
                sec = Sec::Bird;
                let fallback_id = (farm.birds.len() as u32) + 1;
                cur_bird = Some(Bird::new(fallback_id, "", Breed::LeghornHen));
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                flush_bird(&mut cur_bird, &mut farm.birds);
                sec = match line[1..line.len() - 1].trim() {
                    "coop" => Sec::Coop,
                    "inventory" => Sec::Inventory,
                    "stats" => Sec::Stats,
                    "incubation" => Sec::Incubation,
                    _ => Sec::None,
                };
                continue;
            }

            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();

            match sec {
                Sec::Coop => match key {
                    "x" => coop_x = val.parse::<f32>().ok().filter(|n| n.is_finite()),
                    "y" => coop_y = val.parse::<f32>().ok().filter(|n| n.is_finite()),
                    "z" => coop_z = val.parse::<f32>().ok().filter(|n| n.is_finite()),
                    "label" => {
                        let s = unescape_toml_str(val);
                        if !s.is_empty() {
                            coop_label = s;
                        }
                    }
                    _ => {}
                },
                Sec::Inventory => match key {
                    "feed_level" => {
                        if let Ok(n) = val.parse::<f32>() {
                            if n.is_finite() {
                                farm.feed_level = n.clamp(0.0, 100.0);
                            }
                        }
                    }
                    "water_level" => {
                        if let Ok(n) = val.parse::<f32>() {
                            if n.is_finite() {
                                farm.water_level = n.clamp(0.0, 100.0);
                            }
                        }
                    }
                    "uncollected_eggs" => {
                        if let Ok(n) = val.parse::<u32>() {
                            farm.uncollected_eggs = n.min(MAX_NEST_EGGS);
                        }
                    }
                    "uncollected_golden" => {
                        if let Ok(n) = val.parse::<u32>() {
                            farm.uncollected_golden = n.min(MAX_NEST_EGGS);
                        }
                    }
                    "loose_eggs" => {
                        if let Ok(n) = val.parse::<u32>() {
                            farm.loose_eggs = n;
                        }
                    }
                    "egg_cartons" => {
                        if let Ok(n) = val.parse::<u32>() {
                            farm.egg_cartons = n;
                        }
                    }
                    "golden_eggs" => {
                        if let Ok(n) = val.parse::<u32>() {
                            farm.golden_eggs = n;
                        }
                    }
                    "fertilized_eggs" => {
                        if let Ok(n) = val.parse::<u32>() {
                            farm.fertilized_eggs = n.min(MAX_FERTILIZED_EGGS);
                        }
                    }
                    _ => {}
                },
                Sec::Stats => match key {
                    "next_bird_id" => {
                        if let Ok(n) = val.parse::<u32>() {
                            farm.next_bird_id = n.max(1);
                        }
                    }
                    "total_eggs_collected" => {
                        if let Ok(n) = val.parse::<u64>() {
                            farm.total_eggs_collected = n;
                        }
                    }
                    "total_cartons_sold" => {
                        if let Ok(n) = val.parse::<u64>() {
                            farm.total_cartons_sold = n;
                        }
                    }
                    "total_golden_sold" => {
                        if let Ok(n) = val.parse::<u64>() {
                            farm.total_golden_sold = n;
                        }
                    }
                    "lifetime_earnings" => {
                        if let Ok(n) = val.parse::<u64>() {
                            farm.lifetime_earnings = n;
                        }
                    }
                    "rng_state" => {
                        if let Ok(n) = val.parse::<u64>() {
                            if n != 0 {
                                farm.rng_state = n;
                            }
                        }
                    }
                    _ => {}
                },
                Sec::Incubation => match key {
                    "remaining_secs" => {
                        inc_secs = val.parse::<f32>().ok().filter(|n| n.is_finite() && *n >= 0.0);
                    }
                    "breed" => {
                        inc_breed = Breed::from_key(&unescape_toml_str(val));
                    }
                    _ => {}
                },
                Sec::Bird => {
                    if let Some(b) = cur_bird.as_mut() {
                        match key {
                            "id" => {
                                if let Ok(n) = val.parse::<u32>() {
                                    b.id = n.max(1);
                                }
                            }
                            "name" => {
                                b.name = sanitize_name(&unescape_toml_str(val), "");
                            }
                            "breed" => {
                                if let Some(br) = Breed::from_key(&unescape_toml_str(val)) {
                                    b.breed = br;
                                }
                            }
                            "happiness" => {
                                if let Ok(n) = val.parse::<f32>() {
                                    if n.is_finite() {
                                        b.happiness = n.clamp(0.0, 100.0);
                                    }
                                }
                            }
                            "hunger" => {
                                if let Ok(n) = val.parse::<f32>() {
                                    if n.is_finite() {
                                        b.hunger = n.clamp(0.0, 100.0);
                                    }
                                }
                            }
                            "lay_progress" => {
                                if let Ok(n) = val.parse::<f32>() {
                                    if n.is_finite() {
                                        b.lay_progress = n.clamp(0.0, 0.9999);
                                    }
                                }
                            }
                            "eggs_laid" => {
                                if let Ok(n) = val.parse::<u32>() {
                                    b.eggs_laid = n;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Sec::None => {}
            }
        }

        flush_bird(&mut cur_bird, &mut farm.birds);

        if let (Some(x), Some(y), Some(z)) = (coop_x, coop_y, coop_z) {
            farm.coop = Some(CoopLocation {
                x,
                y,
                z,
                label: sanitize_name(&coop_label, "Backyard Coop"),
            });
        }

        if let (Some(secs), Some(breed)) = (inc_secs, inc_breed) {
            farm.incubation = Some(Incubation {
                remaining_secs: secs.min(BASE_INCUBATION_SECS * 2.0),
                breed,
            });
        }

        // Normalize loose_eggs >= 12 into cartons just in case user edited farm.toml manually.
        if farm.loose_eggs >= EGGS_PER_CARTON {
            farm.egg_cartons = farm.egg_cartons.saturating_add(farm.loose_eggs / EGGS_PER_CARTON);
            farm.loose_eggs %= EGGS_PER_CARTON;
        }

        let max_id = farm.birds.iter().map(|b| b.id).max().unwrap_or(0);
        if farm.next_bird_id <= max_id {
            farm.next_bird_id = max_id.saturating_add(1);
        }

        farm
    }
}

/// Computes the Golden Egg probability (`0.0..=1.0`) for a bird given its happiness.
pub fn effective_golden_chance(breed: Breed, happiness: f32) -> f32 {
    let base = breed.golden_chance();
    if base <= 0.0 {
        return 0.0;
    }
    let h = happiness.clamp(0.0, 100.0) / 100.0;
    // Happy hens get up to 1.0x their breed's Golden Egg odds; sad hens drop to 35% of base.
    (base * (0.35 + 0.65 * h)).clamp(0.0, 0.75)
}

/// Hysteresis check for streaming the coop flock in/out cleanly around the player.
pub fn should_stream_in(distance_m: f32, currently_spawned: bool) -> bool {
    if !distance_m.is_finite() {
        return false;
    }
    if currently_spawned {
        distance_m <= DESPAWN_RADIUS_M
    } else {
        distance_m <= SPAWN_RADIUS_M
    }
}

/// Horizontal distance between two 3D points (ignoring vertical elevation differences).
pub fn flat_distance(a: Vec3, b: Vec3) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    Vec3::new(dx, dy, 0.0).length()
}

/// Whether a bird has wandered beyond the soft coop-yard tether radius.
pub fn is_outside_tether(bird_pos: Vec3, coop_pos: Vec3, coop_radius: f32) -> bool {
    flat_distance(bird_pos, coop_pos) > coop_radius.max(4.0)
}

/// Whether a bird was pushed far outside the yard (e.g. by a car) and needs gentle teleport recall.
pub fn needs_hard_recall(bird_pos: Vec3, coop_pos: Vec3, coop_radius: f32) -> bool {
    flat_distance(bird_pos, coop_pos) > (coop_radius.max(4.0) * 2.2)
}

/// Golden-angle distributed spawn offset `(dx, dy)` comfortably inside the coop yard (`<= 0.65 * radius`).
pub fn compute_bird_spawn_offset(index: usize, count: usize, coop_radius: f32) -> (f32, f32) {
    let r_max = (coop_radius * 0.60).clamp(2.5, 16.0);
    let n = count.max(1) as f32;
    let frac = ((index as f32) + 0.5) / n;
    // sqrt-like spread using Vec3::length without requiring std::f32::sqrt
    let r = r_max * (0.35 + 0.65 * frac);
    let angle = (index as f32) * 2.399_963_2; // golden angle in radians
    let dir = viper_rt::math::forward(angle);
    (dir.x * r, dir.y * r)
}

/// Computes a safe inner-yard waypoint for natural wandering or soft tether recall.
pub fn yard_wander_point(coop_pos: Vec3, seed: u64, coop_radius: f32) -> Vec3 {
    let angle = ((seed & 0xFFFF) as f32 / 65535.0) * TAU;
    let dist_frac = 0.15 + (((seed >> 16) & 0xFFFF) as f32 / 65535.0) * 0.62;
    let r = coop_radius.max(4.0) * dist_frac;
    let dir = viper_rt::math::forward(angle);
    Vec3::new(coop_pos.x + dir.x * r, coop_pos.y + dir.y * r, coop_pos.z)
}

/// Computes hay-bale prop perimeter spots around the coop yard.
pub fn haybale_perimeter_spots(coop_pos: Vec3, coop_radius: f32) -> [(Vec3, f32); 3] {
    let r = (coop_radius * 0.45).clamp(3.0, 8.0);
    let angles = [0.4_f32, 2.5_f32, 4.6_f32];
    let mut out = [(coop_pos, 0.0); 3];
    for (i, &a) in angles.iter().enumerate() {
        let dir = viper_rt::math::forward(a);
        out[i] = (
            Vec3::new(coop_pos.x + dir.x * r, coop_pos.y + dir.y * r, coop_pos.z),
            a,
        );
    }
    out
}

pub fn sanitize_name(raw: &str, fallback: &str) -> String {
    let mut s = String::new();
    for ch in raw.trim().chars() {
        if ch.is_control() || ch == '"' || ch == '\\' {
            continue;
        }
        s.push(ch);
        if s.len() >= 32 {
            break;
        }
    }
    let trimmed = s.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn escape_toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' | '\r' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn unescape_toml_str(raw: &str) -> String {
    let trimmed = raw.trim();
    let inner = if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push(' '),
                Some(other) => out.push(other),
                None => break,
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farm_toml_round_trip_preserves_everything() {
        let mut farm = FarmState::default();
        farm.place_coop(Vec3::new(-2202.06, -5238.58, 3.5), "Keys Homestead Yard", true);
        farm.feed_level = 73.5;
        farm.water_level = 64.25;
        farm.uncollected_eggs = 7;
        farm.uncollected_golden = 2;
        farm.loose_eggs = 5;
        farm.egg_cartons = 3;
        farm.golden_eggs = 4;
        farm.fertilized_eggs = 2;
        farm.total_eggs_collected = 142;
        farm.total_cartons_sold = 11;
        farm.total_golden_sold = 3;
        farm.lifetime_earnings = 2480;
        farm.birds[0].eggs_laid = 19;
        farm.birds[0].happiness = 95.5;
        farm.birds[0].lay_progress = 0.625;
        farm.incubation = Some(Incubation {
            remaining_secs: 18.5,
            breed: Breed::CubalayaHen,
        });

        let toml = farm.to_toml();
        let loaded = FarmState::from_toml(&toml);

        assert_eq!(loaded.coop.as_ref().unwrap().label, "Keys Homestead Yard");
        assert!((loaded.coop.as_ref().unwrap().x - (-2202.06)).abs() < 0.01);
        assert_eq!(loaded.birds.len(), 4);
        assert_eq!(loaded.birds[0].name, "Henrietta");
        assert_eq!(loaded.birds[0].breed, Breed::LeghornHen);
        assert_eq!(loaded.birds[0].eggs_laid, 19);
        assert!((loaded.birds[0].happiness - 95.5).abs() < 0.05);
        assert!((loaded.birds[0].lay_progress - 0.625).abs() < 0.005);
        assert_eq!(loaded.uncollected_eggs, 7);
        assert_eq!(loaded.uncollected_golden, 2);
        assert_eq!(loaded.loose_eggs, 5);
        assert_eq!(loaded.egg_cartons, 3);
        assert_eq!(loaded.golden_eggs, 4);
        assert_eq!(loaded.fertilized_eggs, 2);
        assert_eq!(loaded.total_eggs_collected, 142);
        assert_eq!(loaded.total_cartons_sold, 11);
        assert_eq!(loaded.total_golden_sold, 3);
        assert_eq!(loaded.lifetime_earnings, 2480);
        let inc = loaded.incubation.unwrap();
        assert_eq!(inc.breed, Breed::CubalayaHen);
        assert!((inc.remaining_secs - 18.5).abs() < 0.1);
    }

    #[test]
    fn egg_collection_packs_12_egg_cartons_automatically() {
        let mut farm = FarmState::default();
        farm.uncollected_eggs = 29;
        farm.uncollected_golden = 2;

        let summary = farm.collect_eggs();
        assert_eq!(summary.fresh_collected, 29);
        assert_eq!(summary.golden_collected, 2);
        assert_eq!(summary.new_cartons_packed, 2);
        assert_eq!(summary.total_cartons, 2);
        assert_eq!(summary.loose_remainder, 5);
        assert_eq!(farm.uncollected_eggs, 0);
        assert_eq!(farm.uncollected_golden, 0);
        assert_eq!(farm.golden_eggs, 2);
        assert_eq!(farm.total_eggs_collected, 31);

        // Collect 7 more fresh eggs -> completes a 3rd carton cleanly with 0 remainder!
        farm.uncollected_eggs = 7;
        let s2 = farm.collect_eggs();
        assert_eq!(s2.new_cartons_packed, 1);
        assert_eq!(s2.total_cartons, 3);
        assert_eq!(s2.loose_remainder, 0);
    }

    #[test]
    fn golden_egg_odds_scale_with_breed_and_happiness() {
        let sad_leghorn = effective_golden_chance(Breed::LeghornHen, 0.0);
        let happy_leghorn = effective_golden_chance(Breed::LeghornHen, 100.0);
        let happy_cubalaya = effective_golden_chance(Breed::CubalayaHen, 100.0);
        let rooster = effective_golden_chance(Breed::LeghornRooster, 100.0);

        assert!(happy_leghorn > sad_leghorn);
        assert!(happy_cubalaya > happy_leghorn);
        assert_eq!(rooster, 0.0);
        assert!((happy_cubalaya - 0.20).abs() < 1e-6);
    }

    #[test]
    fn rooster_enables_fertilized_eggs_and_chick_hatching() {
        let mut farm = FarmState::default();
        farm.place_coop(Vec3::new(0.0, 0.0, 0.0), "Test Coop", false);
        farm.add_bird(Breed::LeghornHen, Some("Solo")).unwrap();

        // Without a rooster, incubating fails with a helpful message.
        assert!(farm.start_incubation().is_err());

        // Add a rooster -> morale bonus rises and hens produce fertilized eggs over time.
        farm.add_bird(Breed::CubalayaRooster, Some("Rico")).unwrap();
        assert!(farm.has_rooster());
        assert!((farm.flock_morale_bonus() - 0.15).abs() < 1e-6);

        for _ in 0..200 {
            farm.feed_level = 100.0;
            farm.water_level = 100.0;
            farm.tick(5.0, 2.0);
        }
        assert!(farm.fertilized_eggs > 0, "rooster + laying hen should yield fertilized eggs");
        assert!(farm.uncollected_total() > 0);

        // Start incubation and advance until chick hatches.
        let before = farm.birds.len();
        let chosen = farm.start_incubation().expect("incubation should start");
        assert!(chosen.is_chicken());
        let mut hatched_event = None;
        for _ in 0..30 {
            let ev = farm.tick(3.0, 1.0);
            if ev.hatched.is_some() {
                hatched_event = ev.hatched;
                break;
            }
        }
        assert!(hatched_event.is_some(), "chick should hatch after incubation");
        assert_eq!(farm.birds.len(), before + 1);
        assert!(farm.incubation.is_none());
    }

    #[test]
    fn market_pricing_rewards_cartons_golden_eggs_and_bonus_days() {
        let mut farm = FarmState::default();
        farm.egg_cartons = 2; // 2 * 135 = 270
        farm.loose_eggs = 5;  // 5 * 8 = 40
        farm.golden_eggs = 1; // 1 * 275 = 275

        let std_q = farm.quote_sale(MarketDay::Standard);
        assert_eq!(std_q.total_payout, 585);

        let bonus_q = farm.quote_sale(MarketDay::WeekendBrunch);
        assert!(bonus_q.total_payout > std_q.total_payout);

        let sold = farm.sell_all_eggs(MarketDay::LeonidaChefSpecial);
        assert_eq!(sold.cartons, 2);
        assert_eq!(sold.loose_eggs, 5);
        assert_eq!(sold.golden_eggs, 1);
        assert_eq!(farm.egg_cartons, 0);
        assert_eq!(farm.loose_eggs, 0);
        assert_eq!(farm.golden_eggs, 0);
        assert_eq!(farm.lifetime_earnings, u64::from(sold.total_payout));
        assert_eq!(farm.total_cartons_sold, 2);
        assert_eq!(farm.total_golden_sold, 1);
    }

    #[test]
    fn flock_cap_and_tether_and_streaming_hysteresis() {
        let mut farm = FarmState::default();
        for i in 0..MAX_FLOCK {
            assert!(farm.add_bird(Breed::LeghornHen, None).is_ok(), "bird {i}");
        }
        assert_eq!(farm.birds.len(), MAX_FLOCK);
        assert!(farm.add_bird(Breed::PekinDuck, None).is_err());

        // Hysteresis prevents rapid spawn/despawn thrashing at 120m..145m
        assert!(should_stream_in(119.0, false));
        assert!(!should_stream_in(125.0, false));
        assert!(should_stream_in(135.0, true));
        assert!(!should_stream_in(146.0, true));

        // Tether math
        let coop = Vec3::new(100.0, 200.0, 5.0);
        assert!(!is_outside_tether(Vec3::new(108.0, 200.0, 5.0), coop, 14.0));
        assert!(is_outside_tether(Vec3::new(116.0, 200.0, 5.0), coop, 14.0));
        assert!(!needs_hard_recall(Vec3::new(120.0, 200.0, 5.0), coop, 14.0));
        assert!(needs_hard_recall(Vec3::new(140.0, 200.0, 5.0), coop, 14.0));

        // All golden-angle spawn points remain safely inside coop radius
        for i in 0..MAX_FLOCK {
            let (dx, dy) = compute_bird_spawn_offset(i, MAX_FLOCK, 14.0);
            let p = Vec3::new(coop.x + dx, coop.y + dy, coop.z);
            assert!(!is_outside_tether(p, coop, 14.0));
        }

        // Wander points stay inside coop radius
        for seed in 1u64..64 {
            let wp = yard_wander_point(coop, seed.wrapping_mul(0x9E37_79B9_7F4A_7C15), 14.0);
            assert!(!is_outside_tether(wp, coop, 14.0));
        }
    }

    #[test]
    fn care_pet_rename_release_and_corrupt_toml_recovery() {
        let mut farm = FarmState::default();
        assert!(farm.place_coop(Vec3::new(10.0, 20.0, 3.0), "My \"Coop\"", true));
        assert_eq!(farm.birds.len(), 4);
        assert_eq!(farm.coop.as_ref().unwrap().label, "My Coop");

        // Drain feed/water and verify feed_and_water restores them + lifts happiness.
        farm.feed_level = 20.0;
        farm.water_level = 15.0;
        farm.birds[0].happiness = 40.0;
        farm.birds[0].hunger = 30.0;
        let care = farm.feed_and_water();
        assert!(care.was_low);
        assert_eq!(care.birds_fed, 4);
        assert!((farm.feed_level - 100.0).abs() < 1e-6);
        assert!((farm.water_level - 100.0).abs() < 1e-6);
        assert!((farm.birds[0].happiness - 58.0).abs() < 1e-6);
        assert!((farm.birds[0].hunger - 65.0).abs() < 1e-6);

        // Pet, rename, release
        let id = farm.birds[0].id;
        let (_, happy) = farm.pet_bird(id).unwrap();
        assert!((happy - 76.0).abs() < 1e-6);
        assert!(farm.rename_bird(id, "Lady Clucks"));
        assert_eq!(farm.birds[0].name, "Lady Clucks");
        assert!(!farm.rename_bird(id, "   "));
        let released = farm.release_bird(id).unwrap();
        assert_eq!(released.name, "Lady Clucks");
        assert_eq!(farm.birds.len(), 3);

        // Malformed/partial TOML normalizes loose eggs >= 12 into cartons and clamps bounds.
        let messy = r#"
[coop]
x = 12.5
y = -40.0
z = 5.0
label = "Keys Yard"

[inventory]
feed_level = 150.0
water_level = -5.0
loose_eggs = 26
egg_cartons = 1

[[bird]]
id = 9
name = "Sunny"
breed = "cubalaya_hen"
happiness = 999.0
hunger = -20.0
lay_progress = 5.0
"#;
        let recovered = FarmState::from_toml(messy);
        assert!((recovered.feed_level - 100.0).abs() < 1e-6);
        assert!((recovered.water_level - 0.0).abs() < 1e-6);
        assert_eq!(recovered.egg_cartons, 3);
        assert_eq!(recovered.loose_eggs, 2);
        assert_eq!(recovered.birds.len(), 1);
        assert_eq!(recovered.next_bird_id, 10);
        assert!((recovered.birds[0].happiness - 100.0).abs() < 1e-6);
        assert!((recovered.birds[0].hunger - 0.0).abs() < 1e-6);
        assert!(recovered.birds[0].lay_progress < 1.0);
    }

    #[test]
    fn market_calendar_and_haybale_spots_are_valid() {
        let mut saw_bonus = false;
        for wd in 0..7 {
            for day in 1..=28 {
                let m = MarketDay::for_calendar(wd, day);
                assert!(m.multiplier() >= 1.0 && m.multiplier() <= 1.6);
                if m.multiplier() > 1.0 {
                    saw_bonus = true;
                }
            }
        }
        assert!(saw_bonus);

        let coop = Vec3::new(-2202.0, -5238.0, 3.5);
        for (spot, heading) in haybale_perimeter_spots(coop, 14.0) {
            assert!(spot.is_finite() && heading.is_finite());
            assert!(!is_outside_tether(spot, coop, 14.0));
        }
    }
}
