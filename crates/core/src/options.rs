//! "What can I do?" (3.1.2): the actions a character can take on a turn and
//! the ways to spend action points and luck, with that character's own
//! numbers. No I/O: the app describes the character as a `Situation`.

use crate::attribute::{Attribute, Special};
use crate::combat::{dying_test, extended::bonus_d20_cost, InjuryKind};
use crate::skills::Skill;

/// A skill as this character has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Trained {
    pub rank: i32,
    pub tagged: bool,
}

/// One of the character's weapons, perks and mods included.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Armed {
    pub name: String,
    pub skill: Option<Skill>,
    /// The target number to hit with it.
    pub target: Option<u32>,
    /// "4 CD Ph"
    pub damage: String,
    /// Extra shots it can fire in one attack.
    pub rate: i64,
    /// "Close", or "" when it has none.
    pub range: String,
    /// The ammunition it uses and how much is left.
    pub ammo: Option<(String, i64)>,
    /// Lower case, without values.
    pub qualities: Vec<String>,
}

impl Armed {
    fn has(&self, quality: &str) -> bool {
        self.qualities.iter().any(|q| q == quality)
    }

    fn hand_or_thrown(&self) -> bool {
        matches!(self.skill, Some(Skill::MeleeWeapons | Skill::Unarmed | Skill::Throwing | Skill::Explosives))
    }
}

/// Added to the difficulty of STR and AGI tests when carrying `over` more than
/// the most.
pub fn load_penalty(over: i64) -> i64 {
    if over > 0 { 1 + over / 50 } else { 0 }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Situation {
    pub special: Special,
    /// In `Skill::ALL` order.
    pub skills: Vec<Trained>,
    pub defense: i64,
    pub luck_points: i64,
    pub max_luck_points: i64,
    /// `None`: not in a party.
    pub party_ap: Option<i64>,
    pub fatigue: i64,
    pub injuries: Vec<InjuryKind>,
    /// At 0 HP, or marked as dying.
    pub down: bool,
    pub carried: i64,
    pub max_carry: i64,
    pub robot: bool,
    /// Chems carried (a robot: repair kits).
    pub chems: Vec<(String, u32)>,
    pub weapons: Vec<Armed>,
    /// Ranks of the perks that change these numbers.
    pub action_boy: u32,
    pub dodger: u32,
    pub healer: u32,
    /// The Fast Shot trait.
    pub fast_shot: bool,
    /// The character's perks and traits as (name, description); those about actions,
    /// AP or luck are listed.
    pub perks: Vec<(String, String)>,
    /// On the encounter page: leaves out what only happens between fights.
    pub in_combat: bool,
}

/// One thing to do.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// The rule behind it (`rules::rule`), or "".
    pub rule: &'static str,
    pub name: String,
    /// One line, or a first line and one for each case.
    pub detail: String,
    /// Why it can't be done right now.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub title: String,
    pub choices: Vec<Choice>,
}

fn choice(rule: &'static str, detail: impl Into<String>) -> Choice {
    Choice {
        rule,
        name: crate::rules::rule(rule).map(|r| r.title.to_string()).unwrap_or_default(),
        detail: detail.into(),
        blocked: None,
    }
}

/// The cheat sheet's own line is enough.
fn plain(rule: &'static str) -> Choice {
    choice(rule, crate::rules::rule(rule).map(|r| r.short).unwrap_or_default())
}

impl Choice {
    fn unless(mut self, blocked: bool, why: impl Into<String>) -> Choice {
        if blocked && self.blocked.is_none() {
            self.blocked = Some(why.into());
        }
        self
    }
}

fn critical(t: Trained) -> String {
    if t.tagged && t.rank > 1 {
        format!("critical 1-{}", t.rank)
    } else {
        "critical 1".to_string()
    }
}

impl Situation {
    pub fn trained(&self, skill: Skill) -> Trained {
        Skill::ALL.iter().position(|s| *s == skill).and_then(|i| self.skills.get(i).copied()).unwrap_or_default()
    }

    /// "INT + Medicine: TN 12, critical 1-3"
    fn test(&self, a: Attribute, skill: Skill) -> String {
        let t = self.trained(skill);
        format!("{} + {}: TN {}, {}", a.abbreviation(), skill.name(), self.special[a] + t.rank, critical(t))
    }

