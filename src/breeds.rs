//! Verified GTA VI `1.0.2.1` bird breeds, coop presets, decorative props, and cozy name tables.

use viper::{Model, Vec3};

/// Optional decorative hay-bale prop (`prop_haybale_03`). Spawned around the coop yard
/// only when its model is already loaded in world memory; coop placement never fails without it.
pub const PROP_HAYBALE_03: u64 = 0x0368_3158_9045_C3C5;

/// Verified GTA VI `1.0.2.1` poultry & homestead bird breeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Breed {
    LeghornHen,
    LeghornRooster,
    CubalayaHen,
    CubalayaRooster,
    PekinDuck,
    MottledDuck,
    CanadaGoose,
    WildTurkeyHen,
    WildTurkeyTom,
}

/// Static characteristics of a [`Breed`].
#[derive(Clone, Copy, Debug)]
pub struct BreedInfo {
    pub key: &'static str,
    pub display_name: &'static str,
    pub short_name: &'static str,
    pub model_hash: u64,
    pub price: u32,
    /// Relative egg-laying speed (`0.0` for non-laying males/protectors).
    pub lay_rate: f32,
    /// Base probability (`0.0..=1.0`) that a laid egg is a prized Golden Egg at max happiness.
    pub golden_chance: f32,
    /// Flock morale laying bonus contributed while present (`0.0..=0.20`).
    pub morale_bonus: f32,
    /// Whether this bird is a chicken rooster capable of fertilizing hatching eggs.
    pub is_rooster: bool,
    pub description: &'static str,
}

pub const ALL_BREEDS: [Breed; 9] = [
    Breed::LeghornHen,
    Breed::LeghornRooster,
    Breed::CubalayaHen,
    Breed::CubalayaRooster,
    Breed::PekinDuck,
    Breed::MottledDuck,
    Breed::CanadaGoose,
    Breed::WildTurkeyHen,
    Breed::WildTurkeyTom,
];

impl Breed {
    pub const fn info(self) -> BreedInfo {
        match self {
            Breed::LeghornHen => BreedInfo {
                key: "leghorn_hen",
                display_name: "Leghorn Hen",
                short_name: "Leghorn",
                model_hash: 0xD4B6_BD55_42F3_59A2,
                price: 120,
                lay_rate: 1.25,
                golden_chance: 0.08,
                morale_bonus: 0.0,
                is_rooster: false,
                description: "Prolific white-egg layer (1.25x lay rate, 8% Golden Egg chance).",
            },
            Breed::LeghornRooster => BreedInfo {
                key: "leghorn_rooster",
                display_name: "Leghorn Rooster",
                short_name: "Leghorn Rooster",
                model_hash: 0x3851_359D_5123_190C,
                price: 180,
                lay_rate: 0.0,
                golden_chance: 0.0,
                morale_bonus: 0.12,
                is_rooster: true,
                description: "Boosts flock morale (+12% lay speed) & enables fertilized hatching eggs.",
            },
            Breed::CubalayaHen => BreedInfo {
                key: "cubalaya_hen",
                display_name: "Cubalaya Hen",
                short_name: "Cubalaya",
                model_hash: 0x389F_3B73_FB0A_0D87,
                price: 220,
                lay_rate: 1.0,
                golden_chance: 0.20,
                morale_bonus: 0.0,
                is_rooster: false,
                description: "Heritage Leonida/Cuban breed with high prized Golden Egg odds (20%).",
            },
            Breed::CubalayaRooster => BreedInfo {
                key: "cubalaya_rooster",
                display_name: "Cubalaya Rooster",
                short_name: "Cubalaya Rooster",
                model_hash: 0x502A_0DAC_6F98_6643,
                price: 260,
                lay_rate: 0.0,
                golden_chance: 0.0,
                morale_bonus: 0.15,
                is_rooster: true,
                description: "Handsome heritage protector (+15% lay speed) & enables fertilized eggs.",
            },
            Breed::PekinDuck => BreedInfo {
                key: "pekin_duck",
                display_name: "Pekin Duck",
                short_name: "Pekin Duck",
                model_hash: 0xF85D_A27F_7CF0_47AE,
                price: 200,
                lay_rate: 0.90,
                golden_chance: 0.12,
                morale_bonus: 0.0,
                is_rooster: false,
                description: "Cheerful white homestead duck (0.90x lay rate, 12% Golden Egg odds).",
            },
            Breed::MottledDuck => BreedInfo {
                key: "mottled_duck",
                display_name: "Mottled Duck",
                short_name: "Mottled Duck",
                model_hash: 0x13AB_F047_DDA0_7FBD,
                price: 210,
                lay_rate: 0.90,
                golden_chance: 0.14,
                morale_bonus: 0.0,
                is_rooster: false,
                description: "Native Leonida marsh duck (0.90x lay rate, 14% Golden Egg odds).",
            },
            Breed::CanadaGoose => BreedInfo {
                key: "canada_goose",
                display_name: "Canada Goose",
                short_name: "Goose",
                model_hash: 0x19C2_9F14_560B_5178,
                price: 280,
                lay_rate: 0.70,
                golden_chance: 0.16,
                morale_bonus: 0.08,
                is_rooster: false,
                description: "Feisty yard guardian (+8% morale, 0.70x lay rate, 16% Golden odds).",
            },
            Breed::WildTurkeyHen => BreedInfo {
                key: "wild_turkey_hen",
                display_name: "Florida Wild Turkey Hen",
                short_name: "Turkey Hen",
                model_hash: 0xB8D8_1A56_0224_38CD,
                price: 320,
                lay_rate: 0.80,
                golden_chance: 0.24,
                morale_bonus: 0.0,
                is_rooster: false,
                description: "Rare Leonida turkey hen with top Golden Egg odds (24%).",
            },
            Breed::WildTurkeyTom => BreedInfo {
                key: "wild_turkey_tom",
                display_name: "Florida Wild Turkey Tom",
                short_name: "Turkey Tom",
                model_hash: 0xA13F_54B1_AF59_0A18,
                price: 350,
                lay_rate: 0.0,
                golden_chance: 0.0,
                morale_bonus: 0.15,
                is_rooster: false,
                description: "Proud homestead gobbler boosting flock morale (+15% lay speed).",
            },
        }
    }

