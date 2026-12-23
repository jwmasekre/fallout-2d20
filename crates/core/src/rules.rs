//! The players' rules reference (3.1.0): the cheat sheet handed out at the
//! table, checked against the core rulebook. Every entry is a summary in the
//! app's own words with the page to read the rule in full; the book's text
//! is not copied here. House rules live in the database, never in this list.

use crate::combat::InjuryKind;
use crate::{Attribute, Skill};

/// The cheat sheet's boxes, in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    SkillTests,
    ActionPoints,
    Luck,
    Combat,
    Healing,
    Environment,
    Qualities,
    DerivedStats,
    Junk,
    Vehicles,
}

impl Section {
    pub const ALL: [Section; 10] = [
        Section::SkillTests,
        Section::ActionPoints,
        Section::Luck,
        Section::Combat,
        Section::Healing,
        Section::Environment,
        Section::Qualities,
        Section::DerivedStats,
        Section::Junk,
        Section::Vehicles,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::SkillTests => "skill tests",
            Section::ActionPoints => "action points",
            Section::Luck => "luck",
            Section::Combat => "combat",
            Section::Healing => "healing",
            Section::Environment => "terrain, obstacles, cover",
            Section::Qualities => "equipment qualities",
            Section::DerivedStats => "derived stats",
            Section::Junk => "junk",
            Section::Vehicles => "vehicles",
        }
    }

    /// The name saved with a house rule. Never change these.
    pub fn key(self) -> &'static str {
        match self {
            Section::SkillTests => "skill_tests",
            Section::ActionPoints => "action_points",
            Section::Luck => "luck",
            Section::Combat => "combat",
            Section::Healing => "healing",
            Section::Environment => "environment",
            Section::Qualities => "qualities",
            Section::DerivedStats => "derived_stats",
            Section::Junk => "junk",
            Section::Vehicles => "vehicles",
        }
    }

    pub fn from_key(key: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// One rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    /// A fixed name (house rules point at it). Never change these.
    pub key: &'static str,
    pub section: Section,
    /// A heading inside the section, or "".
    pub group: &'static str,
    pub title: &'static str,
    /// The cheat sheet line.
    pub short: &'static str,
    /// The rest of it, or "" when the short line says it all.
    pub text: &'static str,
    /// The page, in `book`.
    pub page: u16,
}

impl Rule {
    /// The sourcebook it's in: Royal Flush has the vehicles, Into the Abyss
    /// (7.2.0) what happens under water, Core the rest.
    pub fn book(&self) -> i64 {
        if self.section == Section::Vehicles {
            7
        } else if self.group == UNDER_WATER || self.key == "q_aquatic" {
            15
        } else {
            1
        }
    }

    pub fn reference(&self) -> String {
        let book = match self.book() {
            7 => "Royal Flush",
            15 => "Into the Abyss",
            _ => "Core Rulebook",
        };
        format!("{book} p. {}", self.page)
    }
}

const UNDER_WATER: &str = "under water";

/// The rule with this key.
pub fn rule(key: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.key == key)
}

/// A quality or effect's name without its value: "Piercing 2", "Piercing X"
/// and "Delay (X)" give "piercing" and "delay".
pub fn base_name(name: &str) -> String {
    let value = |w: &str| {
        let w = w.trim_matches(|c| c == '(' || c == ')');
        w.eq_ignore_ascii_case("x") || w.starts_with(|c: char| c.is_ascii_digit() || c == '+')
    };
    name.split_whitespace().take_while(|w| !value(w)).collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The rules a skill on the sheet is about, the most useful first.
pub fn about_skill(skill: Skill) -> &'static [&'static str] {
    match skill {
        Skill::MeleeWeapons => &["attack_melee", "melee_bonus", "test"],
        Skill::Unarmed => &["attack_unarmed", "melee_bonus", "test"],
        Skill::SmallGuns | Skill::BigGuns | Skill::EnergyWeapons => &["attack_ranged", "range", "test"],
        Skill::Explosives | Skill::Throwing => &["attack_thrown", "range", "test"],
        Skill::Athletics => &["test", "defend"],
        Skill::Medicine => &["test", "first_aid", "stabilize", "medical_attention"],
        Skill::Repair => &["test", "robots", "salvage"],
        Skill::Survival => &["test", "rally", "injury_recovery"],
        Skill::Sneak => &["test", "opposed", "sneak_attack"],
        _ => &["test"],
    }
}

/// The rules an attribute decides.
pub fn about_attribute(attribute: Attribute) -> &'static [&'static str] {
    match attribute {
        Attribute::Strength => &["carry_weight", "melee_bonus"],
        Attribute::Perception => &["initiative"],
        Attribute::Endurance => &["health"],
        Attribute::Charisma | Attribute::Intelligence => &["test"],
        Attribute::Agility => &["defense", "initiative"],
        Attribute::Luck => &["luck_points", "health"],
    }
}

/// What an injury there does.
pub fn about_injury(kind: InjuryKind) -> &'static str {
    match kind {
        InjuryKind::Head => "inj_head",
        InjuryKind::Torso => "inj_torso",
        InjuryKind::Arm => "inj_arm",
        InjuryKind::Leg => "inj_leg",
    }
}

/// Does every word typed start a word somewhere in these texts ("aid" finds
/// "First Aid" but not "paid"; "d20" finds "1d20")? Nothing typed matches
/// everything.
pub fn matches(query: &str, texts: &[&str]) -> bool {
    let all = texts.join(" ").to_lowercase();
    query.to_lowercase().split_whitespace().all(|w| {
        all.match_indices(w).any(|(i, _)| !all[..i].chars().next_back().is_some_and(char::is_alphabetic))
    })
}

