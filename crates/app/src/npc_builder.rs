//! The NPC builder: edits an `NpcDraft` (new, a copy of any NPC, or a custom
//! NPC), with the stat block previewed beside it. With "ignore limits" off
//! the building rules are enforced: an edit that would break them is undone,
//! and derived values (HP, initiative, XP, attack TNs, ...) follow the rules.

use eframe::egui;

use crate::npc_page::block_ui;
use crate::scale::px;
use crate::widgets::header;
use fallout_core::combat::HitTable;
use fallout_core::npc_rules::{LevelUpGains, NpcType};
use fallout_db::{
    damage_type_name, skill_attribute, Db, LegendaryAbility, NamedText, NpcAttack, NpcDraft, NpcKind, PartyNpc, Template,
    WeaponDetail, IMMUNE, SKILL_COLUMNS, SPECIAL_NAMES,
};
use tokio::runtime::Runtime;

const DAMAGE_TYPES: [&str; 5] = ["Ph", "En", "Rad", "Poi", "Ph/En"];
const RANGES: [&str; 6] = ["", "C", "M", "L", "X", "R"];
const LOCATION_NAMES: [&str; 6] = ["Head", "Left Arm", "Right Arm", "Torso", "Left Leg", "Right Leg"];
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 150, 110);

pub enum BuilderAction {
    None,
    /// Leave the builder; the id of the NPC last saved, if any.
    Close(Option<(NpcKind, String)>),
}

pub struct Builder {
    pub draft: NpcDraft,
    pub ignore_limits: bool,
    title: String,
    flash: Option<String>,
    weapons: Vec<WeaponDetail>,
    abilities: Vec<NamedText>,
    perks: Vec<NamedText>,
    families: Vec<(String, Option<String>)>,
    keywords_text: String,
    items_text: String,
    /// effects / qualities text per attack, kept so commas can be typed
    attack_text: Vec<[String; 2]>,
    weapon_search: String,
    ability_search: String,
    option_search: String,
    level_by: i64,
    gains: Option<(i64, i64, LevelUpGains)>,
    attack_dice_left: i64,
    resistances_left: i64,
    /// the Alpha template's +1CD or +1 DR: using one uses up the other
    either_or: bool,
    legendary_pick: Option<LegendaryAbility>,
    template_notes: Vec<String>,
    /// a promotion or template may leave things outside the rules: turn the
    /// limits off instead of undoing it
    allow_once: bool,
    /// Editing a party's copy (2.3.0): saving writes it back to the party.
    party: Option<PartyNpc>,
    /// Building an NPC for an encounter (2.4.0): saving hands the draft back
    /// in `result` instead of writing to the codex.
    pub detached: bool,
    pub result: Option<NpcDraft>,
    saved: Option<(NpcKind, String)>,
    dirty: bool,
    /// The draft as it was opened, or saved last.
    opened: NpcDraft,
    /// In a browser (8.20.0): the server saves it, and `done` says how that
    /// went.
    pub web: bool,
    /// To be sent: the npc, and as it was.
    pub outgoing: Option<(NpcDraft, Option<NpcDraft>)>,
    /// What was sent, and whether to close once it's saved.
    sent: Option<(NpcDraft, bool)>,
}

fn split_list(text: &str, sep: char) -> Vec<String> {
    text.split(sep).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

fn opt_text(ui: &mut egui::Ui, label: &str, value: &mut Option<String>, rows: usize) {
    ui.label(label);
    let mut text = value.clone().unwrap_or_default();
    let edit = if rows > 1 {
        egui::TextEdit::multiline(&mut text).desired_rows(rows).desired_width(f32::INFINITY)
    } else {
        egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY)
    };
    if ui.add(edit).changed() {
        *value = if text.trim().is_empty() { None } else { Some(text) };
    }
}

/// A number that may be "-" (None).
fn opt_number(ui: &mut egui::Ui, value: &mut Option<i64>, range: std::ops::RangeInclusive<i64>) {
    let mut has = value.is_some();
    if ui.checkbox(&mut has, "").on_hover_text("unchecked: shown as -").changed() {
        *value = if has { Some(*range.start()) } else { None };
    }
    if let Some(v) = value {
        ui.add(egui::DragValue::new(v).range(range));
    } else {
        ui.label("-");
    }
}

/// A damage resistance: a number, Immune (255) or "-".
fn dr_edit(ui: &mut egui::Ui, id: &str, value: &mut Option<i64>) {
    let mode = match value {
        Some(v) if *v == IMMUNE => "immune",
        Some(_) => "value",
        None => "-",
    };
    egui::ComboBox::from_id_salt(id).selected_text(mode).width(px(ui, 80.0)).show_ui(ui, |ui| {
        if ui.selectable_label(mode == "value", "value").clicked() && mode != "value" {
            *value = Some(0);
        }
        if ui.selectable_label(mode == "immune", "immune").clicked() {
            *value = Some(IMMUNE);
        }
        if ui.selectable_label(mode == "-", "-").on_hover_text("shown as - (none listed)").clicked() {
            *value = None;
        }
    });
    if let Some(v) = value {
        if *v != IMMUNE {
            ui.add(egui::DragValue::new(v).range(0..=99));
        }
    }
}

fn named_list(ui: &mut egui::Ui, id: &str, list: &mut Vec<NamedText>) {
    let mut remove = None;
    let mut swap = None;
    let n = list.len();
    for (i, entry) in list.iter_mut().enumerate() {
        ui.push_id((id, i), |ui| {
            ui.horizontal(|ui| {
                let mut name = entry.name.clone().unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut name).desired_width(px(ui, 220.0)).hint_text("name")).changed() {
                    entry.name = if name.trim().is_empty() { None } else { Some(name) };
                }
                if ui.add_enabled(i > 0, egui::Button::new("up")).clicked() {
                    swap = Some((i, i - 1));
                }
                if ui.add_enabled(i + 1 < n, egui::Button::new("down")).clicked() {
                    swap = Some((i, i + 1));
                }
                if ui.button("remove").clicked() {
                    remove = Some(i);
                }
            });
            ui.add(egui::TextEdit::multiline(&mut entry.text).desired_rows(2).desired_width(f32::INFINITY));
            ui.add_space(px(ui, 4.0));
        });
    }
    if let Some((a, b)) = swap {
        list.swap(a, b);
    }
    if let Some(i) = remove {
        list.remove(i);
    }
}

