//! Settlements (4.3.0): Settler's Guide p. 34-57. What can be built, what a
//! settlement makes in a day, who does what, and the end of the day.

use crate::dice_pool::{combat_dice, combat_total};
use crate::{Rng, Skill, SkillSet};

const LOCAL_LEADER: i64 = 108;
pub const COMMUNITY_ORGANIZER: i64 = 98;
pub const CONTRACTOR: i64 = 99;
const CAP_COLLECTOR: i64 = 17;
const MEDIC: i64 = 54;
const SCIENCE: i64 = 78;
const GUN_NUT: i64 = 37;
const BLACKSMITH: i64 = 13;
const ARMORER: i64 = 6;
const CHEMIST: i64 = 21;
const ROBOTICS: i64 = 77;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Structure,
    Room,
    Power,
    Defense,
    Resource,
    Store,
    Crafting,
}

impl Group {
    pub const ALL: [Group; 7] = [Group::Structure, Group::Room, Group::Power, Group::Defense, Group::Resource, Group::Store, Group::Crafting];

    pub fn name(self) -> &'static str {
        ["structures", "rooms", "power", "defense", "resources", "stores", "crafting"][self as usize]
    }
}

/// Something that can be built.
#[derive(Debug, Clone, Copy)]
pub struct Object {
    pub key: &'static str,
    pub name: &'static str,
    pub group: Group,
    /// Common, uncommon and rare materials.
    pub materials: [u32; 3],
    /// What else goes into it.
    pub also: &'static str,
    pub caps: u32,
    /// For one person.
    pub days: u32,
    /// All of these, any one within each: (perk, rank).
    pub perks: &'static [&'static [(i64, i32)]],
    pub skills: &'static [(Skill, i32)],
    pub page: i64,
    /// Rooms it gives, or takes up.
    pub gives_rooms: i32,
    pub takes_rooms: i32,
    pub beds: i32,
    pub happiness: i32,
    pub storage: i32,
    pub power: i32,
    pub uses_power: i32,
    pub water: i32,
    pub defense: i32,
    /// A store's Income rating.
    pub income: i32,
    pub note: &'static str,
}

const NONE: Object = Object {
    key: "",
    name: "",
    group: Group::Structure,
    materials: [0, 0, 0],
    also: "",
    caps: 0,
    days: 1,
    perks: &[],
    skills: &[],
    page: 0,
    gives_rooms: 0,
    takes_rooms: 0,
    beds: 0,
    happiness: 0,
    storage: 0,
    power: 0,
    uses_power: 0,
    water: 0,
    defense: 0,
    income: 0,
    note: "",
};
const ROOM: Object = Object { group: Group::Room, takes_rooms: 1, days: 6, skills: &[(Skill::Repair, 2)], page: 41, ..NONE };
const POWER: Object = Object { group: Group::Power, page: 42, ..NONE };
const DEFENSE: Object = Object { group: Group::Defense, page: 44, ..NONE };
const RESOURCE: Object = Object { group: Group::Resource, page: 46, ..NONE };
const STORE: Object = Object { group: Group::Store, takes_rooms: 1, materials: [8, 0, 0], page: 49, ..NONE };
const CRAFTING: Object = Object { group: Group::Crafting, page: 51, ..NONE };