pub const RULES: &[Rule] = &[
    Rule {
        key: "test",
        section: Section::SkillTests,
        group: "",
        title: "Making a test",
        short: "Attribute + skill is your target number; roll 2d20, and each die at or under it is a success",
        text: "The GM picks the attribute and skill (you can suggest a different pair) and sets the difficulty. Add the two together for your target number, buy extra dice if you want them, then roll. Meet the difficulty and you pass. Successes beyond it become Action Points. The GM describes the result, you may spend AP to improve it, and complications come last.",
        page: 13,
    },
    Rule {
        key: "difficulty",
        section: Section::SkillTests,
        group: "",
        title: "Difficulty",
        short: "How many successes you need, usually 0 to 5",
        text: "1 is routine, 3 is hard, 5 takes real commitment. At difficulty 0 you pass without rolling, but you earn no AP. If the GM lets you roll anyway, every success is an AP and a 20 is still a complication.",
        page: 14,
    },
    Rule {
        key: "critical",
        section: Section::SkillTests,
        group: "",
        title: "Critical success",
        short: "A 1 counts as two successes; with a Tag skill, so does anything up to your skill rank",
        text: "Example: Sneak 3 as a Tag skill means each die showing 1, 2 or 3 is worth two successes.",
        page: 14,
    },
    Rule {
        key: "complication",
        section: Section::SkillTests,
        group: "",
        title: "Complication",
        short: "Each 20 adds a problem, even on a success",
        text: "A complication never turns a success into a failure. It adds trouble: a jam, a broken pick, a harder test later. If nobody has an idea for one, the GM can take 1 AP instead.",
        page: 15,
    },
    Rule {
        key: "complication_range",
        section: Section::SkillTests,
        group: "",
        title: "Complication range",
        short: "Risky 19+, Perilous 18+, Precarious 17+, Treacherous 16+",
        text: "Riskier tests cause complications on more results than just a 20. The GM says so before you roll.",
        page: 17,
    },
    Rule {
        key: "opposed",
        section: Section::SkillTests,
        group: "",
        title: "Opposed test",
        short: "The opponent rolls first; their successes are your difficulty",
        text: "The opposing character buys dice and rolls, then the active character does the same. Whoever wins keeps the spare successes as AP. Anything that would raise your difficulty is added to your opponent's successes instead. When two player characters oppose each other, extra dice are paid for by giving the GM AP.",
        page: 16,
    },
    Rule {
        key: "assist",
        section: Section::SkillTests,
        group: "",
        title: "Assistance",
        short: "Say how you help, roll 1d20 and add your successes to theirs",
        text: "You use your own attribute and skill, which can differ from the leader's. Your successes only count if the person you are helping scores at least one. You can't buy dice while assisting, but your die can still crit or cause a complication, and it doesn't count toward their limit of five.",
        page: 16,
    },
    Rule {
        key: "group_test",
        section: Section::SkillTests,
        group: "",
        title: "Group test",
        short: "One leader rolls normally, everyone else assists with 1d20",
        text: "For things the whole party does at once, like sneaking past a patrol. The leader needs at least one success before anyone else's count. Complications from any die apply.",
        page: 17,
    },
    Rule {
        key: "success_at_cost",
        section: Section::SkillTests,
        group: "",
        title: "Success at a cost",
        short: "After a failure, the GM may offer success for one or more complications",
        text: "The GM tells you the price first and you can decline and just fail. You can't spend AP to improve a success bought this way.",
        page: 17,
    },
    Rule {
        key: "ap_pool",
        section: Section::ActionPoints,
        group: "",
        title: "The group pool",
        short: "Shared by the party, 6 AP at most",
        text: "Spare successes become AP. Spend them right away or bank them; anyone in the party can use banked AP.",
        page: 19,
    },
    Rule {
        key: "ap_dice",
        section: Section::ActionPoints,
        group: "",
        title: "Buy d20s",
        short: "1 AP for one, 3 for two, 6 for three",
        text: "Bought after the GM sets the difficulty and before you roll. Three bonus dice is the limit, counting any from perks or traits.",
        page: 18,
    },
    Rule {
        key: "ap_gm",
        section: Section::ActionPoints,
        group: "",
        title: "Buy d20s on credit",
        short: "Pay for dice by giving the GM the AP instead",
        text: "When the pool can't cover it, the GM gains the AP you would have spent. This works for d20s only, not for any other AP spend.",
        page: 19,
    },
    Rule {
        key: "ap_info",
        section: Section::ActionPoints,
        group: "",
        title: "Obtain information",
        short: "1 AP: ask the GM one question about the situation",
        text: "Spent after a test, and the question should follow from it. The answer is true but may not be the whole story.",
        page: 18,
    },
    Rule {
        key: "ap_time",
        section: Section::ActionPoints,
        group: "",
        title: "Reduce time",
        short: "2 AP: the task takes half as long",
        text: "Spent after a successful test, when time matters.",
        page: 18,
    },
    Rule {
        key: "ap_minor",
        section: Section::ActionPoints,
        group: "",
        title: "Extra minor action",
        short: "1 AP: one more minor action this turn (2 at most)",
        text: "No more than two minor actions in a round, however you get them.",
        page: 18,
    },
    Rule {
        key: "ap_major",
        section: Section::ActionPoints,
        group: "",
        title: "Extra major action",
        short: "2 AP: one more major action this turn (2 at most); its test is +1 difficulty",
        text: "No more than two major actions in a round. Any test made as part of the second one is one step harder.",
        page: 18,
    },
    Rule {
        key: "ap_damage",
        section: Section::ActionPoints,
        group: "",
        title: "Extra damage",
        short: "1 AP each: +1 combat die, up to 3, on a melee, unarmed or thrown hit",
        text: "Guns get extra dice by spending ammunition instead, unless you Aim with an Accurate weapon. The AP has to come from the pool or the attack itself; you can't owe it to the GM.",
        page: 29,
    },
    Rule {
        key: "luck_points",
        section: Section::Luck,
        group: "",
        title: "Luck points",
        short: "Start each quest with points equal to your LCK",
        text: "A milestone or a new quest refills them all. You can never hold more than your LCK.",
        page: 20,
    },
    Rule {
        key: "luck_draw",
        section: Section::Luck,
        group: "",
        title: "Luck of the Draw",
        short: "1+: add a helpful fact or find to the scene",
        text: "The right ammo, a dropped key, a password on a sticky note. The GM can refuse or ask for more than one point.",
        page: 20,
    },
    Rule {
        key: "luck_deck",
        section: Section::Luck,
        group: "",
        title: "Stacked Deck",
        short: "1: use LCK in place of the attribute on a test",
        text: "Spend it before you roll. Worth it when your LCK is the higher of the two.",
        page: 20,
    },
    Rule {
        key: "luck_timing",
        section: Section::Luck,
        group: "",
        title: "Lucky Timing",
        short: "1: take your turn now instead of waiting",
        text: "At the start of a round or right after someone else's turn, as long as you haven't acted this round. It is your normal turn, just earlier.",
        page: 20,
    },
    Rule {
        key: "luck_reroll",
        section: Section::Luck,
        group: "",
        title: "Miss Fortune",
        short: "1 each: re-roll 1d20 or up to 3 combat dice",
        text: "Spend as many points as you like on one roll, but each die can only be re-rolled once and the new result stands.",
        page: 21,
    },
    Rule {
        key: "luck_junk",
        section: Section::Luck,
        group: "",
        title: "Lucky junk",
        short: "1: find extra junk equal to your LCK",
        text: "Spent when you find junk while scavenging.",
        page: 208,
    },
    Rule {
        key: "luck_trinket",
        section: Section::Luck,
        group: "",
        title: "Trinket",
        short: "Once per quest, outside combat: regain 1 point",
        text: "Take a moment with your personal trinket and say what it means to you.",
        page: 21,
    },
    Rule {
        key: "carry_weight",
        section: Section::DerivedStats,
        group: "",
        title: "Carry weight",
        short: "150 + (10 x STR) lbs.",
        text: "Perks, mods and gear can add to it.",
        page: 47,
    },
    Rule {
        key: "overencumbered",
        section: Section::DerivedStats,
        group: "",
        title: "Over-encumbered",
        short: "Over the limit: STR and AGI tests +1 difficulty, initiative -1, no Sprint",
        text: "Every full 50 lbs. over adds another +1 difficulty and another -1 initiative. At twice your carry weight you can't move, STR and AGI tests fail automatically and your initiative is 0.",
        page: 47,
    },
    Rule {
        key: "initiative",
        section: Section::DerivedStats,
        group: "",
        title: "Initiative",
        short: "PER + AGI",
        text: "A fixed number that sets the turn order; you don't roll it.",
        page: 48,
    },
    Rule {
        key: "defense",
        section: Section::DerivedStats,
        group: "",
        title: "Defense",
        short: "1 with AGI 1-8, 2 with AGI 9+",
        text: "The base difficulty to hit you.",
        page: 48,
    },
    Rule {
        key: "dr",
        section: Section::DerivedStats,
        group: "",
        title: "Damage resistance",
        short: "Subtracted from damage of the same type",
        text: "Physical, energy and radiation resistance depend on what covers the location that was hit. Poison resistance covers your whole body.",
        page: 48,
    },
    Rule {
        key: "health",
        section: Section::DerivedStats,
        group: "",
        title: "Health",
        short: "END + LCK, plus increases from levels",
        text: "Perks can raise it. Radiation damage lowers the maximum.",
        page: 48,
    },
    Rule {
        key: "melee_bonus",
        section: Section::DerivedStats,
        group: "",
        title: "Melee damage bonus",
        short: "STR 7-8: +1 combat die, 9-10: +2, 11+: +3",
        text: "Added to melee and unarmed damage.",
        page: 48,
    },
    Rule {
        key: "turn_order",
        section: Section::Combat,
        group: "rounds and turns",
        title: "Turn order",
        short: "Whoever starts the fight takes a free turn, then highest initiative first",
        text: "The GM breaks ties. When everyone has acted, a new round starts from the top.",
        page: 24,
    },
    Rule {
        key: "turn",
        section: Section::Combat,
        group: "rounds and turns",
        title: "Your turn",
        short: "1 minor and 1 major action, in any order",
        text: "AP can add one more of each. Only one movement action (Move or Sprint) is allowed per turn.",
        page: 25,
    },
    Rule {
        key: "aim",
        section: Section::Combat,
        group: "minor actions",
        title: "Aim",
        short: "Re-roll 1d20 on your first attack this turn",
        text: "Some weapon qualities add more to aiming: Accurate, Night Vision and Recon. Inaccurate weapons get nothing from it.",
        page: 25,
    },
    Rule {
        key: "draw",
        section: Section::Combat,
        group: "minor actions",
        title: "Draw item",
        short: "Draw, pick up or put away an item",
        text: "It has to be carried or within reach. You can stow one item and draw another in the same action.",
        page: 25,
    },
    Rule {
        key: "interact",
        section: Section::Combat,
        group: "minor actions",
        title: "Interact",
        short: "Open a door, push a button, work your gear",
        text: "For simple things that need no test.",
        page: 25,
    },
    Rule {
        key: "move",
        section: Section::Combat,
        group: "minor actions",
        title: "Move",
        short: "Go up to one zone, or stand up",
        text: "Counts as your movement for the turn. You can end within reach of anything in that zone. It becomes a major action while you are prone or have an injured leg.",
        page: 25,
    },
    Rule {
        key: "take_chem",
        section: Section::Combat,
        group: "minor actions",
        title: "Take chem",
        short: "Use a chem you are holding, on yourself or a willing target in reach",
        text: "If it isn't in your hand, Draw it first.",
        page: 25,
    },
    Rule {
        key: "attack",
        section: Section::Combat,
        group: "major actions",
        title: "Attack",
        short: "Make a melee or ranged attack",
        text: "See \"making an attack\" below.",
        page: 26,
    },
    Rule {
        key: "assist_action",
        section: Section::Combat,
        group: "major actions",
        title: "Assist",
        short: "Help another character with their next test",
        text: "If you haven't acted yet, you can give up your later turn to help someone now.",
        page: 26,
    },
    Rule {
        key: "command",
        section: Section::Combat,
        group: "major actions",
        title: "Command an NPC",
        short: "Pick a major action for an allied NPC",
        text: "You assist its test automatically: CHA + Speech for people, CHA + Survival for animals, INT + Science for robots.",
        page: 26,
    },
    Rule {
        key: "defend",
        section: Section::Combat,
        group: "major actions",
        title: "Defend",
        short: "AGI + Athletics, difficulty equal to your Defense: +1 Defense",
        text: "After a success, 2 AP adds another +1.",
        page: 26,
    },
    Rule {
        key: "first_aid",
        section: Section::Combat,
        group: "major actions",
        title: "First Aid",
        short: "INT + Medicine, difficulty equal to the patient's injuries (+1 on yourself)",
        text: "On a success choose one: heal HP equal to your Medicine rank (+1 per AP), treat one injury, or stabilize someone who is dying. Robots use INT + Repair instead.",
        page: 26,
    },
    Rule {
        key: "rally",
        section: Section::Combat,
        group: "major actions",
        title: "Rally",
        short: "END + Survival at difficulty 0; bank the successes as AP",
        text: "The GM may accept another pair, such as CHA + Speech to encourage the party.",
        page: 26,
    },
    Rule {
        key: "ready",
        section: Section::Combat,
        group: "major actions",
        title: "Ready",
        short: "Name a trigger and a major action to take when it happens",
        text: "If it happens before your next turn, you act at once, interrupting if needed.",
        page: 26,
    },
    Rule {
        key: "sprint",
        section: Section::Combat,
        group: "major actions",
        title: "Sprint",
        short: "Go up to two zones",
        text: "Counts as your movement for the turn. Not possible while prone, over-encumbered or with an injured leg.",
        page: 26,
    },
    Rule {
        key: "test_action",
        section: Section::Combat,
        group: "major actions",
        title: "Test",
        short: "Attempt any other skill test",
        text: "Hacking, lockpicking, breaking a door down and so on.",
        page: 26,
    },
    Rule {
        key: "attack_steps",
        section: Section::Combat,
        group: "making an attack",
        title: "Attack steps",
        short: "Pick a target, test against its Defense, roll location, roll damage, mark off ammo",
        text: "Damage is the weapon's combat dice plus bonuses, less the target's resistance for that type at that location.",
        page: 27,
    },
    Rule {
        key: "attack_melee",
        section: Section::Combat,
        group: "making an attack",
        title: "Melee",
        short: "STR + Melee Weapons, against Defense",
        text: "The target must be within reach.",
        page: 27,
    },
    Rule {
        key: "attack_unarmed",
        section: Section::Combat,
        group: "making an attack",
        title: "Unarmed",
        short: "STR + Unarmed, against Defense",
        text: "The target must be within reach.",
        page: 27,
    },
    Rule {
        key: "attack_ranged",
        section: Section::Combat,
        group: "making an attack",
        title: "Ranged",
        short: "AGI + Small Guns, END + Big Guns or PER + Energy Weapons, against Defense + range",
        text: "You need to see the target.",
        page: 27,
    },
    Rule {
        key: "attack_thrown",
        section: Section::Combat,
        group: "making an attack",
        title: "Thrown",
        short: "PER + Explosives or AGI + Throwing, against Defense + range",
        text: "The weapon leaves your inventory once thrown.",
        page: 27,
    },
    Rule {
        key: "called_shot",
        section: Section::Combat,
        group: "making an attack",
        title: "Called shot",
        short: "+1 difficulty to choose where you hit",
        text: "Otherwise roll 1d20 for the location.",
        page: 27,
    },
    Rule {
        key: "hit_location",
        section: Section::Combat,
        group: "making an attack",
        title: "Hit locations",
        short: "1-2 head, 3-8 torso, 9-11 left arm, 12-14 right arm, 15-17 left leg, 18-20 right leg",
        text: "Creatures with wings, tails or four legs use their own table.",
        page: 28,
    },
    Rule {
        key: "range",
        section: Section::Combat,
        group: "making an attack",
        title: "Range",
        short: "+1 difficulty for each band away from the weapon's ideal range, nearer or farther",
        text: "Close is your own zone, Medium the next one, Long two zones away, Extreme three or more.",
        page: 28,
    },
    Rule {
        key: "within_reach",
        section: Section::Combat,
        group: "making an attack",
        title: "Enemy within reach",
        short: "+2 difficulty on anything but a melee attack",
        text: "Close Quarters weapons ignore this.",
        page: 28,
    },
    Rule {
        key: "sneak_attack",
        section: Section::Combat,
        group: "making an attack",
        title: "Sneak attack",
        short: "Target unaware: -1 difficulty, and the hit gains Vicious",
        text: "If the weapon is Vicious already, add 2 combat dice instead.",
        page: 29,
    },
    Rule {
        key: "extra_ammo",
        section: Section::Combat,
        group: "making an attack",
        title: "Extra ammo",
        short: "+1 combat die per extra shot, up to the weapon's fire rate",
        text: "For guns. The attack itself always costs one shot on top.",
        page: 29,
    },
    Rule {
        key: "prone",
        section: Section::Combat,
        group: "making an attack",
        title: "Prone",
        short: "You can only crawl; attackers nearby hit you more easily, distant ones less",
        text: "Move becomes a major action and you can't Sprint. Attacks from Close range are 1 easier, from Medium or farther 1 harder. You may re-roll your cover dice.",
        page: 25,
    },
    Rule {
        key: "combat_dice",
        section: Section::Combat,
        group: "damage",
        title: "Combat dice",
        short: "1: 1 damage, 2: 2 damage, 3-4: nothing, 5-6: 1 damage and an Effect",
        text: "One or more Effects sets off all of the weapon's damage effects.",
        page: 29,
    },
    Rule {
        key: "radiation",
        section: Section::Combat,
        group: "damage",
        title: "Radiation damage",
        short: "Lowers your maximum HP instead of your current HP",
        text: "Resolve it after any other damage. Current HP drops only if it is now above the maximum. Only RadAway and similar remove it; rest doesn't help.",
        page: 31,
    },
    Rule {
        key: "fx_burst",
        section: Section::Combat,
        group: "damage effects",
        title: "Burst",
        short: "Hits one more target within Close range per Effect",
        text: "Each extra target uses another shot.",
        page: 30,
    },
    Rule {
        key: "fx_breaking",
        section: Section::Combat,
        group: "damage effects",
        title: "Breaking",
        short: "Per Effect, permanently removes 1 of the target's cover dice",
        text: "Without cover, it removes 1 point of the location's resistance to that damage type.",
        page: 30,
    },
    Rule {
        key: "fx_persistent",
        section: Section::Combat,
        group: "damage effects",
        title: "Persistent",
        short: "The damage repeats at the end of the target's turns, one round per Effect",
        text: "A major action and a test (difficulty equal to the Effects rolled) ends it early.",
        page: 30,
    },
    Rule {
        key: "fx_piercing",
        section: Section::Combat,
        group: "damage effects",
        title: "Piercing X",
        short: "Ignores X resistance per Effect",
        text: "",
        page: 30,
    },
    Rule {
        key: "fx_radioactive",
        section: Section::Combat,
        group: "damage effects",
        title: "Radioactive",
        short: "Adds 1 radiation damage per Effect",
        text: "Applied separately, after the normal damage.",
        page: 30,
    },
    Rule {
        key: "fx_spread",
        section: Section::Combat,
        group: "damage effects",
        title: "Spread",
        short: "One extra hit per Effect, for half the damage",
        text: "Each lands on a random location, even after a called shot. Round down.",
        page: 30,
    },
    Rule {
        key: "fx_stun",
        section: Section::Combat,
        group: "damage effects",
        title: "Stun",
        short: "The target loses its normal actions next turn",
        text: "It can still spend AP on extra actions.",
        page: 30,
    },
    Rule {
        key: "fx_vicious",
        section: Section::Combat,
        group: "damage effects",
        title: "Vicious",
        short: "+1 damage per Effect",
        text: "",
        page: 30,
    },
    Rule {
        key: "critical_hit",
        section: Section::Combat,
        group: "injuries and dying",
        title: "Critical hit",
        short: "5 or more damage from one hit, after resistance, causes an injury",
        text: "The effect depends on the location and lasts until the injury is treated.",
        page: 32,
    },
    Rule {
        key: "inj_arm",
        section: Section::Combat,
        group: "injuries and dying",
        title: "Arm injury",
        short: "You drop what that hand held and can't use the arm",
        text: "",
        page: 32,
    },
    Rule {
        key: "inj_leg",
        section: Section::Combat,
        group: "injuries and dying",
        title: "Leg injury",
        short: "You fall prone, can't Sprint, and Move becomes a major action",
        text: "",
        page: 32,
    },
    Rule {
        key: "inj_torso",
        section: Section::Combat,
        group: "injuries and dying",
        title: "Torso injury",
        short: "You bleed: 2 combat dice of physical damage after each of your turns",
        text: "No resistance applies.",
        page: 32,
    },
    Rule {
        key: "inj_head",
        section: Section::Combat,
        group: "injuries and dying",
        title: "Head injury",
        short: "You lose your next turn's normal actions; tests that rely on sight are +2 difficulty",
        text: "You can still spend AP on extra actions during that turn.",
        page: 32,
    },
    Rule {
        key: "dying",
        section: Section::Combat,
        group: "injuries and dying",
        title: "Dying",
        short: "At 0 HP: one injury, prone and unconscious; test END + Survival each turn or die",
        text: "The difficulty is your number of injuries, and 19-20 is a complication. Passing keeps you alive but still dying. Any more damage adds another injury. Dropping to 0 from a critical hit causes two injuries.",
        page: 32,
    },
    Rule {
        key: "stabilize",
        section: Section::Healing,
        group: "",
        title: "Stabilize",
        short: "First Aid, difficulty equal to their injuries: 1 HP and no longer dying",
        text: "They stay unconscious unless you spend 1 AP to wake them. Each further AP heals 1 HP. If radiation has taken their maximum HP to 0, deal with that first.",
        page: 34,
    },
    Rule {
        key: "treat_injury",
        section: Section::Healing,
        group: "",
        title: "Treated injuries",
        short: "The penalty is gone, but the injury can reopen",
        text: "Whenever that location takes damage, roll a combat die: on an Effect, the injury is back.",
        page: 34,
    },
    Rule {
        key: "stimpak",
        section: Section::Healing,
        group: "",
        title: "Stimpak",
        short: "Take Chem: 4 HP, or treat one injury; stabilizes the dying",
        text: "Used as part of First Aid it gives 4 HP on top of the usual result, and AP spent on healing gives 2 HP each.",
        page: 34,
    },
    Rule {
        key: "robots",
        section: Section::Healing,
        group: "",
        title: "Robots and machines",
        short: "INT + Repair, difficulty 2 (+1 per injury)",
        text: "First Aid heals them for the repairer's Repair rank. They can't use chems, food or rest; a robot repair kit works like a stimpak. Outside combat, an hour of work restores twice the repairer's Repair rank.",
        page: 34,
    },
    Rule {
        key: "rest",
        section: Section::Healing,
        group: "",
        title: "Rest",
        short: "6 hours: all HP back; 8 hours somewhere safe: +2 maximum HP until you next sleep",
        text: "One sleep in any 24 hours.",
        page: 35,
    },
    Rule {
        key: "injury_recovery",
        section: Section::Healing,
        group: "",
        title: "Recovering from injuries",
        short: "When you sleep: END + Survival to lose one injury, +1 for every 2 AP",
        text: "Difficulty 1 after a restful day, 2 with light activity, 3 with travel, 4 with travel and combat. Each untreated injury widens the complication range by 1.",
        page: 35,
    },
    Rule {
        key: "medical_attention",
        section: Section::Healing,
        group: "",
        title: "Medical attention",
        short: "INT + Medicine assists a patient's recovery test",
        text: "One carer can look after as many patients as their Medicine rank.",
        page: 35,
    },
    Rule {
        key: "food_drink",
        section: Section::Healing,
        group: "",
        title: "Food and drink",
        short: "Restores the listed HP; not during combat",
        text: "If it is irradiated, roll a combat die: an Effect means 1 radiation damage that ignores resistance.",
        page: 35,
    },
    Rule {
        key: "fatigue",
        section: Section::Healing,
        group: "",
        title: "Fatigue",
        short: "Gain 1 less AP per point, and lose 1 HP per 2 points when a scene starts",
        text: "Comes from hunger, thirst, lack of sleep, exposure and disease. With every cause dealt with, you lose 1 at the end of each non-combat scene.",
        page: 190,
    },
    Rule {
        key: "junk_find",
        section: Section::Junk,
        group: "",
        title: "Finding junk",
        short: "Roll 2d20 for how many; each weighs 2 lbs. and is worth 2 caps",
        text: "",
        page: 208,
    },
    Rule {
        key: "salvage",
        section: Section::Junk,
        group: "",
        title: "Salvage",
        short: "10 minutes each, INT + Repair at difficulty 0: 1 combat die of common materials per item",
        text: "+1 combat die per AP. You need tools or a workbench. The Scrapper perk adds uncommon and rare materials.",
        page: 208,
    },
    Rule {
        key: "mat_common",
        section: Section::Junk,
        group: "",
        title: "Common materials",
        short: "Wood, steel, plastic, rubber, cloth, concrete, bone, ceramic",
        text: "1 cap and 1 lb. each.",
        page: 208,
    },
    Rule {
        key: "mat_uncommon",
        section: Section::Junk,
        group: "",
        title: "Uncommon materials",
        short: "Copper, aluminum, lead, silver, cork, glass, fertilizer, fiberglass, gears, screws, springs",
        text: "3 caps and 1 lb. each.",
        page: 208,
    },
    Rule {
        key: "mat_rare",
        section: Section::Junk,
        group: "",
        title: "Rare materials",
        short: "Asbestos, ballistic fiber, circuitry, fiber optics, chemicals, nuclear material",
        text: "5 caps and 1 lb. each.",
        page: 208,
    },
    Rule {
        key: "scavenging",
        section: Section::Junk,
        group: "",
        title: "Scavenging a place",
        short: "PER + Survival against how searched it is (0 to 3): the minimum of each kind of loot, and 1 AP for each roll more",
        text: "A search takes 1 minute for something tiny, 10 for a room, 30 for a small building and 2 hours for a large one; 2 AP halves that. One character leads and the others can assist. A failure finds nothing, but they can try again. After a roll on a loot table, 1 Luck point moves it by up to the place's level.",
        page: 196,
    },
    Rule {
        key: "crafting",
        section: Section::Junk,
        group: "",
        title: "Crafting",
        short: "INT + the recipe's skill at its workbench: difficulty is the complexity less your skill rank, 1 hour an item (20 minutes cooking)",
        text: "At difficulty 0 you can skip the roll. 2 AP halves the time; a complication adds half of it or wastes something. A failure uses up the ingredients only at a cooking or chemistry station.",
        page: 210,
    },
    Rule {
        key: "haggling",
        section: Section::Junk,
        group: "",
        title: "Trading and haggling",
        short: "Stores pay a quarter of an item's value; CHA + Barter against the trader for 10% better",
        text: "Haggling is an opposed test and the trader rolls first. If you win, the price is 10% better, or 20% for 2 AP. If the trader wins, they can spend 2 AP to make it 10% worse for you.",
        page: 85,
    },
    Rule {
        key: "recipes",
        section: Section::Junk,
        group: "",
        title: "Recipes",
        short: "Common ones everybody knows, uncommon ones come with perks, rare ones have to be found or taught",
        text: "Without a list of its own, a recipe takes materials by its complexity (p. 211).",
        page: 210,
    },
    Rule {
        key: "install_mod",
        section: Section::Junk,
        group: "",
        title: "Fitting a mod",
        short: "INT + the mod's skill at difficulty 1 with the right perks and workbench, 1 hour",
        text: "2 AP halves the time. On a failure roll 1 combat die: an Effect ruins the mod.",
        page: 87,
    },
    Rule {
        key: "repair_item",
        section: Section::Junk,
        group: "",
        title: "Repairing an item",
        short: "INT + Repair at the item's rarity, 30 minutes, with materials by rarity",
        text: "Scrapping a second one of the same item supplies the materials and lowers the difficulty by 1. Each mod on it widens the complication range by 1.",
        page: 210,
    },
    Rule {
        key: "terrain",
        section: Section::Environment,
        group: "",
        title: "Difficult terrain",
        short: "Moving out of it costs AP: 1 for mud, sand or stairs, 2 for swamp or rubble, 3 for steep slopes or fast water",
        text: "Short of AP? Rally to earn some.",
        page: 38,
    },
    Rule {
        key: "obstacles",
        section: Section::Environment,
        group: "",
        title: "Obstacles",
        short: "Crossing costs AP: 1 up to the waist or a short jump, 2 up to the chest or a running jump, 3 above your head or a long jump",
        text: "",
        page: 38,
    },
    Rule {
        key: "cover",
        section: Section::Environment,
        group: "",
        title: "Cover",
        short: "Roll its combat dice on each attack and add the total to your resistance",
        text: "1 die for wood or foliage, 2 for brick or metal fencing, 3 for concrete or steel. It works against physical and energy damage, and has to be in front of the location that was hit.",
        page: 38,
    },
    Rule {
        key: "darkness",
        section: Section::Environment,
        group: "",
        title: "Darkness",
        short: "+1 to +3 difficulty on ranged attacks and PER tests that need sight",
        text: "Aiming with a Night Vision weapon ignores this for the attack.",
        page: 38,
    },
    Rule {
        key: "weather",
        section: Section::Environment,
        group: "",
        title: "Fog, rain and radstorms",
        short: "Fog: +1 difficulty at Medium or farther; rain: +1 or +2 on energy weapons and Survival",
        text: "In a radstorm, anyone without shelter takes 2 combat dice of radiation damage at the start of each turn.",
        page: 38,
    },
    Rule {
        key: "hazards",
        section: Section::Environment,
        group: "",
        title: "Hazards",
        short: "Fire, falls, toxins and radiation deal damage to anyone caught in them",
        text: "A fall is 3 combat dice of Stun damage per zone fallen. A trap can usually be avoided with AGI + Athletics or PER + Survival.",
        page: 39,
    },
    Rule {
        key: "underwater_moving",
        section: Section::Environment,
        group: UNDER_WATER,
        title: "Moving under water",
        short: "One zone per turn, and no sprinting",
        text: "Power armor and robots that can't fly are too heavy to swim and walk along the bottom. Creatures with the Aquatic ability move as they like. Anything else the GM finds awkward down there gets harder, or impossible: talking, for one.",
        page: 13,
    },
    Rule {
        key: "underwater_attacks",
        section: Section::Environment,
        group: UNDER_WATER,
        title: "Attacks under water",
        short: "Ranged: +1 difficulty at Medium, +4 farther; melee with STR: +1",
        text: "Firearms also widen the complication range by 4, and melee attacks with STR by 1. Weapons with the Aquatic quality have none of these penalties.",
        page: 13,
    },
    Rule {
        key: "drowning",
        section: Section::Environment,
        group: UNDER_WATER,
        title: "Breath and drowning",
        short: "Hold it for END rounds in a fight, or END x 10 seconds outside one; then 4 combat dice a turn",
        text: "Drowning damage is physical and ignores Physical DR. At 0 HP you're unconscious and dying. Robots needn't breathe, but water damages them the same way from the first turn, unless they're Aquatic or have the Waterproofing mod, and even those leak once their chassis has been damaged, until it's repaired.",
        page: 13,
    },
    Rule {
        key: "q_accurate",
        section: Section::Qualities,
        group: "",
        title: "Accurate",
        short: "After Aim: +1 combat die per AP, up to 3",
        text: "You can't also spend ammo for extra damage on that attack.",
        page: 90,
    },
    Rule {
        key: "q_inaccurate",
        section: Section::Qualities,
        group: "",
        title: "Inaccurate",
        short: "Aim does nothing for this weapon",
        text: "",
        page: 90,
    },
    Rule {
        key: "q_aquatic",
        section: Section::Qualities,
        group: "",
        title: "Aquatic",
        short: "No penalties for attacks made under water",
        text: "",
        page: 13,
    },
    Rule {
        key: "q_blast",
        section: Section::Qualities,
        group: "",
        title: "Blast",
        short: "Attack a whole zone at difficulty 2, plus range",
        text: "A hit damages everything in the zone. A miss still rolls half the dice, without damage effects.",
        page: 90,
    },
    Rule {
        key: "q_close_quarters",
        section: Section::Qualities,
        group: "",
        title: "Close Quarters",
        short: "No penalty with an enemy within reach",
        text: "",
        page: 90,
    },
    Rule {
        key: "q_concealed",
        section: Section::Qualities,
        group: "",
        title: "Concealed",
        short: "Hidden until you wield it",
        text: "A thorough search finds it with PER + Survival, difficulty 2.",
        page: 90,
    },
    Rule {
        key: "q_debilitating",
        section: Section::Qualities,
        group: "",
        title: "Debilitating",
        short: "Injuries it causes are +1 difficulty to treat",
        text: "",
        page: 90,
    },
    Rule {
        key: "q_gatling",
        section: Section::Qualities,
        group: "",
        title: "Gatling",
        short: "Fires in bursts of 10 shots; each extra burst adds 2 combat dice",
        text: "Extra bursts are limited by the fire rate.",
        page: 90,
    },
    Rule {
        key: "q_mine",
        section: Section::Qualities,
        group: "",
        title: "Mine",
        short: "Once set, goes off when someone comes within reach",
        text: "",
        page: 90,
    },
    Rule {
        key: "q_night_vision",
        section: Section::Qualities,
        group: "",
        title: "Night Vision",
        short: "Aim to ignore the difficulty from darkness",
        text: "",
        page: 90,
    },
    Rule {
        key: "q_parry",
        section: Section::Qualities,
        group: "",
        title: "Parry",
        short: "1 AP: +1 Defense against one melee attack",
        text: "",
        page: 90,
    },
    Rule {
        key: "q_recon",
        section: Section::Qualities,
        group: "",
        title: "Recon",
        short: "Aim to mark a target; the next ally to attack it re-rolls 1d20",
        text: "",
        page: 90,
    },
    Rule {
        key: "q_reliable",
        section: Section::Qualities,
        group: "",
        title: "Reliable",
        short: "Ignores your first complication with it each fight",
        text: "",
        page: 90,
    },
    Rule {
        key: "q_unreliable",
        section: Section::Qualities,
        group: "",
        title: "Unreliable",
        short: "Complication range is 1 wider when you attack with it",
        text: "",
        page: 90,
    },
    Rule {
        key: "q_suppressed",
        section: Section::Qualities,
        group: "",
        title: "Suppressed",
        short: "Enemies unaware of you don't notice the shot, except its target",
        text: "Others can notice with PER + Survival, difficulty 2.",
        page: 90,
    },
    Rule {
        key: "q_thrown",
        section: Section::Qualities,
        group: "",
        title: "Thrown",
        short: "Can be thrown with AGI + Throwing",
        text: "The letter is its ideal range: (C) Close, (M) Medium.",
        page: 90,
    },
    Rule {
        key: "q_two_handed",
        section: Section::Qualities,
        group: "",
        title: "Two-Handed",
        short: "+2 difficulty if used in one hand",
        text: "",
        page: 90,
    },
    Rule {
        key: "v_crew",
        section: Section::Vehicles,
        group: "crew",
        title: "Crew",
        short: "Taking a role in a vehicle is a minor action; everyone else aboard is a passenger",
        text: "One pilot, and one gunner to a weapon each round. Without a pilot it can't move, and one already moving fails every movement test. One character can fill several roles, with +1 difficulty to the tests of each, unless the vehicle is Single-Seat.",
        page: 28,
    },
    Rule {
        key: "v_cargo_space",
        section: Section::Vehicles,
        group: "crew",
        title: "Passengers and cargo",
        short: "A passenger space can hold 200 lbs. instead, and 200 lbs. of cargo space a passenger",
        text: "A vehicle carries nothing extra without the Cargo quality. Riding in the cargo space is rough: +2CD damage from whatever hits the vehicle.",
        page: 33,
    },
    Rule {
        key: "v_maneuver",
        section: Section::Vehicles,
        group: "driving",
        title: "Maneuver (minor)",
        short: "Move anywhere within Close range",
        text: "A vehicle takes one movement action a turn, whichever it is.",
        page: 28,
    },
    Rule {
        key: "v_careful",
        section: Section::Vehicles,
        group: "driving",
        title: "Careful piloting (major)",
        short: "Move half its Speed in zones, rounded up; a terrain test is 1 easier",
        text: "",
        page: 28,
    },
    Rule {
        key: "v_hasty",
        section: Section::Vehicles,
        group: "driving",
        title: "Hasty piloting (major)",
        short: "Move its full Speed; tests by anyone aboard are +1 difficulty until the pilot's next turn",
        text: "",
        page: 29,
    },
    Rule {
        key: "v_defensive",
        section: Section::Vehicles,
        group: "driving",
        title: "Defensive piloting (major)",
        short: "Move its Speed less 1, then AGI + Pilot against its Scale for +1 Defense",
        text: "",
        page: 29,
    },
    Rule {
        key: "v_focused",
        section: Section::Vehicles,
        group: "driving",
        title: "Focused driving (major)",
        short: "AGI + Pilot, difficulty 1: its full Speed, and another zone for each AP",
        text: "Tests by anyone aboard are +1 difficulty until the pilot's next turn.",
        page: 29,
    },
    Rule {
        key: "v_terrain",
        section: Section::Vehicles,
        group: "driving",
        title: "Terrain test",
        short: "AGI + Pilot against the terrain's difficulty, or the vehicle goes out of control",
        text: "Some terrain only matters to vehicles above or below a certain Scale, or with a certain quality. Where size makes it worse, the GM can add the Scale to the difficulty, the complication range or both.",
        page: 30,
    },
    Rule {
        key: "v_ram_through",
        section: Section::Vehicles,
        group: "driving",
        title: "Ram through",
        short: "2 AP after failing a terrain test: keep going anyway",
        text: "The vehicle takes damage, as much as the GM decides. (Wanderer's Guide, p. 130)",
        page: 30,
    },
    Rule {
        key: "v_fuel",
        section: Section::Vehicles,
        group: "driving",
        title: "Fuel",
        short: "A gallon of fuel, or five bottles of liquor, is 1 fuel; at 0 it can't move",
        text: "Miles on 1 fuel by Scale: 40 at 0, 35 at 1, 30 at 2, 25 at 3, 20 at 4, 15 at 5; a fifth more with a High-Quality Engine, a fifth less over difficult terrain without All-Terrain.",
        page: 31,
    },
    Rule {
        key: "v_jarring",
        section: Section::Vehicles,
        group: "out of control",
        title: "Jarring stop",
        short: "It stops at once; everyone aboard suffers 3CD Stun Physical damage",
        text: "",
        page: 30,
    },
    Rule {
        key: "v_skid",
        section: Section::Vehicles,
        group: "out of control",
        title: "Skid",
        short: "It slides the way the GM says",
        text: "If something solid stops it, the vehicle suffers 1CD Piercing 1 Physical damage, +1CD for each zone it moved.",
        page: 30,
    },
    Rule {
        key: "v_spin",
        section: Section::Vehicles,
        group: "out of control",
        title: "Spin",
        short: "It stops, facing another way; its next movement is +1 difficulty, or needs a test",
        text: "",
        page: 30,
    },
    Rule {
        key: "v_stuck",
        section: Section::Vehicles,
        group: "out of control",
        title: "Stuck",
        short: "It stops and can't leave the zone",
        text: "Until whatever holds it is gone, or the pilot passes AGI + Pilot, difficulty 2.",
        page: 30,
    },
    Rule {
        key: "v_plummet",
        section: Section::Vehicles,
        group: "out of control",
        title: "Plummet",
        short: "An aircraft drops three zones and goes one forward",
        text: "If it reaches the ground it crashes: 4CD Piercing 2 Physical damage, +2CD for each zone it moved, to it and to everyone aboard.",
        page: 30,
    },
    Rule {
        key: "v_attack",
        section: Section::Vehicles,
        group: "attacks and damage",
        title: "Attacking a vehicle",
        short: "Defense 1 while it moves, 0 while it stands; roll on its own hit locations",
        text: "It takes no Radiation or Poison damage. Aiming at a location is +1 difficulty, as usual.",
        page: 30,
    },
    Rule {
        key: "v_mounted",
        section: Section::Vehicles,
        group: "attacks and damage",
        title: "Mounted weapons",
        short: "The gunner fires them with the weapon's own skill, as if in two hands and without Recoil",
        text: "",
        page: 30,
    },
    Rule {
        key: "v_passenger",
        section: Section::Vehicles,
        group: "attacks and damage",
        title: "Hitting a passenger",
        short: "2 AP after hitting an Exposed vehicle: hit someone aboard instead",
        text: "Blast hits the vehicle and exposed passengers; Arc and Burst can take them as extra targets. The vehicle's Cover protects them.",
        page: 31,
    },
    Rule {
        key: "v_ram",
        section: Section::Vehicles,
        group: "attacks and damage",
        title: "Ramming",
        short: "END + Pilot, difficulty 1, against something in Reach after moving: deals its Impact",
        text: "Ramming a vehicle or a building costs it half its Impact in Physical damage, rounded up.",
        page: 31,
    },
    Rule {
        key: "v_injury",
        section: Section::Vehicles,
        group: "attacks and damage",
        title: "Vehicle injuries",
        short: "A hit of 5 damage plus its Scale injures the location, once each",
        text: "Chassis: attacks against it deal +2CD. Engine: loses 1 fuel at the start of each of its turns. Weapon: it can't be used. Wheel, track, wing or rudder: +1 difficulty to pilot it and 1 less Speed.",
        page: 32,
    },
    Rule {
        key: "v_zero",
        section: Section::Vehicles,
        group: "attacks and damage",
        title: "A vehicle at 0 HP",
        short: "It takes an injury and stops working, out of control if it moved last turn",
        text: "With more injuries than its Scale it's destroyed for good; otherwise it can be repaired like a robot. With an injured engine, roll 1CD: on an Effect it explodes for 6CD Energy damage to everyone within Close range.",
        page: 32,
    },
    Rule {
        key: "v_bump",
        section: Section::Vehicles,
        group: "attacks and damage",
        title: "Bumps and bruises",
        short: "When the vehicle is injured, roll 1CD for each person aboard: on an Effect they suffer 4CD Stun Physical damage",
        text: "",
        page: 32,
    },
    Rule {
        key: "vq_all_terrain",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "All-Terrain",
        short: "Re-roll 1d20 on tests for difficult terrain, which costs it no extra fuel",
        text: "",
        page: 33,
    },
    Rule {
        key: "vq_cargo",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "Cargo",
        short: "Carries that many pounds besides its passengers",
        text: "",
        page: 33,
    },
    Rule {
        key: "vq_cumbersome",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "Cumbersome",
        short: "Movement tests are +1 difficulty",
        text: "",
        page: 33,
    },
    Rule {
        key: "vq_enclosed",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "Enclosed",
        short: "Nobody inside can be attacked from outside, or attack out of it with their own weapons",
        text: "They're also safe from radiation in the surroundings.",
        page: 33,
    },
    Rule {
        key: "vq_exposed",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "Exposed",
        short: "People aboard can be attacked, and can attack with their own weapons",
        text: "",
        page: 34,
    },
    Rule {
        key: "vq_flying",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "Flying",
        short: "Flies, through the empty zones above the ground; out of control, it plummets",
        text: "",
        page: 34,
    },
    Rule {
        key: "vq_performance",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "High-Performance",
        short: "2 AP after a successful test to move it: another zone",
        text: "Repairing it is +1 difficulty.",
        page: 34,
    },
    Rule {
        key: "vq_engine",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "High-Quality Engine",
        short: "Goes a fifth further on its fuel",
        text: "",
        page: 34,
    },
    Rule {
        key: "vq_nuclear",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "Nuclear Powered",
        short: "Runs on Fusion Cores; its fuel is the core's charges",
        text: "At 0 HP with an injured engine it starts to melt down: roll 1CD at the start of each round after, and on an Effect it explodes for 10CD, plus its Scale, of Breaking, Radioactive, Vicious damage to everything within Close range.",
        page: 34,
    },
    Rule {
        key: "vq_rugged",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "Rugged",
        short: "Repairing it is 1 easier",
        text: "",
        page: 34,
    },
    Rule {
        key: "vq_single_seat",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "Single-Seat",
        short: "The pilot can also be the gunner at no penalty",
        text: "",
        page: 34,
    },
    Rule {
        key: "vq_watercraft",
        section: Section::Vehicles,
        group: "vehicle qualities",
        title: "Watercraft",
        short: "Travels on water, and only there",
        text: "With a Chassis injury it takes on water, and sinks after twice its Scale in rounds. (Wanderer's Guide, p. 131)",
        page: 34,
    },
];