    pub const fn model(self) -> Model {
        Model::from_hash(self.info().model_hash)
    }

    pub const fn key(self) -> &'static str {
        self.info().key
    }

    pub const fn display_name(self) -> &'static str {
        self.info().display_name
    }

    pub const fn short_name(self) -> &'static str {
        self.info().short_name
    }

    pub const fn price(self) -> u32 {
        self.info().price
    }

    pub const fn lay_rate(self) -> f32 {
        self.info().lay_rate
    }

    pub const fn golden_chance(self) -> f32 {
        self.info().golden_chance
    }

    pub const fn morale_bonus(self) -> f32 {
        self.info().morale_bonus
    }

    pub const fn is_rooster(self) -> bool {
        self.info().is_rooster
    }

    pub const fn is_chicken(self) -> bool {
        matches!(
            self,
            Breed::LeghornHen
                | Breed::LeghornRooster
                | Breed::CubalayaHen
                | Breed::CubalayaRooster
        )
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "leghorn_hen" => Some(Breed::LeghornHen),
            "leghorn_rooster" => Some(Breed::LeghornRooster),
            "cubalaya_hen" => Some(Breed::CubalayaHen),
            "cubalaya_rooster" => Some(Breed::CubalayaRooster),
            "pekin_duck" => Some(Breed::PekinDuck),
            "mottled_duck" => Some(Breed::MottledDuck),
            "canada_goose" => Some(Breed::CanadaGoose),
            "wild_turkey_hen" => Some(Breed::WildTurkeyHen),
            "wild_turkey_tom" => Some(Breed::WildTurkeyTom),
            _ => None,
        }
    }

    /// Cozy chatter lines spoken in speech bubbles when happy or greeted.
    pub const fn chatter_lines(self) -> &'static [&'static str] {
        match self {
            Breed::LeghornHen | Breed::CubalayaHen => &[
                "Bawk bawk! *happy cluck*",
                "*pecks the yard happily*",
                "Cluck cluck! Got any corn?",
                "Buk-buk-bawk! Fresh nest!",
            ],
            Breed::LeghornRooster | Breed::CubalayaRooster => &[
                "Cock-a-doodle-doo!",
                "*fluffs feathers proudly*",
                "Bawk! Keeping the yard safe!",
                "*struts around the coop*",
            ],
            Breed::PekinDuck | Breed::MottledDuck => &[
                "Quack quack! *happy waddle*",
                "*splashes by the water trough*",
                "Quack! Looking for treats!",
            ],
            Breed::CanadaGoose => &[
                "Honk! *guards the coop*",
                "HONK honk! Nobody touches the eggs!",
                "*flaps wings proudly*",
            ],
            Breed::WildTurkeyHen | Breed::WildTurkeyTom => &[
                "Gobble gobble!",
                "*fans tail feathers*",
                "Putt-putt-gobble! Nice sunny day!",
            ],
        }
    }
}

/// Verified scenic outdoor GTA VI `1.0.2.1` presets for placing a chicken coop.
#[derive(Clone, Copy, Debug)]
pub struct CoopPreset {
    pub name: &'static str,
    pub region: &'static str,
    pub pos: [f32; 3],
    pub description: &'static str,
}

