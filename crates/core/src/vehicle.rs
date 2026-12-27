//! Vehicles (5.1.0): what one is, driving it, hitting it, and what happens
//! to whoever is aboard. The rules are Royal Flush's (pp. 28-34), which
//! replace the Wanderer's Guide's (pp. 127-131) where the two differ.

use crate::combat::{resolve_hit, roll_combat_dice_detail, CRITICAL_DAMAGE};
use crate::dice::Rng;
use crate::rules::base_name;

/// One row of the hit location table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Place {
    pub name: String,
    /// The highest d20 that hits it; it starts after the one before.
    pub to: u32,
    pub physical: i64,
    pub energy: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Mounted {
    pub name: String,
    /// Combat dice.
    pub damage: i64,
    /// Ph / En
    pub dtype: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub effects: Vec<String>,
    pub rate: i64,
    /// C / M / L / X
    pub range: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub qualities: Vec<String>,
    /// The skill it's fired with, by name.
    pub skill: String,
    /// The hit location that disables it, if it has one of its own.
    #[cfg_attr(feature = "serde", serde(default))]
    pub place: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Vehicle {
    pub name: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub about: String,
    pub scale: i64,
    pub health: i64,
    /// Combat dice of cover for exposed passengers.
    pub cover: i64,
    /// Zones in a turn.
    pub speed: i64,
    pub mph: i64,
    pub passengers: i64,
    /// "+2 in power armor"
    #[cfg_attr(feature = "serde", serde(default))]
    pub passengers_note: String,
    /// Combat dice of damage when it rams.
    pub impact: i64,
    pub max_fuel: i64,
    pub places: Vec<Place>,
    pub qualities: Vec<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub weapons: Vec<Mounted>,
}

/// What an injury to a location does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Chassis,
    Engine,
    Weapon,
    /// Wheels, tracks, wings and rudders.
    Drive,
}

impl Part {
    pub fn of(place: &str) -> Part {
        let l = place.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| l.contains(w));
        if has(&["engine", "motor"]) {
            Part::Engine
        } else if has(&["weapon", "gun", "turret", "cannon"]) {
            Part::Weapon
        } else if has(&["wheel", "track", "tread", "wing", "rudder", "rotor", "tail"]) {
            Part::Drive
        } else {
            Part::Chassis
        }
    }

    pub fn effect(self) -> &'static str {
        match self {
            Part::Chassis => "attacks against the vehicle deal +2CD",
            Part::Engine => "loses 1 fuel at the start of each of its turns; may explode at 0 HP",
            Part::Weapon => "that weapon can't be used until it's repaired",
            Part::Drive => "+1 difficulty to pilot it, and 1 less Speed",
        }
    }
}

/// The qualities a vehicle can have (Cargo also has a number).
pub const QUALITIES: [&str; 12] = [
    "All-Terrain",
    "Cargo",
    "Cumbersome",
    "Enclosed",
    "Exposed",
    "Flying",
    "High-Performance",
    "High-Quality Engine",
    "Nuclear Powered",
    "Rugged",
    "Single-Seat",
    "Watercraft",
];

impl Vehicle {
    /// A plain car to start building from.
    pub fn blank() -> Vehicle {
        let place = |name: &str, to, dr| Place { name: name.into(), to, physical: dr, energy: dr };
        Vehicle {
            scale: 2,
            health: 28,
            cover: 2,
            speed: 2,
            mph: 50,
            passengers: 5,
            impact: 5,
            max_fuel: 8,
            places: vec![
                place("Chassis", 8, 3),
                place("Front Left Wheel", 10, 1),
                place("Front Right Wheel", 12, 1),
                place("Engine", 16, 3),
                place("Rear Left Wheel", 18, 1),
                place("Rear Right Wheel", 20, 1),
            ],
            qualities: vec!["Exposed".into()],
            ..Vehicle::default()
        }
    }

    pub fn has(&self, quality: &str) -> bool {
        self.qualities.iter().any(|q| base_name(q) == quality.to_lowercase())
    }

    /// Pounds it can carry besides passengers.
    pub fn cargo(&self) -> i64 {
        self.qualities.iter().filter(|q| base_name(q) == "cargo").filter_map(|q| q.split_whitespace().last()?.parse::<i64>().ok()).sum()
    }

    /// The lowest and highest d20 for each location.
    pub fn rows(&self) -> Vec<(u32, u32, &Place)> {
        let mut low = 1;
        self.places
            .iter()
            .map(|p| {
                let row = (low, p.to, p);
                low = p.to + 1;
                row
            })
            .collect()
    }

    pub fn place_at(&self, d20: u32) -> Option<&Place> {
        self.places.iter().find(|p| d20 <= p.to).or(self.places.last())
    }

    pub fn place(&self, name: &str) -> Option<&Place> {
        self.places.iter().find(|p| p.name == name)
    }

