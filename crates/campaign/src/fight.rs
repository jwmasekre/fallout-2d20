//! The fight in a scene, measured against the level they'll be.

use eframe::egui;
use fallout_app::scale::px;
use fallout_core::campaign::pacing::{fight_advice, normal_level_worth};
use fallout_core::campaign::{Fight, Foe};
use fallout_core::encounter_tables::{difficulty_text, xp_budget};
use fallout_core::npc_rules::NpcType;
use fallout_core::rewards::challenge_xp;
use fallout_db::{NpcKind, NpcSummary};

use crate::open::{kind_of, kind_text};
use crate::parts::{OK, WARN};

/// How many of the codex are listed at once.
const MOST: usize = 40;

pub struct Picker {
    search: String,
    fits: bool,
    name: String,
    level: Option<i64>,
    kind: NpcType,
}

impl Default for Picker {
    fn default() -> Picker {
        Picker { search: String::new(), fits: true, name: String::new(), level: None, kind: NpcType::Normal }
    }
}

/// The NPCs there's still room for, the ones closest to the usual one for
/// each character first; without `fits`, everybody by name.
fn choices<'a>(npcs: &'a [NpcSummary], search: &str, fits: bool, f: &Fight, level: i64, pcs: i64) -> Vec<&'a NpcSummary> {
    let party = pcs + f.allies.max(0);
    let most = xp_budget(level + 1, party);
    let left = if f.foes_xp() < most { most - f.foes_xp() } else { most };
    let each = xp_budget(level, 1);
    let mut out: Vec<&NpcSummary> =
        npcs.iter().filter(|n| n.matches(search)).filter(|n| !fits || (n.xp > 0 && n.xp <= left && n.level <= level + 5)).collect();
    if fits {
        out.sort_by_key(|n| ((n.xp - each).abs(), n.name.to_lowercase()));
    } else {
        out.sort_by_key(|n| n.name.to_lowercase());
    }
    out
}

pub fn show(ui: &mut egui::Ui, f: &mut Fight, picker: &mut Picker, npcs: &[NpcSummary], level: i64, characters: i64) {
    let pcs = characters.max(1);
    let party = pcs + f.allies.max(0);
    if !f.is_empty() {
        let a = fight_advice(f, level, pcs);
        if !f.foes.is_empty() {
            let color = match a.word {
                "average" => OK,
                _ if f.meant => ui.visuals().text_color(),
                "beyond hard" => WARN,
                _ => ui.visuals().warn_fg_color,
            };
            ui.colored_label(color, difficulty_text(a.xp, (party, level)));
        }
        for n in a.notes.iter().filter(|_| !f.foes.is_empty()) {
            ui.label(format!("- {n}"));
        }
    } else {
        ui.weak(fight_advice(f, level, pcs).notes.join("; "));
    }
    let mut gone = None;
    egui::Grid::new("foes").num_columns(5).striped(true).spacing([px(ui, 12.0), px(ui, 4.0)]).show(ui, |ui| {
        for (i, foe) in f.foes.iter_mut().enumerate() {
            ui.add(egui::DragValue::new(&mut foe.count).range(1..=99).suffix(" x"));
            if foe.in_codex() {
                ui.label(foe.name.as_str()).on_hover_text("in the codex");
                ui.label(format!("level {}", foe.level));
                ui.label(format!("{} XP each", foe.xp));
            } else {
                ui.add(egui::TextEdit::singleline(&mut foe.name).id_salt(("foe", i)).desired_width(px(ui, 220.0)));
                ui.add(egui::DragValue::new(&mut foe.level).range(1..=50).prefix("level "));
                ui.add(egui::DragValue::new(&mut foe.xp).range(0..=9999).suffix(" XP each"));
            }
            if ui.small_button("remove").clicked() {
                gone = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = gone {
        f.foes.remove(i);
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("allies who fight beside them");
        ui.add(egui::DragValue::new(&mut f.allies).range(0..=12)).on_hover_text("each counts as another character");
        ui.checkbox(&mut f.meant, "it's meant to be this easy or hard").on_hover_text("no more advice about it");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("challenges worth XP");
        for d in 3..=5 {
            if ui.button(format!("+ difficulty {d}")).on_hover_text(format!("{} XP at level {level}", challenge_xp(level, d))).clicked() {
                f.challenges.push(d);
            }
        }
        let mut gone = None;
        for (i, d) in f.challenges.iter().enumerate() {
            if ui.button(format!("{d} x")).on_hover_text("remove").clicked() {
                gone = Some(i);
            }
        }
        if let Some(i) = gone {
            f.challenges.remove(i);
        }
    });
    egui::CollapsingHeader::new("add enemies").id_salt("add_foes").default_open(f.foes.is_empty()).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut picker.search).hint_text("search the codex").desired_width(px(ui, 220.0)));
            ui.checkbox(&mut picker.fits, "only what fits").on_hover_text("still within an average fight, and not far above their level; the best match first");
        });
        let found = choices(npcs, &picker.search, picker.fits, f, level, pcs);
        egui::ScrollArea::vertical().id_salt("codex").max_height(px(ui, 220.0)).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("codex_rows").num_columns(5).striped(true).spacing([px(ui, 12.0), px(ui, 2.0)]).show(ui, |ui| {
                for n in found.iter().take(MOST) {
                    if ui.small_button("add").clicked() {
                        add(f, n);
                    }
                    let table = if n.kind == NpcKind::Creature { "npc_creatures" } else { "npc_characters" };
                    fallout_app::books::source(ui.label(n.name.as_str()), table, &n.id);
                    ui.label(format!("level {}", n.level));
                    ui.label(format!("{} XP", n.xp));
                    ui.weak(n.rank.as_str());
                    ui.end_row();
                }
            });
            if found.is_empty() {
                ui.weak("nobody like that");
            } else if found.len() > MOST {
                ui.weak(format!("and {} more: search to narrow it down", found.len() - MOST));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("or somebody new:");
            ui.add(egui::TextEdit::singleline(&mut picker.name).hint_text("name").desired_width(px(ui, 160.0)));
            let mut at = picker.level.unwrap_or_else(|| normal_level_worth(xp_budget(level, 1)));
            if ui.add(egui::DragValue::new(&mut at).range(1..=50).prefix("level ")).changed() {
                picker.level = Some(at);
            }
            egui::ComboBox::from_id_salt("foe_kind").selected_text(picker.kind.name()).show_ui(ui, |ui| {
                for t in [NpcType::Minion, NpcType::Normal, NpcType::Notable, NpcType::Major, NpcType::Mighty, NpcType::Legendary] {
                    ui.selectable_value(&mut picker.kind, t, t.name());
                }
            });
            if ui.button("add").clicked() {
                let name = if picker.name.trim().is_empty() { "somebody" } else { picker.name.trim() };
                f.foes.push(Foe::made_up(name, at, picker.kind, 1));
                (picker.name, picker.level) = (String::new(), None);
            }
        });
    });
}

