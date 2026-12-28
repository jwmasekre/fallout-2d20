//! What a beaten NPC leaves (6.2.0), put on the list of finds: its caps, its
//! gear matched to the app's own items, ammunition for the guns it used, and
//! what butchering or salvaging it brings.

use fallout_core::leavings::{ammo, armor, exact, line, plain, within, yields, Line};
use fallout_core::combat::roll_combat_dice_detail;
use fallout_db::NpcDraft;

use super::*;

/// When the ammunition table has no line for it.
const OTHER_AMMO: &str = "6+3CD";

/// Rolled quantities: one when it doesn't say.
fn rolled(rng: &mut Rng, quantity: &str) -> u32 {
    if quantity.is_empty() {
        1
    } else {
        fallout_core::roll_quantity(rng, quantity)
    }
}

fn list(map: &HashMap<i64, String>) -> impl Iterator<Item = (i64, &str)> {
    map.iter().map(|(id, n)| (*id, n.as_str()))
}

fn text(label: &str) -> LootRow {
    LootRow { kind: "text".into(), label: label.to_string(), ..Default::default() }
}

fn things(kind: &str, id: i64) -> LootRow {
    LootRow { kind: kind.into(), item: Some(id), ..Default::default() }
}

/// The sentences about searching the body.
fn search_notes(d: &NpcDraft) -> Vec<&str> {
    let notes = d.inventory_notes.iter().filter(|n| n.name.as_deref() == Some("Scavenging")).map(|n| n.text.as_str());
    notes.chain(d.junk.as_deref()).chain(d.loot_note.as_deref()).filter(|t| !t.trim().is_empty()).collect()
}

/// What searching this body needs the GM to read: rolls the app doesn't make.
pub(crate) fn remarks(d: &NpcDraft) -> Vec<String> {
    let notes = d.inventory_notes.iter().filter(|n| n.name.is_some()).map(|n| n.text.as_str());
    notes.chain(d.loot_note.as_deref()).filter(|t| !t.trim().is_empty()).map(String::from).collect()
}

impl LootPage {
    /// The weapon a line or an attack means, with the mods its name gives.
    fn weapon_like(&self, name: &str) -> Option<(i64, Vec<i64>)> {
        let id = within(name, list(&self.loot.names.weapons))?;
        let said = format!(" {} ", plain(name));
        let own = plain(&self.loot.names.weapons[&id]);
        let extra = said.replacen(&format!(" {own} "), "  ", 1);
        let mut mods = Vec::new();
        for slot in self.loot.details.weapon_mod_slots.get(&id).into_iter().flatten() {
            let fit = slot
                .mods
                .iter()
                .filter_map(|m| Some((*m, plain(&self.loot.details.mods.get(m)?.prefix))))
                .filter(|(_, p)| !p.is_empty() && extra.contains(&format!(" {p} ")))
                .max_by_key(|(m, p)| (p.len(), std::cmp::Reverse(*m)));
            mods.extend(fit.map(|(m, _)| m));
        }
        Some((id, mods))
    }

