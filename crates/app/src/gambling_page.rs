//! Games of chance for the party (6.4.0): who's playing, what's at stake,
//! the dice, and the caps that change hands.

use std::collections::HashSet;

use eframe::egui;
use fallout_core::dice_pool::{d20s, Test, TestResult};
use fallout_core::gambling::{best, doubled, together, Bet, Game, Settled, BETS};
use fallout_core::{Attribute, Rng, Skill};
use fallout_db::{Db, DbError};
use tokio::runtime::Runtime;

use crate::books::page_link;
use crate::campaign_page::Member;
use crate::dice_window::test_dice;
use crate::scale::px;
use crate::travel_page::{plural, target};
use crate::widgets::header;

const OK: egui::Color32 = egui::Color32::from_rgb(120, 220, 120);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 190, 80);

/// Someone who isn't a player character.
#[derive(Debug, Clone, PartialEq)]
struct Stranger {
    name: String,
    target: u32,
    critical: u32,
}

/// Someone's place at the table, with their latest dice.
#[derive(Debug, Clone)]
struct Hand {
    /// A character's id; `None` for a stranger.
    id: Option<String>,
    name: String,
    test: Test,
    dice: Vec<u32>,
    /// Out of a tie-breaker.
    out: bool,
}

/// What was rolled.
enum Play {
    /// One test, with the help's dice.
    One { hand: Hand, help: Vec<(String, Test, u32)> },
    Table(Vec<Hand>),
    Bet { hand: Hand, bet: Bet, die: u32 },
}

pub struct GamblingTab {
    party_id: String,
    game: Game,
    stake: i64,
    /// Something else is at stake: no caps change hands.
    other: bool,
    /// What everyone else put in the pot (blackjack).
    others: i64,
    risk: u32,
    skill: Skill,
    leader: Option<String>,
    helpers: HashSet<String>,
    /// At the table when everyone plays for themselves.
    seated: HashSet<String>,
    strangers: Vec<Stranger>,
    count: u32,
    bet: Bet,
    play: Option<Play>,
    doubles: u32,
    log: Vec<String>,
    rng: Rng,
    message: Option<(bool, String)>,
}

fn successes(hand: &Hand) -> TestResult {
    hand.test.result(&hand.dice)
}

/// What counts at the table: successes, or AP in a duel for those who pass.
fn score(settled: Settled, hand: &Hand) -> Option<u32> {
    if hand.out {
        return None;
    }
    let r = successes(hand);
    match settled {
        Settled::Duel => r.passed.then_some(r.ap),
        _ => Some(r.successes),
    }
}

impl GamblingTab {
    pub fn new(party_id: &str) -> GamblingTab {
        GamblingTab {
            party_id: party_id.to_string(),
            game: Game::Any,
            stake: 20,
            other: false,
            others: 20,
            risk: 1,
            skill: Skill::Barter,
            leader: None,
            helpers: HashSet::new(),
            seated: HashSet::new(),
            strangers: vec![Stranger { name: "a stranger".into(), target: 9, critical: 1 }],
            count: 2,
            bet: Bet::Kind(0),
            play: None,
            doubles: 0,
            log: Vec::new(),
            rng: Rng::from_time(),
            message: None,
        }
    }

    pub fn party_id(&self) -> &str {
        &self.party_id
    }

