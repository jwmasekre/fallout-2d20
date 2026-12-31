//! After a fight (6.2.0): XP for the NPCs beaten or got past, and searching
//! the bodies. Also the NPCs that act as a group.

use std::collections::HashSet;

use fallout_db::group_of;

use super::*;
use crate::books::page_link;
use fallout_db::finds::Haul;

/// The most NPCs in a group.
pub(super) use fallout_db::fight::GROUP;

/// The page's own state; what was found is kept with the encounter.
pub(super) struct After {
    pub open: bool,
    loot: crate::loot_page::LootPage,
    /// The finds have been read from the encounter.
    read: bool,
    /// Combat dice for junk; one item for each Effect.
    junk: i64,
    /// Whether an NPC counts for XP, when it isn't by being out.
    counts: HashMap<String, bool>,
    /// Characters who don't get the XP.
    left_out: HashSet<String>,
    /// What was last seen on each body's list, by name: it can be put back
    /// after "clear" (8.26.0). Until the encounter is closed.
    kept: HashMap<String, Haul>,
}

impl After {
    pub fn renamed(&mut self, was: &str, now: &str) {
        self.loot.rename(was, now.trim());
        if let Some(mut h) = self.kept.remove(was) {
            h.table = now.trim().to_string();
            self.kept.insert(h.table.clone(), h);
        }
    }
}

impl Default for After {
    fn default() -> Self {
        After { open: false, loot: Default::default(), read: false, junk: 1, counts: HashMap::new(), left_out: HashSet::new(), kept: HashMap::new() }
    }
}

enum Do {
    /// One body, searched before or not; or all that haven't been, for "".
    Search(String),
    /// Its finds go back on the list.
    PutBack(String),
    /// The heading and the sentence.
    Work(String, String),
    Award(i64, Vec<String>, Vec<String>),
}

impl Tracker {
    /// The NPCs whose XP counts, and what they're worth together.
    fn worth(&self, ctx: &Ctx) -> (Vec<String>, i64) {
        let mut ids = Vec::new();
        let mut xp = 0;
        for c in self.combatants.iter().filter(|c| matches!(c.source, Source::Npc) && !c.rewarded) {
            let out = is_out(c, &self.live(c, ctx));
            if self.after.counts.get(&c.id).copied().unwrap_or(out) {
                ids.push(c.id.clone());
                xp += c.draft.as_ref().and_then(|d| d.xp).unwrap_or(0);
            }
        }
        (ids, xp)
    }