fn add(f: &mut Fight, n: &NpcSummary) {
    if let Some(foe) = f.foes.iter_mut().find(|x| x.id == n.id && x.kind == kind_text(n.kind)) {
        foe.count += 1;
        return;
    }
    f.foes.push(Foe { kind: kind_text(n.kind).into(), id: n.id.clone(), name: n.name.clone(), level: n.level, xp: n.xp, count: 1 });
}

/// What to put in the main program: its NPCs, and a line about those who
/// aren't in the codex.
pub fn to_stage(f: &Fight) -> (Vec<(NpcKind, String, String, i64)>, String) {
    let npcs = f.foes.iter().filter(|x| x.in_codex()).map(|x| (kind_of(&x.kind), x.id.clone(), x.name.clone(), x.count)).collect();
    let rest: Vec<String> = f.foes.iter().filter(|x| !x.in_codex()).map(|x| format!("{} x {} (level {})", x.count, x.name, x.level)).collect();
    (npcs, if rest.is_empty() { String::new() } else { format!("Not in the codex yet: {}", rest.join(", ")) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc(id: &str, level: i64, xp: i64) -> NpcSummary {
        NpcSummary { kind: NpcKind::Creature, id: id.into(), name: id.into(), level, rank: String::new(), keywords: vec![], family: None, sourcebook_id: 1, sourcebook: String::new(), xp }
    }

    #[test]
    fn what_fits_comes_first() {
        // four characters at level 5: 240 XP, up to 280
        let all = [npc("rat", 1, 10), npc("raider", 5, 38), npc("ogre", 9, 134), npc("queen", 11, 240), npc("nothing", 5, 0)];
        let names = |f: &Fight, fits| choices(&all, "", fits, f, 5, 4).iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        let mut f = Fight::default();
        assert_eq!(names(&f, true), ["raider", "rat", "ogre"]);
        assert_eq!(names(&f, false).len(), 5);
        add(&mut f, &all[2]);
        add(&mut f, &all[2]);
        assert_eq!((f.foes.len(), f.foes[0].count), (1, 2));
        // 268 of 280 are spent
        assert_eq!(names(&f, true), ["rat"]);
        f.foes.push(Foe::made_up("Bob", 3, NpcType::Normal, 2));
        let (npcs, note) = to_stage(&f);
        assert_eq!((npcs.len(), npcs[0].3, note.as_str()), (1, 2, "Not in the codex yet: 2 x Bob (level 3)"));
    }
}