    /// "3 CD", "Enclosed", "none".
    pub fn cover_text(&self) -> String {
        if self.has("Enclosed") {
            "Enclosed".into()
        } else if self.cover > 0 {
            format!("{} CD", self.cover)
        } else {
            "none".into()
        }
    }

    /// Damage from one hit that injures it.
    pub fn critical_at(&self) -> i64 {
        CRITICAL_DAMAGE + self.scale
    }

    /// Why it can't be saved, if it can't.
    pub fn problem(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("it needs a name".into());
        }
        if self.places.is_empty() {
            return Some("it needs at least one hit location".into());
        }
        let mut last = 0;
        for (i, p) in self.places.iter().enumerate() {
            if p.name.trim().is_empty() {
                return Some(format!("hit location {} needs a name", i + 1));
            }
            if self.places[..i].iter().any(|o| o.name.trim() == p.name.trim()) {
                return Some(format!("there are two hit locations called {}", p.name.trim()));
            }
            if p.to <= last {
                return Some(format!("{} has no d20 numbers: raise it, or lower the one before", p.name.trim()));
            }
            last = p.to;
        }
        if last != 20 {
            return Some("the last hit location has to end at 20".into());
        }
        if self.weapons.iter().any(|w| w.name.trim().is_empty()) {
            return Some("a weapon needs a name".into());
        }
        if self.has("Enclosed") && self.has("Exposed") {
            return Some("it can't be both Enclosed and Exposed".into());
        }
        None
    }
}

/// A change made to a vehicle (5.2.0).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Mod {
    pub name: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub about: String,
    /// "+100 Cargo", "3 Speed", "Gain High-Performance"; anything else is a
    /// note (`Change::parse`).
    #[cfg_attr(feature = "serde", serde(default))]
    pub effects: Vec<String>,
    /// A gun it adds.
    #[cfg_attr(feature = "serde", serde(default))]
    pub weapon: Option<Mounted>,
    /// Caps to have it done; 0 when it isn't said.
    #[cfg_attr(feature = "serde", serde(default))]
    pub cost: i64,
}

/// The numbers a mod can change, as they're written.
pub const NUMBERS: [&str; 11] = ["Speed", "mph", "HP", "Cover", "Impact", "Passengers", "Fuel", "Cargo", "Scale", "Physical DR", "Energy DR"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// "+1 Speed", "-10 HP"
    Add(&'static str, i64),
    /// "3 Speed"
    Set(&'static str, i64),
    Gain(String),
    Lose(String),
    Note(String),
}

impl Change {
    pub fn parse(text: &str) -> Change {
        let t = text.trim();
        let word = |w: &str| t.get(..w.len()).filter(|s| s.eq_ignore_ascii_case(w)).map(|_| t[w.len()..].trim().to_string()).filter(|r| !r.is_empty());
        if let Some(q) = word("Gain ") {
            return Change::Gain(q);
        }
        if let Some(q) = word("Lose ") {
            return Change::Lose(q);
        }
        if let Some((n, what)) = t.split_once(' ') {
            let known = NUMBERS.into_iter().find(|k| k.eq_ignore_ascii_case(what.trim()));
            if let (Ok(value), Some(k)) = (n.trim_start_matches('+').parse::<i64>(), known) {
                return if n.starts_with(['+', '-']) { Change::Add(k, value) } else { Change::Set(k, value) };
            }
        }
        Change::Note(t.to_string())
    }
}

impl Mod {
    /// What it does that isn't a number or a quality.
    pub fn notes(&self) -> Vec<String> {
        self.effects.iter().filter_map(|e| if let Change::Note(n) = Change::parse(e) { Some(n) } else { None }).collect()
    }

    /// "+100 Cargo, Gain High-Performance, adds a Minigun"
    pub fn text(&self) -> String {
        let gun = self.weapon.iter().map(|w| format!("adds a gun: {}", w.name));
        self.effects.iter().cloned().chain(gun).collect::<Vec<_>>().join(", ")
    }
}

impl Vehicle {
    /// The vehicle with these on it.
    pub fn with(&self, mods: &[Mod]) -> Vehicle {
        let mut v = self.clone();
        for m in mods {
            for e in &m.effects {
                match Change::parse(e) {
                    Change::Add(k, n) => v.change(k, |x| x + n),
                    Change::Set(k, n) => v.change(k, |_| n),
                    Change::Gain(q) => v.gain(&q),
                    Change::Lose(q) => v.qualities.retain(|x| base_name(x) != base_name(&q)),
                    Change::Note(_) => {}
                }
            }
            v.weapons.extend(m.weapon.clone());
        }
        v
    }

    fn gain(&mut self, quality: &str) {
        let base = base_name(quality);
        // it can't be both
        let other = match base.as_str() {
            "enclosed" => "exposed",
            "exposed" => "enclosed",
            _ => "",
        };
        self.qualities.retain(|x| base_name(x) != base && base_name(x) != other);
        self.qualities.push(quality.to_string());
        self.qualities.sort();
    }

    fn change(&mut self, what: &str, f: impl Fn(i64) -> i64) {
        let f = |x: i64| f(x).max(0);
        match what {
            "Speed" => self.speed = f(self.speed),
            "mph" => self.mph = f(self.mph),
            "HP" => self.health = f(self.health).max(1),
            "Cover" => self.cover = f(self.cover),
            "Impact" => self.impact = f(self.impact),
            "Passengers" => self.passengers = f(self.passengers),
            "Fuel" => self.max_fuel = f(self.max_fuel),
            "Scale" => self.scale = f(self.scale),
            "Cargo" => {
                let n = f(self.cargo());
                self.qualities.retain(|q| base_name(q) != "cargo");
                if n > 0 {
                    self.gain(&format!("Cargo {n}"));
                }
            }
            "Physical DR" => self.places.iter_mut().for_each(|p| p.physical = f(p.physical)),
            "Energy DR" => self.places.iter_mut().for_each(|p| p.energy = f(p.energy)),
            _ => {}
        }
    }
}

/// Bottles of liquor that make 1 fuel.
pub const BOTTLES: i64 = 5;

/// Pounds a passenger's space holds instead.
pub const SEAT: i64 = 200;

/// A vehicle someone has, between fights (5.2.0).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Owned {
    /// As it came; `built` has the mods on.
    pub vehicle: Vehicle,
    #[cfg_attr(feature = "serde", serde(default))]
    pub mods: Vec<Mod>,
    pub health: i64,
    #[cfg_attr(feature = "serde", serde(default))]
    pub injuries: Vec<String>,
    /// Beyond repair.
    #[cfg_attr(feature = "serde", serde(default))]
    pub wrecked: bool,
    pub fuel: i64,
    /// Liquor in the tank that isn't 1 fuel yet.
    #[cfg_attr(feature = "serde", serde(default))]
    pub bottles: i64,
    /// Driven since the last point of fuel went.
    #[cfg_attr(feature = "serde", serde(default))]
    pub miles: i64,
    /// For the players.
    #[cfg_attr(feature = "serde", serde(default))]
    pub about: String,
    /// The GM's.
    #[cfg_attr(feature = "serde", serde(default))]
    pub notes: String,
}

/// How a trip goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trip {
    /// How far it gets.
    pub miles: i64,
    pub fuel: i64,
    /// Driven since the last point, afterwards.
    pub since: i64,
    pub minutes: i64,
    /// Miles on 1 fuel, this way.
    pub each: i64,
}