    /// Added to the difficulty of STR and AGI tests while over-encumbered.
    pub fn load_penalty(&self) -> i64 {
        load_penalty(self.carried - self.max_carry)
    }

    /// Carrying twice the limit: no moving, STR and AGI tests fail.
    pub fn pinned(&self) -> bool {
        self.max_carry > 0 && self.carried >= 2 * self.max_carry
    }

    fn hurt(&self, kind: InjuryKind) -> bool {
        self.injuries.contains(&kind)
    }

    /// Enough AP? Not being in a party doesn't stop anything: the table
    /// keeps count itself.
    fn costs(&self, c: Choice, ap: i64) -> Choice {
        match self.party_ap {
            Some(have) if have < ap => c.unless(true, format!("needs {ap} AP, the party has {have}")),
            _ => c,
        }
    }
}

/// What weighs on everything this turn.
pub fn warnings(s: &Situation) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if s.pinned() {
        out.push(("overencumbered", "carrying twice your limit: you can't move, and STR and AGI tests fail".to_string()));
    } else if s.load_penalty() > 0 {
        out.push(("overencumbered", format!("over-encumbered: STR and AGI tests are +{} difficulty", s.load_penalty())));
    }
    for (kind, rule, text) in [
        (InjuryKind::Head, "inj_head", "head injury: no normal actions on the turn after the hit (AP can still buy some); sight tests are +2 difficulty"),
        (InjuryKind::Torso, "inj_torso", "torso injury: you take 2 CD at the end of each turn"),
        (InjuryKind::Arm, "inj_arm", "arm injury: that arm can't be used"),
        (InjuryKind::Leg, "inj_leg", "leg injury: Move is a major action, no Sprint"),
    ] {
        if s.hurt(kind) {
            out.push((rule, text.to_string()));
        }
    }
    if s.fatigue > 0 {
        out.push(("fatigue", format!("fatigue {}: you gain {} less AP from each test", s.fatigue, s.fatigue)));
    }
    out
}

pub fn options(s: &Situation) -> Vec<Group> {
    if s.down {
        let (difficulty, complication) = dying_test(s.injuries.len() as i64);
        let text = format!(
            "at the start of your turn, {}, difficulty {difficulty}, complication {complication}-20",
            s.test(Attribute::Endurance, Skill::Survival)
        );
        return vec![Group {
            title: "at 0 HP: no actions".to_string(),
            choices: vec![choice("dying", text), plain("stabilize")],
        }];
    }
    let mut out = vec![minor(s), major(s), attacks(s), action_points(s), luck(s)];
    let perks = perks(s);
    if !perks.choices.is_empty() {
        out.push(perks);
    }
    out
}

fn moving(s: &Situation) -> Choice {
    plain("move").unless(s.pinned(), "you are carrying too much")
}

fn minor(s: &Situation) -> Group {
    let mut choices = vec![plain("aim").unless(s.fast_shot, "Fast Shot"), plain("draw"), plain("interact")];
    if !s.hurt(InjuryKind::Leg) {
        choices.push(moving(s));
    }
    let list = s.chems.iter().map(|(n, q)| if *q > 1 { format!("{n} x{q}") } else { n.clone() }).collect::<Vec<_>>().join(", ");
    let mut chem = choice("take_chem", if list.is_empty() { String::new() } else { format!("you have {list}") });
    if s.robot {
        chem.name = "Use a repair kit".to_string();
    }
    choices.push(chem.unless(s.chems.is_empty(), if s.robot { "no repair kits" } else { "no chems" }));
    Group { title: "minor actions: one a turn".to_string(), choices }
}

