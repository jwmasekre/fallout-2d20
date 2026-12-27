//! What the GM does with a settlement and its stockpile (Settler's Guide p.
//! 34-57), for the desktop app's page and the web's. The day itself is in
//! `fallout_core::settlement`.

use std::collections::{HashMap, HashSet};

use fallout_core::dice_pool::{d20s, Test};
use fallout_core::loot::LootTables;
use fallout_core::settlement::{object, DayEnd, Object, Project, Settlement, Trip, ACTIONS};
use fallout_core::store::{add_stock, Goods, Stock};
use fallout_core::Rng;

use crate::ItemDetails;

pub const FERTILIZER: &str = "Fertilizer";
pub const MATERIALS: [&str; 3] = ["common", "uncommon", "rare"];

/// "2 days"
pub fn plural(n: i32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

// ------------------------------------------------------------ the stockpile

/// Pounds in a stockpile or a trunk.
pub fn stock_weight(stock: &[Stock], weights: &ItemDetails) -> i64 {
    let of = |map: &HashMap<i64, i64>, id: i64| map.get(&id).copied().unwrap_or(0);
    let known: i64 = stock.iter().filter_map(|s| Some(s.material()?.tenths() * i64::from(s.quantity))).sum();
    let rest: i64 = stock
        .iter()
        .filter(|s| s.material().is_none())
        .map(|s| {
            let id = s.item.unwrap_or(-1);
            let each = match s.kind.as_str() {
                "weapons" => weights.weapons.get(&id).map(|w| w.weight).unwrap_or(0) + s.mods.iter().filter_map(|m| weights.mods.get(m)).map(|m| m.weight).sum::<i64>(),
                "apparel" => of(&weights.apparel_weight, id),
                "consumables" => of(&weights.consumable_weight, id),
                "gear" => of(&weights.gear_weight, id),
                "ammo" => of(&weights.ammo_weight, id),
                "robot_modules" => of(&weights.module_weight, id),
                "materials" => i64::from(fallout_core::JUNK_WEIGHT),
                _ => 0,
            };
            each * i64::from(s.quantity)
        })
        .sum();
    rest + (known + 9) / 10
}

/// 0 common, 1 uncommon, 2 rare
pub fn materials(slot: i64, quantity: u32) -> Stock {
    Stock { kind: "materials".into(), item: Some(slot), quantity, ..Default::default() }
}

pub fn material(stock: &[Stock], slot: i64) -> u32 {
    stock.iter().filter(|s| s.kind == "materials" && s.item == Some(slot)).map(|s| s.quantity).sum()
}

pub fn fertilizer(stock: &[Stock]) -> u32 {
    stock.iter().filter(|s| s.label == FERTILIZER).map(|s| s.quantity).sum()
}

/// Food, or drink, in the stockpile, the cheapest first and what's irradiated
/// last: (key, how many, irradiated).
pub fn edible(stock: &[Stock], goods: &Goods, irradiated: &HashSet<i64>, drink: bool) -> Vec<(String, u32, bool)> {
    let class = if drink { 3 } else { 2 };
    let mut list: Vec<(bool, i64, String, u32)> = stock
        .iter()
        .filter_map(|s| {
            let g = goods.of(s).filter(|g| g.kind == "consumables" && g.class == class)?;
            Some((drink && irradiated.contains(&g.id), g.cost, s.key(), s.quantity))
        })
        .collect();
    list.sort();
    list.into_iter().map(|(rads, _, key, n)| (key, n, rads)).collect()
}

/// Uses up two for 1 Food or Water today. Whether they were irradiated; `None`
/// when there aren't two.
pub fn use_up(s: &mut Settlement, stock: &mut Vec<Stock>, goods: &Goods, irradiated: &HashSet<i64>, drink: bool) -> Option<bool> {
    let list = edible(stock, goods, irradiated, drink);
    if list.iter().map(|x| x.1).sum::<u32>() < 2 {
        return None;
    }
    let (mut left, mut rads) = (2, false);
    for (key, _, bad) in list {
        for x in stock.iter_mut().filter(|x| x.key() == key) {
            let used = x.quantity.min(left);
            x.quantity -= used;
            left -= used;
            rads |= bad && used > 0;
        }
    }
    stock.retain(|x| x.quantity > 0);
    if drink {
        s.water_today += 1;
    } else {
        s.food_today += 1;
    }
    if rads {
        s.happiness = (s.happiness - 1).max(1);
    }
    Some(rads)
}

/// 1 fertilizer on six crops; whether there was any.
pub fn fertilize(s: &mut Settlement, stock: &mut Vec<Stock>) -> bool {
    let Some(x) = stock.iter_mut().find(|x| x.label == FERTILIZER && x.quantity > 0) else { return false };
    x.quantity -= 1;
    stock.retain(|x| x.quantity > 0);
    s.fertilized = (s.fertilized + 6).min(s.count("crop").max(0));
    true
}

// ------------------------------------------------------------------ the day

/// Ends the day, and puts what it brought in the stockpile.
pub fn end_day(s: &mut Settlement, stock: &mut Vec<Stock>, organizer: i32, loot: &LootTables, goods: &Goods, rng: &mut Rng) -> DayEnd {
    let end = s.end_day(organizer, rng);
    let mut new = vec![materials(0, end.common), materials(1, end.uncommon)];
    for _ in 0..end.forage {
        for d in loot.outcome("core_foraging", rng).drops {
            new.push(Stock { kind: d.row.kind.clone(), item: d.row.item, label: d.row.label.clone(), quantity: d.quantity.max(1), ..Default::default() });
        }
    }
    for (name, n) in [("Purified Water", end.purified_water), ("Brahmin Milk", end.milk)] {
        if let Some(g) = goods.list.iter().find(|g| g.kind == "consumables" && g.name == name) {
            new.push(Stock::of(g, n));
        }
    }
    new.push(Stock { kind: "text".into(), label: FERTILIZER.into(), quantity: end.fertilizer, ..Default::default() });
    new.into_iter().filter(|n| n.quantity > 0).for_each(|n| add_stock(stock, n));
    end
}

/// "build: guard post"
pub fn project_name(p: &Project) -> String {
    format!("build: {}", object(&p.object).map(|o| o.name.to_lowercase()).unwrap_or_default())
}

/// What a character does today, if anything.
pub fn doing(s: &Settlement, who: &str) -> Option<String> {
    let has = |list: &[String]| list.iter().any(|w| w == who);
    let job = s.jobs.iter().find(|j| has(&j.who)).and_then(|j| ACTIONS.iter().find(|a| a.key == j.action));
    job.map(|a| a.name.to_lowercase()).or_else(|| s.projects.iter().find(|p| has(&p.who)).map(project_name))
}

/// Gives a character an action, or a project by its place, instead of what they
/// did.
pub fn does(s: &mut Settlement, who: &str, action: Option<&str>, project: Option<usize>) {
    s.jobs.iter_mut().for_each(|j| j.who.retain(|w| w != who));
    s.projects.iter_mut().for_each(|p| p.who.retain(|w| w != who));
    if let Some(a) = action {
        s.job_mut(a).who.push(who.into());
    }
    if let Some(p) = project.and_then(|i| s.projects.get_mut(i)) {
        p.who.push(who.into());
    }
}

// ----------------------------------------------------------------- building

/// Something to build.
pub struct Plan<'a> {
    pub object: &'static Object,
    pub label: &'a str,
    pub count: i32,
    /// With Contractor: half the materials, and less happiness.
    pub half: bool,
}

