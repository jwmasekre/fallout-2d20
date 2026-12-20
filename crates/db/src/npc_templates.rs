//! Promotions (Wanderer's Guide), creature templates (Wanderer's Guide) and
//! human conversions (Settler's Guide) applied to an `NpcDraft`. Each change
//! is made to the draft directly; what's left for the user to decide comes
//! back as notes. Templates and conversions are remembered in
//! `NpcDraft::templates`, because some of them change the building limits.
//! The rules are summarized in docs/npc-rules.md.

use crate::npc_edit::NpcDraft;
use crate::npcs::{NamedText, NpcAttack, NpcKind, IMMUNE, SKILL_COLUMNS};
use fallout_core::npc_rules::{self as rules, NpcType};

/// A creature template or human conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    Alpha,
    Glowing,
    Rabid,
    Scorched,
    SuperMutant,
    Synth,
    Ghoul,
}

impl Template {
    pub const ALL: [Template; 7] = [
        Template::Alpha,
        Template::Glowing,
        Template::Rabid,
        Template::Scorched,
        Template::SuperMutant,
        Template::Synth,
        Template::Ghoul,
    ];

    /// The id stored in `NpcDraft::templates`.
    pub fn id(self) -> &'static str {
        match self {
            Template::Alpha => "alpha",
            Template::Glowing => "glowing",
            Template::Rabid => "rabid",
            Template::Scorched => "scorched",
            Template::SuperMutant => "super_mutant",
            Template::Synth => "synth",
            Template::Ghoul => "ghoul",
        }
    }

    pub fn from_id(id: &str) -> Option<Template> {
        Template::ALL.into_iter().find(|t| t.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Template::Alpha => "Alpha",
            Template::Glowing => "Glowing",
            Template::Rabid => "Rabid",
            Template::Scorched => "Scorched",
            Template::SuperMutant => "Super Mutant",
            Template::Synth => "Third generation synth",
            Template::Ghoul => "Ghoul",
        }
    }

    /// Conversions (Settler's Guide) turn a human into something else;
    /// the others are templates (Wanderer's Guide).
    pub fn is_conversion(self) -> bool {
        matches!(self, Template::SuperMutant | Template::Synth | Template::Ghoul)
    }

    /// One line on what it does, for the builder.
    pub fn summary(self) -> &'static str {
        match self {
            Template::Alpha => "creatures: +1 level, Aggressive and Leader of the Pack",
            Template::Glowing => "not robots: Glowing, immune to Radiation, Radioactive melee attacks",
            Template::Rabid => "not robots: Feral and Rabid, Persistent (Poison) melee attacks",
            Template::Scorched => {
                "non-mutated humans or non-robot creatures: Scorched; humans lose CHA, INT, Luck, most skills and ranged weapons"
            }
            Template::SuperMutant => {
                "humans: CHA and INT at most 6, +2 STR and END, no skill above 4, immune to Poison and Radiation, Barbarian"
            }
            Template::Synth => {
                "humans: becomes Major, +1 STR, PER and INT, +1 DR, synth component, immune to Poison and Radiation"
            }
            Template::Ghoul => "humans: immune to Poison and Radiation, Ghoul, Radiation unarmed attacks",
        }
    }
}

/// The Wanderer's Guide's Legendary abilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegendaryAbility {
    Cruel,
    Explosive,
    LegendaryDamage,
    LegendaryProficiency,
    Radioactive,
    RageHeal,
    Scarred,
    Stalker,
    Toxic,
    Tyrant,
}

impl LegendaryAbility {
    pub const ALL: [LegendaryAbility; 10] = [
        LegendaryAbility::Cruel,
        LegendaryAbility::Explosive,
        LegendaryAbility::LegendaryDamage,
        LegendaryAbility::LegendaryProficiency,
        LegendaryAbility::Radioactive,
        LegendaryAbility::RageHeal,
        LegendaryAbility::Scarred,
        LegendaryAbility::Stalker,
        LegendaryAbility::Toxic,
        LegendaryAbility::Tyrant,
    ];

    pub fn name(self) -> &'static str {
        match self {
            LegendaryAbility::Cruel => "Cruel",
            LegendaryAbility::Explosive => "Explosive",
            LegendaryAbility::LegendaryDamage => "Legendary Damage",
            LegendaryAbility::LegendaryProficiency => "Legendary Proficiency",
            LegendaryAbility::Radioactive => "Radioactive",
            LegendaryAbility::RageHeal => "Rage Heal",
            LegendaryAbility::Scarred => "Scarred",
            LegendaryAbility::Stalker => "Stalker",
            LegendaryAbility::Toxic => "Toxic",
            LegendaryAbility::Tyrant => "Tyrant",
        }
    }

    pub fn characters_only(self) -> bool {
        self == LegendaryAbility::LegendaryProficiency
    }

    pub fn available_to(self, kind: NpcKind) -> bool {
        kind == NpcKind::Character || !self.characters_only()
    }
}