fn major(s: &Situation) -> Group {
    let mut choices = vec![plain("assist_action")];
    choices.push(choice(
        "command",
        format!(
            "you assist it with your own roll\npeople: {}\nanimals: {}\nrobots: {}",
            s.test(Attribute::Charisma, Skill::Speech),
            s.test(Attribute::Charisma, Skill::Survival),
            s.test(Attribute::Intelligence, Skill::Science)
        ),
    ));
    let defend = (s.defense + s.load_penalty() - i64::from(s.dodger > 0)).max(0);
    let more = if s.dodger > 1 { 1 } else { 2 };
    choices.push(
        choice(
            "defend",
            format!(
                "{}, difficulty {defend}: +1 Defense, and +1 more for {more} AP",
                s.test(Attribute::Agility, Skill::Athletics)
            ),
        )
        .unless(s.pinned(), "you are carrying too much"),
    );
    let heals = i64::from(s.trained(Skill::Medicine).rank) + i64::from(s.healer);
    let repairs = i64::from(s.trained(Skill::Repair).rank) + i64::from(s.healer);
    let mut aid = format!(
        "heal, treat an injury, or stabilize\nothers: {}, difficulty = their injuries; heals {heals} HP, +1 per AP\nrobots: {}, difficulty 2 + injuries; heals {repairs} HP",
        s.test(Attribute::Intelligence, Skill::Medicine),
        s.test(Attribute::Intelligence, Skill::Repair)
    );
    let on_self = s.injuries.len() + if s.robot { 3 } else { 1 };
    aid.push_str(&format!("\nyourself: difficulty {on_self}"));
    choices.push(choice("first_aid", aid));
    if s.hurt(InjuryKind::Leg) {
        choices.push(moving(s));
    }
    choices.push(choice(
        "rally",
        format!("{}, difficulty 0: bank the successes as AP", s.test(Attribute::Endurance, Skill::Survival)),
    ));
    choices.push(plain("ready"));
    let why = if s.hurt(InjuryKind::Leg) { "leg injury" } else { "over-encumbered" };
    choices.push(plain("sprint").unless(s.hurt(InjuryKind::Leg) || s.load_penalty() > 0, why));
    choices.push(plain("test_action"));
    Group { title: "major actions: one a turn".to_string(), choices }
}

/// The Attack major action, a line for each weapon.
fn attacks(s: &Situation) -> Group {
    let mut choices = Vec::new();
    for w in &s.weapons {
        let Some(skill) = w.skill else { continue };
        let t = s.trained(skill);
        let a = skill.attribute();
        let mut parts = vec![format!("TN {}, {}", s.special[a] + t.rank, critical(t)), w.damage.clone()];
        if !w.range.is_empty() && !matches!(skill, Skill::MeleeWeapons | Skill::Unarmed) {
            parts.push(w.range.clone());
        }
        let mut empty = None;
        if let Some((ammo, left)) = &w.ammo {
            let burst = if w.has("gatling") { 10 } else { 1 };
            if *left < burst {
                empty = Some(if *left == 0 { format!("no {ammo} left") } else { format!("needs {burst} {ammo}, {left} left") });
            }
            parts.push(if *ammo == w.name { format!("{left} left") } else { format!("{ammo}: {left} left") });
            // the attack itself uses the first shot (or burst)
            let extra = w.rate.min(left / burst - 1).max(0);
            if extra > 0 {
                let (dice, shots) = if burst > 1 { (extra * 2, extra * burst) } else { (extra, extra) };
                parts.push(format!("up to +{dice} CD for {shots} more shot{}", if shots == 1 { "" } else { "s" }));
            }
        }
        let load = s.load_penalty();
        if load > 0 && matches!(a, Attribute::Strength | Attribute::Agility) {
            parts.push(format!("+{load} difficulty"));
        }
        if s.hurt(InjuryKind::Arm) && w.has("two-handed") {
            parts.push("+2 difficulty with one arm".to_string());
        }
        let pinned = s.pinned() && matches!(a, Attribute::Strength | Attribute::Agility);
        choices.push(
            Choice {
                rule: crate::rules::about_skill(skill)[0],
                name: w.name.clone(),
                detail: parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", "),
                blocked: empty,
            }
            .unless(pinned, "you are carrying too much"),
        );
    }
    if choices.is_empty() {
        choices.push(plain("attack").unless(true, "no weapons"));
    }
    choices.push(plain("range"));
    choices.push(plain("within_reach"));
    Group { title: "attack: a major action".to_string(), choices }
}

fn names(s: &Situation, which: impl Fn(&Armed) -> bool) -> String {
    s.weapons.iter().filter(|w| which(w)).map(|w| w.name.as_str()).collect::<Vec<_>>().join(", ")
}