    /// Returns true when characters' caps changed.
    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db, members: &[Member]) -> bool {
        let mut changed = None;
        // always a line, so the page doesn't jump
        match &self.message {
            Some((ok, text)) => ui.colored_label(if *ok { OK } else { WARN }, text),
            None => ui.label(" "),
        };
        egui::ScrollArea::vertical().id_salt("gambling").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for g in Game::ALL {
                    if ui.selectable_label(self.game == g, g.name()).clicked() && self.game != g {
                        self.game = g;
                        self.risk = g.difficulty();
                        self.play = None;
                        self.message = None;
                        if let Some(s) = g.skills().first() {
                            self.skill = *s;
                        }
                    }
                }
                page_link(ui, 7, 46);
            });
            ui.weak(self.game.about());
            ui.add_space(px(ui, 4.0));
            let playing = members.iter().filter(|m| m.facts.is_some()).count();
            if playing == 0 {
                ui.label("nobody in the party can play yet");
                return;
            }
            self.stakes_ui(ui);
            match self.game.settled() {
                Settled::House | Settled::Pot => self.house_ui(ui, members),
                Settled::Each | Settled::Duel => self.table_setup(ui, members),
                Settled::Bet => self.bet_ui(ui, members),
            }
            ui.separator();
            changed = self.play_ui(ui, members);
            if !self.log.is_empty() {
                ui.add_space(px(ui, 6.0));
                ui.label(header(ui, "TONIGHT"));
                for line in &self.log {
                    ui.label(line);
                }
            }
        });
        match changed {
            Some((text, caps)) => self.settle(runtime, db, text, caps),
            None => false,
        }
    }

    fn stakes_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("stake");
            ui.add_enabled(!self.other, egui::DragValue::new(&mut self.stake).range(1..=99_999).suffix(" caps"));
            ui.checkbox(&mut self.other, "something else").on_hover_text("an item, a favor, chips: no caps change hands here");
            if self.game.settled() == Settled::Pot && !self.other {
                ui.label("the others put in");
                ui.add(egui::DragValue::new(&mut self.others).range(0..=999_999).suffix(" caps"));
            }
            if matches!(self.game.settled(), Settled::House | Settled::Pot) {
                ui.label("risk");
                ui.add(egui::DragValue::new(&mut self.risk).range(0..=5)).on_hover_text("the difficulty");
            }
        });
        if self.game.settled() == Settled::Bet {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("LCK +");
            let usual = self.game.skills();
            for s in usual {
                ui.selectable_value(&mut self.skill, *s, s.name());
            }
            // any other with a good reason
            let named = usual.contains(&self.skill);
            egui::ComboBox::from_id_salt("gamble_skill").selected_text(if named { "another" } else { self.skill.name() }).show_ui(ui, |ui| {
                for s in Skill::ALL {
                    ui.selectable_value(&mut self.skill, s, s.name());
                }
            });
        });
    }

    /// Picks who plays, the luckiest first.
    fn player_ui(&mut self, ui: &mut egui::Ui, able: &[(&Member, (u32, u32))]) {
        if !able.iter().any(|(m, _)| Some(&m.record.id) == self.leader.as_ref()) {
            // whoever can pay, before whoever is lucky
            self.leader = able.iter().max_by_key(|(m, t)| (m.record.caps >= self.stake, t.0)).map(|(m, _)| m.record.id.clone());
        }
        let name = |m: &Member, t: (u32, u32)| if self.game.settled() == Settled::Bet { format!("{} ({} caps)", m.record.name, m.record.caps) } else { format!("{} (TN {}, {} caps)", m.record.name, t.0, m.record.caps) };
        let current = able.iter().find(|(m, _)| Some(&m.record.id) == self.leader.as_ref()).map(|(m, t)| name(m, *t)).unwrap_or_default();
        egui::ComboBox::from_id_salt("gamble_player").selected_text(current).width(px(ui, 260.0)).show_ui(ui, |ui| {
            for (m, t) in able {
                if ui.selectable_label(Some(&m.record.id) == self.leader.as_ref(), name(m, *t)).clicked() {
                    self.leader = Some(m.record.id.clone());
                    self.play = None;
                }
            }
        });
    }

    fn dice_ui(&mut self, ui: &mut egui::Ui) {
        for n in 2..=5 {
            ui.selectable_value(&mut self.count, n, format!("{n}d20"));
        }
    }

    fn able<'a>(&self, members: &'a [Member]) -> Vec<(&'a Member, (u32, u32))> {
        members.iter().filter_map(|m| Some((m, target(m, Attribute::Luck, self.skill)?))).collect()
    }

    fn test(&self, t: (u32, u32), difficulty: u32) -> Test {
        Test { target: t.0, critical: t.1, complication: 20, difficulty }
    }

    fn house_ui(&mut self, ui: &mut egui::Ui, members: &[Member]) {
        let able = self.able(members);
        let mut roll = false;
        ui.horizontal_wrapped(|ui| {
            self.player_ui(ui, &able);
            self.dice_ui(ui);
            roll = ui.button(egui::RichText::new("play").strong()).clicked();
        });
        if able.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.weak("together against the house:");
                for (m, _) in able.iter().filter(|(m, _)| Some(&m.record.id) != self.leader.as_ref()) {
                    let mut on = self.helpers.contains(&m.record.id);
                    if ui.checkbox(&mut on, m.record.name.as_str()).changed() {
                        if on {
                            self.helpers.insert(m.record.id.clone());
                        } else {
                            self.helpers.remove(&m.record.id);
                        }
                    }
                }
            });
        }
        let helping: Vec<&(&Member, (u32, u32))> = able.iter().filter(|(m, _)| self.helpers.contains(&m.record.id) && Some(&m.record.id) != self.leader.as_ref()).collect();
        let difficulty = together(self.risk, helping.len());
        if difficulty != self.risk {
            ui.weak(format!("difficulty {difficulty}: 1 more for every two who help. The stake is the one's who leads."));
        }
        if roll {
            let Some((m, t)) = able.iter().find(|(m, _)| Some(&m.record.id) == self.leader.as_ref()) else { return };
            let help = helping.iter().map(|(m, t)| (m.record.name.clone(), self.test(*t, difficulty))).collect::<Vec<_>>();
            let hand = Hand { id: Some(m.record.id.clone()), name: m.record.name.clone(), test: self.test(*t, difficulty), dice: d20s(&mut self.rng, self.count), out: false };
            let help = help.into_iter().map(|(n, t)| (n, t, d20s(&mut self.rng, 1)[0])).collect();
            self.start(Play::One { hand, help });
        }
    }

    fn start(&mut self, play: Play) {
        self.play = Some(play);
        self.doubles = 0;
        self.message = None;
    }

    fn table_setup(&mut self, ui: &mut egui::Ui, members: &[Member]) {
        let able = self.able(members);
        let duel = self.game.settled() == Settled::Duel;
        ui.horizontal_wrapped(|ui| {
            ui.label("playing:");
            for (m, t) in &able {
                let mut on = self.seated.contains(&m.record.id);
                if ui.checkbox(&mut on, format!("{} (TN {}, {} caps)", m.record.name, t.0, m.record.caps)).changed() {
                    if on {
                        self.seated.insert(m.record.id.clone());
                    } else {
                        self.seated.remove(&m.record.id);
                    }
                }
            }
        });
        let mut gone = None;
        for (i, s) in self.strangers.iter_mut().enumerate() {
            ui.push_id(("stranger", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("x").on_hover_text("away from the table").clicked() {
                        gone = Some(i);
                    }
                    ui.add(egui::TextEdit::singleline(&mut s.name).id_salt("name").desired_width(px(ui, 180.0)));
                    ui.label("TN");
                    ui.add(egui::DragValue::new(&mut s.target).range(1..=20)).on_hover_text("their LCK and skill; a creature's Mind and Other");
                    ui.label("critical up to");
                    ui.add(egui::DragValue::new(&mut s.critical).range(1..=20)).on_hover_text("the skill's rank when it's a tag skill");
                });
            });
        }
        if let Some(i) = gone {
            self.strangers.remove(i);
        }
        let seats = able.iter().filter(|(m, _)| self.seated.contains(&m.record.id)).count() + self.strangers.len();
        let mut roll = false;
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("+ someone else").clicked() {
                self.strangers.push(Stranger { name: format!("stranger {}", self.strangers.len() + 1), target: 9, critical: 1 });
            }
            self.dice_ui(ui);
            let fits = if duel { seats == 2 } else { seats >= 2 };
            roll = ui.add_enabled(fits, egui::Button::new(egui::RichText::new("play").strong())).on_disabled_hover_text(if duel { "caravan is for two" } else { "it takes two or more" }).clicked();
        });
        if roll {
            let difficulty = if duel { 1 } else { 0 };
            let count = self.count;
            let mut hands = Vec::new();
            for (m, t) in able.iter().filter(|(m, _)| self.seated.contains(&m.record.id)) {
                hands.push(Hand { id: Some(m.record.id.clone()), name: m.record.name.clone(), test: self.test(*t, difficulty), dice: d20s(&mut self.rng, count), out: false });
            }
            for s in self.strangers.clone() {
                hands.push(Hand { id: None, name: s.name, test: self.test((s.target, s.critical), difficulty), dice: d20s(&mut self.rng, 2), out: false });
            }
            self.start(Play::Table(hands));
        }
    }

    fn bet_ui(&mut self, ui: &mut egui::Ui, members: &[Member]) {
        let able = self.able(members);
        let mut roll = false;
        ui.horizontal_wrapped(|ui| {
            self.player_ui(ui, &able);
            ui.label("bets on");
            for (k, (name, _, _, ap)) in BETS.iter().enumerate() {
                ui.selectable_value(&mut self.bet, Bet::Kind(k), *name).on_hover_text(format!("{ap} AP for a right guess"));
            }
            let mut n = if let Bet::Number(n) = self.bet { n } else { 7 };
            if ui.selectable_label(matches!(self.bet, Bet::Number(_)), "a number").on_hover_text("3 AP for a right guess").clicked() {
                self.bet = Bet::Number(n);
            }
            if matches!(self.bet, Bet::Number(_)) && ui.add(egui::DragValue::new(&mut n).range(1..=20)).changed() {
                self.bet = Bet::Number(n);
            }
            roll = ui.button(egui::RichText::new("roll the d20").strong()).clicked();
        });
        if roll {
            let Some((m, t)) = able.iter().find(|(m, _)| Some(&m.record.id) == self.leader.as_ref()) else { return };
            let hand = Hand { id: Some(m.record.id.clone()), name: m.record.name.clone(), test: self.test(*t, 0), dice: Vec::new(), out: false };
            let die = d20s(&mut self.rng, 1)[0];
            self.start(Play::Bet { hand, bet: self.bet, die });
        }
    }

    /// The dice, and what settling them does: a line for the log and the
    /// caps for each character.
    fn play_ui(&mut self, ui: &mut egui::Ui, members: &[Member]) -> Option<(String, Vec<(String, i64)>)> {
        let mut play = self.play.take()?;
        let settled = self.game.settled();
        let mut done = None;
        let stake = if self.other { 0 } else { self.stake };
        match &mut play {
            Play::One { hand, help } => {
                ui.strong(hand.name.as_str());
                if let Some(i) = test_dice(ui, &hand.test, &hand.dice) {
                    hand.dice[i] = d20s(&mut self.rng, 1)[0];
                }
                let mut r = successes(hand);
                let own = r.successes;
                for (name, t, die) in help.iter() {
                    let h = t.result(&[*die]);
                    ui.weak(format!("{name} helps: {die}, {}", if h.successes > 0 { "a success" } else { "nothing" }));
                    // help counts only with a success of their own
                    if own > 0 {
                        r.successes += h.successes;
                    }
                    r.complications += h.complications;
                }
                r.passed = r.successes >= hand.test.difficulty;
                r.ap = if r.passed { r.successes - hand.test.difficulty } else { 0 };
                if r.complications > 0 {
                    ui.colored_label(WARN, format!("{}: someone cries foul, or worse", plural(i64::from(r.complications), "complication")));
                }
                let id = hand.id.clone().unwrap_or_default();
                if !r.passed {
                    ui.colored_label(WARN, "lost");
                    if ui.button(self.stake_text("pay up")).clicked() {
                        done = Some((format!("{} loses at {}", hand.name, self.game.name()), vec![(id, -stake)]));
                    }
                } else if settled == Settled::Pot {
                    ui.colored_label(OK, format!("won, {} AP over", r.ap));
                    let pot = if self.other { 0 } else { self.others };
                    if ui.button(if self.other { "take the pot".to_string() } else { format!("take the pot: +{pot} caps") }).clicked() {
                        done = Some((format!("{} wins at {}", hand.name, self.game.name()), vec![(id, pot)]));
                    }
                } else {
                    ui.colored_label(OK, format!("the stake comes back, and {} AP to spend", r.ap));
                    if self.winnings_ui(ui, r.ap) {
                        done = Some((format!("{} wins at {}", hand.name, self.game.name()), vec![(id, doubled(stake, self.doubles))]));
                    }
                }
            }
            Play::Bet { hand, bet, die } => {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("{} bets on {}:", hand.name, bet.text()));
                    ui.label(egui::RichText::new(die.to_string()).heading());
                });
                let id = hand.id.clone().unwrap_or_default();
                if bet.wins(*die) {
                    ui.colored_label(OK, format!("right: the stake comes back, and {} AP to spend", bet.ap()));
                    if self.winnings_ui(ui, bet.ap()) {
                        done = Some((format!("{} wins at {}", hand.name, self.game.name()), vec![(id, doubled(stake, self.doubles))]));
                    }
                } else {
                    ui.colored_label(WARN, "wrong");
                    if ui.button(self.stake_text("pay up")).clicked() {
                        done = Some((format!("{} loses at {}", hand.name, self.game.name()), vec![(id, -stake)]));
                    }
                }
            }
            Play::Table(hands) => {
                for (i, h) in hands.iter_mut().enumerate() {
                    ui.push_id(("hand", i), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let r = successes(h);
                            let what = match settled {
                                _ if h.out => "out".to_string(),
                                Settled::Duel if r.passed => format!("{} AP", r.ap),
                                Settled::Duel => "failed".into(),
                                _ => if r.successes == 1 { "1 success".to_string() } else { format!("{} successes", r.successes) },
                            };
                            ui.strong(format!("{}: {what}", h.name));
                        });
                        if !h.out {
                            if let Some(k) = test_dice(ui, &h.test, &h.dice) {
                                h.dice[k] = d20s(&mut self.rng, 1)[0];
                            }
                        }
                    });
                }
                let scores: Vec<Option<u32>> = hands.iter().map(|h| score(settled, h)).collect();
                let top = best(&scores);
                match top.as_slice() {
                    [] => {
                        ui.label("nobody wins this hand");
                        if ui.button("deal again").clicked() {
                            for h in hands.iter_mut() {
                                h.dice = d20s(&mut self.rng, h.dice.len() as u32);
                            }
                        }
                    }
                    [one] => {
                        let pot = stake * hands.len() as i64;
                        let winner = &hands[*one];
                        ui.colored_label(OK, format!("{} takes the pot", winner.name));
                        if ui.button(if self.other { "settle".to_string() } else { format!("settle: {pot} caps in the pot") }).clicked() {
                            let caps = hands.iter().enumerate().filter_map(|(i, h)| Some((h.id.clone()?, if i == *one { pot - stake } else { -stake }))).collect();
                            done = Some((format!("{} wins at {}", winner.name, self.game.name()), caps));
                        }
                    }
                    several => {
                        let names: Vec<&str> = several.iter().map(|i| hands[*i].name.as_str()).collect();
                        ui.colored_label(WARN, format!("a tie: {}", names.join(" and ")));
                        if ui.button("they play it out").clicked() {
                            for (i, h) in hands.iter_mut().enumerate() {
                                if several.contains(&i) {
                                    h.dice = d20s(&mut self.rng, h.dice.len() as u32);
                                } else {
                                    h.out = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        // someone's staking more than they have
        let who: Vec<&String> = match &play {
            Play::One { hand, .. } | Play::Bet { hand, .. } => hand.id.iter().collect(),
            Play::Table(hands) => hands.iter().filter_map(|h| h.id.as_ref()).collect(),
        };
        for m in members.iter().filter(|m| who.contains(&&m.record.id) && m.record.caps < stake) {
            ui.colored_label(WARN, format!("{} only has {} caps: losing leaves them with nothing, and a debt", m.record.name, m.record.caps));
        }
        if done.is_none() {
            self.play = Some(play);
        }
        done
    }

    fn stake_text(&self, what: &str) -> String {
        if self.other {
            what.to_string()
        } else {
            format!("{what}: -{} caps", self.stake)
        }
    }

    /// What AP adds; true when the winnings are taken.
    fn winnings_ui(&mut self, ui: &mut egui::Ui, ap: u32) -> bool {
        self.doubles = self.doubles.min(ap);
        ui.horizontal_wrapped(|ui| {
            ui.label("double down");
            ui.add(egui::DragValue::new(&mut self.doubles).range(0..=ap).suffix("x")).on_hover_text("1 AP each: the stake again, then half of it, then a quarter...");
            ui.weak("or for an AP: an item from someone at the table, or a favor from someone who bet too much");
        });
        let text = if self.other { "settle".to_string() } else { format!("settle: +{} caps", doubled(self.stake, self.doubles)) };
        ui.button(text).clicked()
    }

    fn settle(&mut self, runtime: &Runtime, db: &Db, text: String, caps: Vec<(String, i64)>) -> bool {
        let result: Result<(), DbError> = caps.iter().filter(|(id, n)| *n != 0 && !id.is_empty()).try_for_each(|(id, n)| {
            runtime.block_on(db.award(std::slice::from_ref(id), 0, *n))?;
            fallout_net::mark_changed(id);
            Ok(())
        });
        let line = match caps.as_slice() {
            [(_, n)] if *n != 0 => format!("{text}: {n:+} caps"),
            _ if !self.other && caps.len() != 1 => format!("{text}, {} caps each at stake", self.stake),
            _ => text,
        };
        match result {
            Ok(()) => {
                self.log.insert(0, line.clone());
                self.log.truncate(20);
                self.message = Some((true, line));
            }
            Err(e) => self.message = Some((false, e.to_string())),
        }
        self.play = None;
        caps.iter().any(|(_, n)| *n != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(id: Option<&str>, dice: &[u32], difficulty: u32) -> Hand {
        Hand { id: id.map(String::from), name: "x".into(), test: Test { target: 10, critical: 2, complication: 20, difficulty }, dice: dice.to_vec(), out: false }
    }

    #[test]
    fn scores_at_the_table() {
        // three successes, or 2 AP over difficulty 1
        assert_eq!(score(Settled::Each, &hand(None, &[1, 9], 0)), Some(3));
        assert_eq!(score(Settled::Duel, &hand(None, &[1, 9], 1)), Some(2));
        assert_eq!(score(Settled::Each, &hand(None, &[15, 16], 0)), Some(0));
        assert_eq!(score(Settled::Duel, &hand(None, &[15, 16], 1)), None);
        assert_eq!(score(Settled::Each, &Hand { out: true, ..hand(None, &[1, 1], 0) }), None);
    }

    /// Caps change hands on a copy of the database in FALLOUT_DB.
    #[test]
    #[ignore]
    fn settling_up() {
        let from = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB");
        let path = std::env::temp_dir().join(format!("fallout_gamble_{}.db", std::process::id()));
        std::fs::copy(from, &path).unwrap();
        let rt = Runtime::new().unwrap();
        rt.block_on(fallout_db::migrate(&path)).unwrap();
        let db = rt.block_on(Db::open(&path)).unwrap();
        let ids: Vec<String> = rt.block_on(db.list_characters()).unwrap().into_iter().take(2).map(|c| c.id).collect();
        let caps = |i: usize| rt.block_on(db.load_character(&ids[i])).unwrap().caps;
        for (i, id) in ids.iter().enumerate() {
            rt.block_on(db.award(std::slice::from_ref(id), 0, 50 - caps(i))).unwrap();
        }
        let mut t = GamblingTab::new("");
        assert!(t.settle(&rt, &db, "won".into(), vec![(ids[0].clone(), 40), (ids[1].clone(), -20)]));
        assert_eq!((caps(0), caps(1)), (90, 30));
        // a debt isn't kept, and nothing at stake changes nothing
        assert!(t.settle(&rt, &db, "lost".into(), vec![(ids[1].clone(), -99)]));
        assert!(!t.settle(&rt, &db, "for fun".into(), vec![(ids[0].clone(), 0)]));
        assert_eq!((caps(0), caps(1), t.log.len()), (90, 0, 3));
        let _ = std::fs::remove_file(path);
    }
}