/// A search box and a menu of library entries matching it; returns the pick.
fn library_picker(
    ui: &mut egui::Ui,
    id: &str,
    search: &mut String,
    libraries: &[(&str, &[NamedText])],
) -> Option<NamedText> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(search).desired_width(px(ui, 180.0)).hint_text("search the library"));
        let needle = search.trim().to_lowercase();
        egui::ComboBox::from_id_salt(id).selected_text("add from library").height(crate::scale::dropdown(ui.ctx(), 16)).show_ui(ui, |ui| {
            let mut shown = 0;
            for (tag, lib) in libraries {
                for entry in lib.iter() {
                    let name = entry.name.as_deref().unwrap_or("");
                    if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                        continue;
                    }
                    shown += 1;
                    if shown > 200 {
                        break;
                    }
                    let label = if tag.is_empty() { name.to_string() } else { format!("{name} ({tag})") };
                    if ui.selectable_label(false, label).on_hover_text(&entry.text).clicked() {
                        picked = Some(entry.clone());
                    }
                }
            }
            if shown == 0 {
                ui.label("nothing matches");
            }
        });
        if ui.button("add blank").clicked() {
            picked = Some(NamedText { name: Some("New Ability".into()), text: String::new() });
        }
    });
    picked
}

impl Builder {
    pub fn new(runtime: &Runtime, db: &Db, draft: NpcDraft, title: String) -> Builder {
        let mut weapons: Vec<WeaponDetail> = runtime
            .block_on(db.load_item_details())
            .map(|d| d.weapons.into_values().collect())
            .unwrap_or_default();
        weapons.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        let ignore_limits = !draft.limit_problems().is_empty();
        let mut b = Builder {
            keywords_text: draft.keywords.join(", "),
            items_text: draft.items.join("\n"),
            attack_text: Vec::new(),
            opened: draft.clone(),
            web: false,
            outgoing: None,
            sent: None,
            draft,
            ignore_limits,
            title,
            flash: None,
            weapons,
            abilities: runtime.block_on(db.ability_library()).unwrap_or_default(),
            perks: runtime.block_on(db.perk_library()).unwrap_or_default(),
            families: runtime.block_on(db.npc_families()).unwrap_or_default(),
            weapon_search: String::new(),
            ability_search: String::new(),
            option_search: String::new(),
            level_by: 1,
            gains: None,
            attack_dice_left: 0,
            resistances_left: 0,
            either_or: false,
            legendary_pick: Some(LegendaryAbility::Cruel),
            template_notes: Vec::new(),
            allow_once: false,
            party: None,
            detached: false,
            result: None,
            saved: None,
            dirty: false,
        };
        b.sync_attack_text();
        b
    }

    /// The builder on a party's copy of an NPC.
    pub fn for_party(runtime: &Runtime, db: &Db, npc: PartyNpc, title: String) -> Builder {
        let mut b = Builder::new(runtime, db, npc.draft.clone(), title);
        b.party = Some(npc);
        b
    }

    /// As it's in the database now.
    fn take(&mut self, now: NpcDraft) {
        self.keywords_text = now.keywords.join(", ");
        self.items_text = now.items.join("\n");
        self.opened = now.clone();
        self.draft = now;
        self.attack_text.clear();
        self.sync_attack_text();
    }

    /// How saving on the server went; true: close it.
    pub fn done(&mut self, how: Result<(), String>) -> bool {
        let Some((sent, close)) = self.sent.take() else { return false };
        match how {
            Ok(()) => {
                self.flash = Some(format!("saved \"{}\" as a custom npc", sent.name.trim()));
                self.saved = sent.id.clone().map(|id| (sent.kind, id));
                // (they may have gone on)
                self.dirty = self.draft != sent;
                self.opened = sent;
                close && !self.dirty
            }
            Err(why) => {
                self.flash = Some(format!("couldn't save: {why}"));
                false
            }
        }
    }

    pub fn saved(&self) -> Option<(NpcKind, String)> {
        self.saved.clone()
    }

    fn sync_attack_text(&mut self) {
        if self.attack_text.len() != self.draft.attacks.len() {
            self.attack_text =
                self.draft.attacks.iter().map(|a| [a.effects.join(", "), a.qualities.join(", ")]).collect();
        }
    }