/// How a promotion goes for this draft, or why it can't.
#[derive(Debug, Clone, PartialEq)]
pub struct Promotion {
    pub to: NpcType,
    /// Characters: the Normal -> Major promotion may take two perks
    /// instead of a Legendary ability (Notable -> Major: one perk).
    pub perks_instead: usize,
}

/// Words used in ability texts: "The radroach" / "the radroach" / "its" for
/// creatures, the name and "their" for characters.
struct Words {
    cap: String,
    low: String,
    its: &'static str,
    its_cap: &'static str,
}

fn words(d: &NpcDraft) -> Words {
    let name = d.name.trim();
    if d.is_creature() {
        let base = if name.is_empty() { "creature".to_string() } else { name.to_lowercase() };
        Words { cap: format!("The {base}"), low: format!("the {base}"), its: "its", its_cap: "Its" }
    } else {
        let base = if name.is_empty() { "This NPC".to_string() } else { name.to_string() };
        let low = if name.is_empty() { "this NPC".to_string() } else { name.to_string() };
        Words { cap: base, low, its: "their", its_cap: "Their" }
    }
}

fn fill(text: &str, w: &Words) -> String {
    text.replace("{N}", &w.cap).replace("{n}", &w.low).replace("{its}", w.its).replace("{Its}", w.its_cap)
}

const MUTATES: &str = " When {n} is first reduced below half of {its} maximum HP, {n} mutates and immediately takes an \
    extra turn (an NPC can only mutate once, even if healed). ";

/// The ability text for a Legendary ability, worded for this draft.
pub fn legendary_text(d: &NpcDraft, a: LegendaryAbility) -> NamedText {
    let (effect, mutation) = match a {
        LegendaryAbility::Cruel => (
            "{N} gains 1 Luck point for each critical hit {n} inflicts.",
            "While mutated, all of {its} attacks gain the Vicious damage effect (or +2CD if they already have it).",
        ),
        LegendaryAbility::Explosive => (
            "{N} is volatile.",
            "While mutated, {its} melee attacks gain the Radioactive damage effect, and when reduced to 0 HP {n} \
             explodes, inflicting 12CD Radioactive Energy damage on everything within Close range. Salvaging or \
             butchering the remains is +2 difficulty.",
        ),
        LegendaryAbility::LegendaryDamage => (
            "One of {its} attacks inflicts +3CD damage (included); if it is a ranged attack with a Fire Rate of 1 or \
             more, {n} may use Let Rip once more per scene.",
            "While mutated, {n} may spend 1 AP to take an additional major action to make that attack, without the \
             usual difficulty increase, and regains one use of Let Rip.",
        ),
        LegendaryAbility::LegendaryProficiency => (
            "{N} gains 1 automatic success on tests using one of {its} tag skills.",
            "While mutated, this becomes 2 automatic successes.",
        ),
        LegendaryAbility::Radioactive => (
            "{N} is immune to Radiation damage, and {its} melee attacks gain the Radioactive damage effect.",
            "While mutated, anyone who starts their turn within Close range of {n} suffers 5CD Piercing 1 Radiation \
             damage.",
        ),
        LegendaryAbility::RageHeal => (
            "{N} regains 3 HP at the start of each of {its} turns.",
            "On mutating, {n} heals back to {its} maximum HP.",
        ),
        LegendaryAbility::Scarred => (
            "{N} has +2 Physical and Energy damage resistance (included).",
            "On mutating, roll 1CD for each injury {n} has, removing it on an Effect; {n} also gains +2 more Physical \
             and Energy damage resistance.",
        ),
        LegendaryAbility::Stalker => (
            "{N} gains one automatic success on Sneak tests, and {its} Initiative is increased by +2 (included). While \
             in shadow, darkness, or some form of concealment, {its} Defense is increased by +1.",
            "While mutated, {n} is invisible, as if using a Stealth Boy.",
        ),
        LegendaryAbility::Toxic => (
            "{Its} melee attacks gain the Persistent (Poison) damage effect and the Vicious damage effect (or \
             Radioactive or Stun instead), which also applies to the persistent damage.",
            "While mutated, anyone within Reach of {n} at the start of {its} turn suffers 5CD Poison damage with the \
             same damage effect.",
        ),
        LegendaryAbility::Tyrant => (
            "{N} utterly dominates others of {its} kind, and is accompanied by Normal creatures of {its} type: one if \
             they are the same level, two if they are one or two levels lower, or three if they are three or more \
             levels lower.",
            "On mutating, the same number again arrive as reinforcements.",
        ),
    };
    let w = words(d);
    NamedText { name: Some(a.name().to_string()), text: fill(&format!("{effect}{MUTATES}{mutation}"), &w) }
}