pub const OBJECTS: &[Object] = &[
    Object { key: "small_shack", name: "Small shack", materials: [40, 0, 0], days: 4, skills: &[(Skill::Repair, 1)], page: 40, gives_rooms: 1, ..NONE },
    Object { key: "medium_shack", name: "Medium shack", materials: [50, 0, 0], days: 6, skills: &[(Skill::Repair, 2)], page: 40, gives_rooms: 2, note: "or another floor on a large one: Repair 1 higher for each floor up", ..NONE },
    Object { key: "large_shack", name: "Large shack", materials: [60, 0, 0], days: 8, skills: &[(Skill::Repair, 3)], page: 40, gives_rooms: 3, ..NONE },
    Object { key: "private_room", name: "Private room", materials: [25, 0, 0], days: 5, beds: 1, happiness: 1, storage: 100, ..ROOM },
    Object { key: "dormitory", name: "Dormitory", materials: [27, 0, 0], beds: 4, happiness: -1, ..ROOM },
    Object { key: "quarters", name: "Quarters", materials: [26, 0, 0], beds: 2, storage: 100, ..ROOM },
    Object { key: "lounge", name: "Lounge", materials: [28, 0, 0], days: 5, happiness: 2, ..ROOM },
    Object { key: "storage", name: "Storage", materials: [24, 0, 0], storage: 300, ..ROOM },
    Object { key: "office", name: "Office", materials: [26, 0, 0], happiness: 1, storage: 100, note: "one can be the mayor's (someone gets two actions a day), run a store (Income 1 higher) or handle trade (re-roll up to 3 CD)", ..ROOM },
    Object { key: "windmill", name: "Windmill", materials: [15, 16, 0], days: 4, skills: &[(Skill::Repair, 2)], power: 3, note: "outside", ..POWER },
    Object { key: "small_generator", name: "Small generator", materials: [7, 4, 0], days: 5, skills: &[(Skill::Science, 2)], power: 3, note: "two fit in a room", ..POWER },
    Object { key: "medium_generator", name: "Medium generator", materials: [11, 9, 0], days: 8, skills: &[(Skill::Science, 3)], power: 5, note: "noisy; takes up a room if it's inside", ..POWER },
    Object { key: "large_generator", name: "Large generator", materials: [4, 33, 3], days: 12, perks: &[&[(SCIENCE, 1)]], skills: &[(Skill::Science, 3)], power: 10, note: "noisy; outside", ..POWER },
    Object { key: "fusion_reactor", name: "Fusion reactor", materials: [2, 67, 20], days: 30, perks: &[&[(SCIENCE, 4)]], skills: &[(Skill::Science, 4)], power: 100, note: "outside", ..POWER },
    Object { key: "power_pylon", name: "Power pylon", materials: [12, 4, 0], skills: &[(Skill::Science, 2)], note: "brings power to what isn't in the generator's own building", ..POWER },
    Object { key: "lights", name: "Lights", materials: [2, 2, 0], skills: &[(Skill::Science, 2)], happiness: 1, note: "for a building that has power; they don't use any up", ..POWER },
    Object { key: "radio_beacon", name: "Radio beacon", materials: [14, 6, 4], days: 3, skills: &[(Skill::Science, 3)], uses_power: 1, note: "brings new people", ..POWER },
    Object { key: "guard_post", name: "Guard post", materials: [14, 0, 0], days: 2, skills: &[(Skill::Repair, 2)], note: "+1 Defense when a guard uses it, up to 3 each; 2 CD cover, and Initiative +2 on top", ..DEFENSE },
    Object { key: "siren", name: "Siren", materials: [10, 6, 0], days: 2, skills: &[(Skill::Science, 3)], uses_power: 1, note: "+1 Defense for each guard post; works as a pylon", ..DEFENSE },
    Object { key: "mg_turret", name: "Machine gun turret", materials: [8, 4, 1], days: 2, skills: &[(Skill::Repair, 3)], defense: 3, ..DEFENSE },
    Object { key: "heavy_mg_turret", name: "Heavy machine gun turret", materials: [10, 6, 2], days: 3, perks: &[&[(GUN_NUT, 1)]], skills: &[(Skill::Repair, 4)], defense: 4, ..DEFENSE },
    Object { key: "laser_turret", name: "Laser turret", materials: [5, 13, 9], days: 4, perks: &[&[(SCIENCE, 1)]], skills: &[(Skill::Science, 3)], uses_power: 1, defense: 4, ..DEFENSE },
    Object { key: "heavy_laser_turret", name: "Heavy laser turret", materials: [3, 14, 16], days: 4, perks: &[&[(SCIENCE, 3)]], skills: &[(Skill::Science, 4)], uses_power: 2, defense: 6, ..DEFENSE },
    Object { key: "shotgun_turret", name: "Shotgun turret", materials: [6, 17, 5], days: 4, perks: &[&[(GUN_NUT, 2)]], skills: &[(Skill::Repair, 4)], uses_power: 1, defense: 4, ..DEFENSE },
    Object { key: "spotlight", name: "Spotlight turret", materials: [6, 7, 1], days: 2, skills: &[(Skill::Science, 2)], uses_power: 1, defense: 1, ..DEFENSE },
    Object { key: "water_pump", name: "Water pump", materials: [5, 1, 0], days: 2, skills: &[(Skill::Repair, 2)], water: 3, note: "in loose dirt", ..RESOURCE },
    Object { key: "powered_pump", name: "Powered water pump", materials: [25, 12, 0], days: 3, skills: &[(Skill::Repair, 4)], uses_power: 4, water: 10, note: "in loose dirt", ..RESOURCE },
    Object { key: "purifier", name: "Water purifier", materials: [19, 4, 0], days: 4, skills: &[(Skill::Repair, 4)], uses_power: 2, water: 10, note: "in water", ..RESOURCE },
    Object { key: "industrial_purifier", name: "Industrial water purifier", materials: [36, 14, 0], days: 6, perks: &[&[(SCIENCE, 1)]], skills: &[(Skill::Science, 3)], uses_power: 5, water: 40, note: "in water", ..RESOURCE },
    Object { key: "garden_plot", name: "Garden plot", materials: [4, 0, 0], also: "1 fertilizer", skills: &[(Skill::Repair, 1)], note: "4 crops where the ground is no good", ..RESOURCE },
    Object { key: "crop", name: "Crop", also: "1 carrot, corn, gourd, melon, mutfruit, razorgrain or tato", skills: &[(Skill::Survival, 1)], note: "in loose dirt; every 3 use 1 Water. A day's work plants any number", ..RESOURCE },
    Object { key: "scavenging_station", name: "Scavenging station", materials: [8, 0, 0], skills: &[(Skill::Repair, 2)], note: "re-roll up to 3 CD when scavenging", ..RESOURCE },
    Object { key: "caravan_post", name: "Trade caravan post", materials: [5, 0, 0], skills: &[(Skill::Speech, 2)], page: 48, note: "a trader every seven days, and people can go out to trade", ..RESOURCE },
    Object { key: "feed_trough", name: "Brahmin feed trough", materials: [10, 0, 0], days: 2, skills: &[(Skill::Survival, 2)], page: 48, note: "for 2 brahmin", ..RESOURCE },
    Object { key: "trading_1", name: "Trading stand", caps: 300, perks: &[&[(LOCAL_LEADER, 2)]], skills: &[(Skill::Barter, 2)], happiness: 1, income: 1, ..STORE },
    Object { key: "trading_2", name: "Trading shop", caps: 600, days: 2, perks: &[&[(LOCAL_LEADER, 2)]], skills: &[(Skill::Barter, 3)], happiness: 2, income: 2, ..STORE },
    Object { key: "trading_3", name: "Trading emporium", caps: 1500, days: 3, perks: &[&[(LOCAL_LEADER, 2)], &[(CAP_COLLECTOR, 1)]], skills: &[(Skill::Barter, 4)], happiness: 3, income: 3, note: "+1 CD when scavenging", ..STORE },
    Object { key: "medical_1", name: "First aid station", caps: 300, perks: &[&[(LOCAL_LEADER, 2)]], skills: &[(Skill::Barter, 1), (Skill::Medicine, 2)], happiness: 1, income: 1, ..STORE },
    Object { key: "medical_2", name: "Clinic", caps: 600, days: 2, perks: &[&[(LOCAL_LEADER, 2)], &[(MEDIC, 1)]], skills: &[(Skill::Barter, 2), (Skill::Medicine, 3)], happiness: 2, income: 2, ..STORE },
    Object { key: "medical_3", name: "Surgery center", caps: 1500, days: 3, perks: &[&[(LOCAL_LEADER, 2)], &[(MEDIC, 1)], &[(CAP_COLLECTOR, 1)]], skills: &[(Skill::Barter, 3), (Skill::Medicine, 4)], happiness: 3, income: 3, note: "+1 CD when scavenging", ..STORE },
    Object { key: "armor_bench", name: "Armor workbench", materials: [3, 21, 0], days: 2, perks: &[&[(LOCAL_LEADER, 2)], &[(ARMORER, 1)]], skills: &[(Skill::Repair, 3)], ..CRAFTING },
    Object { key: "chem_station", name: "Chemistry station", materials: [14, 14, 0], days: 2, perks: &[&[(LOCAL_LEADER, 2)], &[(CHEMIST, 1)]], skills: &[(Skill::Science, 3)], ..CRAFTING },
    Object { key: "cooking_station", name: "Cooking station", materials: [8, 6, 0], perks: &[&[(LOCAL_LEADER, 2)]], skills: &[(Skill::Survival, 1)], ..CRAFTING },
    Object { key: "power_armor_station", name: "Power armor station", materials: [4, 32, 3], days: 3, perks: &[&[(LOCAL_LEADER, 2)], &[(ARMORER, 2)]], skills: &[(Skill::Science, 3)], ..CRAFTING },
    Object { key: "weapons_bench", name: "Weapons workbench", materials: [10, 14, 0], days: 2, perks: &[&[(LOCAL_LEADER, 2)], &[(BLACKSMITH, 1), (GUN_NUT, 1)]], skills: &[(Skill::Repair, 3)], ..CRAFTING },
    Object { key: "robot_bench", name: "Robot workbench", materials: [18, 36, 6], days: 4, perks: &[&[(LOCAL_LEADER, 2)], &[(ROBOTICS, 2)]], skills: &[(Skill::Repair, 2), (Skill::Science, 2)], ..CRAFTING },
];