    /// Recompute what the rules derive, then undo the edit if it breaks them.
    fn enforce(&mut self, before: &NpcDraft) {
        if self.ignore_limits {
            return;
        }
        self.draft.apply_derived();
        let tns: Vec<Option<i64>> = self.draft.attacks.iter().map(|a| self.draft.attack_tn(a)).collect();
        for (a, tn) in self.draft.attacks.iter_mut().zip(tns) {
            if tn.is_some() {
                a.tn = tn;
            }
        }
        let problems = self.draft.limit_problems();
        if std::mem::take(&mut self.allow_once) && !problems.is_empty() {
            self.ignore_limits = true;
            self.flash = Some(format!("limits turned off; outside the rules now: {}", problems.join("; ")));
            return;
        }
        if let Some(first) = problems.first() {
            self.flash = Some(format!("not allowed: {first} (check \"ignore limits\" to go past the rules)"));
            self.draft = before.clone();
            self.attack_text.clear();
            self.sync_attack_text();
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, runtime: &Runtime, db: &Db) -> BuilderAction {
        let mut action = BuilderAction::None;
        let before = self.draft.clone();
        ui.horizontal(|ui| {
            ui.heading(&self.title);
            ui.add_space(px(ui, 16.0));
            let problems = self.draft.limit_problems();
            let locked = self.ignore_limits && !problems.is_empty();
            let check = ui.add_enabled(!locked, egui::Checkbox::new(&mut self.ignore_limits, "ignore limits"));
            if check.changed() {
                self.flash = None;
            }
            if locked {
                check.on_disabled_hover_text("fix everything listed before turning the limits back on");
            }
        });
        // one status line, always there, so the page doesn't jump
        let status = if let Some(f) = &self.flash {
            egui::RichText::new(f.as_str()).color(WARN)
        } else if self.ignore_limits {
            let problems = self.draft.limit_problems();
            if problems.is_empty() {
                egui::RichText::new("within the rules: \"ignore limits\" can be turned off").weak()
            } else {
                egui::RichText::new(format!("outside the rules: {}", problems.join("; "))).color(WARN)
            }
        } else {
            egui::RichText::new("the building rules are enforced").weak()
        };
        ui.add(egui::Label::new(status).truncate()).on_hover_text(self.draft.limit_problems().join("\n"));
        ui.add_space(px(ui, 4.0));

        let height = (ui.available_height() - px(ui, 44.0)).max(px(ui, 200.0));
        let editor_width = (ui.available_width() * 0.55).max(px(ui, 420.0));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(editor_width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_size(egui::vec2(editor_width, height));
                    ui.set_max_width(editor_width);
                    egui::ScrollArea::vertical().id_salt("npc_builder_editor").auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_max_width((editor_width - px(ui, 14.0)).max(px(ui, 100.0)));
                        self.editor_ui(ui);
                    });
                },
            );
            ui.add_sized([px(ui, 10.0), height], egui::Separator::default().vertical());
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width().max(px(ui, 200.0)), height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical().id_salt("npc_builder_preview").auto_shrink([false, false]).show(ui, |ui| {
                        block_ui(ui, &self.draft.to_block(if self.party.is_some() { "party copy" } else { "Custom" }));
                    });
                },
            );
        });

        self.draft.keywords = split_list(&self.keywords_text, ',');
        self.draft.items = split_list(&self.items_text, '\n');
        if self.draft != before {
            self.enforce(&before);
            if self.draft != before {
                self.dirty = true;
                if !self.flash.as_deref().unwrap_or("").starts_with("not allowed") {
                    self.flash = None;
                }
            }
        }

        ui.add_space(px(ui, 6.0));
        ui.horizontal(|ui| {
            let save = |this: &mut Builder| {
                if this.draft.name.trim().is_empty() {
                    this.flash = Some("give the npc a name first".into());
                    return false;
                }
                if this.detached {
                    this.result = Some(this.draft.clone());
                    this.dirty = false;
                    return true;
                }
                if let Some(p) = this.party.as_mut() {
                    // (it may have been hit since, or its player changed it)
                    if let Ok(now) = runtime.block_on(db.party_npc(&p.id)) {
                        *p = now;
                    }
                    p.draft = this.draft.clone();
                    p.current_health = p.current_health.min(p.max_health());
                    return match runtime.block_on(db.save_party_npc(p)) {
                        Ok(()) => {
                            this.dirty = false;
                            this.flash = Some(format!("saved the party's \"{}\"", this.draft.name.trim()));
                            true
                        }
                        Err(e) => {
                            this.flash = Some(format!("couldn't save: {e}"));
                            false
                        }
                    };
                }
                if this.web {
                    let new = this.opened.id.is_none();
                    // (its id stays, should it be sent again)
                    this.draft = this.draft.clone().with_id();
                    this.outgoing = Some((this.draft.clone(), (!new).then(|| this.opened.clone())));
                    this.sent = Some((this.draft.clone(), false));
                    this.flash = Some("sending...".into());
                    return false;
                }
                match runtime.block_on(db.save_npc_over(&this.draft, &this.opened)) {
                    Ok(id) => {
                        this.draft.id = Some(id.clone());
                        if let Ok(now) = runtime.block_on(db.npc_draft(this.draft.kind, &id)) {
                            // (with what changed on it elsewhere)
                            this.take(now);
                        }
                        this.saved = Some((this.draft.kind, id));
                        this.dirty = false;
                        this.flash = Some(format!("saved \"{}\" as a custom npc", this.draft.name.trim()));
                        true
                    }
                    Err(e) => {
                        this.flash = Some(format!("couldn't save: {e}"));
                        false
                    }
                }
            };
            if self.detached {
                if ui.button("add to the encounter").clicked() && save(self) {
                    action = BuilderAction::Close(None);
                }
            } else {
                let ready = self.sent.is_none();
                if ui.add_enabled(ready, egui::Button::new("save")).clicked() {
                    save(self);
                }
                if ui.add_enabled(ready, egui::Button::new("save and close")).clicked() {
                    if save(self) {
                        action = BuilderAction::Close(self.saved.clone());
                    } else if let Some((_, close)) = &mut self.sent {
                        *close = true;
                    }
                }
            }
            let close_label = if self.dirty && !self.detached { "close without saving" } else if self.detached { "cancel" } else { "close" };
            if ui.add(crate::widgets::inverted(ui, close_label)).clicked() {
                action = BuilderAction::Close(self.saved.clone());
            }
        });
        action
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        let creature = self.draft.is_creature();
        egui::CollapsingHeader::new(header(ui, "BASICS")).id_salt("b_basics").default_open(true).show(ui, |ui| {
            self.basics_ui(ui);
        });
        egui::CollapsingHeader::new(header(ui, "LEVEL UP")).id_salt("b_level").default_open(self.gains.is_some()).show(ui, |ui| {
            self.level_up_ui(ui);
        });
        egui::CollapsingHeader::new(header(ui, "PROMOTE, TEMPLATES AND CONVERSIONS"))
            .id_salt("b_promote")
            .default_open(!self.template_notes.is_empty())
            .show(ui, |ui| self.promote_ui(ui));
        egui::CollapsingHeader::new(header(ui, if creature { "ATTRIBUTES AND SKILLS" } else { "S.P.E.C.I.A.L." }))
            .id_salt("b_attrs")
            .default_open(true)
            .show(ui, |ui| self.attributes_ui(ui));
        if !creature {
            egui::CollapsingHeader::new(header(ui, "SKILLS")).id_salt("b_skills").default_open(true).show(ui, |ui| {
                self.skills_ui(ui);
            });
        }
        egui::CollapsingHeader::new(header(ui, "DERIVED STATISTICS")).id_salt("b_derived").default_open(true).show(ui, |ui| {
            self.derived_ui(ui);
        });
        egui::CollapsingHeader::new(header(ui, "DAMAGE RESISTANCE")).id_salt("b_dr").default_open(true).show(ui, |ui| {
            self.dr_ui(ui);
        });
        egui::CollapsingHeader::new(header(ui, "ATTACKS")).id_salt("b_attacks").default_open(true).show(ui, |ui| {
            self.attacks_ui(ui);
        });
        egui::CollapsingHeader::new(header(ui, "SPECIAL ABILITIES")).id_salt("b_abilities").default_open(true).show(ui, |ui| {
            let libs: [(&str, &[NamedText]); 2] = [("", &self.abilities), ("perk", &self.perks)];
            if let Some(a) = library_picker(ui, "b_ability_pick", &mut self.ability_search, &libs) {
                self.draft.abilities.push(a);
            }
            named_list(ui, "b_ability", &mut self.draft.abilities);
        });
        egui::CollapsingHeader::new(header(ui, "OPTIONAL RULES")).id_salt("b_options").show(ui, |ui| {
            ui.label(egui::RichText::new("variants and sidebars shown under the stat block").weak());
            let libs: [(&str, &[NamedText]); 1] = [("", &self.abilities)];
            if let Some(a) = library_picker(ui, "b_option_pick", &mut self.option_search, &libs) {
                self.draft.options.push(a);
            }
            named_list(ui, "b_option", &mut self.draft.options);
        });
        egui::CollapsingHeader::new(header(ui, "INVENTORY")).id_salt("b_inventory").default_open(true).show(ui, |ui| {
            self.inventory_ui(ui);
        });
    }

    fn basics_ui(&mut self, ui: &mut egui::Ui) {
        let creature = self.draft.is_creature();
        egui::Grid::new("b_basics_grid").num_columns(2).spacing([px(ui, 8.0), px(ui, 4.0)]).show(ui, |ui| {
            ui.label("name");
            ui.add(egui::TextEdit::singleline(&mut self.draft.name).desired_width(px(ui, 280.0)));
            ui.end_row();
            ui.label("type");
            let types: Vec<NpcType> =
                if creature { NpcType::for_creatures().to_vec() } else { NpcType::for_characters().to_vec() };
            let current = self.draft.npc_type();
            egui::ComboBox::from_id_salt("b_type").selected_text(current.name()).show_ui(ui, |ui| {
                for t in types {
                    if ui.selectable_label(current == t, t.name()).clicked() {
                        self.draft.npc_type = t.id();
                    }
                }
            });
            ui.end_row();
            ui.label("level");
            ui.add(egui::DragValue::new(&mut self.draft.level).range(1..=50));
            ui.end_row();
            ui.label("keywords");
            ui.add(
                egui::TextEdit::singleline(&mut self.keywords_text)
                    .desired_width(px(ui, 280.0))
                    .hint_text("comma separated, e.g. Mutated, Insect"),
            );
            ui.end_row();
            ui.label("hit locations");
            // (the keywords are still being typed)
            let guess = NpcDraft { keywords: split_list(&self.keywords_text, ','), hit_table: None, ..self.draft.clone() }.hits();
            let current = self.draft.hit_table.as_deref().and_then(HitTable::named);
            let auto = format!("by its keywords ({})", guess.name());
            egui::ComboBox::from_id_salt("b_hits")
                .selected_text(current.map_or(auto.clone(), |t| t.name().into()))
                .height(crate::scale::dropdown(ui.ctx(), 16))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_none(), &auto).clicked() {
                        self.draft.hit_table = None;
                    }
                    for t in HitTable::ALL {
                        if ui.selectable_label(current == Some(t), t.name()).on_hover_text(t.text()).clicked() {
                            self.draft.hit_table = Some(t.name().into());
                        }
                    }
                })
                .response
                .on_hover_text(current.unwrap_or(guess).text());
            ui.end_row();
            ui.label("group");
            ui.horizontal(|ui| {
                let mut family = self.draft.family.clone().unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut family).desired_width(px(ui, 180.0)).hint_text("none")).changed() {
                    self.draft.family = if family.trim().is_empty() { None } else { Some(family) };
                }
                egui::ComboBox::from_id_salt("b_family").selected_text("pick").height(crate::scale::dropdown(ui.ctx(), 16)).show_ui(ui, |ui| {
                    if ui.selectable_label(false, "(none)").clicked() {
                        self.draft.family = None;
                        self.draft.family_text = None;
                    }
                    for (name, text) in &self.families {
                        if ui.selectable_label(self.draft.family.as_deref() == Some(name), name).clicked() {
                            self.draft.family = Some(name.clone());
                            self.draft.family_text = text.clone();
                        }
                    }
                });
            });
            ui.end_row();
            if self.ignore_limits {
                ui.label("rank label");
                let mut rank = self.draft.rank_override.clone().unwrap_or_default();
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut rank)
                            .desired_width(px(ui, 280.0))
                            .hint_text(format!("{} (leave blank)", self.draft.npc_type().name())),
                    )
                    .changed()
                {
                    self.draft.rank_override = if rank.trim().is_empty() { None } else { Some(rank) };
                }
                ui.end_row();
            }
        });
        opt_text(ui, "description", &mut self.draft.description, 4);
        egui::CollapsingHeader::new("group intro text").id_salt("b_family_text").show(ui, |ui| {
            opt_text(ui, "shared by every npc in the group", &mut self.draft.family_text, 3);
        });
    }

    /// Refresh the text buffers after the draft changed underneath them.
    fn resync(&mut self) {
        self.keywords_text = self.draft.keywords.join(", ");
        self.items_text = self.draft.items.join("\n");
        self.attack_text.clear();
        self.sync_attack_text();
        self.allow_once = true;
    }

    fn legendary_combo(&mut self, ui: &mut egui::Ui, perks_instead: usize) {
        let kind = self.draft.kind;
        let label = match self.legendary_pick {
            Some(a) => a.name().to_string(),
            None => format!("{perks_instead} perk{} instead", if perks_instead == 1 { "" } else { "s" }),
        };
        egui::ComboBox::from_id_salt("b_legendary").selected_text(label).show_ui(ui, |ui| {
            for a in LegendaryAbility::ALL.into_iter().filter(|a| a.available_to(kind)) {
                let taken = self.draft.has_ability(a.name());
                let r = ui.add_enabled(!taken, egui::SelectableLabel::new(self.legendary_pick == Some(a), a.name()));
                if r.clicked() {
                    self.legendary_pick = Some(a);
                }
                r.on_hover_text(fallout_db::legendary_text(&self.draft, a).text);
            }
            if perks_instead > 0 {
                let text = format!("{perks_instead} perk{} instead", if perks_instead == 1 { "" } else { "s" });
                if ui.selectable_label(self.legendary_pick.is_none(), text).clicked() {
                    self.legendary_pick = None;
                }
            }
        });
        if self.legendary_pick.is_some_and(|a| !a.available_to(kind) || self.draft.has_ability(a.name())) {
            self.legendary_pick =
                LegendaryAbility::ALL.into_iter().find(|a| a.available_to(kind) && !self.draft.has_ability(a.name()));
        }
    }

    fn promote_ui(&mut self, ui: &mut egui::Ui) {
        let creature = self.draft.is_creature();
        ui.label(egui::RichText::new("promotion (Wanderer's Guide)").strong());
        match self.draft.promotion() {
            Ok(p) => {
                ui.horizontal_wrapped(|ui| {
                    let what = if creature { "Normal / Mighty creature" } else { "Normal / Notable character" };
                    let from = self.draft.npc_type().name();
                    if ui
                        .button(format!("promote to {}", p.to.name()))
                        .on_hover_text(format!("{what} to {}: {from} now", p.to.name()))
                        .clicked()
                    {
                        match self.draft.promote(self.legendary_pick) {
                            Ok(notes) => {
                                self.template_notes = notes;
                                self.template_notes.insert(0, format!("promoted from {from} to {}:", p.to.name()));
                                self.resync();
                            }
                            Err(e) => self.flash = Some(e),
                        }
                    }
                    ui.label("with");
                    self.legendary_combo(ui, p.perks_instead);
                });
            }
            Err(why) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(format!("can't promote: {why}")).weak());
                    let top = matches!(self.draft.npc_type(), fallout_core::npc_rules::NpcType::Legendary | fallout_core::npc_rules::NpcType::Major);
                    if top {
                        self.legendary_combo(ui, 0);
                        if let Some(a) = self.legendary_pick {
                            if ui.button("add Legendary ability").clicked() {
                                let notes = self.draft.add_legendary(a);
                                self.template_notes = vec![format!("added {}", a.name())];
                                self.template_notes.extend(notes);
                                self.resync();
                            }
                        }
                    }
                });
            }
        }
        ui.add_space(px(ui, 6.0));
        ui.label(
            egui::RichText::new(if creature {
                "templates (Wanderer's Guide; one per creature)"
            } else {
                "template (Wanderer's Guide) and conversions (Settler's Guide)"
            })
            .strong(),
        );
        egui::Grid::new("b_templates").num_columns(2).spacing([px(ui, 8.0), px(ui, 3.0)]).show(ui, |ui| {
            for t in Template::ALL {
                let relevant = match t {
                    Template::Alpha => creature,
                    Template::SuperMutant | Template::Synth | Template::Ghoul => !creature,
                    _ => true,
                };
                if !relevant {
                    continue;
                }
                let blocked = self.draft.template_blocked(t);
                let applied = self.draft.has_template(t);
                let label = if applied { format!("{} (applied)", t.name()) } else { t.name().to_string() };
                let r = ui.add_enabled(blocked.is_none(), egui::Button::new(label));
                let r = match &blocked {
                    Some(why) if !applied => r.on_disabled_hover_text(why.as_str()),
                    _ => r,
                };
                if r.clicked() {
                    let from = self.draft.level;
                    match self.draft.apply_template(t) {
                        Ok((notes, gains)) => {
                            self.template_notes = vec![format!("{}:", t.name())];
                            self.template_notes.extend(notes);
                            if let Some(g) = gains {
                                self.attack_dice_left += 1;
                                self.resistances_left += 1;
                                self.either_or = true;
                                self.gains = Some((from, self.draft.level, g));
                            }
                            self.resync();
                        }
                        Err(e) => self.flash = Some(e),
                    }
                }
                ui.add(egui::Label::new(egui::RichText::new(t.summary()).weak()).wrap());
                ui.end_row();
            }
        });
        if !self.template_notes.is_empty() {
            ui.add_space(px(ui, 4.0));
            for (i, n) in self.template_notes.iter().enumerate() {
                let text = if i == 0 { n.clone() } else { format!("  - {n}") };
                ui.add(egui::Label::new(text).wrap());
            }
        }
        if !self.draft.templates.is_empty() {
            ui.label(
                egui::RichText::new("applied templates change the limits (S.P.E.C.I.A.L. ranges, budgets, skills); to take one back, close without saving")
                    .weak(),
            );
        }
    }

    fn level_up_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("add");
            ui.add(egui::DragValue::new(&mut self.level_by).range(1..=20));
            ui.label(if self.level_by == 1 { "level" } else { "levels" });
            if ui.button("level up").clicked() {
                let from = self.draft.level;
                // level up is always allowed: the new points show in the budgets
                let gains = self.draft.level_up(self.level_by);
                self.items_text = self.draft.items.join("\n");
                self.attack_dice_left += gains.attack_dice;
                self.resistances_left += gains.resistances;
                self.gains = Some((from, self.draft.level, gains));
            }
        });
        if let Some((from, to, g)) = self.gains {
            ui.label(format!("level {from} to {to}:"));
            ui.label(format!("  +{} attribute points (in the budget below)", g.attributes));
            if self.draft.is_creature() {
                ui.label(format!(
                    "  +1CD to an attack, {} left (use the +1CD buttons on the attacks)",
                    self.attack_dice_left
                ));
                ui.label(format!(
                    "  +1 to one damage resistance on all locations, {} left (the +1 buttons under damage resistance)",
                    self.resistances_left
                ));
            } else {
                ui.label(format!("  +{} skill points (in the skills budget)", g.skills));
                ui.label(format!(
                    "  {} weapon and {} armor upgrades: a higher rarity item or a mod (edit attacks and inventory)",
                    g.weapon_upgrades, g.armor_upgrades
                ));
                if g.wealth > 0 {
                    ui.label(format!("  +{} Wealth (added to the inventory)", g.wealth));
                }
            }
            ui.label("  HP and the other derived values follow the new level");
        } else {
            ui.label(
                egui::RichText::new("adds levels following the core rulebook's leveling-up rules").weak(),
            );
        }
    }

    fn attributes_ui(&mut self, ui: &mut egui::Ui) {
        let b = self.draft.budgets();
        if self.draft.is_creature() {
            ui.label(format!("Body + Mind points left: {}", b.attributes));
            egui::Grid::new("b_creature_attrs").num_columns(5).spacing([px(ui, 12.0), px(ui, 4.0)]).show(ui, |ui| {
                for h in ["BODY", "MIND", "MELEE", "GUNS", "OTHER"] {
                    ui.label(header(ui, h));
                }
                ui.end_row();
                ui.add(egui::DragValue::new(&mut self.draft.body).range(0..=30));
                ui.add(egui::DragValue::new(&mut self.draft.mind).range(0..=30));
                ui.add(egui::DragValue::new(self.draft.melee.get_or_insert(0)).range(0..=10));
                ui.horizontal(|ui| opt_number(ui, &mut self.draft.guns, 0..=10));
                ui.horizontal(|ui| opt_number(ui, &mut self.draft.other, 0..=10));
                ui.end_row();
            });
            ui.label(egui::RichText::new("Melee and Guns are tag skills; Guns - means no ranged attacks").weak());
        } else {
            ui.label(format!("S.P.E.C.I.A.L. points left: {}", b.attributes));
            egui::Grid::new("b_special").num_columns(7).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
                for n in SPECIAL_NAMES {
                    ui.label(header(ui, n));
                }
                ui.end_row();
                for v in self.draft.special.iter_mut() {
                    ui.add(egui::DragValue::new(v).range(0..=15));
                }
                ui.end_row();
            });
            opt_text(ui, "note (e.g. STR in power armor)", &mut self.draft.special_note, 1);
        }
    }

    fn skills_ui(&mut self, ui: &mut egui::Ui) {
        let b = self.draft.budgets();
        ui.label(format!("tags left: {}   skill points left: {}", b.tags, b.skills));
        let half = SKILL_COLUMNS.len().div_ceil(2);
        egui::Grid::new("b_skills_grid").num_columns(8).spacing([px(ui, 6.0), px(ui, 2.0)]).show(ui, |ui| {
            for row in 0..half {
                for col in 0..2 {
                    let i = row + col * half;
                    if i >= SKILL_COLUMNS.len() {
                        continue;
                    }
                    let mut tagged = self.draft.tags[i];
                    if ui.checkbox(&mut tagged, "").on_hover_text("tag skill").changed() {
                        self.draft.tags[i] = tagged;
                        if tagged {
                            self.draft.skills[i] = self.draft.skills[i].max(fallout_core::npc_rules::TAG_RANK);
                        }
                    }
                    ui.label(SKILL_COLUMNS[i].1);
                    ui.label(egui::RichText::new(skill_attribute(i)).weak());
                    ui.add(egui::DragValue::new(&mut self.draft.skills[i]).range(0..=6));
                }
                ui.end_row();
            }
        });
    }

    fn derived_ui(&mut self, ui: &mut egui::Ui) {
        let d = self.draft.derived();
        let creature = self.draft.is_creature();
        let show = |v: Option<i64>| v.map(|x| x.to_string()).unwrap_or_else(|| "-".into());
        if !self.ignore_limits {
            ui.label(egui::RichText::new("set by the rules (check \"ignore limits\" to change them)").weak());
        }
        egui::Grid::new("b_derived").num_columns(3).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
            let row = |ui: &mut egui::Ui, name: &str, value: &mut Option<i64>, rule: Option<i64>, ignore: bool| {
                ui.label(name);
                if ignore && rule.is_some() && value.is_some() {
                    ui.add(egui::DragValue::new(value.get_or_insert(0)).range(0..=999));
                } else if ignore {
                    ui.horizontal(|ui| opt_number(ui, value, 0..=999));
                } else {
                    ui.label(show(*value));
                }
                if ignore && *value != rule {
                    ui.colored_label(WARN, format!("rules: {}", show(rule)));
                } else {
                    ui.label("");
                }
                ui.end_row();
            };
            let ig = self.ignore_limits;
            row(ui, "HP", &mut self.draft.health, Some(d.health), ig);
            row(ui, "Initiative", &mut self.draft.initiative, Some(d.initiative), ig);
            row(ui, "Defense", &mut self.draft.defense, Some(d.defense), ig);
            row(ui, "XP", &mut self.draft.xp, Some(d.xp), ig);
            if !creature {
                row(ui, "Carry weight", &mut self.draft.carry_weight, d.carry_weight, ig);
                row(ui, "Melee bonus (CD)", &mut self.draft.melee_bonus, d.melee_bonus, ig);
                row(ui, "Luck points", &mut self.draft.luck_points, d.luck_points, ig);
            }
        });
        if self.ignore_limits && ui.button("use the rules' values").clicked() {
            self.draft.apply_derived();
        }
        opt_text(ui, "HP note (e.g. power armor pieces)", &mut self.draft.health_note, 1);
        opt_text(ui, "Defense note (e.g. 2 if aiming at the face)", &mut self.draft.defense_note, 1);
        if creature {
            ui.label(
                egui::RichText::new("Big and Little (special abilities) change HP and Defense").weak(),
            );
        }
    }

    fn dr_ui(&mut self, ui: &mut egui::Ui) {
        let raise = self.resistances_left > 0;
        egui::Grid::new("b_dr").num_columns(3).spacing([px(ui, 10.0), px(ui, 4.0)]).show(ui, |ui| {
            let mut used = false;
            for (name, value) in [
                ("Physical", &mut self.draft.phys_dr),
                ("Energy", &mut self.draft.enrg_dr),
                ("Radiation", &mut self.draft.rads_dr),
                ("Poison", &mut self.draft.pois_dr),
            ] {
                ui.label(name);
                ui.horizontal(|ui| dr_edit(ui, name, value));
                if raise && !used && *value != Some(IMMUNE) {
                    if ui.button("+1").on_hover_text("level up: +1 on all locations").clicked() {
                        *value = Some(value.unwrap_or(0) + 1);
                        used = true;
                    }
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
            if used {
                self.resistances_left -= 1;
                if self.either_or {
                    self.attack_dice_left = 0;
                    self.either_or = false;
                }
            }
        });
        if !self.draft.is_creature() {
            let mut by_location = self.draft.phys_loc.iter().chain(&self.draft.enrg_loc).chain(&self.draft.rads_loc).any(Option::is_some);
            if ui.checkbox(&mut by_location, "by location").changed() {
                let d = &mut self.draft;
                if by_location {
                    d.phys_loc = [Some(d.phys_dr.unwrap_or(0)); 6];
                    d.enrg_loc = [Some(d.enrg_dr.unwrap_or(0)); 6];
                    d.rads_loc = [Some(d.rads_dr.unwrap_or(0)); 6];
                } else {
                    d.phys_loc = [None; 6];
                    d.enrg_loc = [None; 6];
                    d.rads_loc = [None; 6];
                }
            }
            if by_location {
                egui::Grid::new("b_dr_loc").num_columns(4).spacing([px(ui, 10.0), px(ui, 2.0)]).show(ui, |ui| {
                    ui.label("");
                    for h in ["PHYS.", "ENERGY", "RAD."] {
                        ui.label(header(ui, h));
                    }
                    ui.end_row();
                    for (i, loc) in LOCATION_NAMES.iter().enumerate() {
                        ui.label(*loc);
                        for arr in [&mut self.draft.phys_loc, &mut self.draft.enrg_loc, &mut self.draft.rads_loc] {
                            let mut v = arr[i].unwrap_or(0);
                            if ui.add(egui::DragValue::new(&mut v).range(0..=99)).changed() {
                                arr[i] = Some(v);
                            }
                        }
                        ui.end_row();
                    }
                });
                ui.label(egui::RichText::new("the overall values above are the torso's, as the codex lists them").weak());
            }
        }
        opt_text(ui, "DR note", &mut self.draft.dr_note, 1);
    }

    fn attack_from_weapon(&self, w: &WeaponDetail) -> NpcAttack {
        attack_from_weapon(&self.draft, w)
    }

    fn attacks_ui(&mut self, ui: &mut egui::Ui) {
        let creature = self.draft.is_creature();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.weapon_search).desired_width(px(ui, 180.0)).hint_text("search weapons"));
            let needle = self.weapon_search.trim().to_lowercase();
            let mut picked = None;
            egui::ComboBox::from_id_salt("b_weapon_pick").selected_text("add weapon").height(crate::scale::dropdown(ui.ctx(), 16)).show_ui(ui, |ui| {
                for w in self.weapons.iter().filter(|w| needle.is_empty() || w.name.to_lowercase().contains(&needle)).take(200) {
                    let label = format!("{}  ({}CD {})", w.name, w.damage, damage_type_name(&w.damage_type));
                    if ui.selectable_label(false, label).clicked() {
                        picked = Some(w.clone());
                    }
                }
            });
            if let Some(w) = picked {
                let a = self.attack_from_weapon(&w);
                self.draft.attacks.push(a);
            }
            if ui.button("add natural attack").clicked() {
                let (attribute, skill) = if creature { ("Body", "Melee") } else { ("STR", "Unarmed") };
                let mut a = NpcAttack {
                    name: if creature { "Bite".into() } else { "Unarmed Strike".into() },
                    attribute: Some(attribute.into()),
                    skill: Some(skill.into()),
                    damage: if creature { 3 } else { 2 + self.draft.melee_bonus.unwrap_or(0) },
                    dtype: "Ph".into(),
                    ..Default::default()
                };
                a.tn = self.draft.attack_tn(&a);
                self.draft.attacks.push(a);
            }
        });
        self.sync_attack_text();
        let attributes: Vec<&str> = if creature { vec!["Body", "Mind"] } else { SPECIAL_NAMES.to_vec() };
        let skills: Vec<&str> =
            if creature { vec!["Melee", "Guns", "Other"] } else { SKILL_COLUMNS.iter().map(|(_, n)| *n).collect() };
        let mut remove = None;
        let mut swap = None;
        let n = self.draft.attacks.len();
        let ignore = self.ignore_limits;
        let dice_left = self.attack_dice_left > 0;
        let mut dice_used = false;
        for i in 0..n {
            let title = {
                let a = &self.draft.attacks[i];
                format!("{}: {}, {}", a.name.to_uppercase(), a.test(), a.damage_line())
            };
            let tn_rule = self.draft.attack_tn(&self.draft.attacks[i]);
            ui.push_id(("b_attack", i), |ui| {
                let id = ui.make_persistent_id(("b_attack_h", i));
                let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
                let open = state.is_open();
                let header = ui.horizontal(|ui| {
                    // the summary wraps instead of widening the editor column
                    let icon = ui.add(egui::Button::new(if open { "▾" } else { "▸" }).frame(false));
                    let text = ui.add(egui::Label::new(&title).wrap().sense(egui::Sense::click()));
                    icon.clicked() || text.clicked()
                });
                if header.inner {
                    state.toggle(ui);
                }
                state.show_body_unindented(ui, |ui| {
                  ui.indent(("b_attack_body", i), |ui| {
                    let a = &mut self.draft.attacks[i];
                    let text = &mut self.attack_text[i];
                    egui::Grid::new("b_attack_grid").num_columns(2).spacing([px(ui, 8.0), px(ui, 3.0)]).show(ui, |ui| {
                        ui.label("name");
                        ui.add(egui::TextEdit::singleline(&mut a.name).desired_width(px(ui, 260.0)));
                        ui.end_row();
                        ui.label("test");
                        ui.horizontal(|ui| {
                            let attr = a.attribute.clone().unwrap_or_default();
                            egui::ComboBox::from_id_salt("attr").selected_text(attr.as_str()).width(px(ui, 70.0)).show_ui(ui, |ui| {
                                if ui.selectable_label(a.attribute.is_none(), "(none)").clicked() {
                                    a.attribute = None;
                                }
                                for x in &attributes {
                                    if ui.selectable_label(attr.eq_ignore_ascii_case(x), *x).clicked() {
                                        a.attribute = Some(x.to_string());
                                    }
                                }
                            });
                            ui.label("+");
                            let skill = a.skill.clone().unwrap_or_default();
                            egui::ComboBox::from_id_salt("skill").selected_text(skill.as_str()).width(px(ui, 130.0)).show_ui(ui, |ui| {
                                if ui.selectable_label(a.skill.is_none(), "(none)").clicked() {
                                    a.skill = None;
                                }
                                for x in &skills {
                                    if ui.selectable_label(skill == *x, *x).clicked() {
                                        a.skill = Some(x.to_string());
                                    }
                                }
                            });
                            ui.label("TN");
                            if ignore || tn_rule.is_none() {
                                opt_number(ui, &mut a.tn, 0..=40);
                                if ignore && tn_rule.is_some() && a.tn != tn_rule {
                                    ui.colored_label(WARN, format!("rules: {}", tn_rule.unwrap_or(0)));
                                }
                            } else {
                                ui.label(tn_rule.map(|t| t.to_string()).unwrap_or_default());
                            }
                        });
                        ui.end_row();
                        ui.label("damage");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut a.damage).range(0..=60).suffix("CD"));
                            egui::ComboBox::from_id_salt("dtype")
                                .selected_text(damage_type_name(&a.dtype).to_string())
                                .show_ui(ui, |ui| {
                                    for t in DAMAGE_TYPES {
                                        if ui.selectable_label(a.dtype == t, damage_type_name(t)).clicked() {
                                            a.dtype = t.to_string();
                                        }
                                    }
                                });
                        });
                        ui.end_row();
                        ui.label("effects");
                        if ui.add(egui::TextEdit::singleline(&mut text[0]).desired_width(px(ui, 260.0)).hint_text("e.g. Piercing 1, Vicious")).changed() {
                            a.effects = split_list(&text[0], ',');
                        }
                        ui.end_row();
                        ui.label("qualities");
                        if ui.add(egui::TextEdit::singleline(&mut text[1]).desired_width(px(ui, 260.0)).hint_text("e.g. Two-Handed, Recoil (7)")).changed() {
                            a.qualities = split_list(&text[1], ',');
                        }
                        ui.end_row();
                        ui.label("range");
                        ui.horizontal(|ui| {
                            let r = a.range.clone().unwrap_or_default();
                            egui::ComboBox::from_id_salt("range").selected_text(if r.is_empty() { "-" } else { r.as_str() }).show_ui(ui, |ui| {
                                for x in RANGES {
                                    if ui.selectable_label(r == x, if x.is_empty() { "-" } else { x }).clicked() {
                                        a.range = if x.is_empty() { None } else { Some(x.to_string()) };
                                    }
                                }
                            });
                            ui.label("fire rate");
                            opt_number(ui, &mut a.rate, 0..=10);
                        });
                        ui.end_row();
                        ui.label("note");
                        opt_text_inline(ui, &mut a.note);
                        ui.end_row();
                    });
                    ui.horizontal(|ui| {
                        if ui.add_enabled(i > 0, egui::Button::new("up")).clicked() {
                            swap = Some((i, i - 1));
                        }
                        if ui.add_enabled(i + 1 < n, egui::Button::new("down")).clicked() {
                            swap = Some((i, i + 1));
                        }
                        if ui.button("remove").clicked() {
                            remove = Some(i);
                        }
                    });
                  });
                });
                if dice_left && !dice_used {
                    ui.horizontal(|ui| {
                        ui.add_space(px(ui, 18.0));
                        if ui.small_button("+1CD").on_hover_text("level up: +1CD to this attack").clicked() {
                            self.draft.attacks[i].damage += 1;
                            dice_used = true;
                        }
                    });
                }
            });
        }
        if dice_used {
            self.attack_dice_left -= 1;
            if self.either_or {
                self.resistances_left = 0;
                self.either_or = false;
            }
        }
        if let Some((a, b)) = swap {
            self.draft.attacks.swap(a, b);
            self.attack_text.swap(a, b);
        }
        if let Some(i) = remove {
            self.draft.attacks.remove(i);
            self.attack_text.remove(i);
        }
        if n == 0 {
            ui.label(egui::RichText::new("no attacks yet").weak());
        }
    }

    fn inventory_ui(&mut self, ui: &mut egui::Ui) {
        ui.label("items, one per line");
        ui.add(egui::TextEdit::multiline(&mut self.items_text).desired_rows(4).desired_width(f32::INFINITY));
        opt_text(ui, "caps (e.g. 4d20)", &mut self.draft.caps, 1);
        if self.draft.is_creature() {
            opt_text(ui, "butchery", &mut self.draft.butcher, 2);
            opt_text(ui, "salvage", &mut self.draft.salvage, 2);
            opt_text(ui, "junk", &mut self.draft.junk, 2);
            ui.label("other inventory notes (scavenging, ...)");
            if ui.button("add note").clicked() {
                self.draft.inventory_notes.push(NamedText { name: Some("Scavenging".into()), text: String::new() });
            }
            named_list(ui, "b_inv_note", &mut self.draft.inventory_notes);
        } else {
            opt_text(ui, "salvage", &mut self.draft.salvage, 2);
            opt_text(ui, "loot note", &mut self.draft.loot_note, 2);
        }
    }
}