impl Owned {
    /// In working order with a full tank.
    pub fn new(vehicle: Vehicle) -> Owned {
        Owned { health: vehicle.health, fuel: vehicle.max_fuel, vehicle, ..Owned::default() }
    }

    pub fn built(&self) -> Vehicle {
        self.vehicle.with(&self.mods)
    }

    /// For its stat block, and for a fight.
    pub fn driven(&self) -> Driven {
        Driven { fuel: self.fuel, ..Driven::new(self.built()) }
    }

    /// Puts a mod on, or takes one off; more HP or a bigger tank doesn't
    /// come with damage or missing fuel.
    pub fn change_mods(&mut self, change: impl FnOnce(&mut Vec<Mod>)) {
        let before = self.built();
        change(&mut self.mods);
        let now = self.built();
        if self.health > 0 {
            self.health = (self.health + (now.health - before.health).max(0)).clamp(1, now.health);
        }
        self.fuel = self.fuel.clamp(0, now.max_fuel);
    }

    /// Miles on 1 fuel: a fifth less over difficult terrain, unless it's
    /// made for it.
    pub fn miles_each(&self, rough: bool) -> i64 {
        let v = self.built();
        let (standard, high) = miles_per_fuel(v.scale);
        let each = if v.has("High-Quality Engine") { high } else { standard };
        if rough && !v.has("All-Terrain") {
            each * 4 / 5
        } else {
            each
        }
    }

    /// How far it can still go.
    pub fn reach(&self, rough: bool) -> i64 {
        if self.driven().speed(self.health, &self.injuries) == 0 {
            return 0;
        }
        (self.fuel * self.miles_each(rough) - self.miles).max(0)
    }

    pub fn trip(&self, miles: i64, rough: bool) -> Trip {
        let each = self.miles_each(rough);
        let goes = miles.clamp(0, self.reach(rough));
        let total = self.miles + goes;
        let mph = self.built().mph.max(1);
        Trip { miles: goes, fuel: (total / each).min(self.fuel), since: total % each, minutes: (goes * 60 + mph / 2) / mph, each }
    }