fn action_points(s: &Situation) -> Group {
    let mut choices = Vec::new();
    let mut dice = plain("ap_dice");
    if let Some(have) = s.party_ap {
        let mut spent = 0;
        let mut n = 0;
        while n < 3 && spent + bonus_d20_cost(n + 1) <= have {
            n += 1;
            spent += bonus_d20_cost(n);
        }
        dice.detail.push_str(&match n {
            0 => "; the pool can't pay for any, but the GM can take the AP instead".to_string(),
            3 => "; the pool covers all three".to_string(),
            n => format!("; the pool covers {n}, or give the GM the AP for more"),
        });
    }
    choices.push(dice);
    choices.push(s.costs(plain("ap_minor"), 1));
    let major = if s.action_boy > 0 {
        choice("ap_major", "2 AP: one more major action this turn (2 at most), with no extra difficulty (Action Boy/Girl)")
    } else {
        plain("ap_major")
    };
    // affordable at 1 AP for a Fast Shot character, but only to shoot
    let mut major = s.costs(major, if s.fast_shot { 1 } else { 2 });
    if s.fast_shot {
        major.detail.push_str("; only 1 AP for a ranged attack (Fast Shot)");
    }
    choices.push(major);
    let hand = names(s, Armed::hand_or_thrown);
    if !hand.is_empty() {
        choices.push(s.costs(choice("ap_damage", format!("1 AP each: +1 combat die, up to 3, on a hit with {hand}")), 1));
    }
    let accurate = names(s, |w| w.has("accurate"));
    if !accurate.is_empty() {
        choices.push(s.costs(choice("q_accurate", format!("after Aim, 1 AP each: +1 combat die, up to 3, with {accurate}")), 1));
    }
    let parry = names(s, |w| w.has("parry"));
    if !parry.is_empty() {
        choices.push(s.costs(choice("q_parry", format!("1 AP: +1 Defense against one melee attack, with {parry}")), 1));
    }
    choices.push(s.costs(plain("ap_info"), 1));
    choices.push(s.costs(plain("ap_time"), 2));
    let title = match s.party_ap {
        Some(n) => format!("action points: the party has {n}"),
        None => "action points".to_string(),
    };
    Group { title, choices }
}

fn luck(s: &Situation) -> Group {
    let lck = s.special[Attribute::Luck];
    let lower: Vec<String> = Attribute::ALL
        .into_iter()
        .filter(|a| *a != Attribute::Luck && s.special[*a] < lck)
        .map(|a| format!("{} {}", a.abbreviation(), s.special[a]))
        .collect();
    let deck = if lower.is_empty() {
        choice("luck_deck", format!("1: use LCK in place of the attribute on a test; your LCK {lck} beats none of the others"))
    } else {
        choice("luck_deck", format!("1: use LCK in place of the attribute on a test; your LCK {lck} beats {}", lower.join(", ")))
    };
    let mut choices = vec![plain("luck_reroll"), deck, plain("luck_draw"), plain("luck_timing")];
    if !s.in_combat {
        choices.push(choice("luck_junk", format!("1: find {lck} extra junk")));
    }
    if s.luck_points <= 0 {
        choices = choices.into_iter().map(|c| c.unless(true, "no luck points")).collect();
    }
    if !s.in_combat {
        choices.push(plain("luck_trinket").unless(s.luck_points >= s.max_luck_points, "your luck points are full"));
    }
    Group { title: format!("luck: you have {} of {}", s.luck_points, s.max_luck_points), choices }
}

/// Does this perk's text talk about actions, AP or luck points?
fn about_turns(text: &str) -> bool {
    // "2AP" and "+1 AP" count, "APW" and "map" don't
    let ap = text.match_indices("AP").any(|(i, _)| {
        !text[..i].chars().next_back().is_some_and(char::is_alphabetic) && !text[i + 2..].chars().next().is_some_and(char::is_alphabetic)
    });
    let lower = text.to_lowercase();
    ap || ["minor action", "major action", "luck point", "1 luck", "first luck", "first aid", "sprint", "defend"].iter().any(|w| lower.contains(w))
}