    pub(super) fn after_ui(&mut self, ui: &mut egui::Ui, height: f32, runtime: &Runtime, db: &Db, ctx: &mut Ctx) {
        self.after.loot.ready(runtime, db, &self.enc.party_id);
        if !self.after.read {
            self.after.read = true;
            self.after.loot.import_finds(&self.enc.haul);
        }
        for c in self.combatants.iter().filter(|c| c.searched) {
            if let Some(h) = self.after.loot.haul(&c.name).filter(|h| self.after.kept.get(&c.name) != Some(*h)).cloned() {
                self.after.kept.insert(c.name.clone(), h);
            }
        }
        let mut doing = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(header(ui, "AFTER THE FIGHT"));
            page_link(ui, 1, 335);
        });
        let npcs: Vec<Combatant> = self.combatants.iter().filter(|c| matches!(c.source, Source::Npc)).cloned().collect();
        if npcs.is_empty() {
            ui.weak("no NPCs were added for this fight");
        }
        egui::ScrollArea::both().id_salt("after_npcs").max_height(height * 0.45).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("after_grid").num_columns(4).striped(true).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
                for h in ["counts", "name", "xp", "body"] {
                    ui.label(header(ui, h));
                }
                ui.end_row();
                for c in &npcs {
                    let out = is_out(c, &self.live(c, ctx));
                    let Some(d) = &c.draft else { continue };
                    let mut counts = !c.rewarded && self.after.counts.get(&c.id).copied().unwrap_or(out);
                    let tick = ui.add_enabled(!c.rewarded, egui::Checkbox::new(&mut counts, ""));
                    if tick.on_hover_text("beaten, or got past in some other way").on_disabled_hover_text("this XP has been given out").changed() {
                        self.after.counts.insert(c.id.clone(), counts);
                    }
                    ui.label(c.name.as_str());
                    let xp = d.xp.unwrap_or(0).to_string();
                    ui.label(if c.rewarded { egui::RichText::new(xp).weak().strikethrough() } else { egui::RichText::new(xp) });
                    ui.horizontal(|ui| {
                        if !out {
                            ui.weak("still standing");
                            return;
                        }
                        if c.searched {
                            ui.weak("searched");
                            if self.after.loot.haul(&c.name).is_none() && self.after.kept.contains_key(&c.name) {
                                let tip = "the same things as before, back on the list below; what was given stays marked";
                                if ui.button("put it back").on_hover_text(tip).clicked() {
                                    doing = Some(Do::PutBack(c.name.clone()));
                                }
                            }
                            if ui.button("search again").on_hover_text("rolls anew for what's on the body").clicked() {
                                doing = Some(Do::Search(c.id.clone()));
                            }
                        } else {
                            let notes = crate::loot_page::leavings::remarks(d);
                            let button = ui.button("search");
                            let button = if notes.is_empty() { button } else { button.on_hover_text(notes.join("\n\n")) };
                            if button.clicked() {
                                doing = Some(Do::Search(c.id.clone()));
                            }
                        }
                        for (label, sentence) in [("butcher", &d.butcher), ("salvage", &d.salvage)] {
                            if let Some(s) = sentence {
                                if ui.button(label).on_hover_text(format!("{s}\n\nclick once the test is passed; for AP spent, change the number below")).clicked() {
                                    doing = Some(Do::Work(format!("{}: {label}", c.name), s.clone()));
                                }
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("junk on each body");
            ui.add(egui::DragValue::new(&mut self.after.junk).range(0..=5).suffix(" CD"))
                .on_hover_text("one junk item for each Effect: 1 CD for most people, 2 CD for those who scavenge, 0 for those with nothing on them");
            let left = npcs.iter().filter(|c| !c.searched && is_out(c, &self.live(c, ctx))).count();
            if ui.add_enabled(left > 0, egui::Button::new("search them all")).clicked() {
                doing = Some(Do::Search(String::new()));
            }
        });
        // XP
        let (beaten, xp) = self.worth(ctx);
        let there: Vec<(String, String)> = ctx
            .members
            .iter()
            .filter(|m| self.combatants.iter().any(|c| matches!(&c.source, Source::Character(id) if *id == m.record.id)))
            .map(|m| (m.record.id.clone(), m.record.name.clone()))
            .collect();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{xp} XP")).on_hover_text("every character gets all of it");
            ui.label("each for");
            if there.is_empty() {
                ui.weak("nobody: no characters are in this fight");
            }
            for (id, name) in &there {
                let mut on = !self.after.left_out.contains(id);
                if ui.checkbox(&mut on, name.as_str()).changed() {
                    if on {
                        self.after.left_out.remove(id);
                    } else {
                        self.after.left_out.insert(id.clone());
                    }
                }
            }
            let who: Vec<String> = there.iter().map(|(id, _)| id.clone()).filter(|id| !self.after.left_out.contains(id)).collect();
            if ui.add_enabled(xp > 0 && !who.is_empty(), egui::Button::new("award")).clicked() {
                doing = Some(Do::Award(xp, who, beaten));
            }
        });
        ui.separator();
        let left = (height - ui.min_rect().height()).max(px(ui, 180.0));
        self.after.loot.finds_ui(ui, left, runtime, db);
        if let Some(doing) = doing {
            if let Err(e) = self.after_do(doing, runtime, db, ctx) {
                self.say(false, e.to_string());
            }
        }
        // not in the middle of a drag
        let finds = self.after.loot.export_finds();
        let same = finds == self.enc.haul || (self.enc.haul.is_null() && finds.as_array().is_some_and(|a| a.is_empty()));
        if !same && !ui.input(|i| i.pointer.any_down()) {
            self.enc.haul = finds;
            if let Err(e) = runtime.block_on(db.save_encounter(&self.enc)) {
                self.say(false, e.to_string());
            }
        }
    }

    fn after_do(&mut self, doing: Do, runtime: &Runtime, db: &Db, ctx: &mut Ctx) -> Result<(), DbError> {
        match doing {
            Do::Search(id) => {
                let bodies: Vec<Combatant> = self
                    .combatants
                    .iter()
                    .filter(|c| matches!(c.source, Source::Npc) && if id.is_empty() { !c.searched } else { c.id == id })
                    .filter(|c| is_out(c, &self.live(c, ctx)))
                    .cloned()
                    .collect();
                for c in bodies {
                    let Some(mut d) = c.draft.clone() else { continue };
                    d.name = c.name.clone();
                    self.after.loot.find_on_body(&d, self.after.junk);
                    self.update(runtime, db, &c.id, |c| c.searched = true)?;
                }
            }
            Do::PutBack(name) => {
                if let Some(h) = self.after.kept.get(&name).cloned() {
                    self.after.loot.add(h);
                }
            }
            Do::Work(heading, sentence) => {
                if !self.after.loot.find_in(&heading, &sentence) {
                    self.say(false, format!("{heading}: {sentence}"));
                }
            }
            Do::Award(xp, who, beaten) => {
                runtime.block_on(db.award(&who, xp, 0))?;
                for m in ctx.members.iter_mut().filter(|m| who.contains(&m.record.id)) {
                    m.record.xp = (m.record.xp as i64 + xp).max(0) as u64;
                }
                for id in &beaten {
                    self.update(runtime, db, id, |c| c.rewarded = true)?;
                }
                self.say(true, format!("{xp} xp for {} character(s)", who.len()));
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------- groups

    /// Those of the group still standing; empty when it isn't a group.
    pub(super) fn standing(&self, c: &Combatant, ctx: &Ctx) -> Vec<Combatant> {
        let ids = group_of(&self.combatants, &c.id);
        if ids.len() < 2 {
            return Vec::new();
        }
        ids.iter().filter_map(|id| self.combatant(id)).filter(|c| !is_out(c, &self.live(c, ctx))).cloned().collect()
    }

    pub(super) fn in_group(&self, id: &str) -> bool {
        group_of(&self.combatants, id).len() > 1
    }

    /// Others like this one that aren't in a group or out of the fight.
    pub(super) fn alike(&self, c: &Combatant) -> Vec<String> {
        fight::alike(&self.combatants, c)
    }

    /// These act as one with the first.
    pub(super) fn group(&mut self, runtime: &Runtime, db: &Db, ids: &[String]) -> Result<(), DbError> {
        let mut enc = self.enc.clone();
        self.arrange(runtime, db, |list| fight::group(&mut enc, list, ids))?;
        if enc != self.enc {
            self.enc = enc;
            runtime.block_on(db.save_encounter(&self.enc))?;
        }
        Ok(())
    }

    /// What acting as a group does, on its turn.
    pub(super) fn group_ui(&self, ui: &mut egui::Ui, standing: &[Combatant]) {
        let Some(d) = standing.first().and_then(|c| c.draft.as_ref()) else { return };
        let more = standing.len() as i64 - 1;
        if more == 0 {
            ui.weak(format!("only {} is left of the group", standing[0].name));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("a group of {}", standing.len()));
            ui.weak("one turn between them");
            page_link(ui, 1, 335);
        });
        for line in fight::group_lines(d, standing.len()) {
            ui.add(egui::Label::new(line).wrap());
        }
        ui.separator();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fight on a copy of the database in FALLOUT_DB.
    #[test]
    #[ignore]
    fn a_gang_and_its_leavings() {
        let from = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB");
        let path = std::env::temp_dir().join(format!("fallout_gang_{}.db", std::process::id()));
        std::fs::copy(from, &path).unwrap();
        let rt = Runtime::new().unwrap();
        rt.block_on(fallout_db::migrate(&path)).unwrap();
        let db = rt.block_on(Db::open(&path)).unwrap();
        let who = rt.block_on(db.list_characters()).unwrap().into_iter().find(|c| !c.party_id.is_empty()).unwrap();
        let enc = rt.block_on(db.create_encounter(&who.party_id, "gang")).unwrap();
        let mut t = Tracker::open(&rt, &db, enc);
        let (details, names) = (ItemDetails::default(), ItemNames::default());
        let (mut members, traits) = (Vec::new(), HashMap::new());
        let ctx = &mut Ctx { members: &mut members, details: &details, names: &names, perks: &[], traits: &traits, party_ap: 0 };
        let mut d = NpcDraft::new(NpcKind::Character);
        (d.name, d.initiative, d.health, d.xp) = ("Thug".into(), Some(9), Some(10), Some(24));
        d.items = vec!["Wealth 2".into(), "Pipe Gun".into()];
        t.add_npcs(&rt, &db, d.clone(), "Thug", 6);
        d.initiative = Some(5);
        t.add_npcs(&rt, &db, d, "Boss", 1);
        let id = |t: &Tracker, n: &str| t.combatants.iter().find(|c| c.name == n).unwrap().id.clone();
        let first = t.combatant(&id(&t, "Thug 1")).unwrap().clone();
        let alike = t.alike(&first);
        assert_eq!(alike.len(), 5, "the boss is another kind");
        let ids: Vec<String> = std::iter::once(first.id.clone()).chain(alike).collect();
        t.apply(vec![Op::Group(ids), Op::Start], &rt, &db, ctx);
        // five in the group at most, so three turns a round
        assert_eq!((t.standing(&first, ctx).len(), fight::leaders(&t.combatants).len()), (5, 3));
        assert_eq!(t.enc.current, Some(first.id.clone()));
        // its leader dies and the others go on
        t.apply(vec![Op::Dead(first.id.clone(), true), Op::Next, Op::Next, Op::Next], &rt, &db, ctx);
        assert_eq!((t.enc.round, t.enc.current.clone()), (2, Some(first.id.clone())));
        assert_eq!(t.standing(&first, ctx).len(), 4);
        // only the dead one counts, and only until it's given out
        assert_eq!(t.worth(ctx), (vec![first.id.clone()], 24));
        t.after.loot.ready(&rt, &db, &who.party_id);
        t.after_do(Do::Search(String::new()), &rt, &db, ctx).unwrap();
        assert_eq!(t.after.loot.export_finds().as_array().unwrap().len(), 1);
        assert!(t.combatant(&first.id).unwrap().searched);
        // once more: another list, and only when asked for
        t.after_do(Do::Search(first.id.clone()), &rt, &db, ctx).unwrap();
        t.after_do(Do::Search(String::new()), &rt, &db, ctx).unwrap();
        assert_eq!(t.after.loot.export_finds().as_array().unwrap().len(), 2);
        // cleared too early: back as it was, under its new name too
        let had = t.after.loot.haul("Thug 1").unwrap().clone();
        t.after.kept.insert("Thug 1".into(), had.clone());
        t.after.loot.import_finds(&serde_json::Value::Null);
        t.apply(vec![Op::Call(first.id.clone(), " Big Tony ".into())], &rt, &db, ctx);
        t.after_do(Do::PutBack("Big Tony".into()), &rt, &db, ctx).unwrap();
        assert_eq!(t.after.loot.haul("Big Tony").map(|h| &h.items), Some(&had.items));
        assert_eq!(rt.block_on(db.combatants(&t.enc.id)).unwrap().iter().filter(|c| c.name == "Big Tony").count(), 1);
        let before = rt.block_on(db.load_character(&who.id)).unwrap().xp;
        t.after_do(Do::Award(24, vec![who.id.clone()], vec![first.id.clone()]), &rt, &db, ctx).unwrap();
        assert_eq!(rt.block_on(db.load_character(&who.id)).unwrap().xp, before + 24);
        assert_eq!(t.worth(ctx).1, 0);
        // splitting it: everyone still there acts alone
        t.apply(vec![Op::Ungroup(first.id.clone())], &rt, &db, ctx);
        assert_eq!(fight::leaders(&t.combatants).len(), 7);
        let _ = std::fs::remove_file(path);
    }
}