    /// The rows one line of an inventory is worth.
    fn carried(&self, rng: &mut Rng, quantity: &str, name: &str) -> Vec<(LootRow, u32)> {
        // "Flamer or Laser Pistol", "Pristine 10mm Pistol (50%) or Crossbow (50%)"
        let choices: Vec<&str> = name.split(" or ").collect();
        let name = if choices.len() > 1 && !plain(name).contains("hood or cowl") { choices[rng.below(choices.len() as u32) as usize].trim().trim_end_matches(" (50%)") } else { name };
        let known = |id: i64, map: &HashMap<i64, String>| if map.get(&id).is_some_and(|n| plain(n) == plain(name)) { String::new() } else { name.to_string() };
        if let Some(id) = ammo(name, list(&self.loot.names.ammo)) {
            return vec![(things("ammo", id), rolled(rng, quantity))];
        }
        let n = rolled(rng, quantity);
        if let Some(id) = exact(name, list(&self.loot.names.consumables)) {
            return vec![(things("consumables", id), n)];
        }
        if let Some(id) = exact(name, list(&self.loot.names.gear)) {
            return vec![(things("gear", id), n)];
        }
        let pieces = armor(name, n, list(&self.loot.names.apparel));
        if !pieces.is_empty() {
            return pieces.into_iter().map(|id| (things("apparel", id), 1)).collect();
        }
        if let Some((id, mods)) = self.weapon_like(name) {
            return vec![(LootRow { label: known(id, &self.loot.names.weapons), mods, ..things("weapons", id) }, n)];
        }
        if let Some(id) = within(name, list(&self.loot.names.apparel)) {
            let label = known(id, &self.loot.names.apparel);
            let note = if label.is_empty() { String::new() } else { self.loot.names.apparel[&id].clone() };
            return vec![(LootRow { label, note, ..things("apparel", id) }, n)];
        }
        vec![(text(name), n)]
    }

    /// The row for "2 common materials", "3 junk items", "4 angler meat".
    fn thing(&self, what: &str) -> LootRow {
        let low = plain(what);
        for word in ["Uncommon", "Common", "Rare"] {
            if low.starts_with(&format!("{} material", word.to_lowercase())) {
                return LootRow { kind: "materials".into(), label: format!("{word} materials"), ..Default::default() };
            }
        }
        if low == "cap" || low == "caps" {
            return LootRow { kind: "caps".into(), ..Default::default() };
        }
        if low.starts_with("junk") {
            return LootRow { kind: "junk".into(), label: "Junk".into(), ..Default::default() };
        }
        if let Some(id) = ammo(what, list(&self.loot.names.ammo)) {
            return things("ammo", id);
        }
        // "bloodbug meat" may be on the list as "Bloodbug Meat" or "Bloodbug Steak"
        if let Some(id) = exact(what, list(&self.loot.names.consumables)) {
            return things("consumables", id);
        }
        if let Some(id) = exact(what, list(&self.loot.names.gear)) {
            return things("gear", id);
        }
        match exact(what, list(&self.loot.names.weapons)) {
            Some(id) => things("weapons", id),
            None => text(what),
        }
    }

    /// The standard quantity of a kind of ammunition.
    fn ammo_quantity(&self, id: i64) -> &str {
        let row = self.loot.tables.tables.get("core_ammo").and_then(|t| t.rows.iter().find(|r| r.item == Some(id)));
        row.map(|r| r.quantity.as_str()).filter(|q| !q.is_empty()).unwrap_or(OTHER_AMMO)
    }

    /// Searches a body: `junk` combat dice, one junk item for each Effect.
    pub(crate) fn find_on_body(&mut self, d: &NpcDraft, junk: i64) {
        let mut rng = self.rng.clone();
        let mut rows: Vec<(LootRow, u32)> = Vec::new();
        let caps = |n: u32| (LootRow { kind: "caps".into(), ..Default::default() }, n);
        let own_caps = d.caps.as_deref().filter(|c| fallout_core::dice::parse_quantity(c).is_some());
        if let Some(c) = own_caps {
            rows.push(caps(fallout_core::roll_quantity(&mut rng, c)));
        }
        for item in &d.items {
            match line(item) {
                Line::Wealth(n) => rows.push(caps(fallout_core::roll_quantity(&mut rng, &format!("{n}d20")))),
                Line::Item { quantity, name } => {
                    let found = self.carried(&mut rng, &quantity, &name);
                    rows.extend(found);
                }
            }
        }
        // a robot's guns are salvaged, not picked up
        if d.salvage.is_none() {
            let mut have: Vec<i64> = rows.iter().filter(|(r, _)| r.kind == "ammo").filter_map(|(r, _)| r.item).collect();
            for a in d.attacks.iter().filter(|a| a.range.is_some()) {
                let Some(w) = self.weapon_like(&a.name).and_then(|(id, _)| self.loot.details.weapons.get(&id)) else { continue };
                let Some(id) = w.ammo_id.filter(|id| !have.contains(id)) else { continue };
                // a grenade is its own ammunition
                if self.loot.names.ammo.get(&id).is_some_and(|n| plain(n) == plain(&w.name)) {
                    continue;
                }
                have.push(id);
                let n = fallout_core::roll_quantity(&mut rng, self.ammo_quantity(id));
                rows.push((LootRow { note: format!("for the {}", a.name), ..things("ammo", id) }, n));
            }
        }
        for note in search_notes(d) {
            // other sentences say when, not how much: they're shown as they are
            if !(note.contains("oll ") || note.to_lowercase().contains("junk items") || note.contains("can be found on")) {
                continue;
            }
            for (n, what) in yields(note).roll(&mut rng) {
                let row = self.thing(&what);
                if !(row.kind == "caps" && own_caps.is_some()) && row.kind != "text" {
                    rows.push((row, n));
                }
            }
        }
        let (_, effects) = roll_combat_dice_detail(&mut rng, junk);
        if effects > 0 {
            rows.push((self.thing("junk items"), effects as u32));
        }
        self.rng = rng;
        self.put(&d.name, rows);
    }