impl CoopPreset {
    pub const fn vec3(self) -> Vec3 {
        Vec3::new(self.pos[0], self.pos[1], self.pos[2])
    }
}

pub const COOP_PRESETS: [CoopPreset; 4] = [
    CoopPreset {
        name: "Keys Homestead Yard",
        region: "Key Lento / Leonida Keys",
        pos: [-2202.06, -5238.58, 3.50],
        description: "Breezy tropical backyard in the Leonida Keys near Watson Bay.",
    },
    CoopPreset {
        name: "Leonida Country Farm",
        region: "Leonida Hills / Winery",
        pos: [-3866.96, 5318.86, 56.51],
        description: "Rolling countryside hillside pasture overlooking Leonida Hills.",
    },
    CoopPreset {
        name: "Grassrivers Clearing",
        region: "Watson Bay West / Wetlands",
        pos: [-4582.70, -2945.79, 2.40],
        description: "Quiet marsh-edge homestead clearing great for hens & ducks.",
    },
    CoopPreset {
        name: "Lake View Pasture",
        region: "North Leonida Lakefront",
        pos: [-2019.21, 7045.94, 41.80],
        description: "Peaceful cabin yard by the northern Leonida lakeside.",
    },
];

pub const HEN_NAMES: &[&str] = &[
    "Henrietta",
    "Cluck Norris",
    "Biscuit",
    "Peaches",
    "Sunny",
    "Waffles",
    "Daisy",
    "Cinnamon",
    "Popcorn",
    "Maple",
    "Rosie",
    "Buttercup",
    "Nugget",
    "Pebbles",
    "Pickles",
    "Coco",
    "Tangerine",
    "Marigold",
];

pub const ROOSTER_NAMES: &[&str] = &[
    "Foghorn",
    "El Gallo",
    "Colonel",
    "Maverick",
    "Chanticleer",
    "Rico",
    "Duke",
    "Sarge",
    "Barnaby",
    "Captain",
];

pub const WATERFOWL_NAMES: &[&str] = &[
    "Puddles",
    "Quackers",
    "Mochi",
    "Waddles",
    "Splash",
    "Honks",
    "Noodle",
    "Pippin",
];

pub const TURKEY_NAMES: &[&str] = &[
    "Gobbles",
    "Tomahawk",
    "Autumn",
    "Chestnut",
    "Pecan",
    "Acorn",
];

pub fn default_name_for(breed: Breed, seed: usize) -> &'static str {
    let pool = match breed {
        Breed::LeghornRooster | Breed::CubalayaRooster => ROOSTER_NAMES,
        Breed::PekinDuck | Breed::MottledDuck | Breed::CanadaGoose => WATERFOWL_NAMES,
        Breed::WildTurkeyHen | Breed::WildTurkeyTom => TURKEY_NAMES,
        Breed::LeghornHen | Breed::CubalayaHen => HEN_NAMES,
    };
    pool[seed % pool.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_breeds_round_trip_keys_and_have_unique_models() {
        for (i, &b) in ALL_BREEDS.iter().enumerate() {
            assert_eq!(Breed::from_key(b.key()), Some(b));
            assert_ne!(b.model().hash(), 0);
            assert!(b.price() > 0);
            for &other in &ALL_BREEDS[i + 1..] {
                assert_ne!(b.key(), other.key());
                assert_ne!(b.model().hash(), other.model().hash());
            }
        }
        assert_eq!(Breed::from_key("unknown_bird"), None);
    }

    #[test]
    fn verified_gta_vi_model_hashes_match_catalog() {
        assert_eq!(Breed::LeghornHen.model().hash(), 0xD4B6_BD55_42F3_59A2);
        assert_eq!(Breed::LeghornRooster.model().hash(), 0x3851_359D_5123_190C);
        assert_eq!(Breed::CubalayaHen.model().hash(), 0x389F_3B73_FB0A_0D87);
        assert_eq!(Breed::CubalayaRooster.model().hash(), 0x502A_0DAC_6F98_6643);
        assert_eq!(Breed::PekinDuck.model().hash(), 0xF85D_A27F_7CF0_47AE);
        assert_eq!(Breed::MottledDuck.model().hash(), 0x13AB_F047_DDA0_7FBD);
        assert_eq!(Breed::CanadaGoose.model().hash(), 0x19C2_9F14_560B_5178);
        assert_eq!(Breed::WildTurkeyHen.model().hash(), 0xB8D8_1A56_0224_38CD);
        assert_eq!(Breed::WildTurkeyTom.model().hash(), 0xA13F_54B1_AF59_0A18);
    }
}