pub fn object(key: &str) -> Option<&'static Object> {
    OBJECTS.iter().find(|o| o.key == key)
}

/// Specialties a trading store can have, as `StoreKind::key`; food and
/// drink makes people 1 happier still.
pub const SPECIALTIES: [&str; 5] = ["general", "armor", "weapons", "food", "clothing"];

/// Reputation ranks (p. 53).
pub const REPUTATION: [&str; 6] = ["hostile", "cautious", "neutral", "friendly", "trusting", "allied"];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Built {
    pub object: String,
    /// A store's specialty, what a crop is, or a name.
    pub label: String,
    pub count: i32,
    /// Switched off, or broken.
    pub off: bool,
    /// A store with an office of its own.
    pub office: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Project {
    pub object: String,
    pub label: String,
    pub count: i32,
    pub done: i32,
    pub days: i32,
    /// Workers today.
    pub people: i32,
    /// Characters helping, by id.
    pub who: Vec<String>,
}

/// Who does an action today.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Job {
    /// An `Action::key`.
    pub action: String,
    pub people: i32,
    pub who: Vec<String>,
}

impl Job {
    fn workers(&self) -> i32 {
        self.people + self.who.len() as i32
    }
}

/// Someone out trading.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Trip {
    pub days: i32,
    /// Taken along to sell.
    pub food: i32,
    pub water: i32,
    /// Income taken along to buy with.
    pub for_food: i32,
    pub for_water: i32,
    pub who: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Resident {
    pub name: String,
    pub about: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct LogEntry {
    pub day: i32,
    pub lines: Vec<String>,
}

/// What the place itself provides, or anything the GM adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Extra {
    pub food: i32,
    pub water: i32,
    pub power: i32,
    pub defense: i32,
    pub beds: i32,
    pub storage: i32,
    pub rooms: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct Settlement {
    pub leader: String,
    pub leader_cha: i32,
    /// On top of 10 and the leader's CHA.
    pub more_people: i32,
    pub people: i32,
    /// Characters and companions staying: they eat, drink and sleep too.
    pub guests: i32,
    pub brahmin: i32,
    pub happiness: i32,
    pub income: i32,
    pub reputation: i32,
    pub day: i32,
    pub extra: Extra,
    pub built: Vec<Built>,
    pub projects: Vec<Project>,
    pub jobs: Vec<Job>,
    pub trips: Vec<Trip>,
    /// Hunted yesterday, for today.
    pub hunted: i32,
    /// Bought: used up when there's too little.
    pub food_store: i32,
    pub water_store: i32,
    /// From the stockpile today, less what was sold.
    pub food_today: i32,
    pub water_today: i32,
    /// Crops with fertilizer.
    pub fertilized: i32,
    pub mayors_office: bool,
    pub trade_office: bool,
    /// Good tools: one person tends 12 crops.
    pub good_tools: bool,
    /// Everyone wants the place: always roll for an attack.
    pub coveted: bool,
    /// Days the radio beacon has been on.
    pub beacon: i32,
    /// Days until an attack; the GM's secret.
    pub attack_in: Option<i32>,
    /// Days left without a roll for one.
    pub calm: i32,
    pub residents: Vec<Resident>,
    /// For everyone.
    pub about: String,
    /// The GM's.
    pub notes: String,
    pub log: Vec<LogEntry>,
}

impl Default for Settlement {
    fn default() -> Settlement {
        Settlement {
            leader: String::new(),
            leader_cha: 5,
            more_people: 0,
            people: 0,
            guests: 0,
            brahmin: 0,
            happiness: 10,
            income: 0,
            reputation: 3,
            day: 1,
            extra: Extra::default(),
            built: Vec::new(),
            projects: Vec::new(),
            jobs: Vec::new(),
            trips: Vec::new(),
            hunted: 0,
            food_store: 0,
            water_store: 0,
            food_today: 0,
            water_today: 0,
            fertilized: 0,
            mayors_office: false,
            trade_office: false,
            good_tools: false,
            coveted: false,
            beacon: 0,
            attack_in: None,
            calm: 0,
            residents: Vec::new(),
            about: String::new(),
            notes: String::new(),
            log: Vec::new(),
        }
    }
}

/// Today's numbers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Today {
    /// With guests: who eats, drinks and sleeps here.
    pub people: i32,
    pub max_people: i32,
    pub food: i32,
    pub water: i32,
    /// Of those, from what was bought.
    pub food_bought: i32,
    pub water_bought: i32,
    pub power: i32,
    pub power_used: i32,
    pub defense: i32,
    pub beds: i32,
    pub storage: i32,
    pub rooms: i32,
    pub rooms_used: i32,
    pub crops: i32,
    pub posts: i32,
    /// Actions given out, and how many there are (without the characters').
    pub busy: i32,
    pub hands: i32,
    /// Built things without the power they need, by position.
    pub dark: Vec<usize>,
}