/// A generic ability text worded for this draft (templates, conversions,
/// automatrons); empty text for a name it doesn't know.
pub fn ability_text(d: &NpcDraft, name: &str) -> NamedText {
    let text = match name {
        "Aggressive" => {
            "{N} is quick to action when it senses prey. When {n} enters a scene, immediately generate 1 Action Point: \
             into the group pool if {n} is an ally, or the GM's pool if an enemy."
        }
        "Leader of the Pack" => {
            "While {n} lives, Normal creatures of {its} kind and of a lower level within Close range may re-roll 1d20 \
             on all tests."
        }
        "Glowing" => {
            "{N} is saturated with so much radiation that it glows. Anyone within Reach of {n} at the start of each of \
             {its} turns suffers 2CD Radiation damage. {Its} melee attacks gain the Radioactive damage effect; if they \
             already had it, they instead inflict 2 Radiation damage per Effect rolled."
        }
        "Immune to Radiation" => {
            "{N} reduces all Radiation damage suffered to 0 and cannot suffer any damage or effects from radiation."
        }
        "Immune to Poison" => {
            "{N} reduces all Poison damage suffered to 0 and cannot suffer any damage or effects from poison."
        }
        "Feral" => {
            "{N} is driven purely by feral instinct. Feral NPCs cannot be persuaded or influenced by Speech tests. \
             Feral NPCs will move towards and attack the nearest enemy. If they cannot detect an enemy, they move \
             towards the nearest source of bright light or loud noise. Failing that, they move around randomly or \
             simply lie down and do nothing."
        }
        "Rabid" => {
            "{Its} melee attacks gain the Persistent (Poison) damage effect, and Poison damage inflicted by {n} counts \
             as two exposures to disease (core rulebook p.193)."
        }
        "Scorched" => {
            "{N} is barely intelligent, driven by instinct and aggression against the uninfected. Scorched cannot be \
             persuaded or influenced by Speech tests. They move towards and attack the nearest enemy, and due to their \
             hive mind, when one Scorched becomes aware of prey, all Scorched within Long range are alerted and move \
             to attack. {Its} attacks count as an exposure to disease."
        }
        "Barbarian" => "+2 to Physical and Energy damage resistances (included).",
        "Robot" => {
            "{N} is a robot, immune to the effects of starvation, thirst, and suffocation, and to Poison and Radiation \
             damage. However, machines cannot use food and drink or other consumables, they do not heal naturally, and \
             the Medicine skill cannot be used to heal them: damage to them must be repaired (core rulebook p.34)."
        }
        "Third Generation Synth" => {
            "{N} can pass as human, and any attempt to inspect them reveals them to be human. Third Generation Synths \
             can only be identified after death by the recovery of their Synth Component. A Third Generation Synth \
             posing as a known figure gains a bonus 2d20 to any rolls relating to impersonating the individual."
        }
        "Ghoul" => "{N} is healed by radiation, regaining 1 HP for every 3 points of Radiation damage inflicted on {n}.",
        "Immobile" => {
            "{N} has no legs and cannot take the Move action. If it has arms, it can crawl to anywhere within Medium \
             range as a major action."
        }
        "Jet Propulsion" => "{N} hovers on a thruster, and is unaffected by difficult terrain and obstacles.",
        "360 Vision" => {
            "{N}'s eye stalks see in every direction: the difficulty of PER tests that rely on sight is reduced by 1."
        }
        "Self-Destruct" => {
            "If {n} has both its arms or legs injured, or has been reduced to half or fewer of its maximum HP, it \
             moves towards the nearest enemy and uses its major action to self-destruct: an attack centered on itself \
             that destroys {n}."
        }
        _ => "",
    };
    NamedText { name: Some(name.to_string()), text: fill(text, &words(d)) }
}

fn add_ability(d: &mut NpcDraft, name: &str) {
    if !d.has_ability(name) {
        let a = ability_text(d, name);
        d.abilities.push(a);
    }
}

fn is_melee(d: &NpcDraft, a: &NpcAttack) -> bool {
    let skill = a.skill.as_deref().unwrap_or("");
    if d.is_creature() {
        skill.eq_ignore_ascii_case("Melee")
    } else {
        skill.eq_ignore_ascii_case("Melee Weapons") || skill.eq_ignore_ascii_case("Unarmed")
    }
}