    pub fn drive(&mut self, t: &Trip) {
        self.fuel = (self.fuel - t.fuel).max(0);
        self.miles = if self.fuel == 0 { 0 } else { t.since };
    }

    /// Fuel poured in, as far as it fits. How much went in.
    pub fn refuel(&mut self, points: i64) -> i64 {
        let n = points.clamp(0, (self.built().max_fuel - self.fuel).max(0));
        self.fuel += n;
        n
    }

    /// A bottle of liquor.
    pub fn pour(&mut self) {
        self.bottles += 1;
        if self.bottles >= BOTTLES {
            self.bottles -= BOTTLES;
            self.refuel(1);
        }
    }

    /// The INT + Repair difficulty to patch it up, or treat an injury.
    pub fn repair_difficulty(&self) -> i64 {
        let v = self.built();
        (2 + self.injuries.len() as i64 + i64::from(v.has("High-Performance")) - i64::from(v.has("Rugged"))).max(0)
    }

    pub fn heal(&mut self, points: i64) {
        self.health = (self.health + points).clamp(0, self.built().health);
    }

    /// (pounds it holds, passenger spaces that much takes up besides)
    pub fn load(&self, pounds: i64) -> (i64, i64) {
        let cargo = self.built().cargo();
        (cargo, ((pounds - cargo).max(0) + SEAT - 1) / SEAT)
    }
}

/// Someone in or on a vehicle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Aboard {
    /// The combatant.
    pub id: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub pilot: bool,
    /// The weapon they're on, by its place in the list.
    #[cfg_attr(feature = "serde", serde(default))]
    pub gun: Option<usize>,
    /// Riding in the cargo space.
    #[cfg_attr(feature = "serde", serde(default))]
    pub cargo: bool,
}

/// A vehicle in a fight: its own copy, and how it's doing. HP and injuries
/// are passed in, as they're kept with the combatant.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Driven {
    pub vehicle: Vehicle,
    pub fuel: i64,
    #[cfg_attr(feature = "serde", serde(default))]
    pub crew: Vec<Aboard>,
    /// Moving since the pilot's last turn (Defense 1).
    #[cfg_attr(feature = "serde", serde(default))]
    pub moving: bool,
    /// It has had this turn's movement action.
    #[cfg_attr(feature = "serde", serde(default))]
    pub acted: bool,
    /// Defensive Piloting worked: +1 Defense.
    #[cfg_attr(feature = "serde", serde(default))]
    pub defensive: bool,
    /// Driven hard: tests aboard are +1 difficulty.
    #[cfg_attr(feature = "serde", serde(default))]
    pub rough: bool,
    /// Spun around: the next movement is +1 difficulty.
    #[cfg_attr(feature = "serde", serde(default))]
    pub spun: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    pub stuck: bool,
    /// Nuclear, wrecked with its engine hit: may go off each round.
    #[cfg_attr(feature = "serde", serde(default))]
    pub melting: bool,
    /// The party's own vehicle this is, whose condition it shares.
    #[cfg_attr(feature = "serde", serde(default))]
    pub owned: Option<String>,
}

/// What a hit did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VehicleHit {
    pub damage: i64,
    pub health: i64,
    /// A new injury there (each location takes one).
    pub injured: bool,
    /// This hit took it to 0 HP.
    pub stopped: bool,
    /// Beyond repair: at 0 HP with more injuries than its Scale.
    pub destroyed: bool,
}

fn count(injuries: &[String], part: Part) -> i64 {
    injuries.iter().filter(|i| Part::of(i) == part).count() as i64
}

impl Driven {
    pub fn new(vehicle: Vehicle) -> Driven {
        Driven { fuel: vehicle.max_fuel, vehicle, ..Driven::default() }
    }

    pub fn aboard(&self, id: &str) -> Option<&Aboard> {
        self.crew.iter().find(|a| a.id == id)
    }

    pub fn pilot(&self) -> Option<&str> {
        self.crew.iter().find(|a| a.pilot).map(|a| a.id.as_str())
    }

    /// Puts someone aboard, or changes what they do: one pilot, and one
    /// gunner to a weapon.
    pub fn board(&mut self, who: Aboard) {
        for a in self.crew.iter_mut().filter(|a| a.id != who.id) {
            if who.pilot {
                a.pilot = false;
            }
            if who.gun.is_some() && a.gun == who.gun {
                a.gun = None;
            }
        }
        match self.crew.iter_mut().find(|a| a.id == who.id) {
            Some(a) => *a = who,
            None => self.crew.push(who),
        }
    }

    pub fn leave(&mut self, id: &str) {
        self.crew.retain(|a| a.id != id);
    }

    /// Zones in a turn, with injuries, fuel and HP counted.
    pub fn speed(&self, health: i64, injuries: &[String]) -> i64 {
        if health <= 0 || self.fuel <= 0 {
            return 0;
        }
        (self.vehicle.speed - count(injuries, Part::Drive)).max(0)
    }