impl Plan<'_> {
    /// Materials for each kind.
    pub fn cost(&self) -> [u32; 3] {
        self.object.materials.map(|m| {
            let m = m * self.count.max(1) as u32;
            if self.half && m > 0 { (m / 2).max(1) } else { m }
        })
    }

    /// Crops go in on one day, however many.
    pub fn days(&self) -> i32 {
        if self.object.key == "crop" { 1 } else { self.object.days as i32 * self.count.max(1) }
    }

    /// "4 common (has 2), 10 caps; 2 days of work", and whether materials are
    /// missing.
    pub fn needs(&self, stock: &[Stock]) -> (String, bool) {
        let (mut needs, mut short) = (Vec::new(), false);
        for (slot, n) in self.cost().into_iter().enumerate().filter(|(_, n)| *n > 0) {
            let have = material(stock, slot as i64);
            short |= have < n;
            needs.push(format!("{n} {} (has {have})", MATERIALS[slot]));
        }
        if !self.object.also.is_empty() {
            needs.push(self.object.also.to_string());
        }
        if self.object.caps > 0 {
            needs.push(format!("{} caps", self.object.caps));
        }
        (format!("{}; {} of work", needs.join(", "), plural(self.days(), "day")), short)
    }

    /// Begins it, with the materials there are; what to remember, if anything.
    pub fn begin(&self, s: &mut Settlement, stock: &mut Vec<Stock>, goods: &Goods) -> Option<String> {
        let o = self.object;
        if self.half {
            s.happiness = (s.happiness - 2).max(1);
        }
        let label = self.label.trim();
        s.projects.push(Project { object: o.key.into(), label: label.into(), count: self.count, days: self.days(), ..Default::default() });
        let mut cost = self.cost();
        let mut feed = if o.key == "garden_plot" { self.count.max(0) as u32 } else { 0 };
        let mut seeds = if o.key == "crop" { self.count.max(0) as u32 } else { 0 };
        let take = |x: &mut Stock, left: &mut u32| {
            let used = x.quantity.min(*left);
            x.quantity -= used;
            *left -= used;
        };
        for x in stock.iter_mut() {
            if x.kind == "materials" {
                if let Some(left) = x.item.and_then(|i| cost.get_mut(i as usize)) {
                    take(x, left);
                }
            } else if x.label == FERTILIZER {
                take(x, &mut feed);
            } else if seeds > 0 && goods.stock_name(x).to_lowercase() == label.to_lowercase() {
                take(x, &mut seeds);
            }
        }
        stock.retain(|x| x.quantity > 0);
        (o.caps > 0).then(|| format!("don't forget the {} caps it costs: someone has to pay them", o.caps * self.count as u32))
    }
}