/// Something a person can do in a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action {
    pub key: &'static str,
    pub name: &'static str,
    pub what: &'static str,
}

pub const ACTIONS: [Action; 7] = [
    Action { key: "tend", name: "Tend crops", what: "look after up to 6 crops: +1 Food for every 2" },
    Action { key: "hunt", name: "Hunt and gather", what: "3 CD Food for tomorrow, and something foraged for each Effect" },
    Action { key: "guard", name: "Guard", what: "+1 Defense today, and +1 for each of up to 3 guard posts" },
    Action { key: "scavenge", name: "Scavenge", what: "3 CD common materials, and an uncommon one for each Effect" },
    Action { key: "build", name: "Build", what: "work a day on something under construction" },
    Action { key: "business", name: "Mind a store", what: "a store earns its Income for every 5 people" },
    Action { key: "caravan", name: "Trade caravan", what: "travel to a friendly settlement with goods, and come back with Income" },
];

/// Work to pick up once they're friends (Winter of Atom p. 40), with the
/// attribute it uses.
pub const TASKS: [(&str, &str, &str); 7] = [
    ("Construction work", "STR", "repair walls, fix machines, help put something up"),
    ("Town militia", "PER", "keep watch, or walk a patrol"),
    ("Courier", "END", "carry packages, letters and news around"),
    ("Merchant's assistant", "CHA", "work the counter, count the stock"),
    ("Science assistant", "INT", "help the local expert restock, or with an experiment"),
    ("Supply runner", "AGI", "brave the surroundings for supplies"),
    ("Gambler", "LCK", "there's always a game somewhere"),
];

/// What a day brings that goes in the stockpile, and what happened.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DayEnd {
    pub lines: Vec<String>,
    pub common: u32,
    pub uncommon: u32,
    /// Rolls on the foraging table.
    pub forage: u32,
    pub purified_water: u32,
    pub milk: u32,
    pub fertilizer: u32,
    pub attacked: bool,
}

/// Combat dice with this many of the blanks rolled again.
fn roll(rng: &mut Rng, count: i32, again: i32) -> (i32, i32) {
    let mut faces = combat_dice(rng, count.max(0) as u32);
    let mut left = again;
    for f in faces.iter_mut() {
        if left > 0 && (*f == 3 || *f == 4) {
            *f = combat_dice(rng, 1)[0];
            left -= 1;
        }
    }
    let (total, effects) = combat_total(&faces);
    (total as i32, effects as i32)
}