    pub fn defense(&self) -> i64 {
        i64::from(self.moving) + i64::from(self.defensive)
    }

    /// What's added to the difficulty of the pilot's tests, and why.
    pub fn pilot_penalties(&self, injuries: &[String]) -> Vec<(i64, &'static str)> {
        let mut out = Vec::new();
        let hurt = count(injuries, Part::Drive);
        if hurt > 0 {
            out.push((hurt, "injuries"));
        }
        if self.vehicle.has("Cumbersome") {
            out.push((1, "Cumbersome"));
        }
        if self.spun {
            out.push((1, "spun around"));
        }
        if self.rough {
            out.push((1, "driven hard"));
        }
        if self.crew.iter().any(|a| a.pilot && a.gun.is_some()) && !self.vehicle.has("Single-Seat") {
            out.push((1, "also the gunner"));
        }
        out
    }

    /// The same for a gunner's attacks.
    pub fn gunner_penalties(&self, id: &str) -> Vec<(i64, &'static str)> {
        let mut out = Vec::new();
        if self.rough {
            out.push((1, "driven hard"));
        }
        if self.aboard(id).is_some_and(|a| a.pilot) && !self.vehicle.has("Single-Seat") {
            out.push((1, "also the pilot"));
        }
        out
    }

    /// Whether an injury has knocked a weapon out.
    pub fn weapon_out(&self, weapon: usize, injuries: &[String]) -> bool {
        self.vehicle.weapons.get(weapon).and_then(|w| w.place.as_ref()).is_some_and(|p| injuries.contains(p))
    }

    /// Damage from one hit, by type ("Ph", "En"; the rest does nothing).
    pub fn hit(&self, health: i64, injuries: &[String], place: &str, amount: i64, dtype: &str, piercing: i64) -> VehicleHit {
        let (dr, immune) = self.resistance(place, dtype);
        let damage = resolve_hit(amount, dr, immune, piercing).damage;
        let left = (health - damage).max(0);
        let stopped = health > 0 && left == 0;
        let critical = damage >= self.vehicle.critical_at() || stopped;
        let injured = critical && !injuries.iter().any(|i| i == place);
        let total = injuries.len() as i64 + i64::from(injured);
        VehicleHit { damage, health: left, injured, stopped, destroyed: left == 0 && total > self.vehicle.scale }
    }

    /// (damage resistance, immune) at a location.
    pub fn resistance(&self, place: &str, dtype: &str) -> (i64, bool) {
        let p = self.vehicle.place(place);
        match dtype {
            "Ph" => (p.map(|p| p.physical).unwrap_or(0), false),
            "En" => (p.map(|p| p.energy).unwrap_or(0), false),
            _ => (0, true),
        }
    }

    /// Combat dice when it goes up, and what they do.
    pub fn explosion(&self) -> (i64, &'static str) {
        if self.vehicle.has("Nuclear Powered") {
            (10 + self.vehicle.scale, "Breaking, Radioactive, Vicious")
        } else {
            (6, "")
        }
    }

    /// The pilot's turn comes round again: what lasted until then is over,
    /// and a hit engine leaks. True when it did.
    pub fn new_turn(&mut self, injuries: &[String]) -> bool {
        self.moving = false;
        self.acted = false;
        self.defensive = false;
        self.rough = false;
        let leaks = self.fuel > 0 && !self.vehicle.has("Nuclear Powered") && count(injuries, Part::Engine) > 0;
        if leaks {
            self.fuel -= 1;
        }
        leaks
    }

    /// Drives it. `ap` is what Focused Driving's test had left over; for
    /// Defensive Piloting, `passed` is whether its test worked.
    pub fn drive(&mut self, how: Drive, health: i64, injuries: &[String], ap: i64, passed: bool) -> i64 {
        let zones = how.zones(self.speed(health, injuries), if passed { ap } else { 0 });
        self.moving = how != Drive::Focused || passed;
        self.acted = true;
        self.spun = false;
        self.defensive = how == Drive::Defensive && passed;
        self.rough = matches!(how, Drive::Hasty | Drive::Focused);
        if how == Drive::Focused && !passed {
            return 0;
        }
        zones
    }
}

/// The pilot's movement actions; a vehicle takes one a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drive {
    Maneuver,
    Careful,
    Hasty,
    Defensive,
    Focused,
}

impl Drive {
    pub const ALL: [Drive; 5] = [Drive::Maneuver, Drive::Careful, Drive::Hasty, Drive::Defensive, Drive::Focused];

