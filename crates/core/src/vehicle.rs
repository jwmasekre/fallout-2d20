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

    #[test]
    fn dice_for_crashes_and_bumps() {
        assert_eq!((skid_dice(3), crash_dice(3)), (4, 10));
        assert_eq!(miles_per_fuel(2), (30, 36));
        let mut rng = Rng::new(7);
        let hits = (0..3000).filter(|_| bump(&mut rng, false).is_some()).count();
        assert!((800..1200).contains(&hits), "{hits}");
    }
}