/// The rule for a vehicle quality as a vehicle lists it ("Cargo 100").
pub fn about_vehicle_quality(name: &str) -> Option<&'static Rule> {
    let base = base_name(name);
    RULES.iter().find(|r| r.group == "vehicle qualities" && r.title.to_lowercase() == base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn keys_are_unique_and_every_section_has_rules() {
        let keys: HashSet<&str> = RULES.iter().map(|r| r.key).collect();
        assert_eq!(keys.len(), RULES.len());
        for s in Section::ALL {
            assert!(RULES.iter().any(|r| r.section == s), "{}", s.label());
            assert_eq!(Section::from_key(s.key()), Some(s));
        }
        assert!(RULES.iter().all(|r| !r.title.is_empty() && !r.short.is_empty() && r.page > 0));
    }

    #[test]
    fn groups_are_in_one_piece() {
        // the page prints a heading when the group changes
        for s in Section::ALL {
            let mut seen: Vec<&str> = Vec::new();
            for r in RULES.iter().filter(|r| r.section == s) {
                if seen.last() != Some(&r.group) {
                    assert!(!seen.contains(&r.group), "{} is split", r.group);
                    seen.push(r.group);
                }
            }
        }
    }

    #[test]
    fn the_numbers_agree_with_the_rules_engine() {
        // (what the sheet says must be what the app does)
        let total = |n: i64| (1..=n).map(crate::combat::extended::bonus_d20_cost).sum::<i64>();
        assert_eq!((total(1), total(2), total(3)), (1, 3, 6));
        assert!(rule("ap_dice").unwrap().short.contains("6 for three"));
        assert!(rule("complication_range").unwrap().short.contains("Treacherous 16+"));
    }

    #[test]
    fn hints_point_at_real_rules() {
        let skills = Skill::ALL.into_iter().flat_map(about_skill);
        let attributes = Attribute::ALL.into_iter().flat_map(about_attribute);
        for key in skills.chain(attributes) {
            assert!(rule(key).is_some(), "{key}");
        }
        for kind in [InjuryKind::Head, InjuryKind::Torso, InjuryKind::Arm, InjuryKind::Leg] {
            assert!(rule(about_injury(kind)).is_some());
        }
    }

    #[test]
    fn values_are_not_part_of_a_name() {
        for n in ["Piercing X", "Piercing 2", "piercing (X)", "Piercing (3)"] {
            assert_eq!(base_name(n), "piercing");
        }
        assert_eq!(base_name("Two-Handed"), "two-handed");
        assert_eq!(base_name("Close Quarters"), "close quarters");
    }

    #[test]
    fn vehicles_point_at_their_rules() {
        for q in crate::vehicle::QUALITIES {
            assert!(about_vehicle_quality(q).is_some(), "{q}");
        }
        assert_eq!(about_vehicle_quality("Cargo 400").unwrap().key, "vq_cargo");
        for d in crate::vehicle::Drive::ALL {
            assert_eq!(rule(d.rule()).unwrap().book(), 7);
        }
    }

    #[test]
    fn under_water_is_another_book() {
        for key in ["underwater_moving", "underwater_attacks", "drowning", "q_aquatic"] {
            assert_eq!(rule(key).unwrap().reference(), "Into the Abyss p. 13");
        }
        assert_eq!(rule("hazards").unwrap().reference(), "Core Rulebook p. 39");
    }

    #[test]
    fn searching_needs_every_word() {
        assert!(matches("", &["anything"]));
        assert!(matches("first MED", &["First Aid", "INT + Medicine"]));
        assert!(!matches("first zebra", &["First Aid"]));
        assert!(!matches("aid", &["paid for"]));
        assert!(matches("d20", &["roll 1d20"]));
    }
}