/// "+4 beds, happiness -1"
pub fn effect(o: &Object) -> String {
    let mut out = Vec::new();
    for (n, name) in [(o.gives_rooms, "room"), (o.beds, "bed")] {
        if n > 0 {
            out.push(format!("+{}", plural(n, name)));
        }
    }
    for (n, name) in [(o.power, "Power"), (o.water, "Water"), (o.defense, "Defense")] {
        if n > 0 {
            out.push(format!("+{n} {name}"));
        }
    }
    if o.happiness != 0 {
        out.push(format!("happiness {:+}", o.happiness));
    }
    if o.income > 0 {
        out.push(format!("Income {} for every 5 people when minded", o.income));
    }
    if o.storage > 0 {
        out.push(format!("holds {} lbs", o.storage));
    }
    if o.uses_power > 0 {
        out.push(format!("uses {} Power", o.uses_power));
    }
    if o.takes_rooms > 0 {
        out.push("takes up a room".into());
    }
    if !o.note.is_empty() {
        out.push(o.note.into());
    }
    out.join(", ")
}

// -------------------------------------------------------------------- trade

/// Food and water to sell, Income to spend on each, and for how many days
/// someone's away with it (`None`: with a trader who's here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trading {
    pub food: i32,
    pub water: i32,
    pub for_food: i32,
    pub for_water: i32,
    pub away: Option<i32>,
}

impl Trading {
    pub fn make(&self, s: &mut Settlement, rng: &mut Rng) -> String {
        let Trading { food, water, for_food, for_water, .. } = *self;
        if let Some(days) = self.away {
            // what goes along is gone from today
            s.food_today -= food;
            s.water_today -= water;
            s.income -= for_food + for_water;
            s.trips.push(Trip { days, food, water, for_food, for_water, who: String::new() });
            return format!("someone sets off, back in {}", plural(days, "day"));
        }
        let got = s.sell(food, water, rng);
        let (f, w) = s.buy(for_food, for_water, rng);
        let mut parts = Vec::new();
        if food + water > 0 {
            parts.push(format!("{got} Income"));
        }
        if for_food > 0 {
            parts.push(format!("{f} Food"));
        }
        if for_water > 0 {
            parts.push(format!("{w} Water"));
        }
        format!("traded for {}", parts.join(", "))
    }
}