fn has_effect(a: &NpcAttack, effect: &str) -> bool {
    let word = effect.split(' ').next().unwrap_or(effect).to_lowercase();
    a.effects.iter().any(|e| e.to_lowercase().starts_with(&word))
}

/// Add an effect to every melee attack; returns how many already had it.
fn melee_effect(d: &mut NpcDraft, effect: &str) -> usize {
    let melee: Vec<bool> = d.attacks.iter().map(|a| is_melee(d, a)).collect();
    let mut had = 0;
    for (a, m) in d.attacks.iter_mut().zip(melee) {
        if m {
            if has_effect(a, effect) {
                had += 1;
            } else {
                a.effects.push(effect.to_string());
            }
        }
    }
    had
}

fn has_keyword(d: &NpcDraft, word: &str) -> bool {
    d.keywords.iter().any(|k| k.to_lowercase().split_whitespace().any(|w| w == word.to_lowercase()))
}

fn is_robot(d: &NpcDraft) -> bool {
    has_keyword(d, "robot") || has_keyword(d, "synth") || d.has_ability("Robot")
}

fn is_mutated(d: &NpcDraft) -> bool {
    has_keyword(d, "mutated") || has_keyword(d, "ghoul") || has_keyword(d, "mutant")
}

/// Replace the "Human" keyword (or add one).
fn set_kind_keyword(d: &mut NpcDraft, keyword: &str) {
    if let Some(k) = d.keywords.iter_mut().find(|k| k.eq_ignore_ascii_case("human")) {
        *k = keyword.to_string();
    } else if !d.keywords.iter().any(|k| k.eq_ignore_ascii_case(keyword)) {
        d.keywords.insert(0, keyword.to_string());
    }
}

/// Give `points` S.P.E.C.I.A.L. points: `each` to every attribute first (up
/// to its maximum), the rest one at a time to the lowest. Returns the points
/// that wouldn't fit.
fn add_special(d: &mut NpcDraft, points: i64, each: i64) -> i64 {
    let mut left = points;
    for i in 0..7 {
        let room = (d.special_range(i).1 - d.special[i]).max(0);
        let add = each.min(room).min(left);
        d.special[i] += add;
        left -= add;
    }
    while left > 0 {
        let pick = (0..7).filter(|&i| d.special[i] < d.special_range(i).1).min_by_key(|&i| d.special[i]);
        match pick {
            Some(i) => {
                d.special[i] += 1;
                left -= 1;
            }
            None => break,
        }
    }
    left
}

fn set_immune(d: &mut NpcDraft, poison: bool, radiation: bool) {
    if poison {
        d.pois_dr = Some(IMMUNE);
    }
    if radiation {
        d.rads_dr = Some(IMMUNE);
        for v in d.rads_loc.iter_mut() {
            if v.is_some() {
                *v = Some(IMMUNE);
            }
        }
    }
}

/// +n Physical and Energy DR (overall, and on every location set by location).
fn add_dr(d: &mut NpcDraft, n: i64, energy_too: bool) {
    let bump = |v: &mut Option<i64>| {
        if let Some(x) = v {
            if *x < IMMUNE {
                *x += n;
            }
        } else {
            *v = Some(n);
        }
    };
    bump(&mut d.phys_dr);
    for v in d.phys_loc.iter_mut().filter(|v| v.is_some()) {
        bump(v);
    }
    if energy_too {
        bump(&mut d.enrg_dr);
        for v in d.enrg_loc.iter_mut().filter(|v| v.is_some()) {
            bump(v);
        }
    }
}

const SCORCHED_SKILLS: [&str; 5] = ["Athletics", "Melee Weapons", "Sneak", "Survival", "Unarmed"];

fn skill_index(name: &str) -> usize {
    SKILL_COLUMNS.iter().position(|(_, n)| *n == name).unwrap_or(0)
}

impl NpcDraft {
    pub fn has_template(&self, t: Template) -> bool {
        self.templates.iter().any(|id| id == t.id())
    }

    /// The minimum and maximum for one S.P.E.C.I.A.L. attribute, with the
    /// changes conversions and templates make.
    pub fn special_range(&self, i: usize) -> (i64, i64) {
        let (mut lo, mut hi) = rules::CHARACTER_ATTRIBUTE_RANGE;
        if self.has_template(Template::Scorched) && (i == 3 || i == 4) {
            lo = 1;
            hi = 1;
        }
        if self.has_template(Template::SuperMutant) {
            match i {
                3 | 4 => hi = hi.min(6),
                0 | 2 => hi += 2,
                _ => {}
            }
        }
        if self.has_template(Template::Synth) && matches!(i, 0 | 1 | 4) {
            hi += 1;
        }
        (lo, hi)
    }

