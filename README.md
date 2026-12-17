# Leonida Chicken Coop

A cozy, zero-hook backyard chicken farming mod for GTA VI (`1.0.2.1`) built on the [VIper](https://viper-mods.com) `#![no_std]` Rust modding framework.

## Features

- **Place Your Coop Anywhere (Persistent)**: Set up your chicken coop at your current location or choose one of 4 scenic Leonida presets (Keys Homestead Yard, Leonida Country Farm, Grassrivers Clearing, Lake View Pasture). Your coop coordinates, flock roster, feed/water levels, eggs, cartons, Golden Eggs, and lifetime earnings persist automatically in `mods/viper-chicken-coop/farm.toml`.
- **Living Flock of up to 16 Birds**: Buy and raise 9 verified GTA VI bird breeds:
  - **Leghorn Hen** (`crb_chicken_leghorn_f_00`) — prolific white-egg layer
  - **Leghorn Rooster** (`crb_chicken_leghorn_m_00`) — boosts flock morale & enables fertilized hatching eggs
  - **Cubalaya Hen** (`crb_chicken_cubalaya_f_00`) — heritage Florida/Cuban breed with high Golden Egg odds
  - **Cubalaya Rooster** (`crb_chicken_cubalaya_m_00`) — protector rooster with strong flock morale boost
  - **Homestead Bonus Birds**: Pekin Duck, Mottled Duck, Canada Goose, Florida Wild Turkey Hen & Tom
- **Cozy Daily Care & 12-Egg Carton Loop**:
  - Walk up to your coop and press **E** (or **D-Pad Right** on controller) to feed, water, and collect fresh eggs.
  - Every 12 fresh eggs automatically pack into a **Dozen Egg Carton** for a bonus payout, alongside prized **Golden Eggs** from happy hens.
  - Keep a Rooster in your flock to gather fertilized eggs and incubate brand-new named chicks right into your coop.
  - Sell your harvest directly to the **Farmers Market** for player wallet cash, with rotating bonus market days.
- **Smart Yard Tethering & Protection**: Birds stream in cleanly within 120 m, despawn cleanly past 145 m, wander naturally inside your configurable coop yard radius (never into traffic), chatter with cozy speech bubbles, and stay safe with **Protect Flock (Invincible Birds)** enabled by default.
- **In-Game Mod Menu & Custom Launcher UI**: Open via VIper's auto-assigned Mod Menu hotkey (or `L3+R3` controller root menu) and customize hotkeys, egg production speed, yard radius, Sandbox/Free Mode, and toggles in `viper_chicken_coop.ui.html`.

## Build

```sh
rustup target add x86_64-pc-windows-msvc
cargo build --release --locked
```

Run host unit tests:

```sh
cargo test --target aarch64-apple-darwin
```