fn perks(s: &Situation) -> Group {
    let choices = s
        .perks
        .iter()
        .filter(|(_, text)| about_turns(text))
        .map(|(name, text)| Choice { rule: "", name: name.clone(), detail: text.clone(), blocked: None })
        .collect();
    Group { title: "your perks and traits".to_string(), choices }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn someone() -> Situation {
        let mut skills = vec![Trained::default(); Skill::ALL.len()];
        let mut set = |skill: Skill, rank, tagged| skills[Skill::ALL.iter().position(|s| *s == skill).unwrap()] = Trained { rank, tagged };
        set(Skill::Medicine, 3, true);
        set(Skill::Athletics, 2, false);
        set(Skill::SmallGuns, 4, true);
        Situation {
            // S P E C I A L
            special: Special::new([4, 5, 5, 6, 9, 5, 6]),
            skills,
            defense: 1,
            luck_points: 2,
            max_luck_points: 6,
            party_ap: Some(1),
            fatigue: 0,
            injuries: vec![],
            down: false,
            carried: 100,
            max_carry: 190,
            robot: false,
            chems: vec![("Stimpak".into(), 2)],
            weapons: vec![Armed {
                name: "10mm Pistol".into(),
                skill: Some(Skill::SmallGuns),
                target: Some(9),
                damage: "4 CD Ph".into(),
                rate: 2,
                range: "Close".into(),
                ammo: Some(("10mm".into(), 10)),
                qualities: vec!["reliable".into()],
            }],
            action_boy: 0,
            dodger: 0,
            healer: 0,
            fast_shot: false,
            perks: vec![],
            in_combat: true,
        }
    }

    fn find(s: &Situation, rule: &str) -> Choice {
        options(s).into_iter().flat_map(|g| g.choices).find(|c| c.rule == rule).unwrap_or_else(|| panic!("no {rule}"))
    }

    #[test]
    fn numbers_are_the_characters_own() {
        let s = someone();
        let aid = find(&s, "first_aid");
        assert!(aid.detail.contains("INT + Medicine: TN 12, critical 1-3"), "{}", aid.detail);
        assert!(aid.detail.contains("heals 3 HP") && aid.detail.contains("yourself: difficulty 1"));
        assert!(find(&s, "defend").detail.contains("AGI + Athletics: TN 7, critical 1, difficulty 1"));
        let gun = find(&s, "attack_ranged");
        assert_eq!(gun.detail, "TN 9, critical 1-4, 4 CD Ph, Close, 10mm: 10 left, up to +2 CD for 2 more shots");
        assert!(find(&s, "luck_deck").detail.contains("beats STR 4, PER 5, END 5, AGI 5"));
    }

    #[test]
    fn what_the_party_cannot_pay_for_is_blocked() {
        let mut s = someone();
        assert_eq!(find(&s, "ap_minor").blocked, None);
        assert_eq!(find(&s, "ap_major").blocked.as_deref(), Some("needs 2 AP, the party has 1"));
        // dice can always be bought from the GM
        assert_eq!(find(&s, "ap_dice").blocked, None);
        assert!(find(&s, "ap_dice").detail.contains("covers 1"));
        for (ap, n) in [(0, "can't pay"), (2, "covers 1"), (3, "covers 2"), (5, "covers 2"), (6, "all three")] {
            s.party_ap = Some(ap);
            assert!(find(&s, "ap_dice").detail.contains(n), "{ap}");
        }
        // no party: nothing is known, so nothing is blocked
        s.party_ap = None;
        assert_eq!(find(&s, "ap_major").blocked, None);
        s.luck_points = 0;
        assert!(find(&s, "luck_reroll").blocked.is_some());
    }

    #[test]
    fn injuries_and_loads_change_the_turn() {
        let mut s = someone();
        s.injuries = vec![InjuryKind::Leg];
        let groups = options(&s);
        assert!(!groups[0].choices.iter().any(|c| c.rule == "move"));
        assert!(groups[1].choices.iter().any(|c| c.rule == "move"));
        assert_eq!(find(&s, "sprint").blocked.as_deref(), Some("leg injury"));
        assert!(find(&s, "first_aid").detail.contains("yourself: difficulty 2"));

        let mut s = someone();
        s.carried = 190;
        assert_eq!(s.load_penalty(), 0);
        s.carried = 191;
        assert_eq!(s.load_penalty(), 1);
        s.carried = 240;
        assert_eq!(s.load_penalty(), 2);
        assert!(find(&s, "sprint").blocked.is_some());
        assert!(find(&s, "defend").detail.contains("difficulty 3"));
        assert!(find(&s, "move").blocked.is_none());
        s.carried = 380;
        assert!(find(&s, "move").blocked.is_some());
        assert!(find(&s, "attack_ranged").blocked.is_some());
    }

    #[test]
    fn ammunition_limits_an_attack() {
        let mut s = someone();
        s.weapons[0].ammo = Some(("10mm".into(), 2));
        assert!(find(&s, "attack_ranged").detail.contains("+1 CD for 1 more shot"));
        s.weapons[0].ammo = Some(("10mm".into(), 0));
        assert_eq!(find(&s, "attack_ranged").blocked.as_deref(), Some("no 10mm left"));
        // Gatling: ten shots to a burst, two dice for each more
        s.weapons[0].qualities = vec!["gatling".into()];
        s.weapons[0].rate = 3;
        s.weapons[0].ammo = Some(("5mm".into(), 35));
        assert!(find(&s, "attack_ranged").detail.contains("+4 CD for 20 more shots"));
        s.weapons[0].ammo = Some(("5mm".into(), 9));
        assert_eq!(find(&s, "attack_ranged").blocked.as_deref(), Some("needs 10 5mm, 9 left"));
    }

    #[test]
    fn robots_and_fast_shots() {
        let mut s = someone();
        s.robot = true;
        s.injuries = vec![InjuryKind::Arm];
        assert!(find(&s, "first_aid").detail.ends_with("yourself: difficulty 4"));
        s.fast_shot = true;
        assert!(find(&s, "aim").blocked.is_some());
        // one AP is enough, for a ranged attack
        assert_eq!(find(&s, "ap_major").blocked, None);
        assert!(find(&s, "ap_major").detail.contains("only 1 AP for a ranged attack"));
        s.party_ap = Some(0);
        assert_eq!(find(&s, "ap_major").blocked.as_deref(), Some("needs 1 AP, the party has 0"));
    }

    #[test]
    fn at_zero_health_there_is_only_dying() {
        let mut s = someone();
        s.down = true;
        s.injuries = vec![InjuryKind::Arm];
        let groups = options(&s);
        assert_eq!(groups.len(), 1);
        assert!(groups[0].choices[0].detail.contains("difficulty 1, complication 19-20"));
    }

    #[test]
    fn perks_change_the_numbers_or_are_listed() {
        let mut s = someone();
        s.party_ap = Some(6);
        s.action_boy = 1;
        s.dodger = 2;
        s.healer = 2;
        assert!(find(&s, "ap_major").detail.contains("no extra difficulty"));
        assert!(find(&s, "defend").detail.contains("difficulty 0: +1 Defense, and +1 more for 1 AP"));
        assert!(find(&s, "first_aid").detail.contains("heals 5 HP"));
        s.perks = vec![
            ("Gun Fu".into(), "spend 1AP and 1 ammo".into()),
            ("Hoarder".into(), "a bigger 25mm Grenade APW and a map".into()),
        ];
        let perks = options(&s).pop().unwrap();
        assert_eq!(perks.choices.len(), 1);
        assert_eq!(perks.choices[0].name, "Gun Fu");
    }

    #[test]
    fn every_choice_has_a_rule_behind_it() {
        let mut s = someone();
        s.in_combat = false;
        s.injuries = InjuryKind::ALL.to_vec();
        s.carried = 200;
        s.fatigue = 1;
        s.weapons[0].qualities = vec!["accurate".into(), "parry".into()];
        for c in options(&s).iter().flat_map(|g| &g.choices) {
            assert!(crate::rules::rule(c.rule).is_some() && !c.name.is_empty(), "{c:?}");
        }
        for (rule, _) in warnings(&s) {
            assert!(crate::rules::rule(rule).is_some(), "{rule}");
        }
        assert_eq!(warnings(&s).len(), 6);
    }
}