    /// Extra S.P.E.C.I.A.L. points conversions give past the budget.
    pub fn special_bonus(&self) -> i64 {
        let mut bonus = 0;
        if self.has_template(Template::SuperMutant) {
            bonus += 4;
        }
        if self.has_template(Template::Synth) {
            bonus += 3;
        }
        bonus
    }

    pub fn skill_max(&self) -> i64 {
        if self.has_template(Template::SuperMutant) {
            4
        } else {
            rules::CHARACTER_SKILL_MAX
        }
    }

    /// Scorched characters keep only a few skills.
    pub fn skill_allowed(&self, i: usize) -> bool {
        !self.has_template(Template::Scorched) || SCORCHED_SKILLS.contains(&SKILL_COLUMNS[i].1)
    }

    /// Body + Mind (creatures) or S.P.E.C.I.A.L. (characters) points allowed.
    pub fn attribute_budget(&self) -> i64 {
        let t = self.npc_type();
        if self.is_creature() {
            let budget = rules::creature_attribute_budget(self.level, t);
            if self.has_template(Template::Alpha) && self.level > 1 {
                // the Alpha's level always brings a point
                budget.max(rules::creature_attribute_budget(self.level - 1, t) + 1)
            } else {
                budget
            }
        } else if self.has_template(Template::Scorched) {
            // CHA and INT drop to 1; nothing moves anywhere
            i64::MAX
        } else {
            rules::character_special_budget(self.level, t) + self.special_bonus()
        }
    }

    /// The promotion this draft can take, or why it can't.
    pub fn promotion(&self) -> Result<Promotion, String> {
        match (self.is_creature(), self.npc_type()) {
            (true, NpcType::Normal) => Ok(Promotion { to: NpcType::Legendary, perks_instead: 0 }),
            (true, NpcType::Mighty) => Ok(Promotion { to: NpcType::Legendary, perks_instead: 0 }),
            (false, NpcType::Normal) => Ok(Promotion { to: NpcType::Major, perks_instead: 2 }),
            (false, NpcType::Notable) => Ok(Promotion { to: NpcType::Major, perks_instead: 1 }),
            (_, NpcType::Legendary) | (_, NpcType::Major) => Err("already at the top".into()),
            (_, NpcType::Minion) => Err("minions can't be promoted".into()),
            _ => Err("can't be promoted".into()),
        }
    }

    /// Promote (Wanderer's Guide): Normal / Mighty creatures to Legendary,
    /// Normal / Notable characters to Major. `ability` None means perks
    /// instead (characters). Returns what's left to do.
    pub fn promote(&mut self, ability: Option<LegendaryAbility>) -> Result<Vec<String>, String> {
        let p = self.promotion()?;
        let from = self.npc_type();
        let mut notes = Vec::new();
        self.npc_type = p.to.id();
        if self.is_creature() {
            let (_, hi) = rules::CREATURE_ATTRIBUTE_RANGE;
            let mut give = |d: &mut NpcDraft, body: bool, n: i64| {
                let (a, b) = if body { (&mut d.body, &mut d.mind) } else { (&mut d.mind, &mut d.body) };
                let fit = n.min(hi - *a).max(0);
                *a += fit;
                *b = (*b + n - fit).min(hi);
            };
            if from == NpcType::Normal {
                give(self, true, 2);
                give(self, false, 2);
                notes.push("+2 Body and Mind; HP x3, XP x3".into());
            } else {
                let body = self.body <= self.mind;
                give(self, body, 2);
                notes.push(format!("+2 {}; HP and XP x1.5", if body { "Body" } else { "Mind" }));
            }
        } else {
            let (points, each, tags) = if from == NpcType::Normal { (14, 2, 2) } else { (7, 1, 1) };
            let left = add_special(self, points, each);
            notes.push(format!("+{} S.P.E.C.I.A.L. ({each} to each first)", points - left));
            if left > 0 {
                notes.push(format!("{left} S.P.E.C.I.A.L. points didn't fit"));
            }
            notes.push(format!(
                "pick {tags} more tag skill{} (rank 2) and spend any new skill points",
                if tags == 1 { "" } else { "s" }
            ));
            notes.push(format!(
                "Initiative +{}, HP + {}, Luck points = LCK",
                if from == NpcType::Normal { 4 } else { 2 },
                if from == NpcType::Normal { "2 x LCK" } else { "LCK" }
            ));
            if from == NpcType::Normal {
                notes.push("a Major character should have a unique name".into());
            }
        }
        match ability {
            Some(a) => notes.extend(self.add_legendary(a)),
            None if p.perks_instead > 0 => notes.push(format!(
                "add {} perk{} (special abilities, from the library) instead of a Legendary ability",
                p.perks_instead,
                if p.perks_instead == 1 { "" } else { "s" }
            )),
            None => notes.push("add a Legendary ability".into()),
        }
        notes.push(
            "inventory: one Legendary weapon or armor: make a carried item Legendary, or roll d20 (1-10 armor, \
             core p.201; 11-15 ranged weapons, p.204; 16-20 melee weapons, p.205) and give it a Legendary property \
             (Wanderer's Guide p.96 / p.104); adjust attacks or DR"
                .into(),
        );
        self.apply_derived();
        Ok(notes)
    }