fn opt_text_inline(ui: &mut egui::Ui, value: &mut Option<String>) {
    let mut text = value.clone().unwrap_or_default();
    if ui.add(egui::TextEdit::singleline(&mut text).desired_width(px(ui, 260.0))).changed() {
        *value = if text.trim().is_empty() { None } else { Some(text) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_split_and_trim() {
        assert_eq!(split_list("Mutated, Insect ,", ','), vec!["Mutated", "Insect"]);
        assert_eq!(split_list("Road Leathers\n\nWealth 1\n", '\n'), vec!["Road Leathers", "Wealth 1"]);
    }
}

/// An attack for an NPC wielding a weapon from the weapons table.
pub(crate) fn attack_from_weapon(draft: &NpcDraft, w: &WeaponDetail) -> NpcAttack {
    let idx = (w.skill_id - 1).clamp(0, 16) as usize;
    let melee = idx == 7 || idx == 16;
    let creature = draft.is_creature();
    let (attribute, skill) = if creature {
        ("Body".to_string(), if melee { "Melee" } else { "Guns" }.to_string())
    } else {
        (skill_attribute(idx).to_string(), SKILL_COLUMNS[idx].1.to_string())
    };
    let base: i64 = w.damage.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
    let bonus = if melee && !creature { draft.melee_bonus.unwrap_or(0) } else { 0 };
    let fill = |name: &str, v: Option<i64>| match v {
        Some(v) if name.contains('X') => name.replace('X', &v.to_string()),
        Some(v) => format!("{name} {v}"),
        None => name.replace(" X", "").replace(" (X)", ""),
    };
    let mut a = NpcAttack {
        name: w.name.clone(),
        attribute: Some(attribute),
        skill: Some(skill),
        tn: None,
        damage: base + bonus,
        dtype: if w.damage_type.is_empty() { "Ph".into() } else { w.damage_type.clone() },
        effects: w.effects.iter().map(|(n, v)| fill(n, *v)).collect(),
        qualities: w.qualities.iter().map(|(n, v)| fill(n, *v)).collect(),
        rate: if melee { None } else { Some(w.rate) },
        range: if melee || w.range.is_empty() { None } else { Some(w.range.clone()) },
        note: None,
    };
    a.tn = draft.attack_tn(&a);
    a
}