fn count(n: i32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl Settlement {
    pub fn count(&self, key: &str) -> i32 {
        self.built.iter().filter(|b| b.object == key && !b.off).map(|b| b.count).sum()
    }

    pub fn job(&self, action: &str) -> Option<&Job> {
        self.jobs.iter().find(|j| j.action == action)
    }

    /// The one for this action, made if it isn't there.
    pub fn job_mut(&mut self, action: &str) -> &mut Job {
        if let Some(i) = self.jobs.iter().position(|j| j.action == action) {
            return &mut self.jobs[i];
        }
        self.jobs.push(Job { action: action.into(), ..Default::default() });
        self.jobs.last_mut().expect("just added")
    }

    fn workers(&self, action: &str) -> i32 {
        self.job(action).map(Job::workers).unwrap_or(0)
    }

    pub fn stores(&self) -> i32 {
        self.built.iter().filter(|b| !b.off && object(&b.object).is_some_and(|o| o.group == Group::Store)).map(|b| b.count).sum()
    }

    /// Can someone do this here now?
    pub fn offers(&self, action: &str) -> bool {
        match action {
            "tend" => self.count("crop") + self.brahmin > 0,
            "build" => !self.projects.is_empty(),
            "business" => self.stores() > 0,
            "caravan" => self.count("caravan_post") > 0,
            _ => true,
        }
    }

    /// Today's numbers; `organizer` is the party's best rank of Community
    /// Organizer.
    pub fn today(&self, organizer: i32) -> Today {
        let mut t = Today {
            people: self.people + self.guests,
            max_people: 10 + self.leader_cha + self.more_people,
            power: self.extra.power,
            beds: self.extra.beds,
            storage: 300 + self.extra.storage,
            rooms: self.extra.rooms,
            defense: self.extra.defense,
            hands: self.people + i32::from(self.mayors_office && self.people > 0),
            ..Default::default()
        };
        for b in self.built.iter().filter(|b| !b.off) {
            let Some(o) = object(&b.object) else { continue };
            t.power += o.power * b.count;
            t.beds += o.beds * b.count;
            t.storage += o.storage * b.count;
            t.rooms += o.gives_rooms * b.count;
            t.rooms_used += o.takes_rooms * b.count;
        }
        let mut water = self.extra.water;
        let mut siren = false;
        for (i, b) in self.built.iter().enumerate().filter(|(_, b)| !b.off) {
            let Some(o) = object(&b.object) else { continue };
            // in the order they stand, until it runs out
            let on = if o.uses_power > 0 { b.count.min((t.power - t.power_used) / o.uses_power).max(0) } else { b.count };
            t.power_used += on * o.uses_power;
            if on < b.count {
                t.dark.push(i);
            }
            water += o.water * on;
            t.defense += o.defense * on;
            siren |= o.key == "siren" && on > 0;
        }
        t.crops = self.count("crop");
        let tending = self.workers("tend");
        let each = if self.good_tools { 12 } else { 6 };
        let mut left = t.crops + self.brahmin;
        let (mut tended, mut food) = (0, 0);
        for _ in 0..tending {
            let n = left.min(each);
            left -= n;
            tended += n;
            food += n / 2;
        }
        food += self.fertilized.min(t.crops).min(tended) / 2;
        food += self.extra.food + self.hunted + self.food_today;
        if tending > 0 || self.workers("hunt") > 0 {
            food += organizer;
        }
        water += self.water_today - t.crops / 3;
        t.posts = self.count("guard_post");
        let guards = self.workers("guard");
        t.defense += guards + t.posts.min(guards * 3) + if siren { t.posts } else { 0 };
        if guards > 0 {
            t.defense += organizer;
        }
        // what was bought makes up for what's missing
        t.food_bought = (t.people - food).clamp(0, self.food_store.max(0));
        t.water_bought = (t.people - water).clamp(0, self.water_store.max(0));
        t.food = (food + t.food_bought).max(0);
        t.water = (water + t.water_bought).max(0);
        t.busy = self.jobs.iter().map(|j| j.people).sum::<i32>() + self.projects.iter().map(|p| p.people).sum::<i32>() + self.trips.iter().filter(|x| x.who.is_empty()).count() as i32;
        t
    }

    /// Adds something built, and the happiness it brings.
    pub fn add_built(&mut self, key: &str, label: &str, n: i32) {
        self.happiness = (self.happiness + Self::cheer(key, label) * n).clamp(1, 20);
        let same = |b: &&mut Built| b.object == key && b.label == label && !b.off && !b.office;
        match self.built.iter_mut().find(same) {
            Some(b) => b.count += n,
            None => self.built.push(Built { object: key.into(), label: label.into(), count: n, ..Default::default() }),
        }
    }

    /// Takes one away, and the happiness it brought.
    pub fn remove_built(&mut self, i: usize) {
        let Some(b) = self.built.get_mut(i) else { return };
        b.count -= 1;
        let cheer = Self::cheer(&b.object.clone(), &b.label.clone());
        if self.built[i].count <= 0 {
            self.built.remove(i);
        }
        self.happiness = (self.happiness - cheer).clamp(1, 20);
    }

    /// The happiness one brings, once.
    pub fn cheer(key: &str, label: &str) -> i32 {
        let food = i32::from(label == "food" && key.starts_with("trading"));
        object(key).map(|o| o.happiness).unwrap_or(0) + food
    }

    /// Sells some of today's Food or Water: Income.
    pub fn sell(&mut self, food: i32, water: i32, rng: &mut Rng) -> i32 {
        self.food_today -= food;
        self.water_today -= water;
        self.sold(food, water, rng)
    }

    fn sold(&mut self, food: i32, water: i32, rng: &mut Rng) -> i32 {
        let again = if self.trade_office { 3 } else { 0 };
        let got = [food, water].into_iter().filter(|n| *n > 0).map(|n| 1 + roll(rng, n, again).0).sum();
        self.income += got;
        got
    }

    /// Spends Income on Food and Water to keep: what came of it.
    pub fn buy(&mut self, for_food: i32, for_water: i32, rng: &mut Rng) -> (i32, i32) {
        self.income -= for_food + for_water;
        self.bought(for_food, for_water, rng)
    }

    fn bought(&mut self, for_food: i32, for_water: i32, rng: &mut Rng) -> (i32, i32) {
        let again = if self.trade_office { 3 } else { 0 };
        let mut get = |n: i32| if n > 0 { roll(rng, n, again).0.max(1) } else { 0 };
        let got = (get(for_food), get(for_water));
        self.food_store += got.0;
        self.water_store += got.1;
        got
    }

    /// A trader from the caravan post is here today.
    pub fn trader_today(&self) -> bool {
        self.count("caravan_post") > 0 && self.day % 7 == 0
    }

    /// Everything the end of a day brings, in the book's order; the next
    /// day begins.
    pub fn end_day(&mut self, organizer: i32, rng: &mut Rng) -> DayEnd {
        let t = self.today(organizer);
        let mut end = DayEnd::default();
        let mut say = Vec::new();

        // what they need
        for (have, what) in [(t.beds, "beds"), (t.food, "food"), (t.water, "water"), (t.defense, "defense")] {
            if have < t.people {
                self.happiness -= 1;
                say.push(format!("not enough {what} ({have} for {}): happiness -1", t.people));
            }
        }
        self.food_store -= t.food_bought;
        self.water_store -= t.water_bought;

        // what they did
        let mut hunted = 0;
        let hunters = self.workers("hunt");
        if hunters > 0 {
            let (total, effects) = roll(rng, 2 + hunters + organizer, 0);
            hunted = total;
            end.forage += effects as u32;
            say.push(format!("hunting: {total} Food for tomorrow, {} foraged", count(effects, "thing")));
        }
        let scavengers = self.workers("scavenge");
        if scavengers > 0 {
            let more = self.count("trading_3") + self.count("medical_3");
            let (total, effects) = roll(rng, 2 + scavengers + organizer + more, 3 * self.count("scavenging_station"));
            end.common += total as u32;
            end.uncommon += effects as u32;
            say.push(format!("scavenging: {total} common and {effects} uncommon materials"));
        }
        for i in (0..self.projects.len()).rev() {
            let p = &mut self.projects[i];
            p.done += p.people + p.who.len() as i32;
            if p.done >= p.days {
                let p = self.projects.remove(i);
                let name = object(&p.object).map(|o| o.name.to_lowercase()).unwrap_or_default();
                let many = if p.count > 1 { format!(" x{}", p.count) } else { String::new() };
                say.push(format!("built: {name}{many}"));
                self.add_built(&p.object, &p.label, p.count.max(1));
            }
        }
        let made = t.food - t.food_bought - t.people;
        if made > 0 && self.workers("tend") + hunters > 0 {
            end.forage += made as u32;
            say.push(format!("{made} Food more than they need: that many foraged items"));
        }
        let spare = (t.water - t.water_bought - t.people) / 2;
        if spare > 0 {
            end.purified_water += spare as u32;
            say.push(format!("Water to spare: {spare} purified water"));
        }
        if self.brahmin > 0 {
            end.milk += self.brahmin as u32;
            end.fertilizer += roll(rng, 2 * self.brahmin, 0).0 as u32;
            say.push(format!("brahmin: {} milk, {} fertilizer", end.milk, end.fertilizer));
        }
        for mut trip in std::mem::take(&mut self.trips) {
            trip.days -= 1;
            if trip.days > 0 {
                self.trips.push(trip);
                continue;
            }
            let mut got = self.sold(trip.food, trip.water, rng);
            // other little trades: an Effect is an expense
            let faces = combat_dice(rng, 2);
            let little: i32 = faces.iter().map(|f| match f { 1 => 1, 2 => 2, 5 | 6 => -1, _ => 0 }).sum();
            self.income += little;
            got += little;
            let (food, water) = self.bought(trip.for_food, trip.for_water, rng);
            let mut text = format!("the caravan is back: {got} Income");
            if food + water > 0 {
                text.push_str(&format!(", {food} Food and {water} Water to keep"));
            }
            say.push(text);
        }

        // the end of the day
        let mut minded = self.workers("business");
        let mut stores: Vec<i32> = Vec::new();
        for b in self.built.iter().filter(|b| !b.off) {
            if let Some(o) = object(&b.object).filter(|o| o.group == Group::Store) {
                stores.extend(std::iter::repeat_n(o.income + i32::from(b.office), b.count as usize));
            }
        }
        stores.sort_unstable_by(|a, b| b.cmp(a));
        let mut earned = 0;
        for rating in stores {
            if minded > 0 {
                minded -= 1;
                earned += rating * (self.people / 5);
            }
        }
        if earned > 0 {
            self.income += earned;
            say.push(format!("the stores earn {earned} Income"));
        }
        match self.attack_in {
            Some(days) if days <= 1 => {
                end.attacked = true;
                self.attack_in = None;
                self.calm = 5;
                say.push("THE ATTACK COMES".into());
            }
            Some(days) => self.attack_in = Some(days - 1),
            None if self.calm > 0 => self.calm -= 1,
            None => {
                let dice = i32::from(t.food > t.people) + i32::from(t.water > t.people) + i32::from(self.coveted);
                let noisy = self.count("medium_generator") + self.count("large_generator");
                let highest = (0..dice).map(|_| rng.below(20) as i32 + 1).max().map(|d| d + noisy);
                if let Some(d) = highest.filter(|d| *d > t.defense) {
                    let days = roll(rng, 3, 0).0.max(1);
                    self.attack_in = Some(days);
                    say.push(format!("someone has an eye on the place ({d} against Defense {}): an attack in {}", t.defense, count(days, "day")));
                }
            }
        }
        if self.happiness < self.people {
            self.people -= 1;
            say.push("someone leaves for a better life elsewhere".into());
        }
        let beacon = self.built.iter().enumerate().any(|(i, b)| b.object == "radio_beacon" && !b.off && !t.dark.contains(&i));
        if beacon && self.people < t.max_people {
            self.beacon += 1;
            let over = self.beacon - self.people;
            if over > 0 && roll(rng, over, 0).1 > 0 {
                self.beacon = 0;
                self.people += 1;
                let mut text = String::from("the beacon brings a new settler tomorrow");
                if self.brahmin < 2 * self.count("feed_trough") && roll(rng, 1, 0).1 > 0 {
                    self.brahmin += 1;
                    text.push_str(", with a brahmin");
                }
                say.push(text);
            }
        }
        self.happiness = self.happiness.clamp(1, 20);
        self.food_today = 0;
        self.water_today = 0;
        self.hunted = hunted;
        self.log.insert(0, LogEntry { day: self.day, lines: say.clone() });
        self.log.truncate(30);
        self.day += 1;
        end.lines = say;
        end
    }

    /// A reputation test at a milestone (Winter of Atom p. 39): the change
    /// in rank, for successes counted by `reputation_successes`.
    pub fn reputation_change(successes: u32, good: u32, bad: u32) -> i32 {
        if successes > bad {
            1
        } else if bad > good {
            -1
        } else {
            0
        }
    }

    /// Dice at or under the rank count double.
    pub fn reputation_successes(dice: &[u32], target: u32, rank: u32) -> u32 {
        dice.iter().map(|d| if *d <= rank { 2 } else { u32::from(*d <= target) }).sum()
    }
}

/// What the party lacks to build it, given everyone's (perks, skill ranks):
/// the names of what's missing.
pub fn missing(o: &Object, people: &[(&[(i64, i32)], &SkillSet)], perk_name: impl Fn(i64) -> String) -> Vec<String> {
    let mut out = Vec::new();
    for any in o.perks {
        let have = people.iter().any(|(perks, _)| any.iter().any(|(id, rank)| perks.iter().any(|(p, r)| p == id && r >= rank)));
        if !have {
            out.push(any.iter().map(|(id, rank)| format!("{} {rank}", perk_name(*id))).collect::<Vec<_>>().join(" or "));
        }
    }
    for (skill, rank) in o.skills {
        if !people.iter().any(|(_, s)| s[*skill] >= *rank) {
            out.push(format!("{} {rank}", skill.name()));
        }
    }
    out
}

/// Places to begin with (p. 55-57).
pub struct Ruin {
    pub name: &'static str,
    pub page: i64,
    pub make: fn() -> Settlement,
}

pub const RUINS: [Ruin; 4] = [
    Ruin { name: "Old farmstead", page: 55, make: farmstead },
    Ruin { name: "Red Rocket truck stop", page: 56, make: red_rocket },
    Ruin { name: "Abandoned munitions factory", page: 56, make: munitions },
    Ruin { name: "New'k", page: 57, make: newk },
];

fn with(built: &[(&str, &str, i32)]) -> Vec<Built> {
    built.iter().map(|(object, label, count)| Built { object: (*object).into(), label: (*label).into(), count: *count, ..Default::default() }).collect()
}

fn farmstead() -> Settlement {
    Settlement {
        built: with(&[("large_shack", "farmhouse", 1), ("medium_shack", "upper floor", 1), ("quarters", "", 2), ("lounge", "", 1), ("cooking_station", "farmhouse kitchen", 1), ("large_shack", "barn", 1), ("storage", "barn", 1), ("water_pump", "", 1), ("feed_trough", "", 1)]),
        extra: Extra { storage: 300, ..Default::default() },
        happiness: 12,
        good_tools: true,
        about: "A farmhouse and a barn among overgrown fields. Good soil, once the fields are cleared, and the old tools still work.".into(),
        notes: "6 to 10 feral ghouls live in the farmhouse. Clearing the fields takes 2 days of work. The rest of the barn has room for a large generator.".into(),
        ..Default::default()
    }
}

fn red_rocket() -> Settlement {
    Settlement {
        built: with(&[("large_shack", "truck stop", 1), ("office", "", 1), ("armor_bench", "garage", 1), ("power_armor_station", "garage", 1), ("water_pump", "", 1)]),
        happiness: 11,
        about: "A sturdy truck stop, well placed for trade. The old storefront could be a store or a storage room, and the roof takes another floor.".into(),
        notes: "4 to 6 mongrel dogs live here. The front is concrete; there's room for 12 crops in the polluted dirt out back, so food has to be traded for if the place grows.".into(),
        ..Default::default()
    }
}

fn munitions() -> Settlement {
    let mut s = Settlement {
        built: with(&[("office", "", 1), ("lounge", "", 1), ("storage", "", 1), ("dormitory", "", 2), ("weapons_bench", "machine shop", 1), ("armor_bench", "machine shop", 1), ("chem_station", "machine shop", 1), ("large_generator", "basement", 1)]),
        extra: Extra { rooms: 10, storage: 300, ..Default::default() },
        happiness: 11,
        coveted: true,
        about: "Two huge floors of five rooms each, with a machine shop. Hardly any ground to grow things on, and everyone wants it.".into(),
        notes: "A raider gang of 12 to 15 lives here. The generator in the basement is off until the circuit breakers are found and reset. The factory is still wired to a power station: brought back, that's 200 Power. Three rooms upstairs are full of junk. Ammosmiths make twice the ammunition here.".into(),
        ..Default::default()
    };
    if let Some(g) = s.built.last_mut() {
        g.off = true;
    }
    s
}

fn newk() -> Settlement {
    let mut s = Settlement {
        built: with(&[
            ("medium_shack", "control tower", 1),
            ("guard_post", "control tower", 1),
            ("small_shack", "crashed jet", 1),
            ("windmill", "jet engines", 4),
            ("garden_plot", "crashed jet", 3),
            ("crop", "tato", 12),
            ("crop", "corn", 27),
            ("crop", "mutfruit", 15),
            ("water_pump", "crashed jet", 1),
            ("large_shack", "hangars B, D and E", 3),
            ("dormitory", "", 3),
            ("quarters", "", 2),
            ("storage", "", 1),
            ("lounge", "", 1),
            ("office", "", 1),
            ("trading_2", "general", 1),
            ("lights", "", 5),
            ("caravan_post", "", 1),
            ("powered_pump", "", 1),
        ]),
        people: 16,
        leader_cha: 6,
        happiness: 17,
        income: 2,
        reputation: 2,
        about: "An old landing strip north of the Appalachians, planted with corn and mutfruit from end to end. A crashed jet is its greenhouse, and a sniper watches the open ground from the control tower.".into(),
        ..Default::default()
    };
    // the crops drink more than the book counts
    s.extra.water = 18;
    s.jobs = [("tend", 9), ("caravan", 0), ("business", 1), ("guard", 5)].map(|(a, n)| Job { action: a.into(), people: n, who: Vec::new() }).into();
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newk_comes_to_the_books_numbers() {
        let s = newk();
        let t = s.today(0);
        assert_eq!((t.people, t.food, t.water, t.power, t.beds), (16, 27, 13, 12, 16));
        assert_eq!((t.crops, t.power_used, t.max_people), (54, 4, 16));
        // five guards and the one post
        assert_eq!(t.defense, 6);
        assert_eq!((t.busy, t.hands), (15, 16));
    }

    #[test]
    fn every_object_is_whole() {
        for (i, o) in OBJECTS.iter().enumerate() {
            assert!(!OBJECTS[..i].iter().any(|p| p.key == o.key), "{}", o.key);
            assert!(o.days > 0 && o.page > 0 && !o.skills.is_empty(), "{}", o.key);
            assert!(o.materials.iter().sum::<u32>() + o.caps > 0 || !o.also.is_empty(), "{}", o.key);
        }
        for r in &RUINS {
            let s = (r.make)();
            assert!(s.built.iter().all(|b| object(&b.object).is_some() && b.count > 0), "{}", r.name);
            let t = s.today(0);
            assert!(t.rooms_used <= t.rooms, "{}: {} rooms used of {}", r.name, t.rooms_used, t.rooms);
        }
        assert!(ACTIONS.iter().any(|a| a.key == "guard"));
    }

    #[test]
    fn power_and_guards() {
        let mut s = Settlement { people: 4, built: with(&[("windmill", "", 1), ("purifier", "", 2), ("guard_post", "", 4), ("siren", "", 1), ("mg_turret", "", 1)]), ..Default::default() };
        let t = s.today(0);
        // power for one purifier, then the siren
        assert_eq!((t.water, t.power_used, t.dark.as_slice()), (10, 3, &[1usize][..]));
        assert_eq!(t.defense, 3 + 4);
        s.job_mut("guard").people = 1;
        s.job_mut("guard").who.push("ada".into());
        // two guards at four posts, with the siren, a turret and an organizer
        assert_eq!(s.today(2).defense, 2 + 4 + 4 + 3 + 2);
        s.built[0].off = true;
        assert_eq!(s.today(0).water, 0);
    }

    #[test]
    fn crops_are_tended_by_the_person() {
        let mut s = Settlement { people: 5, built: with(&[("crop", "corn", 9)]), ..Default::default() };
        assert_eq!(s.today(0).food, 0);
        s.job_mut("tend").people = 1;
        assert_eq!(s.today(0).food, 3);
        s.job_mut("tend").people = 2;
        // six and three
        assert_eq!(s.today(1).food, 3 + 1 + 1);
        s.fertilized = 6;
        assert_eq!(s.today(0).food, 7);
        s.good_tools = true;
        s.job_mut("tend").people = 1;
        assert_eq!(s.today(0).food, 4 + 3);
        // bought food fills the gap, and only the gap
        s.fertilized = 0;
        s.food_store = 9;
        let t = s.today(0);
        assert_eq!((t.food, t.food_bought), (5, 1));
    }

    #[test]
    fn a_bad_day() {
        let mut rng = Rng::new(4);
        let mut s = Settlement { people: 10, happiness: 10, ..Default::default() };
        let end = s.end_day(0, &mut rng);
        // no beds, food, water or defense; and someone goes
        assert_eq!((s.happiness, s.people, s.day), (6, 9, 2));
        assert_eq!(end.lines.len(), 5);
        assert_eq!(s.log[0].day, 1);
        assert!(s.attack_in.is_none());
    }

    #[test]
    fn building_takes_days_of_work() {
        let mut rng = Rng::new(4);
        let mut s = Settlement { people: 2, happiness: 10, extra: Extra { food: 2, water: 2, defense: 40, beds: 2, ..Default::default() }, ..Default::default() };
        s.projects.push(Project { object: "lounge".into(), count: 1, days: 5, people: 2, who: vec!["ada".into()], ..Default::default() });
        s.end_day(0, &mut rng);
        assert_eq!((s.projects[0].done, s.happiness), (3, 10));
        let end = s.end_day(0, &mut rng);
        assert!(s.projects.is_empty() && end.lines.iter().any(|l| l == "built: lounge"));
        assert_eq!((s.happiness, s.count("lounge")), (12, 1));
        s.remove_built(0);
        assert_eq!((s.happiness, s.built.len()), (10, 0));
        s.add_built("trading_1", "food", 1);
        assert_eq!(s.happiness, 12);
    }

    #[test]
    fn stores_earn_when_minded() {
        let mut rng = Rng::new(4);
        let mut s = Settlement { people: 15, happiness: 20, extra: Extra { food: 15, water: 15, defense: 40, beds: 15, ..Default::default() }, ..Default::default() };
        s.built = with(&[("trading_1", "general", 1), ("medical_2", "", 1)]);
        s.end_day(0, &mut rng);
        assert_eq!(s.income, 0);
        s.job_mut("business").people = 1;
        s.end_day(0, &mut rng);
        // the better one
        assert_eq!(s.income, 6);
        s.built[1].office = true;
        s.end_day(0, &mut rng);
        assert_eq!(s.income, 6 + 9);
    }

    #[test]
    fn plenty_draws_attention() {
        let mut rng = Rng::new(1);
        let mut s = Settlement { people: 2, happiness: 20, extra: Extra { food: 9, water: 9, beds: 2, ..Default::default() }, ..Default::default() };
        // no defense: any roll is too high
        s.end_day(0, &mut rng);
        let days = s.attack_in.expect("an attack is coming");
        let mut attacks = 0;
        for _ in 0..days {
            attacks += i32::from(s.end_day(0, &mut rng).attacked);
        }
        assert_eq!((attacks, s.attack_in, s.calm), (1, None, 5));
        for _ in 0..5 {
            s.end_day(0, &mut rng);
            assert!(s.attack_in.is_none());
        }
        s.end_day(0, &mut rng);
        assert!(s.attack_in.is_some());
    }

    #[test]
    fn trade_and_reputation() {
        let mut rng = Rng::new(6);
        let mut s = Settlement { people: 3, extra: Extra { food: 9, ..Default::default() }, ..Default::default() };
        let got = s.sell(4, 0, &mut rng);
        assert!((1..=9).contains(&got) && s.income == got && s.today(0).food == 5);
        s.income = 5;
        let (food, water) = s.buy(1, 2, &mut rng);
        assert!(food >= 1 && water >= 1 && s.income == 2 && (s.food_store, s.water_store) == (food, water));
        assert_eq!(Settlement::reputation_successes(&[1, 7, 12, 3], 8, 3), 5);
        assert_eq!([Settlement::reputation_change(3, 1, 2), Settlement::reputation_change(2, 1, 2), Settlement::reputation_change(0, 1, 1)], [1, -1, 0]);
    }

    #[test]
    fn what_a_builder_lacks() {
        let mut skills = SkillSet::default();
        skills[Skill::Repair] = 3;
        let perks = [(LOCAL_LEADER, 2), (GUN_NUT, 1)];
        let name = |id: i64| format!("perk {id}");
        assert!(missing(object("weapons_bench").unwrap(), &[(&perks, &skills)], name).is_empty());
        assert_eq!(missing(object("armor_bench").unwrap(), &[(&perks, &skills)], name), vec![format!("perk {ARMORER} 1")]);
        assert_eq!(missing(object("robot_bench").unwrap(), &[], name).len(), 4);
    }
}