    /// Add a Legendary ability and what it changes. Returns notes.
    pub fn add_legendary(&mut self, a: LegendaryAbility) -> Vec<String> {
        let mut notes = Vec::new();
        if self.has_ability(a.name()) {
            return vec![format!("already has {}", a.name())];
        }
        let text = legendary_text(self, a);
        self.abilities.push(text);
        match a {
            LegendaryAbility::Cruel | LegendaryAbility::Explosive | LegendaryAbility::RageHeal => {}
            LegendaryAbility::LegendaryDamage => {
                let best = self.attacks.iter().enumerate().max_by_key(|(_, at)| at.damage).map(|(i, _)| i);
                match best {
                    Some(i) => {
                        self.attacks[i].damage += 3;
                        notes.push(format!("+3CD on {} (move it if another attack fits better)", self.attacks[i].name));
                    }
                    None => notes.push("add +3CD to one attack".into()),
                }
            }
            LegendaryAbility::LegendaryProficiency => {
                let best = (0..17).filter(|&i| self.tags[i]).max_by_key(|&i| self.skills[i]);
                if let Some(i) = best {
                    let skill = SKILL_COLUMNS[i].1;
                    if let Some(last) = self.abilities.last_mut() {
                        last.text = last.text.replacen("one of their tag skills", &format!("{skill}"), 1);
                    }
                    notes.push(format!("Legendary Proficiency uses {skill} (edit the text to change it)"));
                }
            }
            LegendaryAbility::Radioactive => {
                set_immune(self, false, true);
                melee_effect(self, "Radioactive");
            }
            LegendaryAbility::Scarred => add_dr(self, 2, true),
            LegendaryAbility::Stalker => notes.push("Initiative +2 (included)".into()),
            LegendaryAbility::Toxic => {
                melee_effect(self, "Persistent (Poison)");
                melee_effect(self, "Vicious");
            }
            LegendaryAbility::Tyrant => {}
        }
        self.apply_derived();
        notes
    }

    /// Why a template or conversion can't be applied, if it can't.
    pub fn template_blocked(&self, t: Template) -> Option<String> {
        if self.has_template(t) {
            return Some("already applied".into());
        }
        let creature = self.is_creature();
        let template_taken = self.templates.iter().filter_map(|id| Template::from_id(id)).find(|x| !x.is_conversion());
        let conversion_taken = self.templates.iter().filter_map(|id| Template::from_id(id)).find(|x| x.is_conversion());
        if t.is_conversion() {
            if creature {
                return Some("conversions are for human characters".into());
            }
            if !has_keyword(self, "human") || is_mutated(self) || is_robot(self) {
                return Some("conversions are for (non-mutated) human characters".into());
            }
            if let Some(c) = conversion_taken {
                return Some(format!("already converted ({})", c.name()));
            }
            if t == Template::Synth && self.npc_type() == NpcType::Minion {
                return Some("synths become Major characters; minions can't".into());
            }
            if self.has_template(Template::Scorched) {
                return Some("Scorched".into());
            }
            return None;
        }
        if let Some(other) = template_taken {
            return Some(format!("one template per NPC ({} already)", other.name()));
        }
        match t {
            Template::Alpha if !creature => Some("creatures only".into()),
            Template::Glowing | Template::Rabid if is_robot(self) => Some("not for robots".into()),
            Template::Scorched if creature && is_robot(self) => Some("not for robots".into()),
            Template::Scorched if !creature && (!has_keyword(self, "human") || is_mutated(self) || is_robot(self)) => {
                Some("non-mutated human characters only".into())
            }
            Template::Scorched if conversion_taken.is_some() => Some("converted already".into()),
            _ => None,
        }
    }