    pub fn name(self) -> &'static str {
        match self {
            Drive::Maneuver => "maneuver",
            Drive::Careful => "careful piloting",
            Drive::Hasty => "hasty piloting",
            Drive::Defensive => "defensive piloting",
            Drive::Focused => "focused driving",
        }
    }

    /// The rule it's in.
    pub fn rule(self) -> &'static str {
        match self {
            Drive::Maneuver => "v_maneuver",
            Drive::Careful => "v_careful",
            Drive::Hasty => "v_hasty",
            Drive::Defensive => "v_defensive",
            Drive::Focused => "v_focused",
        }
    }

    /// Zones it covers (0 for Maneuver: anywhere in Close range).
    pub fn zones(self, speed: i64, ap: i64) -> i64 {
        if speed <= 0 {
            return 0;
        }
        match self {
            Drive::Maneuver => 0,
            Drive::Careful => (speed + 1) / 2,
            Drive::Hasty => speed,
            Drive::Defensive => speed - 1,
            Drive::Focused => speed + ap.max(0),
        }
    }

    /// The base difficulty of its own AGI + Pilot test, if it has one.
    pub fn difficulty(self, scale: i64) -> Option<i64> {
        match self {
            Drive::Defensive => Some(scale),
            Drive::Focused => Some(1),
            _ => None,
        }
    }
}

/// What a failed terrain test can lead to; the GM picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutOfControl {
    JarringStop,
    Skid,
    Spin,
    Stuck,
    Plummet,
}

impl OutOfControl {
    pub const ALL: [OutOfControl; 5] = [OutOfControl::JarringStop, OutOfControl::Skid, OutOfControl::Spin, OutOfControl::Stuck, OutOfControl::Plummet];

    pub fn name(self) -> &'static str {
        match self {
            OutOfControl::JarringStop => "jarring stop",
            OutOfControl::Skid => "skid",
            OutOfControl::Spin => "spin",
            OutOfControl::Stuck => "stuck",
            OutOfControl::Plummet => "plummet",
        }
    }

    pub fn effect(self) -> &'static str {
        match self {
            OutOfControl::JarringStop => "stops at once; everyone aboard suffers 3CD Stun Physical damage",
            OutOfControl::Skid => "slides the way the GM says; hitting something solid deals the vehicle 1CD Piercing 1 Physical damage, +1CD for each zone it moved",
            OutOfControl::Spin => "stops, facing another way; its next movement is +1 difficulty, or needs a test",
            OutOfControl::Stuck => "stops, held in place until it's freed or the pilot passes AGI + Pilot, difficulty 2",
            OutOfControl::Plummet => "an aircraft drops three zones and goes one forward; if it hits the ground, it and everyone aboard suffer 4CD Piercing 2 Physical damage, +2CD for each zone it moved",
        }
    }
}

/// Combat dice in a skid that ends against something, or a crash.
pub fn skid_dice(zones: i64) -> i64 {
    1 + zones.max(0)
}

pub fn crash_dice(zones: i64) -> i64 {
    4 + 2 * zones.max(0)
}

/// More dice for whoever rides in the cargo space.
pub const CARGO_BUMP: i64 = 2;

/// What an injury to the vehicle does to someone aboard: usually nothing;
/// on an Effect, 4CD (6CD in the cargo space). (damage, stunned)
pub fn bump(rng: &mut Rng, in_cargo: bool) -> Option<(i64, bool)> {
    if roll_combat_dice_detail(rng, 1).1 == 0 {
        return None;
    }
    let (damage, effects) = roll_combat_dice_detail(rng, 4 + if in_cargo { CARGO_BUMP } else { 0 });
    Some((damage, effects > 0))
}