/// Asking for some of the Income in caps (p. 55): CHA + Barter.
pub fn cash_test(s: &Settlement, cha: i64, barter: i64, tagged: bool) -> Test {
    Test { target: (cha + barter).max(0) as u32, critical: if tagged { barter.max(1) as u32 } else { 1 }, complication: 20, difficulty: (6 - s.reputation).max(1) as u32 }
}

/// The caps for so much Income: 1d20 each, the reputation at least.
pub fn cash(s: &Settlement, income: i32, rng: &mut Rng) -> i64 {
    d20s(rng, income.max(0) as u32).iter().map(|d| i64::from((*d).max(s.reputation.max(0) as u32))).sum()
}

// ------------------------------------------------------------------- attack

/// The fight when they're attacked: its name, notes, and the turrets that
/// defend the place (the codex's name, what it's called here, how many).
pub fn attack(name: &str, s: &Settlement, organizer: i32) -> (String, String, Vec<(&'static str, &'static str, i64)>) {
    let turrets = [
        ("mg_turret", "Machine Gun Turret Mk I"),
        ("heavy_mg_turret", "Machine Gun Turret Mk V"),
        ("laser_turret", "Laser Turret (Wall Mount)"),
        ("heavy_laser_turret", "Machine Gun Turret Mk V"),
        ("shotgun_turret", "Shotgun Turret"),
    ];
    let t = s.today(organizer);
    let there = turrets.iter().map(|(key, npc)| (*npc, object(key).map_or(*npc, |o| o.name), i64::from(s.count(key)))).filter(|(.., n)| *n > 0);
    let notes = format!(
        "{name} is under attack: Defense {}, {}, {}. The turrets are the settlement's (don't count their XP); add whoever attacks.",
        t.defense,
        plural(s.people, "settler"),
        plural(t.posts, "guard post")
    );
    (format!("attack on {name}"), notes, there.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn building_takes_what_there_is() {
        let object = object("guard_post").unwrap();
        let plan = Plan { object, label: " the gate ", count: 2, half: false };
        let [common, ..] = plan.cost();
        assert!(common > 1);
        let (mut s, mut stock) = (Settlement::default(), vec![materials(0, common - 1), materials(2, 5)]);
        assert!(plan.needs(&stock).1);
        assert_eq!(plan.begin(&mut s, &mut stock, &Goods::default()), None);
        assert_eq!((material(&stock, 0), material(&stock, 2) + plan.cost()[2]), (0, 5));
        assert_eq!((s.projects[0].label.as_str(), s.projects[0].days), ("the gate", object.days as i32 * 2));
        // a character does one thing a day
        does(&mut s, "ann", Some("guard"), None);
        assert_eq!(doing(&s, "ann").as_deref(), Some("guard"));
        does(&mut s, "ann", None, Some(0));
        assert_eq!((doing(&s, "ann").as_deref(), s.job("guard").unwrap().who.len()), (Some("build: guard post"), 0));
        does(&mut s, "ann", None, None);
        assert_eq!(doing(&s, "ann"), None);
    }

    #[test]
    fn trading_and_cash() {
        let mut rng = Rng::new(7);
        let mut s = Settlement { income: 5, reputation: 4, ..Default::default() };
        let away = Trading { food: 2, water: 0, for_food: 3, for_water: 0, away: Some(3) };
        assert_eq!(away.make(&mut s, &mut rng), "someone sets off, back in 3 days");
        assert_eq!((s.income, s.food_today, s.trips.len()), (2, -2, 1));
        assert!((8..=40).contains(&cash(&s, 2, &mut rng)));
        assert_eq!(cash_test(&s, 6, 3, true), Test { target: 9, critical: 3, complication: 20, difficulty: 2 });
    }
}