    /// Apply a template or conversion. Returns notes on what changed and
    /// what's left to do, plus (Alpha) the level-up gains.
    pub fn apply_template(&mut self, t: Template) -> Result<(Vec<String>, Option<rules::LevelUpGains>), String> {
        if let Some(why) = self.template_blocked(t) {
            return Err(why);
        }
        self.templates.push(t.id().to_string());
        let mut notes = Vec::new();
        let mut gains = None;
        match t {
            Template::Alpha => {
                gains = Some(self.level_up(1));
                add_ability(self, "Aggressive");
                add_ability(self, "Leader of the Pack");
                notes.push("+1 level: +1 Body or Mind (in the budget), +1 to one skill".into());
                notes.push("+1 to one damage resistance or +1CD to one attack (one of the two)".into());
                notes.push("consider \"Alpha\" in the name".into());
            }
            Template::Glowing => {
                add_ability(self, "Glowing");
                add_ability(self, "Immune to Radiation");
                set_immune(self, false, true);
                let had = melee_effect(self, "Radioactive");
                if had > 0 {
                    notes.push("melee attacks that were already Radioactive inflict +2 Radiation per Effect".into());
                }
            }
            Template::Rabid => {
                add_ability(self, "Feral");
                add_ability(self, "Rabid");
                melee_effect(self, "Persistent (Poison)");
            }
            Template::Scorched => {
                add_ability(self, "Scorched");
                if !self.is_creature() {
                    self.special[3] = 1;
                    self.special[4] = 1;
                    // tags on lost skills move to kept ones
                    let mut moved = 0;
                    for i in 0..17 {
                        if !self.skill_allowed(i) {
                            if self.tags[i] {
                                moved += 1;
                            }
                            self.tags[i] = false;
                            self.skills[i] = 0;
                        }
                    }
                    for name in SCORCHED_SKILLS {
                        if moved == 0 {
                            break;
                        }
                        let i = skill_index(name);
                        if !self.tags[i] {
                            self.tags[i] = true;
                            self.skills[i] = self.skills[i].max(rules::TAG_RANK);
                            moved -= 1;
                        }
                    }
                    let before = self.attacks.len();
                    let keep: Vec<bool> = self.attacks.iter().map(|a| is_melee(self, a)).collect();
                    let mut it = keep.iter();
                    self.attacks.retain(|_| *it.next().unwrap_or(&true));
                    if self.attacks.len() < before {
                        notes.push(format!("removed {} ranged attack(s)", before - self.attacks.len()));
                    }
                    notes.push("CHA and INT 1, no Luck points, skills only Athletics, Melee Weapons, Sneak, Survival \
                                and Unarmed"
                        .into());
                }
            }
            Template::SuperMutant => {
                set_kind_keyword(self, "Mutated Human");
                // CHA and INT at most 6, the points go to the others
                let mut freed = 0;
                for i in [3, 4] {
                    if self.special[i] > 6 {
                        freed += self.special[i] - 6;
                        self.special[i] = 6;
                    }
                }
                self.special[0] += 2;
                self.special[2] += 2;
                let mut left = freed;
                while left > 0 {
                    let pick = [0usize, 1, 2, 5, 6]
                        .into_iter()
                        .filter(|&i| self.special[i] < self.special_range(i).1)
                        .min_by_key(|&i| self.special[i]);
                    match pick {
                        Some(i) => {
                            self.special[i] += 1;
                            left -= 1;
                        }
                        None => break,
                    }
                }
                let mut skill_points = 0;
                for r in self.skills.iter_mut() {
                    if *r > 4 {
                        skill_points += *r - 4;
                        *r = 4;
                    }
                }
                if skill_points > 0 {
                    notes.push(format!("{skill_points} skill point(s) from skills at 5 to spend (none above 4)"));
                }
                set_immune(self, true, true);
                add_ability(self, "Immune to Radiation");
                add_ability(self, "Immune to Poison");
                add_ability(self, "Barbarian");
                add_dr(self, 2, true);
                notes.push("CHA and INT at most 6, +2 STR and END, +2 Physical and Energy DR (Barbarian)".into());
            }
            Template::Synth => {
                set_kind_keyword(self, "Robotic Synth");
                if self.npc_type() != NpcType::Major {
                    notes.extend(self.promote(None).unwrap_or_default());
                }
                for i in [0, 1, 4] {
                    self.special[i] += 1;
                }
                add_dr(self, 1, true);
                set_immune(self, true, true);
                add_ability(self, "Robot");
                add_ability(self, "Third Generation Synth");
                if !self.items.iter().any(|i| i.eq_ignore_ascii_case("Synth Component")) {
                    self.items.push("Synth Component".into());
                }
                notes.push("+1 STR, PER and INT, +1 Physical and Energy DR, Synth Component".into());
            }
            Template::Ghoul => {
                set_kind_keyword(self, "Mutated Human");
                set_immune(self, true, true);
                add_ability(self, "Immune to Radiation");
                add_ability(self, "Immune to Poison");
                add_ability(self, "Ghoul");
                let mut n = 0;
                for a in self.attacks.iter_mut() {
                    if a.skill.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("Unarmed")) {
                        a.dtype = "Rad".into();
                        n += 1;
                    }
                }
                if n > 0 {
                    notes.push(format!("{n} unarmed attack(s) now do Radiation damage"));
                }
            }
        }
        self.apply_derived();
        Ok((notes, gains))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn human() -> NpcDraft {
        let mut d = NpcDraft::new(NpcKind::Character);
        d.name = "Judy".into();
        d.level = 5;
        d.special = [5, 5, 5, 5, 5, 5, 5];
        d.skills[0] = 2;
        d.tags[0] = true;
        d.skills[11] = 5;
        d.tags[11] = true;
        d.attacks = vec![
            NpcAttack {
                name: "Unarmed Strike".into(),
                attribute: Some("STR".into()),
                skill: Some("Unarmed".into()),
                damage: 2,
                dtype: "Ph".into(),
                ..Default::default()
            },
            NpcAttack {
                name: "Combat Rifle".into(),
                attribute: Some("AGI".into()),
                skill: Some("Small Guns".into()),
                damage: 5,
                dtype: "Ph".into(),
                ..Default::default()
            },
        ];
        d.apply_derived();
        d
    }