/// Miles on one point of fuel: (standard, high-quality engine).
pub fn miles_per_fuel(scale: i64) -> (i64, i64) {
    match scale.clamp(0, 5) {
        0 => (40, 48),
        1 => (35, 42),
        2 => (30, 36),
        3 => (25, 30),
        4 => (20, 24),
        _ => (15, 18),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car() -> Driven {
        Driven::new(Vehicle { name: "Car".into(), ..Vehicle::blank() })
    }

    fn hurt(places: &[&str]) -> Vec<String> {
        places.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn locations_and_their_numbers() {
        let v = car().vehicle;
        assert_eq!(v.problem(), None);
        assert_eq!(v.rows().iter().map(|(a, b, p)| (*a, *b, p.name.as_str())).nth(1), Some((9, 10, "Front Left Wheel")));
        assert_eq!(v.place_at(1).unwrap().name, "Chassis");
        assert_eq!(v.place_at(16).unwrap().name, "Engine");
        assert_eq!(v.place_at(20).unwrap().name, "Rear Right Wheel");
        assert_eq!([Part::of("Left Engine"), Part::of("Weapon (Nose Guns)"), Part::of("Right Wing"), Part::of("Rear Left Track"), Part::of("Hull")], [Part::Engine, Part::Weapon, Part::Drive, Part::Drive, Part::Chassis]);
    }

    #[test]
    fn what_stops_one_being_saved() {
        let mut v = car().vehicle;
        v.places[1].to = 8;
        assert!(v.problem().unwrap().contains("Front Left Wheel"));
        v.places[1].to = 10;
        v.places[5].to = 19;
        assert!(v.problem().unwrap().contains("20"));
        v.places[5].to = 20;
        v.qualities.push("Enclosed".into());
        assert!(v.problem().unwrap().contains("both"));
    }

    #[test]
    fn qualities_and_cargo() {
        let mut v = car().vehicle;
        v.qualities = vec!["Cargo 100".into(), "High-Performance".into()];
        assert_eq!(v.cargo(), 100);
        assert!(v.has("Cargo") && v.has("high-performance") && !v.has("Exposed"));
    }

    #[test]
    fn scale_makes_it_harder_to_injure() {
        let c = car();
        // scale 2: 7 after resistance
        let h = c.hit(28, &[], "Chassis", 9, "Ph", 0);
        assert_eq!((h.damage, h.health, h.injured), (6, 22, false));
        assert!(c.hit(28, &[], "Chassis", 10, "Ph", 0).injured);
        assert!(c.hit(28, &[], "Chassis", 9, "Ph", 1).injured);
        // each location is only injured once
        assert!(!c.hit(28, &hurt(&["Chassis"]), "Chassis", 20, "Ph", 0).injured);
        assert_eq!(c.hit(28, &[], "Chassis", 20, "Rad", 0).damage, 0);
        assert_eq!(c.hit(28, &[], "Chassis", 20, "Poi", 0).damage, 0);
    }

    #[test]
    fn at_zero_it_is_injured_and_may_be_done_for() {
        let c = car();
        let h = c.hit(2, &[], "Rear Left Wheel", 3, "Ph", 0);
        assert!(h.stopped && h.injured && !h.destroyed);
        let h = c.hit(2, &hurt(&["Chassis", "Engine"]), "Rear Left Wheel", 3, "Ph", 0);
        assert!(h.destroyed);
        // more hits on a wreck count too
        assert!(c.hit(0, &hurt(&["Chassis", "Engine"]), "Rear Left Wheel", 9, "Ph", 0).destroyed);
        assert!(!c.hit(0, &hurt(&["Chassis", "Engine"]), "Rear Left Wheel", 9, "Ph", 0).stopped);
    }

    #[test]
    fn driving() {
        let mut c = car();
        c.vehicle.speed = 3;
        assert_eq!(Drive::ALL.map(|d| d.zones(3, 2)), [0, 2, 3, 2, 5]);
        assert_eq!(c.defense(), 0);
        assert_eq!(c.drive(Drive::Hasty, 28, &[], 0, true), 3);
        assert_eq!((c.defense(), c.pilot_penalties(&[]).len()), (1, 1));
        c.new_turn(&[]);
        assert_eq!((c.defense(), c.rough), (0, false));
        assert_eq!(c.drive(Drive::Defensive, 28, &[], 0, true), 2);
        assert_eq!(c.defense(), 2);
        // failing doesn't stop it moving, but gives no Defense
        c.new_turn(&[]);
        assert_eq!((c.drive(Drive::Defensive, 28, &[], 0, false), c.defense()), (2, 1));
        assert_eq!(c.drive(Drive::Focused, 28, &[], 2, false), 0);
        // two wheels gone, then no fuel
        assert_eq!(c.speed(28, &hurt(&["Rear Left Wheel", "Rear Right Wheel", "Chassis"])), 1);
        c.fuel = 0;
        assert_eq!(c.speed(28, &[]), 0);
        assert_eq!(Drive::Defensive.zones(0, 0), 0);
    }

    #[test]
    fn a_hit_engine_leaks() {
        let mut c = car();
        assert!(!c.new_turn(&hurt(&["Chassis"])));
        assert!(c.new_turn(&hurt(&["Engine"])));
        assert_eq!(c.fuel, 7);
        c.vehicle.qualities.push("Nuclear Powered".into());
        assert_eq!(c.explosion().0, 12);
        assert!(!c.new_turn(&hurt(&["Engine"])));
    }

    #[test]
    fn crew() {
        let mut c = car();
        c.vehicle.weapons = vec![Mounted { place: Some("Chassis".into()), ..Mounted::default() }];
        let who = |id: &str, pilot, gun| Aboard { id: id.into(), pilot, gun, cargo: false };
        c.board(who("a", true, None));
        c.board(who("b", false, Some(0)));
        assert_eq!((c.pilot(), c.pilot_penalties(&[]).len()), (Some("a"), 0));
        // b takes the wheel too, and a the gun
        c.board(who("b", true, Some(0)));
        assert_eq!((c.pilot(), c.crew.len()), (Some("b"), 2));
        assert_eq!((c.pilot_penalties(&[]).len(), c.gunner_penalties("b").len()), (1, 1));
        c.vehicle.qualities.push("Single-Seat".into());
        assert_eq!((c.pilot_penalties(&[]).len(), c.gunner_penalties("b").len()), (0, 0));
        c.board(who("a", false, Some(0)));
        assert_eq!(c.aboard("b").unwrap().gun, None);
        c.leave("b");
        assert_eq!(c.pilot(), None);
        assert!(c.weapon_out(0, &hurt(&["Chassis"])) && !c.weapon_out(0, &[]));
    }

    fn a_mod(effects: &[&str]) -> Mod {
        Mod { name: "m".into(), effects: effects.iter().map(|e| e.to_string()).collect(), ..Mod::default() }
    }

    #[test]
    fn mods_change_it() {
        assert_eq!(Change::parse("+100 Cargo"), Change::Add("Cargo", 100));
        assert_eq!(Change::parse("-1 speed"), Change::Add("Speed", -1));
        assert_eq!(Change::parse("90 mph"), Change::Set("mph", 90));
        assert_eq!(Change::parse("gain High-Performance"), Change::Gain("High-Performance".into()));
        assert_eq!(Change::parse("+1 to being cool"), Change::Note("+1 to being cool".into()));
        assert_eq!(Change::parse("Gain "), Change::Note("Gain".into()));
        let v = Vehicle { qualities: vec!["Cargo 200".into(), "Exposed".into()], ..Vehicle::blank() };
        let gun = Mod { weapon: Some(Mounted { name: "Minigun".into(), ..Mounted::default() }), ..a_mod(&["Gain Enclosed", "+2 Energy DR", "honks"]) };
        let w = v.with(&[a_mod(&["+100 Cargo", "3 Speed", "-99 Cover"]), gun.clone()]);
        assert_eq!((w.cargo(), w.speed, w.cover, w.weapons.len()), (300, 3, 0, 1));
        assert!(w.has("Enclosed") && !w.has("Exposed"));
        assert_eq!(w.places.iter().map(|p| p.energy).max(), Some(5));
        assert_eq!((gun.notes(), gun.text().ends_with("Minigun")), (vec!["honks".to_string()], true));
        // one that had no trunk
        assert_eq!(Vehicle::blank().with(&[a_mod(&["+100 Cargo"])]).cargo(), 100);
    }

    #[test]
    fn owning_one() {
        let mut o = Owned::new(Vehicle { name: "Car".into(), ..Vehicle::blank() });
        o.health = 20;
        o.change_mods(|m| m.push(a_mod(&["+10 HP"])));
        assert_eq!((o.health, o.built().health), (30, 38));
        o.change_mods(|m| m.clear());
        assert_eq!((o.health, o.built().health), (28, 28));
        assert_eq!(o.repair_difficulty(), 2);
        o.injuries = hurt(&["Chassis", "Engine"]);
        o.vehicle.qualities.push("Rugged".into());
        assert_eq!(o.repair_difficulty(), 3);
        o.heal(-99);
        assert_eq!((o.health, o.reach(false)), (0, 0));
        assert_eq!([o.load(0), o.load(200), o.load(201)], [(0, 0), (0, 1), (0, 2)]);
        o.vehicle.qualities.push("Cargo 100".into());
        assert_eq!([o.load(100), o.load(101)], [(100, 0), (100, 1)]);
    }

    #[test]
    fn trips_use_fuel() {
        // scale 2: 30 miles a point, 50 mph
        let mut o = Owned::new(Vehicle::blank());
        assert_eq!((o.reach(false), o.reach(true)), (240, 192));
        let t = o.trip(75, false);
        assert_eq!((t.miles, t.fuel, t.since, t.minutes), (75, 2, 15, 90));
        o.drive(&t);
        assert_eq!((o.fuel, o.miles, o.reach(false)), (6, 15, 165));
        // the rest of that point is already gone
        assert_eq!(o.trip(15, false).fuel, 1);
        let t = o.trip(500, false);
        assert_eq!((t.miles, t.fuel), (165, 6));
        o.drive(&t);
        assert_eq!((o.fuel, o.miles, o.reach(false)), (0, 0, 0));
        for _ in 0..6 {
            o.pour();
        }
        assert_eq!((o.fuel, o.bottles), (1, 1));
        assert_eq!((o.refuel(20), o.fuel), (7, 8));
        o.vehicle.qualities.push("All-Terrain".into());
        assert_eq!(o.miles_each(true), 30);
    }

    #[test]
    fn dice_for_crashes_and_bumps() {
        assert_eq!((skid_dice(3), crash_dice(3)), (4, 10));
        assert_eq!(miles_per_fuel(2), (30, 36));
        let mut rng = Rng::new(7);
        let hits = (0..3000).filter(|_| bump(&mut rng, false).is_some()).count();
        assert!((800..1200).contains(&hits), "{hits}");
    }
}