    /// Butchering or salvaging it, once the test is passed. Returns whether
    /// anything in the sentence could be read.
    pub(crate) fn find_in(&mut self, heading: &str, sentence: &str) -> bool {
        let y = yields(sentence);
        if y.is_empty() {
            return false;
        }
        let mut rng = self.rng.clone();
        let rows = y.roll(&mut rng).into_iter().map(|(n, what)| (self.thing(&what), n)).collect();
        self.rng = rng;
        self.put(heading, rows);
        true
    }

    fn put(&mut self, heading: &str, rows: Vec<(LootRow, u32)>) {
        let items = rows.into_iter().filter(|(_, n)| *n > 0).map(|(row, quantity)| Item { row, quantity, given: None }).collect();
        self.message = None;
        self.found.insert(0, Haul { table: heading.to_string(), steps: Vec::new(), items });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every NPC in the books can be searched; prints what isn't matched.
    #[test]
    #[ignore]
    fn every_body_can_be_searched() {
        let runtime = Runtime::new().unwrap();
        let source = std::env::var("FALLOUT_DB").expect("FALLOUT_DB");
        let path = std::env::temp_dir().join(format!("leavings_{}.db", std::process::id()));
        std::fs::copy(source, &path).unwrap();
        let db = runtime.block_on(Db::open_and_migrate(&path)).unwrap();
        let mut page = LootPage::default();
        page.load(&runtime, &db);
        let (mut all, mut loose) = (0, std::collections::BTreeMap::new());
        let mut unread = Vec::new();
        for n in runtime.block_on(db.list_npcs()).unwrap() {
            let d = runtime.block_on(db.npc_draft(n.kind, &n.id)).unwrap();
            page.found.clear();
            page.find_on_body(&d, 2);
            for s in d.butcher.iter().chain(&d.salvage) {
                if !page.find_in(&d.name, s) {
                    unread.push(s.clone());
                }
            }
            for i in page.found.iter().flat_map(|h| &h.items) {
                all += 1;
                assert!(page.loot.gifts(i).is_some(), "{}: {:?}", d.name, i.row);
                if i.row.kind == "text" {
                    *loose.entry(i.row.label.clone()).or_insert(0) += 1;
                }
                if std::env::var("SHOW").is_ok() && i.row.kind != "text" {
                    println!("{}: {:?}", d.name, page.loot.describe_as(&i.row, &i.quantity.to_string()));
                }
            }
        }
        let unmatched: i32 = loose.values().sum();
        println!("{unmatched} of {all} not matched: {:?}", loose);
        println!("not read: {unread:#?}");
        assert!(unmatched * 4 < all, "{unmatched} of {all}");
        let _ = std::fs::remove_file(path);
    }
}