    fn creature() -> NpcDraft {
        let mut d = NpcDraft::new(NpcKind::Creature);
        d.name = "Mole Rat".into();
        d.level = 4;
        d.body = 6;
        d.mind = 4;
        d.melee = Some(2);
        d.attacks = vec![NpcAttack {
            name: "Bite".into(),
            attribute: Some("Body".into()),
            skill: Some("Melee".into()),
            damage: 3,
            dtype: "Ph".into(),
            ..Default::default()
        }];
        d.apply_derived();
        d
    }

    #[test]
    fn promotions_follow_the_rules() {
        let mut c = creature();
        let xp = c.xp.unwrap();
        c.promote(Some(LegendaryAbility::Stalker)).unwrap();
        assert_eq!((c.body, c.mind), (8, 6));
        assert_eq!(c.npc_type(), NpcType::Legendary);
        assert_eq!(c.xp, Some(xp * 3));
        assert!(c.has_ability("Stalker"));
        assert_eq!(c.initiative, Some(16));
        assert!(c.limit_problems().is_empty(), "{:?}", c.limit_problems());
        assert!(c.promotion().is_err());

        let mut h = human();
        h.promote(None).unwrap();
        assert_eq!(h.npc_type(), NpcType::Major);
        assert_eq!(h.special.iter().sum::<i64>(), 35 + 14);
        assert!(h.limit_problems().is_empty(), "{:?}", h.limit_problems());
        assert_eq!(h.budgets().tags, 2);
    }

    #[test]
    fn templates_and_conversions() {
        let mut c = creature();
        c.apply_template(Template::Glowing).unwrap();
        assert_eq!(c.rads_dr, Some(IMMUNE));
        assert!(c.attacks[0].effects.contains(&"Radioactive".to_string()));
        assert!(c.template_blocked(Template::Rabid).is_some());
        assert!(c.abilities.iter().any(|a| a.text.starts_with("The mole rat")));

        let mut a = creature();
        let level = a.level;
        a.apply_template(Template::Alpha).unwrap();
        assert_eq!(a.level, level + 1);
        assert_eq!(a.budgets().attributes, 1);

        let mut s = human();
        s.special = [5, 5, 5, 7, 6, 5, 5];
        s.apply_template(Template::SuperMutant).unwrap();
        assert_eq!(s.special[3], 6);
        assert_eq!(s.special[4], 6);
        assert_eq!(s.skills[11], 4);
        assert!(s.keywords.contains(&"Mutated Human".to_string()));
        assert!(s.limit_problems().is_empty(), "{:?}", s.limit_problems());
        assert!(s.template_blocked(Template::Ghoul).is_some());

        let mut y = human();
        y.apply_template(Template::Synth).unwrap();
        assert_eq!(y.npc_type(), NpcType::Major);
        assert!(y.items.contains(&"Synth Component".to_string()));
        assert!(y.limit_problems().is_empty(), "{:?}", y.limit_problems());

        let mut g = human();
        g.apply_template(Template::Ghoul).unwrap();
        assert_eq!(g.attacks[0].dtype, "Rad");
        assert_eq!(g.pois_dr, Some(IMMUNE));

        let mut x = human();
        x.apply_template(Template::Scorched).unwrap();
        assert_eq!(x.special[3], 1);
        assert_eq!(x.attacks.len(), 1);
        assert!(!x.tags[11]);
        assert_eq!(x.tags.iter().filter(|t| **t).count(), 2);
        assert_eq!(x.luck_points, Some(0));
        assert!(x.limit_problems().is_empty(), "{:?}", x.limit_problems());
    }
}
