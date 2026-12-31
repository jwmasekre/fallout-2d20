//! Runs against a copy of your real database. Skipped unless FALLOUT_DB is
//! set:
//!
//!     FALLOUT_DB=/path/to/fallout_2d20.db cargo test -p fallout_db -- --ignored
//!
//! The original file is never touched; each test works on a temp copy.

use std::path::PathBuf;

use fallout_core::derived::derive;
use fallout_core::origin_traits::trait_options;
use fallout_db::{migrate, BackgroundItems, Db};

fn temp_copy(name: &str) -> PathBuf {
    let src = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB to the path of fallout_2d20.db");
    let dst = std::env::temp_dir().join(format!("fallout_db_test_{name}.db"));
    // a write-ahead log left by an earlier run would be replayed into the
    // fresh copy and corrupt it
    for side in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{side}", dst.display()));
    }
    std::fs::copy(src, &dst).expect("copy db");
    dst
}

#[tokio::test]
#[ignore]
async fn migrates_twice_and_loads_characters() {
    let path = temp_copy("migrate");
    migrate(&path).await.expect("first migration");
    migrate(&path).await.expect("second migration is a no-op");
    let db = Db::open(&path).await.unwrap();

    let ids: Vec<(String,)> = sqlx::query_as("SELECT id FROM characters")
        .fetch_all(db.pool())
        .await
        .unwrap();
    assert!(ids.len() >= 9, "characters: {}", ids.len());
    for (id,) in &ids {
        let facts = db.load_character_facts(id).await.unwrap();
        assert!(facts.special.total() >= 28, "special for {id}");
        let stats = derive(&facts);
        assert!(stats.max_health > 0);
        assert_eq!(db.load_skill_ranks(id).await.unwrap().iter().count(), 17);
    }
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn save_special_updates_in_place() {
    let path = temp_copy("save");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let id = "019e47d3-6985-7651-b344-87775382946a";
    let mut special = db.load_special(id).await.unwrap().unwrap();
    special.set(fallout_core::Attribute::Luck, 8);
    db.save_special(id, &special).await.unwrap();
    db.save_special(id, &special).await.unwrap();
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM character_special WHERE character_id = ?1")
        .bind(id)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(db.load_special(id).await.unwrap().unwrap(), special);
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn reference_data_loads_into_the_rules_types() {
    let path = temp_copy("reference");
    let db = Db::open_and_migrate(&path).await.unwrap();

    let perks = db.load_perks().await.unwrap();
    assert!(perks.len() >= 197, "perks: {}", perks.len());
    assert!(perks.iter().any(|p| p.needs_book()));

    // Survivor (origin 5): pick two of six traits
    let rows = db.load_origin_trait_rows(5).await.unwrap();
    let options = trait_options(&rows, false);
    assert_eq!((options.options.len(), options.picks), (6, 2));

    // Mercenary (background 3): leather torso, or one arm and one leg
    let apparel = db
        .load_background_choices(BackgroundItems::Apparel, 3)
        .await
        .unwrap();
    assert_eq!(apparel.groups.len(), 1);
    assert_eq!(apparel.groups[0].options.len(), 5);

    // Nukatron (background 31): 148 x4 or 147 x2
    let consumables = db
        .load_background_choices(BackgroundItems::Consumables, 31)
        .await
        .unwrap();
    assert_eq!(consumables.groups.len(), 1);
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn creation_data_loads_and_the_origin_step_saves() {
    use fallout_core::{origin_enabled, trait_options, OriginDraft};
    use fallout_core::{Attribute, Inventory, RollTable, Rng, Skill, SkillSet, SkilledChoice, Special, TagSource};
    use fallout_db::{new_id, AcceptStep, BackgroundStep, OriginStep, PerkStep, SkillStep, SpecialStep, NIL_ID};

    let path = temp_copy("origin_step");
    let db = Db::open_and_migrate(&path).await.unwrap();

    let sourcebooks = db.load_sourcebooks().await.unwrap();
    assert!(sourcebooks.len() >= 5, "sourcebooks: {}", sourcebooks.len());
    let players = db.load_players().await.unwrap();
    assert_eq!(players[0].id, NIL_ID);
    let parties = db.load_parties().await.unwrap();
    assert_eq!(parties[0].id, NIL_ID);
    assert!(!parties[0].sourcebook_ids.is_empty());

    let origins = db.load_origins().await.unwrap();
    let all_traits = db.load_all_origin_traits().await.unwrap();
    let traits = db.load_traits().await.unwrap();
    assert!(!traits.is_empty());
    assert!(origins.iter().all(|o| origin_enabled(o.sourcebook_id, &parties[0].sourcebook_ids)));

    // a new party limited to one sourcebook, a new player
    let party_id = db.create_party("test party", &[1]).await.unwrap();
    let player_id = db.create_player("test player").await.unwrap();
    assert!(db.load_parties().await.unwrap().iter().any(|p| p.id == party_id && p.sourcebook_ids == vec![1]));

    // walk the origin page for a Survivor and save it twice
    let survivor = origins.iter().find(|o| o.name.contains("Survivor")).expect("survivor origin");
    let rows = all_traits.get(&survivor.id).cloned().unwrap_or_default();
    let options = trait_options(&rows, false);
    let mut draft = OriginDraft::default();
    draft.name = "Test".to_string();
    draft.select_origin(survivor.id);
    for t in options.options.iter().take(options.picks) {
        draft.toggle_pick(*t, &options);
    }
    assert!(draft.is_complete(&options));
    let step = OriginStep {
        character_id: new_id(),
        player_id,
        party_id,
        name: draft.name.clone(),
        level: draft.level,
        xp: draft.starting_xp(),
        origin_id: survivor.id,
        trait_ids: draft.final_traits(&options).unwrap(),
        version: (0, 1, 2),
    };
    db.save_origin_step(&step).await.unwrap();
    db.save_origin_step(&step).await.unwrap();
    let facts = db.load_character_facts(&step.character_id).await.unwrap();
    assert_eq!(facts.origin_id, survivor.id);
    assert_eq!(facts.trait_ids.len(), 2);

    // SPECIAL step: saving twice keeps one row; gifted picks become boosts
    assert_eq!(db.load_special_info().await.unwrap().len(), 7);
    let special = Special::new([6, 6, 6, 6, 6, 5, 5]);
    let special_step = SpecialStep {
        character_id: step.character_id.clone(),
        special,
        gifted: vec![Attribute::Luck, Attribute::Agility],
    };
    db.save_special_step(&special_step).await.unwrap();
    db.save_special_step(&special_step).await.unwrap();
    assert_eq!(db.load_special(&step.character_id).await.unwrap(), Some(special));
    let (boosts,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM character_special_boosts WHERE character_id = ?1 AND gifted = 1",
    )
    .bind(&step.character_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(boosts, 2);

    // skill step: ranks and tags are replaced, never duplicated
    assert_eq!(db.load_skill_info().await.unwrap().len(), 17);
    let mut ranks = SkillSet::new();
    ranks[Skill::Sneak] = 2;
    ranks[Skill::Speech] = 1;
    let skill_step = SkillStep {
        character_id: step.character_id.clone(),
        ranks,
        tags: vec![(Skill::Sneak, TagSource::Base), (Skill::Science, TagSource::Trait(5))],
    };
    db.save_skill_step(&skill_step).await.unwrap();
    db.save_skill_step(&skill_step).await.unwrap();
    assert_eq!(db.load_skill_ranks(&step.character_id).await.unwrap(), ranks);
    let tags = db.load_skill_tags(&step.character_id).await.unwrap();
    assert_eq!(tags.len(), 2);
    assert!(tags.iter().any(|(s, source)| *s == Skill::Science && source == "trait"));

    // perk step: writes perks, flags, choices, Intense Training counts, the
    // Skilled selections and the skills in one go, and can be repeated
    let perk_step = PerkStep {
        character_id: step.character_id.clone(),
        special: Special::new([6, 6, 6, 6, 7, 5, 5]),
        gifted: vec![Attribute::Luck, Attribute::Agility],
        trained: vec![Attribute::Intelligence],
        ranks,
        tags: vec![
            (Skill::Sneak, TagSource::Base),
            (Skill::Lockpick, TagSource::Perk(92)),
        ],
        skilled: vec![
            SkilledChoice::One(Skill::Speech),
            SkilledChoice::Two(Skill::Barter, Skill::Sneak),
        ],
        perks: vec![(45, 1), (83, 2), (12, 1)],
        flagged: vec![3, 8],
        choices: vec![(12, "Lady Killer".to_string())],
    };
    db.save_perk_step(&perk_step).await.unwrap();
    db.save_perk_step(&perk_step).await.unwrap();
    let count = |table: &'static str| {
        let db = db.clone();
        let id = step.character_id.clone();
        async move {
            let (n,): (i64,) = sqlx::query_as(&format!("SELECT COUNT(*) FROM {table} WHERE character_id = ?1"))
                .bind(id)
                .fetch_one(db.pool())
                .await
                .unwrap();
            n
        }
    };
    assert_eq!(count("character_perks").await, 3);
    assert_eq!(count("flagged_perks").await, 2);
    assert_eq!(count("character_perk_choices").await, 1);
    assert_eq!(count("character_skilled_choices").await, 2);
    assert_eq!(count("character_skill_tags").await, 2);
    let facts = db.load_character_facts(&step.character_id).await.unwrap();
    assert_eq!(facts.perk_rank(83), 2);
    assert_eq!(facts.special, Special::new([6, 6, 6, 6, 7, 5, 5]));

    // background step: reference data loads, and the inventory replaces itself
    let backgrounds = db.load_backgrounds().await.unwrap();
    assert!(backgrounds.iter().any(|b| b.origin_id == survivor.id));
    let tables = db.load_loot_tables().await.unwrap();
    assert!(tables.tables["core_food"].rows.len() > 30);
    let mut rng = Rng::new(1);
    assert!(!tables.roll(RollTable::Food, &mut rng).found.is_empty());
    let names = db.load_item_names().await.unwrap();
    let first = |map: &std::collections::HashMap<i64, String>| *map.keys().min().unwrap();
    let mut inventory = Inventory::default();
    inventory.caps = 50;
    inventory.misc.push("Medal".to_string());
    inventory.junk = 2;
    inventory.add_weapon(first(&names.weapons), Some(first(&names.weapon_mods)));
    inventory.apparel.push(first(&names.apparel));
    inventory.add_consumable(first(&names.consumables), 2);
    inventory.add_gear(first(&names.gear), 1);
    inventory.add_ammo(first(&names.ammo), 15);
    inventory.robot_modules.push(first(&names.robot_modules));
    let background_step = BackgroundStep {
        character_id: step.character_id.clone(),
        background_id: backgrounds[0].id,
        inventory,
    };
    db.save_background_step(&background_step).await.unwrap();
    db.save_background_step(&background_step).await.unwrap();
    for table in [
        "character_weapons",
        "character_apparel",
        "character_consumables",
        "character_gear",
        "character_ammo",
        "character_robot_modules",
    ] {
        assert_eq!(count(table).await, 1, "{table}");
    }
    let (caps,): (i64,) = sqlx::query_as("SELECT caps FROM characters WHERE id = ?1")
        .bind(&step.character_id)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(caps, 50);

    // review and accept: details load, and accepting wears the apparel once
    let details = db.load_item_details().await.unwrap();
    assert!(!details.weapons.is_empty() && !details.apparel.is_empty());
    let worn = *names.apparel.keys().min().unwrap();
    db.accept_character(&AcceptStep {
        character_id: step.character_id.clone(),
        luck_points: 5,
        max_health: 13,
        equipped_apparel: vec![worn],
    })
    .await
    .unwrap();
    let (equipped, accepted): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM character_apparel WHERE character_id = ?1 AND equipped = 1), \
                (SELECT accepted FROM characters WHERE id = ?1)",
    )
    .bind(&step.character_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!((equipped, accepted), (1, 1));
    // load, list, duplicate, delete
    let record = db.load_character(&step.character_id).await.unwrap();
    assert!(record.accepted);
    assert_eq!(record.id, step.character_id);
    assert_eq!(record.caps, 50);
    assert!(record.special.is_some() && record.skill_ranks.is_some());
    assert_eq!(record.apparel.iter().filter(|a| a.equipped).count(), 1);
    let listed = db.list_characters().await.unwrap();
    assert!(listed.iter().any(|c| c.id == record.id && c.accepted));
    let copy_id = db.duplicate_character(&record.id).await.unwrap();
    let copy = db.load_character(&copy_id).await.unwrap();
    assert_ne!(copy.id, record.id);
    assert_eq!(copy.special, record.special);
    assert_eq!(copy.skill_ranks, record.skill_ranks);
    let sorted = |mut v: Vec<(i64, u32)>| {
        v.sort();
        v
    };
    assert_eq!(sorted(copy.perks.clone()), sorted(record.perks.clone()));
    assert_eq!(copy.weapons.len(), record.weapons.len());
    assert_eq!(sorted(copy.ammo.clone()), sorted(record.ammo.clone()));
    assert_eq!(copy.caps, record.caps);
    db.delete_character(&copy_id).await.unwrap();
    assert!(db.load_character(&copy_id).await.is_err());
    assert!(db.load_character(&record.id).await.is_ok());
    // export to JSON, import it back as a new character
    let text = fallout_db::export_character(&record, "", "");
    let imported = fallout_db::import_character(&text).unwrap();
    assert_ne!(imported.id, record.id);
    db.insert_character(&imported).await.unwrap();
    let back = db.load_character(&imported.id).await.unwrap();
    assert_eq!(back.special, record.special);
    assert_eq!(back.skill_ranks, record.skill_ranks);
    assert_eq!(sorted(back.perks.clone()), sorted(record.perks.clone()));
    assert_eq!(back.caps, record.caps);
    assert_eq!(back.accepted, record.accepted);
    let party = db.load_parties().await.unwrap().into_iter().next().unwrap();
    let player = db.load_players().await.unwrap().into_iter().next().unwrap();
    db.set_character_owner(&imported.id, &player.id, &party.id).await.unwrap();
    let moved = db.load_character(&imported.id).await.unwrap();
    assert_eq!((moved.player_id.as_str(), moved.party_id.as_str()), (player.id.as_str(), party.id.as_str()));
    assert!(db.set_character_owner("no such id", &player.id, &party.id).await.is_err());
    // sheet edits
    db.set_luck_points(&imported.id, 3).await.unwrap();
    db.set_current_health(&imported.id, 7).await.unwrap();
    db.set_rads(&imported.id, 2, 7).await.unwrap();
    db.set_xp(&imported.id, 1234).await.unwrap();
    db.set_caps(&imported.id, -5).await.unwrap(); // never below zero
    db.set_notes(&imported.id, "line one\nline two").await.unwrap();
    let edited = db.load_character(&imported.id).await.unwrap();
    assert_eq!(
        (edited.luck_points, edited.current_health, edited.rad_points, edited.xp, edited.caps),
        (3, 7, 2, 1234, 0)
    );
    assert_eq!(edited.notes, "line one\nline two");
    // rads take from the maximum, and saved HP over it is read as the maximum
    let full = i64::from(fallout_core::derived::full_health(&edited.facts(|_| None).unwrap()));
    let now = i64::from(fallout_core::derive(&edited.facts(|_| None).unwrap()).max_health);
    assert_eq!(now, full - 2);
    db.set_rads(&imported.id, 3, full).await.unwrap();
    assert_eq!(db.load_character(&imported.id).await.unwrap().current_health, full - 3);
    db.set_rads(&imported.id, full + 5, full).await.unwrap();
    assert_eq!(db.load_character(&imported.id).await.unwrap().current_health, 0);
    db.set_rads(&imported.id, 2, 7).await.unwrap();
    if !edited.apparel.is_empty() {
        let last = edited.apparel.len() - 1;
        let flipped = !edited.apparel[last].equipped;
        db.set_apparel_equipped(&imported.id, last, flipped).await.unwrap();
        let again = db.load_character(&imported.id).await.unwrap();
        assert_eq!(again.apparel[last].equipped, flipped);
        for (i, a) in again.apparel.iter().enumerate() {
            if i != last {
                assert_eq!(a.equipped, edited.apparel[i].equipped, "only one item changes");
            }
        }
        assert!(db.set_apparel_equipped(&imported.id, 999, true).await.is_err());
    }
    // level change: written together with the skills and perks
    if let (Some(special), Some(mut ranks)) = (edited.special, edited.skill_ranks) {
        ranks[fallout_core::Skill::Barter] += 1;
        let step = fallout_db::PerkStep {
            character_id: imported.id.clone(),
            special,
            gifted: edited.gifted.clone(),
            trained: edited.trained.clone(),
            ranks,
            tags: edited.tags.clone(),
            skilled: edited.skilled.clone(),
            perks: edited.perks.clone(),
            flagged: edited.flagged.clone(),
            choices: edited.perk_choices.clone(),
        };
        db.save_level_change(&step, edited.level + 1).await.unwrap();
        let leveled = db.load_character(&imported.id).await.unwrap();
        assert_eq!(leveled.level, edited.level + 1);
        assert_eq!(
            leveled.skill_ranks.unwrap()[fallout_core::Skill::Barter],
            edited.skill_ranks.unwrap()[fallout_core::Skill::Barter] + 1
        );
        assert_eq!(sorted(leveled.perks.clone()), sorted(edited.perks.clone()));
        let missing = fallout_db::PerkStep { character_id: "no such id".into(), ..step };
        assert!(db.save_level_change(&missing, 9).await.is_err());
    }
    // items
    {
        let names = db.load_item_names().await.unwrap();
        let cid = &imported.id;
        let before = db.load_character(cid).await.unwrap();
        let consumable = *names.consumables.keys().min().unwrap();
        db.set_stack(cid, fallout_db::StackKind::Consumable, consumable, 4).await.unwrap();
        db.set_stack(cid, fallout_db::StackKind::Consumable, consumable, 6).await.unwrap(); // replaces, never doubles
        let now = db.load_character(cid).await.unwrap();
        let total: u32 = now.consumables.iter().filter(|(i, _)| *i == consumable).map(|(_, q)| *q).sum();
        assert_eq!(total, 6);
        db.set_stack(cid, fallout_db::StackKind::Consumable, consumable, 0).await.unwrap();
        let gone = db.load_character(cid).await.unwrap();
        assert!(gone.consumables.iter().all(|(i, _)| *i != consumable));

        let apparel = *names.apparel.keys().min().unwrap();
        db.add_apparel(cid, apparel).await.unwrap();
        let with = db.load_character(cid).await.unwrap();
        assert_eq!(with.apparel.len(), before.apparel.len() + 1);
        assert!(!with.apparel.last().unwrap().equipped);
        db.remove_apparel(cid, with.apparel.len() - 1).await.unwrap();
        assert_eq!(db.load_character(cid).await.unwrap().apparel.len(), before.apparel.len());
        assert!(db.remove_apparel(cid, 999).await.is_err());

        let weapon = *names.weapons.keys().min().unwrap();
        db.add_weapon(cid, weapon).await.unwrap();
        let armed = db.load_character(cid).await.unwrap();
        assert_eq!(armed.weapons.len(), before.weapons.len() + 1);
        db.remove_weapon(cid, armed.weapons.len() - 1).await.unwrap();
        assert_eq!(db.load_character(cid).await.unwrap().weapons.len(), before.weapons.len());

        db.set_misc(cid, &["a coin".to_string(), "a \"quoted\" note".to_string()]).await.unwrap();
        assert_eq!(db.load_character(cid).await.unwrap().misc, vec!["a coin".to_string(), "a \"quoted\" note".to_string()]);
    }
    db.delete_character(&imported.id).await.unwrap();
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn players_and_parties_are_managed_and_deleting_moves_characters() {
    let path = temp_copy("owners_manage");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let books: Vec<i64> = db.load_sourcebooks().await.unwrap().iter().map(|b| b.id).collect();

    // add, with names checked
    let player = db.add_player("Test Player").await.unwrap();
    assert!(db.add_player("test player").await.is_err(), "duplicate names are refused");
    assert!(db.add_player("  ").await.is_err(), "empty names are refused");
    let party = db.add_party("Test Party", &books[..1]).await.unwrap();

    // rename and sourcebooks
    db.rename_player(&player, "Renamed Player").await.unwrap();
    db.rename_party(&party, "Renamed Party").await.unwrap();
    db.set_party_sourcebooks(&party, &books).await.unwrap();
    let parties = db.load_parties().await.unwrap();
    let row = parties.iter().find(|p| p.id == party).unwrap();
    assert_eq!(row.name, "Renamed Party");
    assert_eq!(row.sourcebook_ids, books);

    // a character in both, then delete both: it moves to the defaults
    let character = db.list_characters().await.unwrap()[0].id.clone();
    db.set_character_owner(&character, &player, &party).await.unwrap();
    assert_eq!(db.delete_player(&player).await.unwrap(), 1);
    assert_eq!(db.delete_party(&party).await.unwrap(), 1);
    let moved = db.list_characters().await.unwrap().into_iter().find(|c| c.id == character).unwrap();
    assert_eq!(moved.player_id, fallout_db::NIL_ID);
    assert_eq!(moved.party_id, fallout_db::NIL_ID);

    // the defaults stay
    assert!(db.delete_player(fallout_db::NIL_ID).await.is_err());
    assert!(db.delete_party(fallout_db::NIL_ID).await.is_err());
    assert!(db.rename_party(fallout_db::NIL_ID, "x").await.is_err());
}

#[tokio::test]
#[ignore]
async fn using_a_consumable_takes_one_and_keeps_its_effect_until_ended() {
    let path = temp_copy("consumables_use");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let info = db.load_consumables().await.unwrap();
    // Buffout: text effects that last
    let (cid, buffout) = info.iter().find(|(_, c)| c.name == "Buffout").map(|(k, v)| (*k, v.clone())).unwrap();
    let character = db.list_characters().await.unwrap()[0].id.clone();
    db.set_stack(&character, fallout_db::StackKind::Consumable, cid, 2).await.unwrap();

    let out = fallout_core::use_consumable(&buffout, 3, 10, 0, 0);
    db.use_consumable(&character, cid, out.health, out.rads, out.lasting.as_ref()).await.unwrap();
    let record = db.load_character(&character).await.unwrap();
    let left: u32 = record.consumables.iter().filter(|(i, _)| *i == cid).map(|(_, q)| *q).sum();
    assert_eq!(left, 1);
    let effects = db.load_effects(&character).await.unwrap();
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].name, "Buffout");

    // syncing keeps it, by the same id when nothing changed (8.0.0)
    let text = fallout_db::sync_text(&record);
    let mut same = fallout_db::record_from_sync(&text, &record.id, &record.player_id, &record.party_id).unwrap();
    db.replace_character(&same).await.unwrap();
    assert_eq!(db.load_effects(&character).await.unwrap(), effects);
    // a file from before then doesn't say, so it changes nothing
    let kept = same.effects.take();
    db.replace_character(&same).await.unwrap();
    assert_eq!(db.load_effects(&character).await.unwrap(), effects);
    // ended on the other side, and back
    same.effects = Some(Vec::new());
    db.replace_character(&same).await.unwrap();
    assert!(db.load_effects(&character).await.unwrap().is_empty());
    same.effects = kept;
    db.replace_character(&same).await.unwrap();
    let effects = db.load_effects(&character).await.unwrap();
    assert_eq!((effects.len(), effects[0].name.as_str()), (1, "Buffout"));

    db.end_effect(&character, effects[0].id).await.unwrap();
    assert!(db.load_effects(&character).await.unwrap().is_empty());

    // the last one, then none left: refused and nothing changes
    db.use_consumable(&character, cid, 5, 0, None).await.unwrap();
    assert!(db.use_consumable(&character, cid, 9, 0, None).await.is_err());
    assert_eq!(db.load_character(&character).await.unwrap().current_health, 5);
}

#[tokio::test]
#[ignore]
async fn carried_mods_attach_swap_and_come_back_off() {
    use fallout_db::ModKind;
    let path = temp_copy("mods");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let details = db.load_item_details().await.unwrap();
    // a character with a moddable weapon
    let ids: Vec<(String,)> = sqlx::query_as("SELECT id FROM characters").fetch_all(db.pool()).await.unwrap();
    let mut found = None;
    for (id,) in &ids {
        let r = db.load_character(id).await.unwrap();
        if let Some((i, w)) = r.weapons.iter().enumerate().find(|(_, w)| {
            details.weapon_mod_slots.get(&w.weapon_id).is_some_and(|s| s.iter().any(|s| s.mods.len() >= 2))
        }) {
            found = Some((id.clone(), i, w.weapon_id));
            break;
        }
    }
    let (id, index, weapon_id) = found.expect("a character with a moddable weapon");
    let slot = details.weapon_mod_slots[&weapon_id].iter().find(|s| s.mods.len() >= 2).unwrap().clone();
    let (a, b) = (slot.mods[0], slot.mods[1]);
    let before = db.load_character(&id).await.unwrap();
    // strip whatever is in that slot first, so the test starts clean
    for m in before.weapons[index].mod_ids.clone() {
        if details.mods.get(&m).and_then(|d| d.slot) == Some(slot.slot_id) {
            db.detach_weapon_mod(&id, index, m).await.unwrap();
        }
    }
    db.set_carried_mod(&id, ModKind::Weapon, a, Some(weapon_id), 1).await.unwrap();
    db.set_carried_mod(&id, ModKind::Weapon, b, None, 1).await.unwrap();

    db.attach_weapon_mod(&id, index, a, Some(weapon_id)).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert!(r.weapons[index].mod_ids.contains(&a));
    assert!(!r.weapon_mods.iter().any(|m| m.mod_id == a), "a left the inventory");

    // b goes in the same slot: a comes off and back into the inventory
    db.attach_weapon_mod(&id, index, b, None).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert!(r.weapons[index].mod_ids.contains(&b) && !r.weapons[index].mod_ids.contains(&a));
    assert!(r.weapon_mods.iter().any(|m| m.mod_id == a && m.quantity == 1 && m.for_id == Some(weapon_id)));
    assert!(!r.weapon_mods.iter().any(|m| m.mod_id == b));

    db.detach_weapon_mod(&id, index, b).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert!(!r.weapons[index].mod_ids.contains(&b));
    assert!(r.weapon_mods.iter().any(|m| m.mod_id == b && m.for_id == Some(weapon_id)));

    // nothing to attach is an error and changes nothing
    db.set_carried_mod(&id, ModKind::Weapon, a, Some(weapon_id), 0).await.unwrap();
    assert!(db.attach_weapon_mod(&id, index, a, Some(weapon_id)).await.is_err());

    // carried mods survive duplicating the character
    let copy = db.duplicate_character(&id).await.unwrap();
    let c = db.load_character(&copy).await.unwrap();
    assert_eq!(c.weapon_mods, db.load_character(&id).await.unwrap().weapon_mods);

    // a mod made for another weapon does not go on this one
    assert!(db.attach_weapon_mod(&id, index, a, Some(weapon_id + 100_000)).await.is_err());

    // removing the weapon puts its mods in the inventory
    db.set_carried_mod(&id, ModKind::Weapon, b, Some(weapon_id), 0).await.unwrap();
    db.set_carried_mod(&id, ModKind::Weapon, b, Some(weapon_id), 1).await.unwrap();
    db.attach_weapon_mod(&id, index, b, Some(weapon_id)).await.unwrap();
    let weapons_before = db.load_character(&id).await.unwrap().weapons.len();
    db.remove_weapon(&id, index).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.weapons.len(), weapons_before - 1);
    assert!(r.weapon_mods.iter().any(|m| m.mod_id == b && m.for_id == Some(weapon_id) && m.quantity == 1));

    db.set_carried_mod(&id, ModKind::Apparel, 1, None, 3).await.unwrap();
    assert_eq!(db.load_character(&id).await.unwrap().apparel_mods[0].quantity, 3);
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn bayonets_come_and_go_and_muzzles_close() {
    use fallout_db::{ModKind, ModChange};
    let path = temp_copy("mod_rules");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let details = db.load_item_details().await.unwrap();
    let weapon = |name: &str| details.weapons.values().filter(|w| w.name == name).map(|w| w.id).min().unwrap();
    let wmod = |name: &str| details.mods.values().find(|m| m.name == name).unwrap().id;
    let (id,): (String,) = sqlx::query_as("SELECT id FROM characters LIMIT 1").fetch_one(db.pool()).await.unwrap();
    let (rifle, bayonet, musket) = (weapon("Hunting Rifle"), weapon("Bayonet"), weapon("Laser Musket"));
    let count = |r: &fallout_core::CharacterRecord, w: i64| r.weapons.iter().filter(|x| x.weapon_id == w).count();

    // a loose Bayonet first, then the rifle
    db.add_weapon(&id, bayonet).await.unwrap();
    db.add_weapon(&id, rifle).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    let loose = r.weapons.len() - 2;
    let index = r.weapons.len() - 1;
    let bayonets = count(&r, bayonet);
    db.set_carried_mod(&id, ModKind::Weapon, wmod("Bayonet"), Some(rifle), 1).await.unwrap();

    // attaching the bayonet mod brings a Bayonet weapon
    let at = db
        .change_weapon_mod(&id, index, ModChange::Attach { mod_id: wmod("Bayonet"), for_id: Some(rifle) }, &details)
        .await
        .unwrap();
    assert_eq!(at, index);
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(count(&r, bayonet), bayonets + 1);
    assert!(r.weapons[index].mod_ids.contains(&wmod("Bayonet")));

    // that new Bayonet gets sold; taking the mod off removes the loose one
    // before the rifle, so the rifle's index moves down
    db.remove_weapon(&id, r.weapons.len() - 1).await.unwrap();
    let at = db
        .change_weapon_mod(&id, index, ModChange::Detach(wmod("Bayonet")), &details)
        .await
        .unwrap();
    assert_eq!(at, index - 1);
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.weapons[at].weapon_id, rifle);
    assert!(r.weapons[at].mod_ids.is_empty());
    assert_eq!(count(&r, bayonet), bayonets - 1);
    assert!(loose < at + 1);
    assert!(r.weapon_mods.iter().any(|m| m.mod_id == wmod("Bayonet") && m.for_id == Some(rifle)));

    // Laser Musket: the muzzle is only open with a bracketed barrel on
    db.add_weapon(&id, musket).await.unwrap();
    let index = db.load_character(&id).await.unwrap().weapons.len() - 1;
    let (barrel, muzzle) = (wmod("Bracketed Short"), wmod("Beam Splitter (Energy Weapons)"));
    db.set_carried_mod(&id, ModKind::Weapon, barrel, Some(musket), 1).await.unwrap();
    db.set_carried_mod(&id, ModKind::Weapon, muzzle, Some(musket), 1).await.unwrap();
    db.change_weapon_mod(&id, index, ModChange::Attach { mod_id: barrel, for_id: Some(musket) }, &details)
        .await
        .unwrap();
    db.change_weapon_mod(&id, index, ModChange::Attach { mod_id: muzzle, for_id: Some(musket) }, &details)
        .await
        .unwrap();
    assert_eq!(db.load_character(&id).await.unwrap().weapons[index].mod_ids.len(), 2);
    db.change_weapon_mod(&id, index, ModChange::Detach(barrel), &details).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert!(r.weapons[index].mod_ids.is_empty(), "the muzzle came off with the barrel");
    assert!(r.weapon_mods.iter().any(|m| m.mod_id == muzzle && m.quantity == 1));
    assert!(r.weapon_mods.iter().any(|m| m.mod_id == barrel && m.quantity == 1));
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn apparel_mods_add_resistance_and_come_back_off() {
    use fallout_db::{ModChange, ModKind};
    let path = temp_copy("apparel_mods");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let details = db.load_item_details().await.unwrap();
    let piece = |name: &str| *db_names(&details, name).first().unwrap();
    fn db_names(d: &fallout_db::ItemDetails, name: &str) -> Vec<i64> {
        let mut v: Vec<i64> = d.apparel.values().filter(|p| p.name == name).map(|p| p.id).collect();
        v.sort();
        v
    }
    let amod = |name: &str| details.apparel_mods.values().find(|m| m.name == name).unwrap().id;
    let (id,): (String,) = sqlx::query_as("SELECT id FROM characters LIMIT 1").fetch_one(db.pool()).await.unwrap();
    let leg = piece("Leather Right Leg");
    let (boiled, girded) = (amod("Boiled"), amod("Girded"));

    db.add_apparel(&id, leg).await.unwrap();
    let index = db.load_character(&id).await.unwrap().apparel.len() - 1;
    db.set_carried_mod(&id, ModKind::Apparel, boiled, Some(leg), 1).await.unwrap();
    db.set_carried_mod(&id, ModKind::Apparel, girded, Some(leg), 1).await.unwrap();

    let plain = details.apparel[&leg].clone();
    db.change_apparel_mod(&id, index, ModChange::Attach { mod_id: boiled, for_id: Some(leg) }).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.apparel[index].mod_ids, vec![boiled]);
    let worn = details.worn_piece(&r.apparel[index]).unwrap();
    assert_eq!(worn.physical, plain.physical + 1);
    assert_eq!(worn.energy, plain.energy + 1);

    // same slot (Material): Boiled comes off into the inventory
    db.change_apparel_mod(&id, index, ModChange::Attach { mod_id: girded, for_id: Some(leg) }).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.apparel[index].mod_ids, vec![girded]);
    assert!(r.apparel_mods.iter().any(|m| m.mod_id == boiled && m.for_id == Some(leg) && m.quantity == 1));
    assert_eq!(details.worn_piece(&r.apparel[index]).unwrap().physical, plain.physical + 2);

    // a mod made for another piece does not go on this one
    assert!(db.attach_mod(ModKind::Apparel, &id, index, boiled, Some(leg + 1)).await.is_err());

    // duplicating keeps attached apparel mods
    let copy = db.duplicate_character(&id).await.unwrap();
    assert_eq!(db.load_character(&copy).await.unwrap().apparel[index].mod_ids, vec![girded]);

    // removing the piece puts its mod in the inventory
    db.remove_apparel(&id, index).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert!(r.apparel_mods.iter().any(|m| m.mod_id == girded && m.for_id == Some(leg) && m.quantity == 1));
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn fatigue_addictions_and_diseases_are_kept() {
    use fallout_core::{Need, Needs};
    let path = temp_copy("conditions");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let c = db.load_conditions().await.unwrap();
    let (id,): (String,) = sqlx::query_as("SELECT id FROM characters LIMIT 1").fetch_one(db.pool()).await.unwrap();

    // characters start sated, hydrated and rested
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.needs, Needs::default());
    let mut needs = r.needs;
    for _ in 0..3 {
        needs.step(Need::Hunger, 1);
    }
    needs.adjust_exposure(2);
    db.set_needs(&id, &needs).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.needs, needs);
    assert_eq!(r.needs.total_fatigue(), 3);

    // Berry Mentats and Mentats are one addiction; Ultra Jet can't be cured
    let mut ids = Vec::new();
    for name in ["Berry Mentats", "Mentats", "Ultra Jet"] {
        let (cid,): (i64,) = sqlx::query_as("SELECT id FROM consumables WHERE name = ?1 AND sourcebook_id = 1")
            .bind(name)
            .fetch_one(db.pool())
            .await
            .unwrap();
        ids.push(cid);
    }
    let (berry, mentats, ultra) = (ids[0], ids[1], ids[2]);
    assert_eq!(c.addiction_type_of(berry).unwrap().name, "Mentat Addiction");
    assert_eq!(c.addiction_of[&berry], c.addiction_of[&mentats]);
    assert!(c.addiction_type_of(ultra).unwrap().permanent);
    db.add_addiction(&id, berry).await.unwrap();
    db.add_addiction(&id, berry).await.unwrap(); // once only
    db.add_addiction(&id, mentats).await.unwrap();
    db.add_addiction(&id, ultra).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.addictions.len(), 3);
    assert_eq!(fallout_db::addictions_by_type(&c, &r.addictions).len(), 2);
    db.remove_addictions(&id, &[berry, mentats]).await.unwrap();
    assert_eq!(db.load_character(&id).await.unwrap().addictions, vec![ultra]);

    // custom addictive chems: ask the GM
    let (hydra,): (i64,) = sqlx::query_as("SELECT id FROM consumables WHERE name = 'Hydra'").fetch_one(db.pool()).await.unwrap();
    assert_eq!(c.addiction_type_of(hydra).unwrap().effect, "Ask the GM");

    // alcoholic drinks share Alcohol Addiction at a rating of 2
    let (beer, rating): (i64, i64) = sqlx::query_as("SELECT id, addiction FROM consumables WHERE name = 'Beer'")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(rating, 2);
    assert_eq!(c.addiction_type_of(beer).unwrap().name, "Alcohol Addiction");

    // diseases: the core table has 20, one per d20 result
    assert_eq!(c.core_diseases().len(), 20);
    db.add_disease(&id, c.diseases[2].id).await.unwrap();
    db.add_disease(&id, c.diseases[4].id).await.unwrap();
    db.add_disease(&id, c.diseases[4].id).await.unwrap(); // once only
    assert_eq!(db.load_character(&id).await.unwrap().diseases.len(), 2);
    db.remove_disease(&id, 0).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.diseases, vec![c.diseases[4].id]);

    // all of it survives duplicating
    let copy = db.duplicate_character(&id).await.unwrap();
    let d = db.load_character(&copy).await.unwrap();
    assert_eq!((d.needs, d.addictions.clone(), d.diseases.clone()), (r.needs, r.addictions.clone(), r.diseases.clone()));
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn power_armor_frames_and_legendary_effects() {
    use fallout_db::ModKind;
    let path = temp_copy("power_armor");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let details = db.load_item_details().await.unwrap();
    let piece = |name: &str| details.apparel.values().filter(|p| p.name == name).map(|p| p.id).min().unwrap();
    let (frame_id, torso, torso2, helm) = (piece("Power Armor Frame"), piece("T-45 Torso"), piece("T-60 Torso"), piece("T-45 Head"));
    assert!(details.frames.contains(&frame_id));
    let (id,): (String,) = sqlx::query_as("SELECT id FROM characters LIMIT 1").fetch_one(db.pool()).await.unwrap();
    let start = db.load_character(&id).await.unwrap().apparel.len();
    for a in [frame_id, torso, helm, torso2] {
        db.add_apparel(&id, a).await.unwrap();
    }
    let (frame, t45, head, t60) = (start, start + 1, start + 2, start + 3);

    db.attach_to_frame(&id, t45, frame, None).await.unwrap();
    db.attach_to_frame(&id, head, frame, None).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.apparel[t45].on_frame, Some(frame));
    assert_eq!(r.apparel[head].on_frame, Some(frame));

    // out of the armor: the pieces on the frame don't count
    let before = details.worn_set(&r.apparel);
    assert!(!before.iter().any(|p| p.id == torso || p.id == frame_id));
    // in it: only the frame's pieces count
    db.set_in_frame(&id, frame, true).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(details.frame_worn(&r.apparel), Some(frame));
    let worn: Vec<i64> = details.worn_set(&r.apparel).iter().map(|p| p.id).collect();
    assert_eq!(worn.len(), 2);
    assert!(worn.contains(&torso) && worn.contains(&helm));
    assert_eq!(details.piece_health(&r.apparel[t45]), 14);

    // damage and repair; a piece at 0 health is broken and stops counting
    db.set_apparel_damage(&id, t45, 5).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(details.piece_current_health(&r.apparel[t45]), 9);
    db.set_apparel_damage(&id, t45, 14).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert!(details.piece_broken(&r.apparel[t45]));
    assert!(!details.worn_set(&r.apparel).iter().any(|p| p.id == torso));
    db.set_apparel_damage(&id, t45, 0).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(details.piece_current_health(&r.apparel[t45]), 14);
    assert!(details.worn_set(&r.apparel).iter().any(|p| p.id == torso));
    db.set_apparel_damage(&id, head, 3).await.unwrap();

    // swapping the torso takes the old one off the frame
    db.attach_to_frame(&id, t60, frame, Some(t45)).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.apparel[t45].on_frame, None);
    assert_eq!(r.apparel[t60].on_frame, Some(frame));

    // duplicating keeps pieces on their frame
    let copy = db.duplicate_character(&id).await.unwrap();
    let c = db.load_character(&copy).await.unwrap();
    assert_eq!(c.apparel[t60].on_frame, Some(frame));
    assert!(c.apparel[frame].equipped);
    assert_eq!(c.apparel[head].health_lost, 3);

    // removing the frame leaves its pieces in the inventory
    db.remove_apparel(&id, frame).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert!(r.apparel.iter().all(|a| a.on_frame.is_none()));
    assert_eq!(r.apparel.len(), start + 3);

    // one legendary effect at a time
    let w = details.weapon_legendary[0].id;
    let w2 = details.weapon_legendary[1].id;
    db.set_legendary(ModKind::Weapon, &id, 0, Some(w)).await.unwrap();
    db.set_legendary(ModKind::Weapon, &id, 0, Some(w2)).await.unwrap();
    assert_eq!(db.load_character(&id).await.unwrap().weapons[0].legendary_id, Some(w2));
    let a = details.armor_legendary[0].id;
    db.set_legendary(ModKind::Apparel, &id, 0, Some(a)).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.apparel[0].legendary_id, Some(a));
    assert!(r.apparel[0].legendary);
    db.set_legendary(ModKind::Apparel, &id, 0, None).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!(r.apparel[0].legendary_id, None);
    assert!(!r.apparel[0].legendary);
    // the options fit the item: no Explosive on a melee weapon
    let knife = details.weapons.values().find(|x| x.name == "Combat Knife").unwrap().id;
    assert!(!details.legendary_options(true, knife).iter().any(|l| l.name == "Explosive"));
    assert!(details.legendary_options(true, knife).iter().any(|l| l.name == "Berserker’s"));
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn core_creatures_are_loaded_with_json_stat_blocks() {
    let path = temp_copy("creatures");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM npc_creatures WHERE sourcebook_id = 1")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert!(n >= 18, "core creatures: {n}");
    let (health, attacks, abilities): (i64, String, String) =
        sqlx::query_as("SELECT health, attacks, abilities FROM npc_creatures WHERE name = 'Deathclaw'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(health, 31);
    let attacks: serde_json::Value = serde_json::from_str(&attacks).unwrap();
    assert_eq!(attacks.as_array().unwrap().len(), 3);
    assert_eq!(attacks[2]["range"], "M");
    let abilities: serde_json::Value = serde_json::from_str(&abilities).unwrap();
    assert!(abilities.as_array().unwrap().iter().any(|a| a["name"] == "Big"));
    let (init,): (i64,) = sqlx::query_as("SELECT initiative FROM npc_creatures WHERE name = 'Stingwing'")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(init, 11);

    let (strength, melee, head, tags): (i64, i64, i64, String) = sqlx::query_as(
        "SELECT s.strength, k.meleeWeapons, n.head_phys_dr, n.tag_skills FROM npc_characters n
         JOIN npc_character_special s ON s.npc_character_id = n.id
         JOIN npc_character_skills k ON k.npc_character_id = n.id
         WHERE n.name = 'Super Mutant Brute'",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!((strength, melee, head), (9, 4, 4));
    assert_eq!(tags, r#"["Melee Weapons"]"#);
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM npc_characters WHERE sourcebook_id = 1")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert!(n >= 18, "core characters: {n}");
    let (lances,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM weapons WHERE name = 'Thermic Lance'")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(lances, 2);

    let (torso_rads, note): (i64, String) =
        sqlx::query_as("SELECT torso_rads_dr, special_note FROM npc_characters WHERE name = 'Paladin'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!((torso_rads, note.as_str()), (9, "STR 11 in power armor"));
}

#[tokio::test]
#[ignore]
async fn the_codex_lists_and_loads_every_npc() {
    use fallout_db::{dr_cell, NpcKind, NpcStats};
    let path = temp_copy("codex");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let list = db.list_npcs().await.unwrap();
    assert!(list.len() >= 271, "npcs: {}", list.len());
    let fanatic = list.iter().find(|s| s.name == "Children of Atom Fanatic (Shotgun)").unwrap();
    assert_eq!((fanatic.rank.as_str(), fanatic.sourcebook.as_str()), ("Minion Character", "Atom"));
    let vengeful = list.iter().find(|s| s.name == "Vengeful Mothman").unwrap();
    assert_eq!((vengeful.kind, vengeful.rank.as_str()), (NpcKind::Creature, "Major Character"));
    assert!(list.iter().any(|s| s.name == "Deacon" && s.sourcebook == "Settlers"));
    for s in &list {
        let block = db.npc_block(s).await.unwrap_or_else(|e| panic!("{}: {e}", s.name));
        // every NPC has attacks except the Bee Swarm (its stings are an ability) and Robert House
        assert!(!block.attacks.is_empty() || matches!(s.name.as_str(), "Bee Swarm" | "Robert House"), "{} has no attacks", s.name);
        assert!(block.health.is_some(), "{} has no HP", s.name);
    }
    let paladin = list.iter().find(|s| s.name == "Paladin").unwrap();
    assert_eq!((paladin.kind, paladin.rank.as_str(), paladin.sourcebook.as_str()), (NpcKind::Character, "Notable Character", "Core"));
    let block = db.npc_block(paladin).await.unwrap();
    assert_eq!(dr_cell(block.phys_dr, &block.phys_by_location), "9 (Torso); 7 (Head); 6 (Arms, Legs)");
    let NpcStats::Character { special, skills, melee_bonus, .. } = &block.stats else { panic!("not a character") };
    assert_eq!(special[0], 7);
    assert_eq!(*melee_bonus, Some(3));
    assert!(skills.contains(&("Unarmed".to_string(), 3, true)));
    let queen = list.iter().find(|s| s.name == "Mirelurk Queen").unwrap();
    let block = db.npc_block(queen).await.unwrap();
    assert_eq!(block.summary.rank, "Normal Creature");
    assert!(block.loot.iter().any(|n| n.name.as_deref() == Some("Scavenging")));
    assert_eq!(block.caps.as_deref(), Some("4d20"));
}

#[tokio::test]
#[ignore]
async fn every_npc_has_a_body() {
    use fallout_core::combat::HitTable;
    let path = temp_copy("bodies");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let mut by_table: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
    for s in db.list_npcs().await.unwrap() {
        let d = db.npc_draft(s.kind, &s.id).await.unwrap();
        let block = db.npc_block(&s).await.unwrap();
        assert_eq!(block.hits, d.hits(), "{}", s.name);
        if s.sourcebook_id == 2 {
            continue;
        }
        let stored = d.hit_table.as_deref().and_then(HitTable::named).unwrap_or_else(|| panic!("{}: {:?}", s.name, d.hit_table));
        by_table.entry(stored.name()).or_default().push(s.name.clone());
        // copies from before 8.8.1 don't say, and are guessed: only these differ
        if d.guessed_hits() != stored {
            let known = ["Snallygaster", "ED-E", "Liberator", "Ahab", "Eliza's Dragon", "Rudy", "Mr. Frothy", "Victor", "Yes Man"];
            assert!(known.contains(&s.name.as_str()), "{} is a {}, but guessed as {}", s.name, stored.name(), d.guessed_hits().name());
        }
    }
    for (table, names) in &by_table {
        if *table != "humanoid" {
            println!("{table}: {}", names.join(", "));
        }
    }
    println!("humanoid creatures: {}", by_table["humanoid"].len());
    assert_eq!(by_table.len(), HitTable::ALL.len(), "a table nobody uses");
    assert!(by_table["quadruped"].iter().any(|n| n == "Dogmeat"));
}

#[tokio::test]
#[ignore]
async fn every_npc_copies_into_a_custom_npc_and_back() {
    use fallout_db::{export_npcs, parse_npc_file, NpcKind};
    let path = temp_copy("npc_builder");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let list = db.list_npcs().await.unwrap();
    let before = list.len();
    let mut saved = Vec::new();
    for s in &list {
        let draft = db.npc_draft(s.kind, &s.id).await.unwrap_or_else(|e| panic!("{}: {e}", s.name));
        let _ = draft.limit_problems();
        assert!(!db.npc_is_custom(s.kind, &s.id).await.unwrap());
        let id = db.save_npc(&draft).await.unwrap_or_else(|e| panic!("save {}: {e}", s.name));
        let mut back = db.npc_draft(s.kind, &id).await.unwrap();
        assert!(db.npc_is_custom(s.kind, &id).await.unwrap());
        back.id = draft.id.clone();
        assert_eq!(back, draft, "{} changed in the copy", s.name);
        saved.push((s.kind, id));
    }
    assert_eq!(db.list_npcs().await.unwrap().len(), before * 2);
    // edit in place
    let (kind, id) = saved[0].clone();
    let mut d = db.npc_draft(kind, &id).await.unwrap();
    d.name = "Renamed".into();
    assert_eq!(db.save_npc(&d).await.unwrap(), id);
    assert_eq!(db.npc_draft(kind, &id).await.unwrap().name, "Renamed");
    // templates and promotions save and come back, for both kinds
    for (kind, id) in &saved {
        let mut d = db.npc_draft(*kind, id).await.unwrap();
        let t = if *kind == NpcKind::Creature { fallout_db::Template::Alpha } else { fallout_db::Template::Ghoul };
        if d.template_blocked(t).is_some() || d.promotion().is_err() {
            continue;
        }
        d.apply_template(t).unwrap();
        d.promote(Some(fallout_db::LegendaryAbility::Scarred)).unwrap();
        db.save_npc(&d).await.unwrap();
        let back = db.npc_draft(*kind, id).await.unwrap();
        assert_eq!(back, d);
        assert_eq!(back.templates, vec![t.id().to_string()]);
        if *kind == NpcKind::Character {
            break;
        }
    }
    // export, delete everything custom, import again
    let custom = db.custom_npc_drafts().await.unwrap();
    assert_eq!(custom.len(), before);
    let file = export_npcs(&custom);
    for (kind, id) in &saved {
        db.delete_custom_npc(*kind, id).await.unwrap();
    }
    assert_eq!(db.list_npcs().await.unwrap().len(), before);
    // book NPCs aren't deleted
    db.delete_custom_npc(list[0].kind, &list[0].id).await.unwrap();
    assert_eq!(db.list_npcs().await.unwrap().len(), before);
    let parsed = parse_npc_file(&file).unwrap();
    assert_eq!(db.import_npcs(&parsed).await.unwrap(), before);
    db.import_npcs(&parsed[..1]).await.unwrap();
    let names: Vec<String> = db.custom_npc_drafts().await.unwrap().into_iter().map(|d| d.name).collect();
    assert!(names.iter().any(|n| n.ends_with("(imported)")));
    assert!(db.ability_library().await.unwrap().iter().any(|a| a.name.as_deref() == Some("Big")));
    assert!(db.npc_families().await.unwrap().iter().any(|(f, _)| f == "Raiders"));
    let _ = NpcKind::Creature;
}

#[tokio::test]
#[ignore]
async fn party_npcs_companions_and_reputation() {
    use fallout_db::{NpcKind, NpcRole, PartyNpc, Reputation};
    let path = temp_copy("party_npcs");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    // a party with at least two characters
    let mut found = None;
    for p in db.load_parties().await.unwrap() {
        let members = db.party_members(&p.id).await.unwrap();
        if members.len() >= 2 {
            found = Some((p, members));
            break;
        }
    }
    let (party, members) = found.expect("a party with two characters");
    let perks = db.companion_perk_list().await.unwrap();
    assert_eq!(perks.len(), 17);
    let list = db.list_npcs().await.unwrap();
    let dog = list.iter().find(|n| n.kind == NpcKind::Creature).unwrap();
    let draft = db.npc_draft(dog.kind, &dog.id).await.unwrap();
    let owner = &members[0];
    let npc = PartyNpc::new(&party.id, draft.clone(), Some(dog.name.clone()), NpcRole::Companion, Some(owner.id.clone()));
    let (saved, _) = db.add_party_npc(npc).await.unwrap();
    assert!(saved.draft.level >= owner.level.min(saved.draft.level));
    // a second companion for the same character is refused
    let again = PartyNpc::new(&party.id, draft.clone(), None, NpcRole::Companion, Some(owner.id.clone()));
    assert!(db.add_party_npc(again).await.is_err());
    // an ally is fine, a recurring NPC needs no owner
    let ally = PartyNpc::new(&party.id, draft.clone(), None, NpcRole::Ally, Some(owner.id.clone()));
    let (ally, _) = db.add_party_npc(ally).await.unwrap();
    let other = PartyNpc::new(&party.id, draft.clone(), None, NpcRole::Npc, None);
    db.add_party_npc(other).await.unwrap();
    let all = db.party_npcs(&party.id).await.unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(all[0], saved);
    assert_eq!(db.npcs_owned_by(&owner.id).await.unwrap().len(), 2);
    db.swap_party_npcs(&all[0], &all[1]).await.unwrap();
    assert_eq!(db.party_npcs(&party.id).await.unwrap()[0].id, ally.id);
    // live state round trip
    let mut s = saved.clone();
    s.current_health = 0;
    s.injuries.push("Head".into());
    s.notes = "bit a mole rat".into();
    db.save_party_npc(&s).await.unwrap();
    assert_eq!(db.party_npc(&s.id).await.unwrap(), s);
    // reputation: party members only
    let rep = Reputation { character_id: members[1].id.clone(), rank: 4, negative: 1, notes: "saved her".into() };
    db.set_npc_reputation(&s.id, &rep).await.unwrap();
    assert_eq!(db.npc_reputation(&s.id).await.unwrap(), vec![rep.clone()]);
    let outsider = db.list_characters().await.unwrap().into_iter().find(|c| c.party_id != party.id);
    if let Some(o) = outsider {
        let bad = Reputation { character_id: o.id, ..rep.clone() };
        assert!(db.set_npc_reputation(&s.id, &bad).await.is_err());
    }
    db.remove_party_npc(&s.id).await.unwrap();
    assert_eq!(db.party_npcs(&party.id).await.unwrap().len(), 2);
    assert!(db.npc_reputation(&s.id).await.unwrap().is_empty());
    // automatron parts and robot plating
    let parts = db.robot_parts().await.unwrap();
    assert_eq!(parts.len(), 28);
    assert_eq!(parts.iter().filter(|p| p.slot == "torso").count(), 5);
    let plating = db.robot_plating().await.unwrap();
    assert_eq!(plating.len(), 18);
    for tier in ["Robot", "Sturdy", "Heavy"] {
        for loc in ["Torso", "Head", "Left Arm", "Right Arm", "Left Leg", "Right Leg"] {
            assert!(plating.iter().any(|p| p.tier == tier && p.location == loc), "{tier} {loc}");
        }
    }
}

#[tokio::test]
#[ignore]
async fn encounters_combatants_and_ranges() {
    use fallout_core::combat::RangeBand;
    use fallout_db::{turn_order, Combatant, RangeMode, Source};
    let path = temp_copy("encounters");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let party = db.load_parties().await.unwrap().into_iter().find(|p| p.id != fallout_db::NIL_ID).unwrap();
    let members = db.party_members(&party.id).await.unwrap();
    assert!(db.create_encounter(&party.id, "  ").await.is_err());
    let mut enc = db.create_encounter(&party.id, "ambush").await.unwrap();
    assert_eq!(db.encounters(&party.id).await.unwrap().len(), 1);
    // a character and two raiders
    let c = Combatant::for_character(&enc.id, &members[0].id, &members[0].name, 9);
    db.save_combatant(&c).await.unwrap();
    let npc = db.list_npcs().await.unwrap().into_iter().find(|n| n.name.contains("Raider")).unwrap();
    let draft = db.npc_draft(npc.kind, &npc.id).await.unwrap();
    let r1 = Combatant::for_npc(&enc.id, draft.clone(), "Raider 1");
    let r2 = Combatant::for_npc(&enc.id, draft, "Raider 2");
    db.save_combatant(&r1).await.unwrap();
    db.save_combatant(&r2).await.unwrap();
    let mut list = db.combatants(&enc.id).await.unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(list[1].name, r1.name);
    assert_eq!(list[1].draft, r1.draft);
    assert_eq!(list[1].sort, 1);
    // live state round trip
    list[2].current_health = 1;
    list[2].injuries.push("Head".into());
    list[2].dying = true;
    db.save_combatant(&list[2]).await.unwrap();
    assert_eq!(db.combatants(&enc.id).await.unwrap()[2], list[2]);
    assert_eq!(turn_order(&list).len(), 3);
    // zones and pairs
    let z1 = db.add_zone(&enc.id, "bridge").await.unwrap();
    let z2 = db.add_zone(&enc.id, "ridge").await.unwrap();
    db.set_zone_distance(&enc.id, &z2.id, &z1.id, 2).await.unwrap();
    list[0].zone = Some(z1.id.clone());
    list[1].zone = Some(z2.id.clone());
    db.save_combatant(&list[0]).await.unwrap();
    db.save_combatant(&list[1]).await.unwrap();
    db.set_pair_range(&enc.id, &list[1].id, &list[0].id, RangeBand::Extreme).await.unwrap();
    let ranges = db.ranges(&enc.id).await.unwrap();
    let list = db.combatants(&enc.id).await.unwrap();
    assert_eq!(ranges.between(RangeMode::Zones, &list[0], &list[1]), Some(RangeBand::Long));
    assert_eq!(ranges.between(RangeMode::Pairs, &list[0], &list[1]), Some(RangeBand::Extreme));
    db.remove_zone(&z1.id).await.unwrap();
    assert!(db.combatants(&enc.id).await.unwrap()[0].zone.is_none());
    // the encounter's state
    enc.round = 2;
    enc.current = Some(list[1].id.clone());
    enc.range_mode = RangeMode::Pairs;
    db.save_encounter(&enc).await.unwrap();
    assert_eq!(db.encounter(&enc.id).await.unwrap(), enc);
    db.remove_combatant(&enc, &list[1].id).await.unwrap();
    assert!(db.ranges(&enc.id).await.unwrap().pairs.is_empty());
    // a group carries on when its leader is gone (6.2.0)
    let of = |list: &[Combatant], id: &str| fallout_db::group_of(list, id);
    let mut made = Vec::new();
    for k in 0..3 {
        let mut n = Combatant::for_npc(&enc.id, r1.draft.clone().unwrap(), &format!("Gang {k}"));
        if let Some(first) = made.first() {
            (n.follows, n.grouped) = (Some(String::clone(first)), true);
        }
        n.searched = k == 1;
        n.rewarded = k == 2;
        db.save_combatant(&n).await.unwrap();
        made.push(n.id);
    }
    let list = db.combatants(&enc.id).await.unwrap();
    assert_eq!(of(&list, &made[2]), made);
    assert_eq!(of(&list, &list[0].id).len(), 1);
    assert_eq!(list.iter().filter(|c| c.searched || c.rewarded).count(), 2);
    enc.current = Some(made[0].clone());
    enc.haul = serde_json::json!([{"table": "Gang 0", "steps": [], "items": []}]);
    db.save_encounter(&enc).await.unwrap();
    db.remove_combatant(&enc, &made[0]).await.unwrap();
    let list = db.combatants(&enc.id).await.unwrap();
    assert_eq!(of(&list, &made[2]), made[1..]);
    let after = db.encounter(&enc.id).await.unwrap();
    assert_eq!((after.current.as_ref(), after.haul), (Some(&made[1]), enc.haul.clone()));
    // character injuries
    let mut inj = [0i64; fallout_core::INJURY_SLOTS];
    inj[3] = 2;
    db.set_injuries(&members[0].id, &inj).await.unwrap();
    assert_eq!(db.load_character(&members[0].id).await.unwrap().injuries, inj);
    assert!(matches!(db.combatants(&enc.id).await.unwrap()[0].source, Source::Character(_)));
    db.delete_encounter(&enc.id).await.unwrap();
    assert!(db.encounters(&party.id).await.unwrap().is_empty());
}

#[tokio::test]
#[ignore]
async fn extended_tests_and_variable_initiative() {
    use fallout_db::{Attempt, Combatant, ExtendedTest};
    let path = temp_copy("extended");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let party = db.load_parties().await.unwrap().into_iter().find(|p| p.id != fallout_db::NIL_ID).unwrap();
    let members = db.party_members(&party.id).await.unwrap();
    let mut t = ExtendedTest::example(&party.id);
    t.participants = vec![members[0].id.clone()];
    let mut t = db.create_extended_test(&t).await.unwrap();
    assert_eq!(t.skills.len(), 3);
    assert_eq!((t.effort, t.required, t.resistance), (20, 4, 2));
    assert_eq!(t.participants, vec![members[0].id.clone()]);
    let (damage, b) = t.resolve(true, 8, 10);
    assert_eq!((damage, b), (6, 1));
    let a = Attempt {
        id: 0,
        character_id: Some(members[0].id.clone()),
        who: members[0].name.clone(),
        test: "PER + Survival".into(),
        success: true,
        dice: 5,
        rolled: 8,
        damage,
        breakthroughs: b,
        effort_left: t.effort_left,
        ap_spent: 1,
        minutes: 10,
        note: String::new(),
        created: String::new(),
    };
    db.record_attempt(&t, &a).await.unwrap();
    assert_eq!(db.extended_test(t.id).await.unwrap(), t);
    let log = db.test_attempts(t.id).await.unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!((log[0].damage, log[0].effort_left, log[0].breakthroughs), (6, 14, 1));
    assert_eq!(db.extended_tests(&party.id).await.unwrap().len(), 1);
    db.delete_extended_test(t.id).await.unwrap();
    assert!(db.extended_tests(&party.id).await.unwrap().is_empty());

    // variable initiative saves on the encounter and the combatant
    let mut enc = db.create_encounter(&party.id, "ambush").await.unwrap();
    enc.variable_initiative = true;
    enc.advantage = Some("enemies".into());
    db.save_encounter(&enc).await.unwrap();
    assert_eq!(db.encounter(&enc.id).await.unwrap(), enc);
    let mut c = Combatant::for_character(&enc.id, &members[0].id, &members[0].name, 9);
    c.roll = Some(7);
    db.save_combatant(&c).await.unwrap();
    assert_eq!(db.combatants(&enc.id).await.unwrap()[0].roll, Some(7));
}

#[tokio::test]
#[ignore]
async fn characters_replace_in_place_and_sync_round_trip() {
    use fallout_db::{fingerprint, record_from_sync, sync_text, RemoteLink, NIL_ID};
    let path = temp_copy("sync");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let list = db.list_characters().await.unwrap();
    for c in &list {
        let r = db.load_character(&c.id).await.unwrap();
        let fp = fingerprint(&r);
        // the same record written back: nothing changes
        db.replace_character(&r).await.unwrap();
        let back = db.load_character(&c.id).await.unwrap();
        assert_eq!(back, r, "{} changed when replaced", c.name);
        assert_eq!(fingerprint(&back), fp);
        // through the sync text (as the network carries it)
        let text = sync_text(&r);
        let copy = record_from_sync(&text, &r.id, &r.player_id, &r.party_id).unwrap();
        assert_eq!(fingerprint(&copy), fp, "{} differs after the sync text", c.name);
    }
    // a change comes through, and what refers to the character survives
    let party = db.load_parties().await.unwrap().into_iter().find(|p| p.id != NIL_ID).unwrap();
    let members = db.party_members(&party.id).await.unwrap();
    let enc = db.create_encounter(&party.id, "test").await.unwrap();
    let c = fallout_db::Combatant::for_character(&enc.id, &members[0].id, &members[0].name, 5);
    db.save_combatant(&c).await.unwrap();
    let mut r = db.load_character(&members[0].id).await.unwrap();
    r.notes = "changed on the client".into();
    r.xp += 100;
    if let Some(w) = r.weapons.first().cloned() {
        r.weapons.push(w);
    }
    db.replace_character(&r).await.unwrap();
    assert_eq!(db.load_character(&r.id).await.unwrap(), r);
    assert_eq!(db.combatants(&enc.id).await.unwrap().len(), 1);
    // a brand new character arrives with its own id
    let mut fresh = record_from_sync(&sync_text(&r), "11111111-2222-4333-8444-555555555555", NIL_ID, NIL_ID).unwrap();
    fresh.name = "Arrived".into();
    db.replace_character(&fresh).await.unwrap();
    assert_eq!(db.load_character(&fresh.id).await.unwrap().name, "Arrived");
    // links and local owners
    let (player, party_id) = db.local_owner("Remote Player", "Wasteland Wanderers (hosted)").await.unwrap();
    assert_eq!(db.local_owner("remote player", "wasteland wanderers (hosted)").await.unwrap(), (player.clone(), party_id.clone()));
    let link = RemoteLink {
        character_id: fresh.id.clone(),
        host: "gm-pc".into(),
        remote_party_id: party.id.clone(),
        remote_party: party.name.clone(),
        remote_player_id: "p".into(),
        remote_rev: "abc".into(),
        synced_hash: fingerprint(&fresh),
        offer_pending: false,
    };
    db.save_remote_link(&link).await.unwrap();
    assert_eq!(db.remote_link(&fresh.id).await.unwrap(), Some(link));
    db.delete_character(&fresh.id).await.unwrap();
    assert!(db.remote_links().await.unwrap().is_empty());
}

/// Every publication teaches a perk, and what's read goes along everywhere a
/// character goes.
#[tokio::test]
#[ignore]
async fn publications_teach_and_are_remembered() {
    let path = temp_copy("publications");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let (perks, consumables) = (db.load_perks().await.unwrap(), db.load_consumables().await.unwrap());
    let kinds: Vec<(i64, i64)> = sqlx::query_as("SELECT id, sourcebook_id FROM consumables WHERE type = 5").fetch_all(db.pool()).await.unwrap();
    for (id, book) in kinds.iter().filter(|(_, book)| [1, 4].contains(book)) {
        let c = &consumables[id];
        let perk = perks.iter().find(|p| Some(p.id) == c.teaches).unwrap_or_else(|| panic!("{} teaches nothing", c.name));
        assert!(!perk.description.is_empty() && if *book == 1 { perk.from_magazine() && perk.name == c.name } else { perk.needs_book() && c.effects == [perk.name.clone()] }, "{}", c.name);
    }
    assert_eq!(perks.iter().filter(|p| p.from_magazine()).count(), 95);
    // each has its page, and the NPC editor isn't flooded
    let paged: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM page_refs r JOIN perks p ON p.id = r.item_id WHERE r.kind = 'perks' AND p.reqs LIKE '%Magazine%'").fetch_one(db.pool()).await.unwrap();
    assert_eq!((paged, db.perk_library().await.unwrap().len()), (95, perks.len() - 95));
    // the numbers the app works out are the right perks
    use fallout_core::ids::perk;
    for (id, name) in [
        (perk::MAD_RUSSIANS_REVENGE, "Mad Russian"),
        (perk::STARLET_SNIPER, "Starlet Sniper"),
        (perk::GIANT_INSECTS_INVADE, "Giant Insects"),
        (perk::DEADLY_LASERS, "Deadly Lasers"),
        (perk::SCIENCE_GONE_MAD, "Science Gone Mad"),
        (perk::LIFE_LONG_BEST_FRIENDS, "Life Long Best"),
        (perk::NUKE_THE_MAN, "Nuke-the-Man"),
        (perk::ADVICE_FROM_MARRIED_MEN, "Married Men"),
    ] {
        assert!(perks.iter().any(|p| p.id == id && p.name.contains(name)), "{name}");
    }

    let mut r = fallout_core::CharacterRecord::new(fallout_db::new_id(), fallout_db::NIL_ID.into(), fallout_db::NIL_ID.into(), 1);
    (r.name, r.reading) = ("Reader".into(), vec![(188, 1), (226, 1)]);
    db.insert_character(&r).await.unwrap();
    let copy = db.duplicate_character(&r.id).await.unwrap();
    assert_eq!(db.load_character(&copy).await.unwrap().reading, r.reading);
    let text = fallout_db::sync_text(&db.load_character(&r.id).await.unwrap());
    db.set_read(&r.id, 226, Some(4)).await.unwrap();
    db.set_read(&r.id, 188, None).await.unwrap();
    assert_eq!(db.load_character(&r.id).await.unwrap().reading, [(226, 4)]);
    assert!(text.contains("reading"));
    // an unknown one, of a newer version, is left out
    r.reading.push((99_999, 1));
    db.replace_character(&r).await.unwrap();
    assert_eq!(db.load_character(&r.id).await.unwrap().reading, [(188, 1), (226, 1)]);
    db.pool().close().await;
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn house_rules_and_extra_rules() {
    use fallout_db::HouseRule;
    let path = temp_copy("house_rules");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    assert!(db.house_rules().await.unwrap().is_empty());
    let mut rule = HouseRule {
        section: "luck".into(),
        about: Some("luck_reroll".into()),
        title: "Kinder re-rolls".into(),
        text: "Keep the better die.".into(),
        ..Default::default()
    };
    rule.id = db.save_house_rule(&rule).await.unwrap();
    rule.text = "Keep either die.".into();
    db.save_house_rule(&rule).await.unwrap();
    assert_eq!(db.house_rules().await.unwrap(), vec![rule.clone()]);
    db.delete_house_rule(rule.id).await.unwrap();
    assert!(db.house_rules().await.unwrap().is_empty());

    let extra = db.extra_rules().await.unwrap();
    // the supplements' are there, the core book's are not repeated
    assert!(extra.iter().any(|r| r.name == "Surge" && !r.effect));
    assert!(extra.iter().any(|r| r.name == "Arc" && r.effect));
    for core in ["Accurate", "Two-Handed", "Piercing X", "Vicious", "Stun"] {
        assert!(!extra.iter().any(|r| r.name == core), "{core}");
    }
}

#[tokio::test]
#[ignore]
async fn every_page_belongs_to_an_entry() {
    let path = temp_copy("page_refs");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let refs = db.load_page_refs().await.unwrap();
    assert!(refs.len() > 1700);
    let books: Vec<i64> = db.load_sourcebooks().await.unwrap().iter().map(|b| b.id).collect();
    assert!(refs.values().all(|(b, p)| books.contains(b) && (1..=436).contains(p)));

    let details = db.load_item_details().await.unwrap();
    let page = |kind: &str, id: String| refs.get(&(kind.to_string(), id)).copied();
    let weapon = |name: &str| details.weapons.values().find(|w| w.name == name).unwrap().id.to_string();
    assert_eq!(page("weapons", weapon("10mm Pistol")), Some((1, 96)));
    assert!(refs.keys().filter(|(k, _)| k == "weapons").all(|(_, id)| details.weapons.contains_key(&id.parse().unwrap())));
    for (kind, id) in refs.keys().filter(|(k, _)| k.starts_with("npc_")) {
        assert!(db.list_npcs().await.unwrap().iter().any(|n| n.id == *id), "{kind} {id}");
    }
    let perks = db.load_perks().await.unwrap();
    assert!(perks.iter().filter(|p| p.sourcebook_id != 2).all(|p| page("perks", p.id.to_string()).map(|x| x.0) == Some(p.sourcebook_id)));
    // the supplements' qualities know theirs
    assert!(db.extra_rules().await.unwrap().iter().any(|e| e.name == "Arc" && e.page == Some((3, 88))));
}

#[tokio::test]
#[ignore]
async fn loot_tables_are_whole() {
    use fallout_core::loot::chance;
    let path = temp_copy("loot");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let tables = db.loot_tables().await.unwrap();
    let names = db.load_item_names().await.unwrap();
    assert_eq!(tables.len(), 59);
    for t in &tables {
        assert!(!t.rows.is_empty(), "{}", t.id);
        // every result once
        let mut lows: Vec<(u32, u32)> = t.rows.iter().map(|r| (r.low, r.high)).collect();
        lows.dedup();
        if t.d20s > 0 {
            let total: f64 = lows.iter().map(|(l, h)| chance(t.d20s, *l, *h)).sum();
            assert!((total - 1.0).abs() < 1e-9, "{} adds up to {total}", t.id);
        }
        for r in &t.rows {
            let known = |m: &std::collections::HashMap<i64, String>| r.item.is_some_and(|i| m.contains_key(&i));
            let ok = match r.kind.as_str() {
                "consumables" => known(&names.consumables),
                "ammo" => known(&names.ammo),
                "gear" => known(&names.gear),
                "weapons" => known(&names.weapons) && r.mods.iter().all(|m| names.weapon_mods.contains_key(m)),
                "apparel" => known(&names.apparel),
                "robot_modules" => known(&names.robot_modules),
                "weapon_legendary" | "armor_legendary" => r.item.is_some(),
                "caps" | "prewar" => fallout_core::parse_quantity(&r.quantity).is_some(),
                "table" => r.target.as_ref().is_some_and(|x| tables.iter().any(|t| t.id == *x)),
                _ => !r.label.is_empty(),
            };
            assert!(ok, "{} {}: {r:?}", t.id, r.low);
            assert!(r.quantity.is_empty() || fallout_core::parse_quantity(&r.quantity).is_some(), "{} {}", t.id, r.quantity);
        }
    }
    // the rows that used to be wrong
    let all = db.load_loot_tables().await.unwrap();
    let name = |table: &str, roll: u32| {
        let r = all.tables[table].at(roll).next().unwrap();
        match r.kind.as_str() {
            "weapons" => names.weapons[&r.item.unwrap()].clone(),
            "consumables" => names.consumables[&r.item.unwrap()].clone(),
            _ => r.label.clone(),
        }
    };
    assert_eq!(name("core_melee", 3), "Shishkebab");
    assert_eq!(name("core_thrown", 2), "Nuka Grenade");
    assert_eq!(name("core_food", 14), "Squirrel Bits");
    assert_eq!(name("core_foraging", 20), "Bloodleaf");
    assert_eq!(name("core_beverages", 15), "Blood Pack");
    let mut rng = fallout_core::Rng::new(4);
    for id in all.tables.keys().filter(|k| *k != "core_junk") {
        for _ in 0..30 {
            assert!(!all.roll_on(id, &mut rng).found.is_empty(), "{id}");
        }
    }
}

#[tokio::test]
#[ignore]
async fn loot_is_added_to_what_they_have() {
    use fallout_db::{Gift, StackKind};
    let path = temp_copy("gifts");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let id = db.list_characters().await.unwrap()[0].id.clone();
    let before = db.load_character(&id).await.unwrap();
    let names = db.load_item_names().await.unwrap();
    let find = |m: &std::collections::HashMap<i64, String>, n: &str| *m.iter().filter(|(_, x)| *x == n).map(|(i, _)| i).min().unwrap();
    let (jet, ammo, knives) = (find(&names.consumables, "Jet"), find(&names.ammo, "10mm"), find(&names.weapons, "Throwing Knives"));
    let gifts = [
        Gift::Stack(StackKind::Consumable, jet, 2),
        Gift::Stack(StackKind::Consumable, jet, 1),
        Gift::Stack(StackKind::Ammo, ammo, 7),
        Gift::Weapon { id: 18, mods: vec![18, 48] },
        Gift::WeaponOnce(knives),
        Gift::WeaponOnce(knives),
        Gift::Caps(30),
        Gift::Junk(1, 4),
        Gift::Misc("Duct tape".into()),
    ];
    db.give(&id, &gifts).await.unwrap();
    let after = db.load_character(&id).await.unwrap();
    let count = |list: &[(i64, u32)], id: i64| list.iter().filter(|(i, _)| *i == id).map(|(_, q)| *q).sum::<u32>();
    assert_eq!(count(&after.consumables, jet), count(&before.consumables, jet) + 3);
    assert_eq!(count(&after.ammo, ammo), count(&before.ammo, ammo) + 7);
    let rifle = after.weapons.iter().rev().find(|w| w.weapon_id == 18).unwrap();
    assert_eq!(rifle.mod_ids, vec![18, 48]);
    assert_eq!(after.weapons.iter().filter(|w| w.weapon_id == knives).count(), 1.max(before.weapons.iter().filter(|w| w.weapon_id == knives).count()));
    assert_eq!(after.caps, before.caps + 30);
    assert_eq!(after.junk[1], before.junk[1] + 4);
    assert_eq!(after.misc.last().unwrap(), "Duct tape");
    // one bad gift and nothing is given
    assert!(db.give(&id, &[Gift::Caps(5), Gift::Junk(9, 1)]).await.is_err());
    assert_eq!(db.load_character(&id).await.unwrap().caps, before.caps + 30);
    assert!(db.give("nobody", &[Gift::Caps(5)]).await.is_err());
}

#[tokio::test]
#[ignore]
async fn crafting_uses_ingredients_and_adds_the_result() {
    use fallout_core::crafting::{have, Ingredient, Knows, Need};
    use fallout_db::{Gift, ModKind};
    let path = temp_copy("crafting");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let recipes = db.load_recipes().await.unwrap();
    let details = db.load_item_details().await.unwrap();
    let names = db.load_item_names().await.unwrap();
    assert!(recipes.iter().filter(|r| r.id > 0).count() == 623);
    assert!(recipes.iter().any(|r| r.id < 0 && r.name == ".38"));
    assert!(!recipes.iter().any(|r| r.id < 0 && (r.name == "Frag Grenade" || r.name == "Berserk")));
    for r in recipes.iter().filter(|r| r.id > 0) {
        // what it makes exists, and a mod goes on something
        let there = match r.kind.as_str() {
            "weapon_mods" => details.weapon_mod_slots.values().flatten().any(|s| s.mods.contains(&r.item)),
            "apparel_mods" => details.apparel_mod_slots.values().flatten().any(|s| s.mods.contains(&r.item)),
            "consumables" => names.consumables.contains_key(&r.item),
            "ammo" => names.ammo.contains_key(&r.item),
            "weapons" => names.weapons.contains_key(&r.item),
            "apparel" => names.apparel.contains_key(&r.item),
            "robot_modules" => names.robot_modules.contains_key(&r.item),
            "robot_parts" => true,
            other => panic!("{other}"),
        };
        assert!(there, "{} makes nothing", r.name);
        assert!(r.source.is_some(), "{}", r.name);
        // uncommon recipes are the ones perks teach
        assert!(!r.needs(false, false).is_empty());
    }
    let id = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted).unwrap().id;
    let find = |name: &str| recipes.iter().find(|r| r.name == name).unwrap();
    let stimpak = find("Stimpak");
    let gain: Vec<Gift> = stimpak
        .needs(false, false)
        .iter()
        .map(|i| match &i.need {
            Need::Material(s) => Gift::Junk(*s, i.quantity + 1),
            Need::Specific(m) => Gift::Material(*m, i.quantity + 1),
            Need::Consumable(c) => Gift::Stack(fallout_db::StackKind::Consumable, *c, i.quantity),
            Need::Ammo(a) => Gift::Stack(fallout_db::StackKind::Ammo, *a, i.quantity),
            Need::Gear(g) => Gift::Stack(fallout_db::StackKind::Gear, *g, i.quantity),
            Need::Named(n) => Gift::Misc(format!("{n} x{}", i.quantity)),
        })
        .collect();
    let made = [Gift::Stack(fallout_db::StackKind::Consumable, stimpak.item, 1)];
    let start = db.load_character(&id).await.unwrap();
    // nothing is taken when something is missing
    assert!(db.craft(&id, &stimpak.needs(false, false), &made).await.is_err());
    assert_eq!(db.load_character(&id).await.unwrap(), start);
    db.give(&id, &gain).await.unwrap();
    let before = db.load_character(&id).await.unwrap();
    db.craft(&id, &stimpak.needs(false, false), &made).await.unwrap();
    let after = db.load_character(&id).await.unwrap();
    for i in stimpak.needs(false, false) {
        assert_eq!(have(&after, &i.need) + i.quantity, have(&before, &i.need), "{i:?}");
    }
    let count = |r: &fallout_core::CharacterRecord| have(r, &Need::Consumable(stimpak.item));
    assert_eq!(count(&after), count(&before) + 1);
    // a mod is carried for the item it was made for
    let (weapon, slots) = details.weapon_mod_slots.iter().next().unwrap();
    let m = slots[0].mods[0];
    db.craft(&id, &[Ingredient { need: Need::Material(0), quantity: 1 }], &[Gift::Mod { kind: ModKind::Weapon, id: m, for_item: *weapon }])
        .await
        .unwrap();
    let last = db.load_character(&id).await.unwrap();
    assert!(last.weapon_mods.iter().any(|x| x.mod_id == m && x.for_id == Some(*weapon)));
    // found recipes are part of the character
    let rare = find("Dirty Wastelander");
    assert_eq!(rare.knows(&last), Knows::NotFound);
    db.set_recipe_found(&id, rare.id, true).await.unwrap();
    let found = db.load_character(&id).await.unwrap();
    assert_eq!(rare.knows(&found), Knows::Yes);
    db.replace_character(&found).await.unwrap();
    assert_eq!(db.load_character(&id).await.unwrap().recipes, [rare.id]);
}

#[tokio::test]
#[ignore]
async fn stores_are_rolled_and_saved() {
    use fallout_core::store::{roll_stock, Source, Stock, StoreKind, StoreSize};
    use fallout_db::Store;
    let path = temp_copy("stores");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let goods = db.load_goods().await.unwrap();
    let tables = db.load_loot_tables().await.unwrap();
    let books = [1, 3, 4, 5, 6, 7];
    let mut rng = fallout_core::Rng::new(11);
    // the book's prices
    let priced = |kind: &str, name: &str| goods.list.iter().find(|g| g.kind == kind && g.name == name).map(|g| (g.cost, g.rarity)).unwrap();
    assert_eq!(priced("weapons", "Assault Rifle"), (144, Some(2)));
    assert_eq!(priced("ammo", "Plasma Grenade"), (135, Some(3)));
    assert_eq!(priced("apparel", "Combat, Heavy Left Arm"), (145, Some(4)));
    assert_eq!(priced("consumables", "Backwoodsman - Homesteading Horror"), (100, Some(3)));
    // every sort and size of store finds something to sell
    for kind in StoreKind::ALL {
        for size in StoreSize::ALL {
            let limit = size.max_rarity(kind);
            for source in [Source::LootTables, Source::Anything] {
                let stock = roll_stock(kind, limit, size.lines(), source, &goods, &tables, &books, &mut rng);
                assert!(stock.len() >= 3, "{kind:?} {size:?} {source:?}: {}", stock.len());
                for s in &stock {
                    let g = goods.of(s).unwrap();
                    assert!(g.rarity.unwrap() <= limit && kind.sells(g) && goods.price(s, 100) > 0 && s.quantity > 0, "{s:?}");
                }
            }
        }
    }
    let party = db.load_parties().await.unwrap()[0].id.clone();
    let mut store = Store::new(&party, "Test Trader", StoreKind::General, StoreSize::Shop);
    store.stock = roll_stock(store.kind, 2, 10, Source::LootTables, &goods, &tables, &books, &mut rng);
    store.stock.push(Stock { kind: "text".into(), label: "a map".into(), quantity: 1, price: Some(25), ..Default::default() });
    store.stock.push(Stock { kind: "weapon_mods".into(), item: Some(1), for_item: Some(12), quantity: 2, ..Default::default() });
    store.rev = db.save_store(&store).await.unwrap();
    assert_eq!(db.stores(&party).await.unwrap(), [store.clone()]);
    store.stock.remove(0);
    store.keeper = "Percy".into();
    let old = store.clone();
    store.rev = db.save_store(&store).await.unwrap();
    assert_eq!(db.stores(&party).await.unwrap(), [store.clone()]);
    // one that was read before the last change isn't saved over it
    assert!(matches!(db.save_store(&old).await, Err(fallout_db::DbError::Conflict)));
    assert_eq!(db.stores(&party).await.unwrap(), [store.clone()]);
    // tied to an npc
    let codex = db.list_npcs().await.unwrap();
    let trader = codex.iter().find(|n| n.name == "Trader / Caravan Merchant").unwrap();
    store.keeper_npc = Some(fallout_db::keeper_ref(trader.kind, &trader.id));
    store.rev = db.save_store(&store).await.unwrap();
    assert_eq!(db.stores(&party).await.unwrap(), [store.clone()]);
    let d = db.store_keeper(&store).await.unwrap().unwrap();
    assert!(d.name == trader.name && d.haggling().2);
    println!("{:?}", d.haggling());
    for gone in ["party:nobody", "creature:999999", "character:nobody"] {
        store.keeper_npc = Some(gone.into());
        assert_eq!(db.store_keeper(&store).await.unwrap(), None, "{gone}");
    }
    store.keeper_npc = None;
    store.rev = db.save_store(&store).await.unwrap();
    let mut copy = store.copy();
    copy.rev = db.save_store(&copy).await.unwrap();
    db.delete_store(&store.id).await.unwrap();
    assert_eq!(db.stores(&party).await.unwrap(), [copy]);
}

#[tokio::test]
#[ignore]
async fn trades_move_goods_and_caps() {
    use fallout_core::store::{Stock, StoreKind, StoreSize};
    use fallout_core::trade::sellables;
    use fallout_db::{Deal, Gift, ModKind, StackKind, Store};
    let path = temp_copy("trade");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let goods = db.load_goods().await.unwrap();
    let who = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted).unwrap();
    let id = who.id.as_str();
    let item = |kind: &str, name: &str| goods.list.iter().find(|g| g.kind == kind && g.name == name && g.book != Some(2)).unwrap().id;
    let (gun, grenade, stimpak) = (item("weapons", "Pipe Gun"), item("weapons", "Frag Grenade"), item("consumables", "Stimpak"));
    let armor = item("apparel", "Leather Torso");
    let armor_mod = db.load_item_details().await.unwrap().apparel_mod_slots[&armor][0].mods[0];
    let line = |kind: &str, item: i64, quantity: u32| Stock { kind: kind.into(), item: Some(item), quantity, ..Default::default() };
    let mut store = Store::new(&who.party_id, "Trade Test", StoreKind::General, StoreSize::Shop);
    store.caps = 100;
    store.stock = vec![
        Stock { mods: vec![5], ..line("weapons", gun, 2) },
        line("weapons", grenade, 3),
        line("consumables", stimpak, 4),
        Stock { for_item: Some(gun), ..line("weapon_mods", 1, 1) },
        line("materials", 0, 9),
        Stock { kind: "text".into(), label: "a map".into(), price: Some(5), quantity: 1, ..Default::default() },
    ];
    db.save_store(&store).await.unwrap();
    db.give(
        id,
        &[Gift::Caps(500), Gift::Weapon { id: gun, mods: vec![] }, Gift::ModdedApparel { id: armor, mods: vec![armor_mod] }, Gift::Stack(StackKind::Ammo, 1, 10)],
    )
    .await
    .unwrap();
    let before = db.load_character(id).await.unwrap();
    let had = sellables(&before, &goods);
    let key = |s: &Stock| s.key();
    let find = |kind: &str, item: i64, mods: usize| had.iter().find(|s| s.kind == kind && s.item == Some(item) && s.mods.len() == mods).unwrap();
    let deal = Deal {
        store_id: store.id.clone(),
        character_id: id.into(),
        buy: store.stock.iter().map(|s| (key(s), if s.kind == "materials" { 4 } else { 1 })).collect(),
        sell: vec![(key(find("weapons", gun, 0)), 1), (key(find("apparel", armor, 1)), 1), (key(find("ammo", 1, 0)), 6)],
        caps: 120,
    };
    // refused trades change nothing
    for bad in [
        Deal { caps: before.caps + 1, ..deal.clone() },
        Deal { caps: -101, ..deal.clone() },
        Deal { buy: vec![(key(&store.stock[0]), 3)], ..deal.clone() },
        Deal { sell: vec![(key(find("ammo", 1, 0)), 9999)], ..deal.clone() },
        Deal { sell: vec![("nothing".into(), 1)], ..deal.clone() },
    ] {
        assert!(db.trade(&bad, &goods).await.is_err(), "{bad:?}");
        assert_eq!(db.load_character(id).await.unwrap(), before);
    }
    db.trade(&deal, &goods).await.unwrap();
    let after = db.load_character(id).await.unwrap();
    assert_eq!(after.caps, before.caps - 120);
    let guns = |r: &fallout_core::CharacterRecord, mods: &[i64]| r.weapons.iter().filter(|w| w.weapon_id == gun && w.mod_ids == mods).count();
    assert_eq!((guns(&after, &[5]), guns(&after, &[])), (guns(&before, &[5]) + 1, guns(&before, &[]) - 1));
    assert_eq!(after.apparel.len(), before.apparel.len() - 1);
    assert_eq!(after.junk[0], before.junk[0] + 4);
    assert!(after.misc.contains(&"a map".to_string()));
    assert!(after.weapons.iter().any(|w| w.weapon_id == grenade));
    assert!(after.weapon_mods.iter().any(|m| m.mod_id == 1 && m.for_id == Some(gun)));
    let now = db.store(&store.id).await.unwrap();
    assert_eq!(now.caps, 220);
    assert_eq!(now.stock[0].quantity, 1);
    // it keeps what it bought, the armor with its mod
    assert!(now.stock.iter().any(|s| s.item == Some(armor) && s.mods == [armor_mod] && s.quantity == 1));
    assert!(now.stock.iter().any(|s| s.kind == "ammo" && s.item == Some(1) && s.quantity == 6));
    // and sells it again with it on
    let armor_line = now.stock.iter().find(|s| s.item == Some(armor)).unwrap().key();
    db.trade(&Deal { buy: vec![(armor_line, 1)], sell: vec![], caps: 10, ..deal }, &goods).await.unwrap();
    assert!(db.load_character(id).await.unwrap().apparel.iter().any(|a| a.apparel_id == armor && a.mod_ids == [armor_mod]));
    let _ = ModKind::Weapon;
}

#[tokio::test]
#[ignore]
async fn encounter_tables_are_whole() {
    use fallout_core::encounter_tables::{roll, HowMany};
    let path = temp_copy("encounter_tables");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let tables = db.encounter_tables().await.unwrap();
    assert_eq!(tables.len(), 29);
    // the ones the travel page rolls on
    use fallout_core::{camp, journey::Method};
    let camps = [camp::Style::Winter, camp::Style::Mojave].map(|s| camp::Camp::new("", s).visitors());
    for id in Method::ALL.iter().flat_map(|m| m.trouble().into_iter().chain([m.encounters()])).chain(camps).chain(["rf_camp"]) {
        assert!(tables.iter().any(|t| t.id == id), "{id}");
    }
    // the gear that brings a camp its traits
    let names = db.load_item_names().await.unwrap();
    for t in camp::TRAITS.iter().filter(|t| !t.item.is_empty()) {
        assert!(names.gear.values().any(|n| n == t.item), "{}", t.item);
    }
    assert!(["Critter Meat", "Purified Water"].iter().all(|i| names.consumables.values().any(|n| n == i)));
    let npcs = db.list_npcs().await.unwrap();
    let mut rng = fallout_core::Rng::new(11);
    for t in &tables {
        for v in 1..=if t.deck { 52 } else { 20 } {
            assert_eq!(t.rows.iter().filter(|r| r.low <= v && v <= r.high).count(), 1, "{} {v}", t.id);
        }
        for r in &t.rows {
            assert!(r.target.as_ref().is_none_or(|x| tables.iter().any(|t| t.id == *x)), "{} {}", t.id, r.title);
            for g in &r.who {
                assert!(HowMany::read(&g.count, 4, &mut rng).is_some(), "{} {}", t.id, g.count);
                assert!(!g.npcs.is_empty());
                for (kind, id) in &g.npcs {
                    let kind = if kind == "creature" { fallout_db::NpcKind::Creature } else { fallout_db::NpcKind::Character };
                    let n = npcs.iter().find(|n| n.kind == kind && n.id == *id);
                    assert!(n.is_some_and(|n| n.xp > 0), "{} {}: {id}", t.id, r.title);
                }
            }
        }
        for _ in 0..50 {
            let hits = roll(&tables, &t.id, &mut Vec::new(), &mut rng);
            assert!(!hits.is_empty() && hits.iter().all(|h| tables.iter().any(|t| t.id == h.table() && t.at(h.value()).is_some())), "{}", t.id);
        }
    }
    let rats = npcs.iter().find(|n| n.name == "Mole Rat" && n.sourcebook_id == 1).unwrap();
    assert!(tables.iter().any(|t| t.id == "rf_deck" && t.at(3).unwrap().who[0].npcs == vec![("creature".to_string(), rats.id.clone())]));
    // the block reads
    assert_eq!(db.npc_draft(rats.kind, &rats.id).await.unwrap().health, Some(7));
    let party: String = db.load_parties().await.unwrap()[0].id.clone();
    assert!(db.deck_out(&party).await.unwrap().is_empty());
    db.set_deck_out(&party, &[4, 52]).await.unwrap();
    db.set_deck_out(&party, &[4, 52, 1]).await.unwrap();
    assert_eq!(db.deck_out(&party).await.unwrap(), vec![4, 52, 1]);
}

#[tokio::test]
#[ignore]
async fn places_are_whole_and_copy() {
    let path = temp_copy("locations");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let books = db.book_locations().await.unwrap();
    assert_eq!(books.len(), 104);
    let tables = db.load_loot_tables().await.unwrap();
    let names = db.load_item_names().await.unwrap();
    let npcs = db.list_npcs().await.unwrap();
    let mut rng = fallout_core::Rng::new(3);
    for l in &books {
        // something to find, here or in the places inside
        assert!(!l.lines.is_empty() || books.iter().any(|b| b.parent.as_ref() == Some(&l.id)), "{}", l.id);
        assert!(!l.about.is_empty(), "{}", l.id);
        assert!(fallout_core::scavenging::CATEGORIES.iter().any(|c| c.key == l.category), "{}", l.category);
        for line in &l.lines {
            assert!(line.table == "weapons" || tables.tables.contains_key(&line.table), "{} {}", l.id, line.table);
            assert!(line.min <= line.max);
            for i in &line.items {
                let map = match i.kind.as_str() {
                    "weapons" => &names.weapons,
                    "ammo" => &names.ammo,
                    "apparel" => &names.apparel,
                    "consumables" => &names.consumables,
                    "gear" => &names.gear,
                    "robot_modules" => &names.robot_modules,
                    _ => continue,
                };
                assert!(!i.ids.is_empty() && i.quantity > 0 && i.ids.iter().all(|id| map.contains_key(id)), "{} {i:?}", l.id);
            }
        }
        for r in l.problems.iter().flat_map(|p| &p.who) {
            assert!(fallout_core::encounter_tables::HowMany::read(&r.count, 4, &mut rng).is_some(), "{}", r.count);
            for (kind, id) in &r.npcs {
                assert!(npcs.iter().any(|n| n.id == *id && (n.kind == fallout_db::NpcKind::Creature) == (kind == "creature")), "{} {id}", l.id);
            }
        }
    }
    // the power plant: three zones, and a room in two of them
    let party = db.load_parties().await.unwrap()[0].id.clone();
    let mut copy = fallout_db::copy_location(&books, "wg_poseidon", &party);
    assert_eq!(copy.len(), 6);
    assert_eq!(copy.iter().filter(|c| c.parent.as_ref() == Some(&copy[0].id)).count(), 3);
    copy[0].lines[0].taken = 2;
    for c in &copy {
        db.save_location(c).await.unwrap();
    }
    copy[0].closed = true;
    db.save_location(&copy[0]).await.unwrap();
    let mine = db.locations(&party).await.unwrap();
    assert_eq!(mine.len(), 6);
    let first = mine.iter().find(|m| m.id == copy[0].id).unwrap();
    assert_eq!(first, &copy[0]);
    db.delete_location(&copy[0].id).await.unwrap();
    assert!(db.locations(&party).await.unwrap().is_empty());
    // the books' own stay
    assert!(db.save_location(&books[0]).await.is_err());
    db.delete_location("wg_poseidon").await.unwrap();
    assert_eq!(db.book_locations().await.unwrap().len(), 104);
}

#[tokio::test]
#[ignore]
async fn settlements_keep_and_share_their_stockpile() {
    use fallout_core::settlement::{self, RUINS};
    use fallout_db::Deal;
    let path = temp_copy("settlements");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    // the perks the building rules name
    let perks = db.load_perks().await.unwrap();
    for (id, name) in [(108, "Local Leader"), (settlement::COMMUNITY_ORGANIZER, "Community Organizer"), (settlement::CONTRACTOR, "Contractor"), (78, "Science"), (54, "Medic")] {
        assert!(perks.iter().any(|p| p.id == id && p.name == name), "{name}");
    }
    let who = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted).unwrap();
    let before = db.stores(&who.party_id).await.unwrap().len();
    let mut s = db.create_settlement(&who.party_id, "New'k", &(RUINS[3].make)()).await.unwrap();
    s.state.end_day(1, &mut fallout_core::Rng::new(5));
    s.visible = false;
    db.save_settlement(&s).await.unwrap();
    assert_eq!(db.settlements(&who.party_id).await.unwrap(), vec![s.clone()]);
    // not a storefront, but it trades like one
    assert_eq!(db.stores(&who.party_id).await.unwrap().len(), before);
    let goods = db.load_goods().await.unwrap();
    let corn = goods.list.iter().find(|g| g.name == "Corn").unwrap();
    let mut stock = db.store(&s.id).await.unwrap();
    stock.stock = vec![fallout_core::store::Stock::of(corn, 5)];
    db.save_store(&stock).await.unwrap();
    let key = stock.stock[0].key();
    let deal = Deal { store_id: s.id.clone(), character_id: who.id.clone(), buy: vec![(key.clone(), 3)], ..Default::default() };
    db.trade(&deal, &goods).await.unwrap();
    db.trade(&Deal { buy: vec![], sell: vec![(key, 1)], ..deal }, &goods).await.unwrap();
    assert_eq!(db.store(&s.id).await.unwrap().stock.iter().map(|s| s.quantity).sum::<u32>(), 3);
    assert!(db.irradiated().await.unwrap().contains(&corn.id));
    db.delete_settlement(&s.id).await.unwrap();
    assert!(db.settlements(&who.party_id).await.unwrap().is_empty() && db.store(&s.id).await.is_err());
}

#[tokio::test]
#[ignore]
async fn factions_are_kept_per_party() {
    use fallout_core::faction::{known, Faction, KNOWN};
    use fallout_db::FactionRecord;
    let path = temp_copy("factions");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let who = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted).unwrap();
    for k in KNOWN.iter().take(2) {
        db.save_faction(&FactionRecord::new(&who.party_id, k.name, Faction::of(k))).await.unwrap();
    }
    let mut f = db.factions(&who.party_id).await.unwrap().remove(0);
    assert_eq!(f.state, Faction::of(known("brotherhood").unwrap()));
    f.state.set_own(&who.id, true);
    f.state.set_rank(Some(&who.id), "them", 3, "a test");
    f.visible = false;
    db.save_faction(&f).await.unwrap();
    let list = db.factions(&who.party_id).await.unwrap();
    assert_eq!((list.len(), &list[0]), (2, &f));
    db.delete_faction(&f.id).await.unwrap();
    assert_eq!(db.factions(&who.party_id).await.unwrap().len(), 1);
}

#[tokio::test]
#[ignore]
async fn weapons_take_other_ammunition() {
    let path = temp_copy("ammo");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let d = db.load_item_details().await.unwrap();
    let ammo = |name: &str| *d.ammo.iter().filter(|(_, a)| a.name == name).map(|(id, _)| id).min().unwrap();
    let weapon = |name: &str| *d.weapons.iter().filter(|(_, w)| w.name == name).map(|(id, _)| id).min().unwrap();
    let who = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted).unwrap();
    let at = db.load_character(&who.id).await.unwrap().weapons.len();
    db.add_weapon(&who.id, weapon("Syringer")).await.unwrap();
    db.set_weapon_ammo(&who.id, at, Some(ammo("Lock Joint"))).await.unwrap();
    let r = db.load_character(&who.id).await.unwrap();
    let a = d.weapon_ammo(&r.weapons[at]).unwrap();
    assert_eq!((a.usual, a.loaded), (ammo("Syringe"), ammo("Lock Joint")));
    assert_eq!(d.ammo[&a.loaded].effects, ["Gain Stun"]);
    // it survives a trip over the network, and what doesn't fit is ignored
    let back = fallout_db::record_from_sync(&fallout_db::sync_text(&r), &r.id, &r.player_id, &r.party_id).unwrap();
    assert_eq!(back.weapons, r.weapons);
    db.set_weapon_ammo(&who.id, at, Some(ammo("Missile"))).await.unwrap();
    let r = db.load_character(&who.id).await.unwrap();
    assert_eq!(d.weapon_ammo(&r.weapons[at]).unwrap().loaded, ammo("Syringe"));
    assert_eq!(d.weapons[&weapon("Crossbow")].ammo_id, Some(ammo("Crossbow Bolt")));
    // only the player's own kinds can be changed
    assert!(db.set_ammo_effects(ammo("Lock Joint"), &[]).await.is_err());
    db.set_ammo_effects(ammo("10mm AP"), &["Gain Piercing 1".into()]).await.unwrap();
    assert_eq!(db.load_item_details().await.unwrap().ammo[&ammo("10mm AP")].effects, ["Gain Piercing 1"]);
}

#[tokio::test]
#[ignore]
async fn the_gms_own_tables() {
    use fallout_core::{custom_tables, encounter_tables, loot};
    let path = temp_copy("own_tables");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let all = db.encounter_tables().await.unwrap();
    let book = all.iter().find(|t| t.id == "core_commonwealth").unwrap();
    // the books' stay as they are
    assert!(db.save_encounter_table(book).await.is_err());
    let mut mine = encounter_tables::EncounterTable { id: "mine".into(), name: "Mine".into(), category: "custom".into(), sourcebook_id: 2, page: None, d20s: 2, ..book.clone() };
    for (r, (low, high)) in mine.rows.iter_mut().zip(custom_tables::spread(2, book.rows.len()).unwrap()) {
        (r.low, r.high) = (low, high);
    }
    db.save_encounter_table(&mine).await.unwrap();
    let read = |all: Vec<encounter_tables::EncounterTable>| all.into_iter().find(|t| t.id == "mine");
    assert_eq!(read(db.encounter_tables().await.unwrap()), Some(mine.clone()));
    mine.rows.truncate(2);
    mine.rows[0].target = Some("mine2".into());
    db.save_encounter_table(&mine).await.unwrap();
    assert_eq!(read(db.encounter_tables().await.unwrap()), Some(mine.clone()));
    db.save_encounter_table(&encounter_tables::EncounterTable { id: "mine2".into(), rows: vec![], ..mine.clone() }).await.unwrap();
    assert!(db.delete_encounter_table("mine2").await.unwrap_err().to_string().contains("Mine leads to it"));
    db.delete_encounter_table("mine").await.unwrap();
    db.delete_encounter_table("mine2").await.unwrap();
    db.delete_encounter_table("core_weird").await.unwrap_err();
    db.delete_encounter_table("core_commonwealth").await.unwrap();
    assert_eq!(db.encounter_tables().await.unwrap(), all);

    let tables = db.loot_tables().await.unwrap();
    let book = tables.iter().find(|t| t.id == "core_nuka_cola").unwrap();
    assert!(db.save_loot_table(book).await.is_err());
    let mut mine = loot::LootTable { id: "mine".into(), name: "Mine".into(), category: "custom".into(), sourcebook_id: 2, page: None, ..book.clone() };
    db.save_loot_table(&mine).await.unwrap();
    mine.rows.push(loot::LootRow { low: 20, high: 20, kind: "table".into(), target: Some("core_ammo".into()), ..Default::default() });
    db.save_loot_table(&mine).await.unwrap();
    let after = db.load_loot_tables().await.unwrap();
    assert_eq!(after.tables["mine"], mine);
    let out = after.outcome_at("mine", 20, &mut fallout_core::Rng::new(1));
    assert!(out.drops.iter().any(|d| d.row.kind == "ammo"));
    db.delete_loot_table("mine").await.unwrap();
    assert_eq!(db.loot_tables().await.unwrap(), tables);
}

#[tokio::test]
#[ignore]
async fn backgrounds_give_something_to_throw() {
    let path = temp_copy("molotov");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let missing: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM background_weapons b JOIN weapons w ON w.id = b.weapon_id JOIN ammo a ON a.id = w.ammo AND a.name = w.name \
         WHERE (SELECT COUNT(*) FROM background_ammo x WHERE x.bg_weapon_id = b.id AND x.ammo_id = a.id) <> 1",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(missing, 0);
}

#[tokio::test]
#[ignore]
async fn custom_ammunition_does_something() {
    let path = temp_copy("custom_ammo");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let d = db.load_item_details().await.unwrap();
    let ammo = |name: &str| *d.ammo.iter().filter(|(_, a)| a.name == name).map(|(id, _)| id).min().unwrap();
    // every variant changes something, but the plain old .45-70
    let mut plain: Vec<&str> = Vec::new();
    for (base, variants) in &d.ammo_variants {
        plain.extend(variants.iter().filter(|v| d.ammo_effects(*base, **v).is_empty()).map(|v| d.ammo[v].name.as_str()));
    }
    assert_eq!(plain, [".45-70 Gov\u{2019}t"]);
    // names the app knows: nothing meant as a number is left as a note
    for a in d.ammo.values().filter(|a| a.custom) {
        for e in &a.effects {
            match fallout_core::parse_mod_effect(e) {
                fallout_core::ModEffect::Gain(n, _) | fallout_core::ModEffect::Lose(n, _) => {
                    let known = d.effect_names.effects.iter().chain(&d.effect_names.qualities).any(|k| k.trim_end_matches(" X") == n);
                    assert!(known, "{}: {e}", a.name);
                }
                // the editor splits on commas
                fallout_core::ModEffect::Note(n) => assert!(fallout_core::against(&[n.clone()]).is_some() && !n.contains(','), "{}: {e}", a.name),
                _ => {}
            }
        }
    }
    // .38 is only weaker in a .357
    assert_eq!(d.ammo_effects(ammo(".357 Magnum"), ammo(".38")), ["-1CD Dam", "Gain Reliable"]);
    assert_eq!(d.ammo_effects(ammo(".357 Magnum"), ammo(".38 SWC")), ["-1CD Dam", "Gain Reliable", "Gain Piercing 1"]);
    assert!(d.ammo_effects(ammo(".38"), ammo(".38")).is_empty());
}

#[tokio::test]
#[ignore]
async fn vehicles_from_the_books_and_your_own() {
    use fallout_core::vehicle::{Aboard, Drive, Vehicle};
    use fallout_db::{Combatant, VehicleRecord};
    let path = temp_copy("vehicles");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let list = db.vehicles().await.unwrap();
    assert_eq!(list.len(), 13);
    let names = db.load_item_details().await.unwrap().effect_names;
    for v in &list {
        assert_eq!(v.vehicle.problem(), None, "{}", v.vehicle.name);
        assert!(v.page.is_some() && v.vehicle.max_fuel > 0);
        for q in &v.vehicle.qualities {
            assert!(fallout_core::rules::about_vehicle_quality(q).is_some(), "{q}");
        }
        for w in &v.vehicle.weapons {
            assert!(fallout_core::Skill::from_name(&w.skill).is_some(), "{}", w.skill);
            assert!(w.place.as_ref().is_none_or(|p| v.vehicle.place(p).is_some()));
            for e in &w.effects {
                let base = fallout_core::rules::base_name(e);
                assert!(names.effects.iter().any(|n| fallout_core::rules::base_name(n) == base), "{e}");
            }
            for q in &w.qualities {
                let base = fallout_core::rules::base_name(q);
                assert!(names.qualities.iter().any(|n| fallout_core::rules::base_name(n) == base), "{q}");
            }
        }
    }
    // the books' can't be changed, a copy can
    let mut book = list[0].clone();
    book.vehicle.health = 1;
    assert!(db.save_vehicle(&book).await.is_err());
    db.delete_vehicle(&book.id).await.unwrap();
    let mut mine = VehicleRecord::custom(Vehicle { name: "Rig".into(), ..Vehicle::blank() });
    db.save_vehicle(&mine).await.unwrap();
    mine.vehicle.health = 60;
    db.save_vehicle(&mine).await.unwrap();
    let list = db.vehicles().await.unwrap();
    assert_eq!((list.len(), list.last().unwrap()), (14, &mine));
    // in a fight
    let party = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted && !c.party.is_empty()).unwrap().party_id;
    let e = db.create_encounter(&party, "chase").await.unwrap();
    let mut c = Combatant::for_vehicle(&e.id, mine.vehicle.clone(), "Rig");
    let d = c.driven.as_mut().unwrap();
    d.board(Aboard { id: "x".into(), pilot: true, ..Aboard::default() });
    d.drive(Drive::Hasty, 60, &[], 0, true);
    db.save_combatant(&c).await.unwrap();
    let back = db.combatants(&e.id).await.unwrap().remove(0);
    assert!(back.is_vehicle() && !back.is_party());
    assert_eq!((back.current_health, &back.driven), (60, &c.driven));
    db.delete_vehicle(&mine.id).await.unwrap();
    assert_eq!(db.vehicles().await.unwrap().len(), 13);
}

#[tokio::test]
#[ignore]
async fn a_party_keeps_its_vehicles() {
    use fallout_core::store::Stock;
    use fallout_core::vehicle::{Change, Mod};
    use fallout_db::{Combatant, Deal, VehicleMod};
    let path = temp_copy("party_vehicles");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let who = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted && !c.party.is_empty()).unwrap();
    let car = db.vehicles().await.unwrap().remove(0).vehicle;
    let stores = db.stores(&who.party_id).await.unwrap().len();
    let mut v = db.create_party_vehicle(&who.party_id, "Rustbucket", car).await.unwrap();
    assert_eq!((v.owner_id.clone(), v.state.health, db.stores(&who.party_id).await.unwrap().len()), (None, 28, stores));

    // the books' mods say things the app understands
    let mods = db.vehicle_mods().await.unwrap();
    assert_eq!(mods.len(), 5);
    assert_eq!(mods.iter().flat_map(|m| &m.data.effects).filter(|e| matches!(Change::parse(e), Change::Note(_))).count(), 1);
    v.state.change_mods(|m| m.push(mods[0].data.clone()));
    v.owner_id = Some(who.id.clone());
    db.save_party_vehicle(&v).await.unwrap();
    assert_eq!(db.party_vehicle(&v.id).await.unwrap().unwrap(), v);
    assert_eq!(v.state.built().cargo(), 200);
    let mut book = mods[0].clone();
    book.data.name = "changed".into();
    assert!(db.save_vehicle_mod(&book).await.is_err());
    let mine = VehicleMod::custom(Mod { name: "Spikes".into(), effects: vec!["+2 Impact".into()], ..Mod::default() });
    db.save_vehicle_mod(&mine).await.unwrap();
    assert_eq!(db.vehicle_mods().await.unwrap().last(), Some(&mine));
    db.delete_vehicle_mod(&mine.id).await.unwrap();

    // its trunk: in and out as with a stockpile
    let goods = db.load_goods().await.unwrap();
    let stimpak = goods.list.iter().find(|g| g.name == "Stimpak").unwrap();
    db.set_stack(&who.id, fallout_db::StackKind::Consumable, stimpak.id, 3).await.unwrap();
    let key = Stock::of(stimpak, 1).key();
    let deal = |buy: Vec<(String, u32)>, sell| Deal { store_id: v.id.clone(), character_id: who.id.clone(), buy, sell, caps: 0 };
    db.trade(&deal(vec![], vec![(key.clone(), 2)]), &goods).await.unwrap();
    assert_eq!(db.store(&v.id).await.unwrap().stock[0].quantity, 2);
    db.trade(&deal(vec![(key, 1)], vec![]), &goods).await.unwrap();

    // a fight changes the vehicle itself, and one opened later sees it as it is
    let a = db.create_encounter(&who.party_id, "a").await.unwrap();
    let b = db.create_encounter(&who.party_id, "b").await.unwrap();
    for e in [&a, &b] {
        db.save_combatant(&Combatant::for_party_vehicle(&e.id, &v)).await.unwrap();
    }
    let mut c = db.combatants(&a.id).await.unwrap().remove(0);
    c.current_health = 11;
    c.injuries.push("Engine".into());
    c.driven.as_mut().unwrap().fuel = 3;
    db.save_combatant(&c).await.unwrap();
    let state = db.party_vehicle(&v.id).await.unwrap().unwrap().state;
    assert_eq!((state.health, state.fuel, state.injuries.len(), state.mods.len()), (11, 3, 1, 1));
    let other = db.combatants(&b.id).await.unwrap().remove(0);
    assert_eq!((other.current_health, other.injuries.len(), other.driven.unwrap().fuel), (11, 1, 3));

    // gone, but the fight keeps its copy
    db.delete_party_vehicle(&v.id).await.unwrap();
    assert!(db.store(&v.id).await.is_err());
    assert_eq!(db.combatants(&a.id).await.unwrap()[0].current_health, 11);
}

#[tokio::test]
#[ignore]
async fn specific_junk_goes_back_and_forth() {
    use fallout_core::crafting::{Ingredient, Need};
    use fallout_core::junk::{is_junk_item, Known, Material};
    use fallout_core::store::{StoreKind, StoreSize};
    use fallout_core::trade::sellables;
    use fallout_db::{Deal, Gift, Store};
    let path = temp_copy("specific_junk");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let m = |n: &str| Material::named(n).unwrap();
    // every junk item the loot tables can turn up is known
    let all = db.load_loot_tables().await.unwrap();
    for r in all.tables.values().filter(|t| t.id.starts_with("junk")).flat_map(|t| &t.rows).filter(|r| r.kind == "junk") {
        assert!(is_junk_item(&r.label), "{}", r.label);
    }
    let who = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted && !c.party.is_empty()).unwrap();
    let (id, party) = (who.id.as_str(), who.party_id.as_str());
    for (slot, n) in [(0, 10), (1, 4), (2, 0)] {
        db.set_junk(id, slot, n).await.unwrap();
    }
    // generic: as ever
    let r = db.load_character(id).await.unwrap();
    assert!(!r.specific_junk && r.materials.is_empty());
    let spend = |slot, quantity| vec![Ingredient { need: Need::Material(slot), quantity }];
    db.craft(id, &spend(0, 2), &[]).await.unwrap();

    // specific: nothing can be used until it's said what it is
    db.set_specific_junk(party, true).await.unwrap();
    assert!(db.craft(id, &spend(0, 1), &[]).await.is_err());
    assert!(db.identify_junk(id, &Known::from([(m("Steel"), 9)])).await.is_err());
    db.identify_junk(id, &Known::from([(m("Steel"), 5), (m("Wood"), 1), (m("Gear"), 1)])).await.unwrap();
    db.craft(id, &spend(0, 2), &[Gift::Material(m("Acid"), 3)]).await.unwrap();
    let r = db.load_character(id).await.unwrap();
    assert_eq!((r.junk, r.materials.clone()), ([6, 4, 3], Known::from([(m("Steel"), 3), (m("Wood"), 1), (m("Gear"), 1), (m("Acid"), 3)])));
    assert_eq!([0, 1, 2].map(|s| r.generic_junk(s)), [2, 3, 0]);

    // trading by name; it's still steel on the other side
    let goods = db.load_goods().await.unwrap();
    let mut store = Store::new(party, "Trunk", StoreKind::General, StoreSize::Stand);
    store.rev = db.save_store(&store).await.unwrap();
    let has = sellables(&r, &goods);
    let steel = has.iter().find(|s| s.label == "Steel").unwrap();
    assert_eq!((steel.quantity, goods.stock_name(steel).as_str(), goods.book_price(steel)), (3, "Steel", 1));
    let plain = has.iter().find(|s| s.kind == "materials" && s.label.is_empty() && s.item == Some(0)).unwrap();
    assert_eq!(plain.quantity, 2);
    let deal = |buy: Vec<(String, u32)>, sell: Vec<(String, u32)>| Deal { store_id: store.id.clone(), character_id: id.into(), buy, sell, caps: 0 };
    db.trade(&deal(vec![], vec![(steel.key(), 2), (plain.key(), 1)]), &goods).await.unwrap();
    let r = db.load_character(id).await.unwrap();
    assert_eq!((r.junk[0], r.materials[&m("Steel")], r.generic_junk(0)), (3, 1, 1));
    db.trade(&deal(vec![(steel.key(), 1)], vec![]), &goods).await.unwrap();

    // back to generic: used up generic first, and what's known is kept
    db.set_specific_junk(party, false).await.unwrap();
    db.craft(id, &spend(0, 1), &[]).await.unwrap();
    let r = db.load_character(id).await.unwrap();
    assert_eq!((r.junk[0], r.materials[&m("Steel")], r.materials[&m("Wood")]), (3, 2, 1));
    db.give(id, &[Gift::Junk(0, 5)]).await.unwrap();
    db.set_specific_junk(party, true).await.unwrap();
    let r = db.load_character(id).await.unwrap();
    assert_eq!((r.junk[0], r.generic_junk(0), r.specific_junk), (8, 5, true));
    // fewer than what's known: that shrinks
    db.set_junk(id, 0, 1).await.unwrap();
    let r = db.load_character(id).await.unwrap();
    assert_eq!((r.generic_junk(0), fallout_core::junk::known(&r.materials, 0)), (0, 1));

    // junk items come apart, and it all survives a trip over the network
    db.give(id, &[Gift::Misc("Bucket x2".into())]).await.unwrap();
    db.salvage_junk_item(id, "Bucket", &Known::from([(m("Steel"), 2)])).await.unwrap();
    let r = db.load_character(id).await.unwrap();
    assert!(r.misc.iter().any(|x| x == "Bucket"));
    db.salvage_junk_item(id, "Bucket", &Known::from([(m("Steel"), 2)])).await.unwrap();
    assert!(db.salvage_junk_item(id, "Bucket", &Known::new()).await.is_err());
    let r = db.load_character(id).await.unwrap();
    let mut back = fallout_db::record_from_sync(&fallout_db::sync_text(&r), &r.id, &r.player_id, &r.party_id).unwrap();
    assert_eq!((back.junk, back.materials.clone()), (r.junk, r.materials.clone()));
    back.materials.insert(m("Cork"), 0);
    db.replace_character(&back).await.unwrap();
    assert_eq!(db.load_character(id).await.unwrap().materials, r.materials);
}

/// 5.4.0: with specific junk every recipe asks for the book's amounts by name.
/// With JUNK_CSV set to a path it also writes the whole table there
/// (docs/junk-recipes.csv).
#[tokio::test]
#[ignore]
async fn recipes_ask_for_specific_junk() {
    use fallout_core::crafting::{rarities, Ingredient, Need, Station};
    use fallout_core::junk::Material;
    use fallout_db::Gift;
    let path = temp_copy("recipe_junk");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let recipes = db.load_recipes().await.unwrap();
    let mut csv = String::from("recipe_id,workbench,category,recipe,book common,book uncommon,book rare,common materials,uncommon materials,rare materials,placeholder\n");
    for r in &recipes {
        for torso in [false, true] {
            assert_eq!(rarities(&r.needs(torso, true)), rarities(&r.needs(torso, false)), "{} ({})", r.name, r.category);
        }
        let needs = r.needs(false, true);
        assert!(!needs.iter().any(|i| matches!(i.need, Need::Material(_))));
        let book = rarities(&needs);
        if book == [0; 3] {
            continue;
        }
        let of = |rarity: usize| {
            let list: Vec<String> = needs
                .iter()
                .filter_map(|i| match i.need {
                    Need::Specific(m) if m.rarity() == rarity => Some(format!("{} {}", i.quantity, m.name())),
                    _ => None,
                })
                .collect();
            list.join("; ")
        };
        let q = |t: &str| format!("\"{}\"", t.replace('"', "\"\""));
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{}\n",
            r.id,
            r.station.name(),
            q(&r.category),
            q(&r.name),
            book[0],
            book[1],
            book[2],
            q(&of(0)),
            q(&of(1)),
            q(&of(2)),
            if r.specific.is_empty() { "yes" } else { "no" }
        ));
    }
    if let Ok(to) = std::env::var("JUNK_CSV") {
        std::fs::write(to, csv).unwrap();
    }
    // rows in the table replace the placeholder, for Ammosmith too
    for recipe in [1, -1] {
        sqlx::query("INSERT INTO recipe_materials VALUES (?1, 'Gold', 7), (?1, 'Not a material', 1)").bind(recipe).execute(db.pool()).await.unwrap();
    }
    let gold = vec![Ingredient { need: Need::Specific(Material::named("Gold").unwrap()), quantity: 7 }];
    let changed = db.load_recipes().await.unwrap();
    for recipe in [1, -1] {
        assert_eq!(changed.iter().find(|r| r.id == recipe).unwrap().needs(false, true), gold);
    }
    // crafting takes them by name
    let id = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted && !c.party.is_empty()).unwrap().id;
    let party = db.load_character(&id).await.unwrap().party_id;
    db.set_specific_junk(&party, true).await.unwrap();
    let r = recipes.iter().find(|r| r.station == Station::Weapons && r.id > 0 && r.ingredients.is_empty() && r.complexity >= 5).unwrap();
    let needs = r.needs(false, true);
    let gain: Vec<Gift> = needs.iter().map(|i| if let Need::Specific(m) = i.need { Gift::Material(m, i.quantity) } else { unreachable!() }).collect();
    // the right amounts of something else won't do
    let steel = Material::named("Steel").unwrap();
    let wrong: Vec<Ingredient> = vec![Ingredient { need: Need::Specific(steel), quantity: 99 }];
    assert!(db.craft(&id, &wrong, &[]).await.is_err());
    let before = db.load_character(&id).await.unwrap();
    db.give(&id, &gain).await.unwrap();
    assert_ne!(db.load_character(&id).await.unwrap().materials, before.materials);
    db.craft(&id, &needs, &[]).await.unwrap();
    let after = db.load_character(&id).await.unwrap();
    assert_eq!((after.materials, after.junk), (before.materials, before.junk));
}

/// 6.1.0: every companion in the rules is in the codex, and a dog levels,
/// learns and wears armor from its owner's inventory.
#[tokio::test]
#[ignore]
async fn companions_and_their_armor() {
    use fallout_core::companion;
    use fallout_db::{NpcRole, PartyNpc};
    let path = temp_copy("companions");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let codex = db.list_npcs().await.unwrap();
    for k in &companion::KINDS {
        let s = codex.iter().find(|s| s.name == k.name && s.keywords.iter().any(|w| w == "Companion")).unwrap_or_else(|| panic!("{}", k.name));
        let d = db.npc_draft(s.kind, &s.id).await.unwrap();
        assert_eq!((d.level, d.xp), (1, Some(10)), "{}", k.name);
        assert!(!d.attacks.is_empty() && d.has_ability("Companion"), "{}", k.name);
        // the printed target numbers follow from the attributes and skills
        for a in &d.attacks {
            assert_eq!(a.tn, d.attack_tn(a), "{} {}", k.name, a.name);
        }
    }
    let who = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted && !c.party.is_empty()).unwrap().id;
    let r = db.load_character(&who).await.unwrap();
    sqlx::query("DELETE FROM party_npcs WHERE owner_id = ?1").bind(&who).execute(db.pool()).await.unwrap();
    sqlx::query("INSERT INTO character_perks (character_id, perk_id, rank) VALUES (?1, ?2, 1)").bind(&who).bind(companion::DOGMEAT).execute(db.pool()).await.unwrap();
    sqlx::query("UPDATE characters SET level = 10 WHERE id = ?1").bind(&who).execute(db.pool()).await.unwrap();
    let member = db.party_members(&r.party_id).await.unwrap().into_iter().find(|m| m.id == who).unwrap();
    assert_eq!(member.companion_perks, [companion::DOGMEAT]);
    let s = codex.iter().find(|s| s.name == "Dog, Hunting").unwrap();
    let draft = db.npc_draft(s.kind, &s.id).await.unwrap();
    let dog = PartyNpc::new(&r.party_id, draft, Some(s.name.clone()), NpcRole::Companion, Some(who.clone()));
    let (dog, _) = db.add_party_npc(dog).await.unwrap();
    assert!(dog.is_dog());
    // level 10: 9 more HP, and two more dice on the bite
    assert_eq!((dog.max_health(), dog.draft.attacks[0].damage, dog.perks_left()), (15, 4, 2));
    // armor comes from the owner and goes back
    let has = |r: &fallout_core::CharacterRecord, id: i64| r.apparel.iter().filter(|a| a.apparel_id == id).count();
    assert!(db.dress_dog(&dog.id, 189).await.is_err());
    for id in [186, 187, 189] {
        db.add_apparel(&who, id).await.unwrap();
    }
    assert_eq!(db.dog_armor_of(&who).await.unwrap()[0].1, "Dog Helmet");
    db.dress_dog(&dog.id, 186).await.unwrap();
    db.dress_dog(&dog.id, 187).await.unwrap();
    let dog = db.dress_dog(&dog.id, 189).await.unwrap();
    assert_eq!((dog.armor_at("Head"), dog.armor_at("Left Hind Leg"), dog.armor.len()), ((2, 1), (3, 3), 2));
    let r = db.load_character(&who).await.unwrap();
    assert_eq!((has(&r, 186), has(&r, 187), has(&r, 189)), (0, 1, 0));
    // saving anything else keeps what it wears; removing it gives it back
    db.save_party_npc(&dog).await.unwrap();
    assert_eq!(db.party_npc(&dog.id).await.unwrap().armor, dog.armor);
    db.remove_party_npc(&dog.id).await.unwrap();
    let r = db.load_character(&who).await.unwrap();
    assert_eq!((has(&r, 186), has(&r, 187), has(&r, 189)), (1, 1, 1));
    // the Grappling Gun has a long barrel of its own
    let details = db.load_item_details().await.unwrap();
    let long: Vec<(String, String)> = sqlx::query_as(
        "SELECT m.name, m.effects FROM weapon_mod_available a JOIN weapon_mods m ON m.id = a.mod_id JOIN weapons w ON w.id = a.weapon_id WHERE w.name = 'Grappling Gun' AND m.name LIKE 'Long%'",
    )
    .fetch_all(db.pool())
    .await
    .unwrap();
    assert_eq!(long, [("Long (Grappling Gun)".to_string(), "[\"Lose Inaccurate\"]".to_string())]);
    assert!(!details.weapon_mod_slots.is_empty());
}

#[tokio::test]
#[ignore]
async fn ore_and_a_doctor() {
    use fallout_core::crafting::{Ingredient, Need};
    use fallout_core::junk::Material;
    use fallout_core::store::{StoreKind, StoreSize};
    use fallout_db::{Gift, StackKind, Store, Treatment};
    let path = temp_copy("clinic");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    // every ore is there, and on the table
    let names = db.load_item_names().await.unwrap();
    let ore = |name: &str| *names.gear.iter().find(|(_, n)| *n == name).unwrap_or_else(|| panic!("{name}")).0;
    let tables = db.load_loot_tables().await.unwrap();
    let table = &tables.tables["wanderers_ore"];
    for (name, ..) in fallout_core::mining::ORES {
        let id = ore(name);
        assert!(table.rows.iter().any(|r| r.kind == "gear" && r.item == Some(id)), "{name}");
    }
    assert!((1..=20).all(|v| table.rows.iter().filter(|r| r.low <= v && v <= r.high).count() == 1));
    let id = db.list_characters().await.unwrap()[0].id.clone();
    let iron = ore("Iron Ore");
    db.give(&id, &[Gift::Stack(StackKind::Gear, iron, 4), Gift::Junk(1, 3)]).await.unwrap();
    let before = db.load_character(&id).await.unwrap();
    let spend = [Ingredient { need: Need::Gear(iron), quantity: 3 }, Ingredient { need: Need::Material(1), quantity: 3 }];
    db.craft(&id, &spend, &[Gift::Material(Material::named("Iron").unwrap(), 5)]).await.unwrap();
    let after = db.load_character(&id).await.unwrap();
    assert_eq!(after.gear.iter().find(|(g, _)| *g == iron).map(|(_, n)| *n), Some(1));
    assert_eq!((after.junk[0] - before.junk[0], before.junk[1] - after.junk[1]), (5, 3));
    assert!(db.craft(&id, &spend, &[]).await.is_err(), "only one left");

    // a clinic: the caps go to its till
    let store = Store { caps: 10, ..Store::new(&after.party_id, "Doc", StoreKind::Medical, StoreSize::Shop) };
    db.save_store(&store).await.unwrap();
    db.award(std::slice::from_ref(&id), 0, 150 - after.caps).await.unwrap();
    let mut injuries = [0i64; fallout_core::INJURY_SLOTS];
    injuries[1] = 2;
    db.set_injuries(&id, &injuries).await.unwrap();
    let chem = *db.load_conditions().await.unwrap().addiction_of.keys().min().unwrap();
    db.add_addiction(&id, chem).await.unwrap();
    let t = Treatment { health: Some(3), rads: Some(1), injury: Some(1), thirst: Some(1), cured: vec![chem], caps: 100 };
    db.treat(&id, &store.id, &t).await.unwrap();
    let r = db.load_character(&id).await.unwrap();
    assert_eq!((r.caps, r.current_health, r.rad_points, r.injuries[1], r.needs.states[1]), (50, 3, 1, 1, 1));
    assert!(!r.addictions.contains(&chem));
    let till = db.stores(&after.party_id).await.unwrap().into_iter().find(|s| s.id == store.id).unwrap();
    assert_eq!(till.caps, 110);
    // too dear: nothing changes
    assert!(db.treat(&id, &store.id, &Treatment { health: Some(9), caps: 100, ..Default::default() }).await.is_err());
    assert_eq!(db.load_character(&id).await.unwrap().current_health, 3);
}

#[tokio::test]
#[ignore]
async fn npc_packs_are_in() {
    let path = temp_copy("packs");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let npcs = db.list_npcs().await.unwrap();
    let count = |book: i64| npcs.iter().filter(|n| n.sourcebook_id == book).count();
    assert_eq!([9, 10, 11, 12, 13].map(count), [18, 22, 12, 7, 10]);

    // the user's own shovel and the supplement's tesla rifle stay as they are
    let dam = sqlx::query_as::<_, (String, i64, String)>("SELECT name, sourcebook_id, dam FROM weapons WHERE name IN ('Shovel', 'Tesla Rifle') ORDER BY 1, 2").fetch_all(db.pool()).await.unwrap();
    let dam: Vec<_> = dam.iter().map(|d| (d.0.as_str(), d.1, d.2.as_str())).collect();
    assert_eq!(dam, [("Shovel", 2, "4"), ("Shovel", 9, "3"), ("Tesla Rifle", 3, "4"), ("Tesla Rifle", 10, "5")]);
    // the ammunition is the pack's own
    let shells: Vec<(String,)> = sqlx::query_as("SELECT a.name FROM weapons w JOIN ammo a ON a.id = w.ammo WHERE w.sourcebook_id = 9 ORDER BY 1").fetch_all(db.pool()).await.unwrap();
    assert_eq!(shells.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), [".308", "9mm", "Custom Shell", "Tranquilizer Dart", "Tranquilizer Dart"]);
}

#[tokio::test]
#[ignore]
async fn quest_books_are_in() {
    let path = temp_copy("quests");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let npcs = db.list_npcs().await.unwrap();
    let count = |book: i64| npcs.iter().filter(|n| n.sourcebook_id == book).count();
    assert_eq!([14, 15, 16].map(count), [25, 5, 10]);

    // the Warhorse armor covers the whole body, and its left arm costs as much as its right
    let armor: Vec<(String, i64, i64)> = sqlx::query_as("SELECT a.name, a.base_health, c.location_id FROM apparel a JOIN apparel_covers c ON c.apparel_id = a.id WHERE a.sourcebook_id = 14 AND a.type = 5 ORDER BY 3").fetch_all(db.pool()).await.unwrap();
    assert_eq!(armor.iter().map(|a| (a.1, a.2)).collect::<Vec<_>>(), [(14, 1), (14, 2), (14, 3), (29, 4), (14, 5), (14, 6)]);
    // the speargun shoots the Settlers harpoons, and works under water
    let quals: Vec<(String,)> = sqlx::query_as("SELECT q.name FROM weapons w JOIN weapon_quals x ON x.weapon_id = w.id JOIN qualities q ON q.id = x.qual_id JOIN ammo a ON a.id = w.ammo WHERE w.name = 'Speargun' AND a.name = 'Harpoon' ORDER BY 1").fetch_all(db.pool()).await.unwrap();
    assert_eq!(quals.iter().map(|q| q.0.as_str()).collect::<Vec<_>>(), ["Aquatic", "Suppressed", "Two-Handed"]);
    // the wetsuit was in Wanderers without its effect
    let suit: (String,) = sqlx::query_as("SELECT eff FROM apparel WHERE name = 'Marine Wetsuit' AND sourcebook_id = 4").fetch_one(db.pool()).await.unwrap();
    assert!(suit.0.contains("breathe under water"));
}

#[tokio::test]
#[ignore]
async fn map_packs_are_in() {
    let path = temp_copy("maps");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let npcs = db.list_npcs().await.unwrap();
    let count = |book: i64| npcs.iter().filter(|n| n.sourcebook_id == book).count();
    assert_eq!([17, 18].map(count), [3, 15]);

    // sixteen maps, and a party's copy of a place keeps its own
    let books = db.book_locations().await.unwrap();
    assert_eq!(books.iter().filter(|l| l.map_page.is_some()).count(), 16);
    let party: (String,) = sqlx::query_as("SELECT id FROM parties LIMIT 1").fetch_one(db.pool()).await.unwrap();
    let copy = fallout_db::copy_location(&books, "mp_checkpoint", &party.0);
    assert_eq!(copy.iter().map(|l| l.map_page).collect::<Vec<_>>(), [Some(25), None]);
    for l in &copy {
        db.save_location(l).await.unwrap();
    }
    let saved = db.locations(&party.0).await.unwrap();
    let saved = saved.iter().find(|l| l.id == copy[0].id).unwrap();
    assert_eq!(saved.map_page, Some(25));
    assert_eq!(saved.lines[0].items[0].dice, "8+4CD");

    // a list of what's there never promises more than it holds
    let cabinet = books.iter().find(|l| l.id == "aa_wt_storage").unwrap();
    for l in books.iter().filter(|l| l.sourcebook_id >= Some(17)).chain([cabinet]) {
        assert!(l.lines.iter().all(|x| x.items.is_empty() || x.min as usize <= x.items.len()), "{}", l.name);
    }
}

/// Every kind of campaign, saved and read again (7.4.0).
#[tokio::test]
#[ignore]
async fn campaigns_come_back_as_they_were() {
    use fallout_core::campaign::{templates, Campaign, Entry, EntryKind, Foe, LogKind, LogLine, Outline, Status};
    async fn same(db: &Db, o: &Outline, what: &str) {
        let (mut o, mut back) = (o.clone(), db.campaign_outline(&o.campaign.id).await.unwrap());
        for x in [&mut o, &mut back] {
            x.nodes.sort_by(|a, b| a.id.cmp(&b.id));
            x.links.sort_by(|a, b| a.id.cmp(&b.id));
        }
        assert_eq!(back, o, "{what}");
    }
    let path = temp_copy("campaigns");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let today = db.today().await.unwrap();
    assert_eq!(today.len(), 10);
    let mut id = || fallout_db::new_id();
    let mut made = Vec::new();
    for shape in templates::CAMPAIGNS {
        let c = Campaign { id: id(), name: format!("Test {}", shape.key), template: shape.key.into(), start_level: 3, end_level: Some(9), ..Default::default() };
        let mut o = templates::start(c, &mut id);
        db.create_campaign(&o).await.unwrap();
        same(&db, &o, shape.key).await;
        let before = o.clone();
        let e = Entry { id: id(), kind: EntryKind::Place, name: "It's a place".into(), notes: "a\nb".into(), source: Some(("location".into(), "mp_garage".into())) };
        let first = &mut o.nodes[1];
        first.slots.insert("goal".into(), "don't \"quote\" me".into());
        first.fight.foes.push(Foe { kind: "creature".into(), id: "1".into(), name: "x".into(), level: 2, xp: 17, count: 3 });
        first.fight.challenges = vec![3, 5];
        first.status = Status::Active;
        first.place = Some((1.5, -2.0));
        first.entries.push(e.id.clone());
        o.log.push(LogLine { id: id(), session: 2, date: today.clone(), node: Some(first.id.clone()), kind: LogKind::Decision, text: "so be it".into() });
        o.entries.push(e);
        o.campaign.session = 2;
        db.save_campaign_changes(&before, &o).await.unwrap();
        same(&db, &o, shape.key).await;
        made.push(o);
    }

    // a chapter takes everything in it along, except a quest that moved out;
    // and all of it can come back
    let whole = made.remove(1);
    let mut o = whole.clone();
    let chapters: Vec<String> = o.children(None).iter().map(|n| n.id.clone()).collect();
    let moved = o.children(Some(&chapters[0]))[2].id.clone();
    o.node_mut(&moved).unwrap().parent = Some(chapters[1].clone());
    o.remove(&chapters[0]);
    assert_eq!((o.log.len(), o.log[0].node.clone()), (1, None));
    db.save_campaign_changes(&whole, &o).await.unwrap();
    same(&db, &o, "removed").await;
    db.save_campaign_changes(&o, &whole).await.unwrap();
    same(&db, &whole, "undone").await;

    // all or nothing
    let mut bad = whole.clone();
    bad.nodes[0].title = "changed".into();
    bad.links[0].to = "nobody".into();
    assert!(db.save_campaign_changes(&whole, &bad).await.is_err());
    same(&db, &whole, "refused").await;

    // deleting one leaves nothing of it
    let id = &whole.campaign.id;
    db.delete_campaign(id).await.unwrap();
    for t in ["nodes", "links", "entries", "log"] {
        let (n,): (i64,) = sqlx::query_as(&format!("SELECT COUNT(*) FROM campaign_{t} WHERE campaign_id = ?1")).bind(id).fetch_one(db.pool()).await.unwrap();
        assert_eq!(n, 0, "{t}");
    }
    db.close().await;
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn a_campaign_outlives_its_party() {
    use fallout_core::campaign::{Campaign, Outline};
    let path = temp_copy("campaign_party");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let party = db.create_party("Short-lived", &[]).await.unwrap();
    let c = Campaign { id: fallout_db::new_id(), name: "Test".into(), party_id: Some(party.clone()), ..Default::default() };
    let o = Outline { campaign: c.clone(), ..Default::default() };
    db.create_campaign(&o).await.unwrap();
    assert_eq!(db.campaign_outline(&c.id).await.unwrap().campaign.party_id, Some(party.clone()));
    db.delete_party(&party).await.unwrap();
    assert_eq!(db.campaign_outline(&c.id).await.unwrap().campaign.party_id, None);
    // still open in the builder, which doesn't know yet
    let mut later = o.clone();
    later.campaign.name = "Renamed".into();
    db.save_campaign_changes(&o, &later).await.unwrap();
    let back = db.campaign_outline(&c.id).await.unwrap().campaign;
    assert_eq!((back.name.as_str(), back.party_id), ("Renamed", None));
    db.close().await;
    let _ = std::fs::remove_file(&path);
}

/// A scene's fight, sent to the main program's encounter list.
#[tokio::test]
#[ignore]
async fn fights_are_staged_for_a_party() {
    let path = temp_copy("stage_fight");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let party = db.create_party("Stagers", &[]).await.unwrap();
    let all = db.list_npcs().await.unwrap();
    let pick = |k: fallout_db::NpcKind| all.iter().find(|n| n.kind == k).unwrap();
    let (a, b) = (pick(fallout_db::NpcKind::Creature), pick(fallout_db::NpcKind::Character));
    let npcs = [(a.kind, a.id.clone(), "Beast".to_string(), 3), (b.kind, b.id.clone(), "Boss".to_string(), 1), (a.kind, a.id.clone(), "Beast".to_string(), 1)];
    let e = db.stage_fight(&party, "The gate", "from the campaign", &npcs).await.unwrap();
    let list = db.encounters(&party).await.unwrap();
    assert_eq!((list.len(), list[0].id == e.id, list[0].notes.as_str()), (1, true, "from the campaign"));
    let mut names: Vec<String> = db.combatants(&e.id).await.unwrap().into_iter().map(|c| c.name).collect();
    names.sort();
    assert_eq!(names, ["Beast 1", "Beast 2", "Beast 3", "Beast 4", "Boss"]);
    // one that's gone from the codex: nothing is made
    let gone = [(a.kind, a.id.clone(), "Beast".to_string(), 1), (b.kind, "nobody".to_string(), "Ghost".to_string(), 1)];
    assert!(db.stage_fight(&party, "Another", "", &gone).await.unwrap_err().to_string().contains("Ghost"));
    assert_eq!(db.encounters(&party).await.unwrap().len(), 1);
    db.close().await;
    let _ = std::fs::remove_file(&path);
}

/// A new table has to be put in one of the two lists by hand (8.0.0).
#[tokio::test]
#[ignore]
async fn every_table_is_sorted() {
    let path = temp_copy("game_data_lists");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    for table in db.tables().await.unwrap() {
        let table = table.as_str();
        assert!(
            fallout_db::SENT.contains(&table) || fallout_db::KEPT.contains(&table),
            "{table} is new: may players' browsers have it? Put it in SENT or KEPT (db/src/game_data.rs)"
        );
    }
}

#[tokio::test]
#[ignore]
async fn copies_of_items_are_the_same_as_the_item() {
    use fallout_db::ItemKind;
    let path = temp_copy("own_items_copy");
    let db = Db::open_and_migrate(&path).await.unwrap();
    for kind in ItemKind::ALL {
        let lines = db.item_lines(kind).await.unwrap();
        assert!(!lines.is_empty());
        for (n, l) in lines.iter().enumerate() {
            let one = db.item_draft(kind, l.id).await.unwrap();
            assert_eq!(one.kind(), kind);
            assert!(one.problem().is_none(), "{} {}: {:?}", kind.table(), l.name, one.problem());
            if n % 9 != 0 {
                continue;
            }
            let mut copy = one.clone().copy();
            copy.name = format!("{} no. {n}", one.name);
            let id = db.save_item(&copy).await.unwrap();
            assert!(id < 0);
            let back = db.item_draft(kind, id).await.unwrap();
            copy.id = Some(id);
            assert_eq!(back, copy, "{} {}", kind.table(), l.name);
            // saving it again changes nothing
            assert_eq!(db.save_item(&back).await.unwrap(), id);
            assert_eq!(db.item_draft(kind, id).await.unwrap(), back);
            // and the one it came from is as it was
            assert_eq!(db.item_draft(kind, l.id).await.unwrap(), one);
            db.delete_item(kind, id).await.unwrap();
            assert!(db.item_draft(kind, id).await.is_err());
        }
        // nothing is left of them
        assert_eq!(db.item_lines(kind).await.unwrap(), lines);
    }
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM own_items").fetch_one(db.pool()).await.unwrap();
    assert_eq!(left, 0);
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
#[ignore]
async fn a_weapon_of_the_gm_s_own() {
    use fallout_db::{ItemDraft, ItemKind, Shots, StackKind, What};
    let path = temp_copy("own_items_weapon");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let hero: String = sqlx::query_scalar("SELECT id FROM characters WHERE accepted <> 0 AND id <> '00000000-0000-0000-0000-000000000000' LIMIT 1").fetch_one(db.pool()).await.unwrap();
    let find = |lines: Vec<fallout_db::ItemLine>, name: &str| lines.into_iter().find(|l| l.name == name).unwrap().id;
    let pistol = find(db.item_lines(ItemKind::Weapon).await.unwrap(), "10mm Pistol");

    // the books' stay as they are
    let book = db.item_draft(ItemKind::Weapon, pistol).await.unwrap();
    assert!(db.save_item(&book).await.is_err());
    assert!(db.delete_item(ItemKind::Weapon, pistol).await.is_err());
    // and keep their names
    let mut mine = book.clone().copy();
    mine.name = "10MM pistol ".into();
    assert!(db.save_item(&mine).await.unwrap_err().to_string().contains("another name"));

    // one slot, one mod, of the GM's own making
    let mut barrel = ItemDraft::blank(ItemKind::WeaponMod);
    barrel.name = "Rifled by Hand".into();
    barrel.text = vec!["+2CD Dam".into(), "Called \"Lucky\", by some".into()];
    let slot = match &mut barrel.what {
        What::WeaponMod(m) => {
            m.prefix = "Lucky".into();
            m.slot = 2;
            m.slot
        }
        _ => unreachable!(),
    };
    let barrel_id = db.save_item(&barrel).await.unwrap();
    mine.name = "Old Faithful".into();
    if let What::Weapon(w) = &mut mine.what {
        w.damage = 7;
        w.slots = vec![slot];
        // the pistol's others have no slot any more
        w.mods.push(barrel_id);
    }
    let id = db.save_item(&mine).await.unwrap();
    let details = db.load_item_details().await.unwrap();
    assert_eq!(details.weapons[&id].damage, "7");
    assert_eq!(details.weapon_mod_slots[&id].iter().map(|s| s.slot_id).collect::<Vec<_>>(), [slot]);
    assert!(details.weapon_mod_slots[&id][0].mods.contains(&barrel_id));
    assert_eq!(details.mods[&barrel_id].effects, barrel.text);
    // a surprise: stores have it by hand only
    assert!(details.secret.contains(&("weapons".to_string(), id)));
    let good = |goods: &fallout_core::store::Goods| goods.get("weapons", id).unwrap().rarity;
    assert_eq!(good(&db.load_goods().await.unwrap()), None);
    let mut open = db.item_draft(ItemKind::Weapon, id).await.unwrap();
    open.secret = false;
    db.save_item(&open).await.unwrap();
    assert_eq!(good(&db.load_goods().await.unwrap()), Some(mine.rarity));

    // a character with it, and its mod
    db.add_weapon(&hero, id).await.unwrap();
    let why = db.delete_item(ItemKind::Weapon, id).await.unwrap_err().to_string();
    assert!(why.contains("has it"), "{why}");
    let r = db.load_character(&hero).await.unwrap();
    let back = fallout_db::import_character(&fallout_db::export_character(&r, "", "")).unwrap();
    assert_eq!(back.weapons.iter().filter(|w| w.weapon_id == id).count(), 1);
    let _ = std::fs::remove_file(&path);

    // a thrown one is its own ammunition, by the same name
    let path = temp_copy("own_items_thrown");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let grenade = find(db.item_lines(ItemKind::Weapon).await.unwrap(), "Frag Grenade");
    let mut holy = db.item_draft(ItemKind::Weapon, grenade).await.unwrap().copy();
    holy.name = "Holy Hand Grenade".into();
    assert!(matches!(&holy.what, What::Weapon(w) if w.shots == Shots::Itself));
    let id = db.save_item(&holy).await.unwrap();
    let d = db.load_item_details().await.unwrap();
    let ammo = d.weapons[&id].ammo_id.unwrap();
    assert!(d.ammo[&ammo].thrown && d.ammo[&ammo].name == "Holy Hand Grenade");
    // the rename takes both along
    let mut holy = db.item_draft(ItemKind::Weapon, id).await.unwrap();
    holy.name = "Antioch Grenade".into();
    db.save_item(&holy).await.unwrap();
    let d = db.load_item_details().await.unwrap();
    assert_eq!(d.weapons[&id].ammo_id, Some(ammo));
    assert!(d.ammo[&ammo].thrown && d.ammo[&ammo].name == "Antioch Grenade");
    // someone carrying some keeps it from going
    db.set_stack(&hero, StackKind::Ammo, ammo, 3).await.unwrap();
    assert!(db.delete_item(ItemKind::Weapon, id).await.is_err());
    if let What::Weapon(w) = &mut holy.what {
        w.shots = Shots::Nothing;
    }
    holy.id = Some(id);
    assert!(db.save_item(&holy).await.is_err());
    db.set_stack(&hero, StackKind::Ammo, ammo, 0).await.unwrap();
    // making rounds with Ammosmith tells its recipes by the sign of their id
    let recipes = db.load_recipes().await.unwrap();
    assert!(recipes.iter().filter(|r| r.item < 0).all(|r| r.is_ammosmith()));
    db.save_item(&holy).await.unwrap();
    assert!(!db.load_item_details().await.unwrap().ammo.contains_key(&ammo));
    db.delete_item(ItemKind::Weapon, id).await.unwrap();
    let _ = std::fs::remove_file(&path);
}

/// What a player makes, until the GM has answered; then in that campaign only,
/// and in the players' copies of the database.
#[tokio::test]
#[ignore]
async fn a_player_s_item_and_the_gm_s_answer() {
    use fallout_db::ModKind;
    use fallout_db::{AskState, ItemAsk, ItemDraft, ItemKind, Shots, What};
    let (path, copy) = (temp_copy("item_requests"), temp_copy("item_requests_player"));
    let db = Db::open_and_migrate(&path).await.unwrap();
    let pc = Db::open_and_migrate(&copy).await.unwrap();
    let nobody = "00000000-0000-0000-0000-000000000000";
    let (player, party): (String, String) =
        sqlx::query_as("SELECT player_id, party_id FROM characters WHERE accepted <> 0 AND player_id <> ?1 AND party_id <> ?1 LIMIT 1").bind(nobody).fetch_one(db.pool()).await.unwrap();
    let hero: String = sqlx::query_scalar("SELECT id FROM characters WHERE player_id = ?1 AND party_id = ?2 LIMIT 1").bind(&player).bind(&party).fetch_one(db.pool()).await.unwrap();
    let line = |lines: Vec<fallout_db::ItemLine>, name: &str| lines.into_iter().find(|l| l.name == name).unwrap().id;
    let pistol = line(db.item_lines(ItemKind::Weapon).await.unwrap(), "10mm Pistol");
    let grenade = line(db.item_lines(ItemKind::Weapon).await.unwrap(), "Frag Grenade");
    let ask = |id: &str, draft: &ItemDraft| ItemAsk { id: id.into(), draft: draft.clone(), note: "please".into() };

    let mut boom = db.item_draft(ItemKind::Weapon, grenade).await.unwrap().copy();
    boom.name = "Big Boom".into();
    // what a player can't decide, and what isn't there
    (boom.secret, boom.party) = (true, Some("elsewhere".into()));
    if let What::Weapon(w) = &mut boom.what {
        w.mods.push(-77);
        w.effects.push((9999, None));
    }
    boom.id = Some(grenade);
    db.ask_item(&party, &player, &ask("a", &boom)).await.unwrap();
    // sent twice, it's one
    db.ask_item(&party, &player, &ask("a", &boom)).await.unwrap();
    assert!(db.ask_item(&party, nobody, &ask("a", &boom)).await.is_err());
    let waiting = db.waiting_item_requests().await.unwrap();
    assert_eq!(waiting.len(), 1);
    let q = &waiting[0];
    assert_eq!((q.player_id.as_str(), q.party_id.as_str(), q.note.as_str()), (player.as_str(), party.as_str(), "please"));
    assert!(!q.draft.secret && q.draft.party.is_none());
    // (never the id of something that's here)
    let id = q.draft.id.unwrap();
    assert!(id < 0);
    assert!(matches!(&q.draft.what, What::Weapon(w) if !w.mods.contains(&-77) && !w.effects.iter().any(|(e, _)| *e == 9999)));
    // it's nowhere yet
    assert!(db.item_lines(ItemKind::Weapon).await.unwrap().iter().all(|l| l.name != "Big Boom"));
    // rubbish, and too much of it
    assert!(db.ask_item(&party, &player, &ask("b", &ItemDraft::blank(ItemKind::Gear))).await.is_err());
    let wordy = ItemDraft { text: vec!["x".repeat(40_000)], name: "Wordy".into(), ..ItemDraft::blank(ItemKind::Gear) };
    assert!(db.ask_item(&party, &player, &ask("b", &wordy)).await.is_err());
    let thing = ItemDraft { name: "Thing".into(), ..ItemDraft::blank(ItemKind::Gear) };
    for n in 1..20 {
        db.ask_item(&party, &player, &ask(&format!("t{n}"), &thing)).await.unwrap();
    }
    assert!(db.ask_item(&party, &player, &ask("t20", &thing)).await.is_err());
    // changing one that waits still goes
    db.ask_item(&party, &player, &ask("t1", &thing)).await.unwrap();
    // only they can take theirs back
    db.drop_item_request("t1", nobody).await.unwrap();
    assert_eq!(db.waiting_item_requests().await.unwrap().len(), 20);
    for n in 1..20 {
        db.drop_item_request(&format!("t{n}"), &player).await.unwrap();
    }

    // approved, with a change of the GM's; twice is the same item
    let mut item = q.draft.clone();
    (item.party, item.name) = (Some(party.clone()), "Bigger Boom".into());
    assert_eq!(db.save_item(&item).await.unwrap(), id);
    assert_eq!(db.save_item(&item).await.unwrap(), id);
    db.answer_item_request("a", Some(&item), " have fun ").await.unwrap();
    assert!(db.answer_item_request("a", None, "").await.is_err());
    assert!(db.ask_item(&party, &player, &ask("a", &boom)).await.is_err());
    let mine = db.item_requests_of(&player).await.unwrap();
    assert_eq!((mine[0].state, mine[0].answer.as_str(), mine[0].draft.name.as_str()), (AskState::Approved, "have fun", "Bigger Boom"));
    assert!(db.waiting_item_requests().await.unwrap().is_empty());

    // a mod for the book's pistol, in that campaign only, and a secret
    let mut sight = ItemDraft { name: "Glass Eye".into(), party: Some(party.clone()), ..ItemDraft::blank(ItemKind::WeaponMod) };
    if let What::WeaponMod(m) = &mut sight.what {
        m.fits = vec![pistol];
    }
    let sight_id = db.save_item(&sight).await.unwrap();
    let secret = db.save_item(&ItemDraft { name: "The Truth".into(), ..ItemDraft::blank(ItemKind::Gear) }).await.unwrap();
    let book = db.load_rulebook().await.unwrap();
    let offers = |party: &str, gm: bool| {
        let c = book.catalog(gm, party);
        c.shelves.iter().flat_map(|s| &s.groups).flat_map(|g| &g.items).any(|i| i.id == id)
    };
    assert!(offers(&party, false) && offers(&party, true) && !offers(nobody, false) && !offers(nobody, true));
    let fits = |party: &str| book.fits(ModKind::Weapon, pistol, party).unwrap().slots.iter().flat_map(|s| &s.mods).any(|m| m.id == sight_id);
    assert!(fits(&party) && !fits(nobody));
    // no roll finds it for another party's store
    assert_eq!(db.load_goods().await.unwrap().get("weapons", id).unwrap().rarity, None);

    // to a player's copy, where the campaign is another party
    let here: String = sqlx::query_scalar("SELECT id FROM parties WHERE id <> ?1 LIMIT 1").bind(nobody).fetch_one(pc.pool()).await.unwrap();
    let items = db.items_for(&party, &player).await.unwrap();
    let has = |items: &[ItemDraft], id: i64| items.iter().any(|d| d.id == Some(id));
    assert!(has(&items, id) && has(&items, sight_id) && !has(&items, secret));
    assert!(!has(&db.items_for(nobody, &player).await.unwrap(), id));
    assert!(pc.take_items(&items, Some(&here)).await.unwrap());
    assert!(!pc.take_items(&items, Some(&here)).await.unwrap());
    let there = pc.item_draft(ItemKind::Weapon, id).await.unwrap();
    assert_eq!((there.name.as_str(), there.party.as_deref()), ("Bigger Boom", Some(here.as_str())));
    let (a, b) = (db.load_item_details().await.unwrap(), pc.load_item_details().await.unwrap());
    let ammo = a.weapons[&id].ammo_id.unwrap();
    assert_eq!(b.weapons[&id].ammo_id, Some(ammo));
    assert!(b.ammo[&ammo].thrown && matches!(&there.what, What::Weapon(w) if w.shots == Shots::Itself));
    assert!(b.weapon_mod_slots[&pistol].iter().any(|s| s.mods.contains(&sight_id)));

    // a character with the secret on them brings it along, and loads there
    db.add_weapon(&hero, id).await.unwrap();
    db.set_stack(&hero, fallout_db::StackKind::Gear, secret, 1).await.unwrap();
    let items = db.items_for(&party, &player).await.unwrap();
    assert!(has(&items, secret));
    let r = db.load_character(&hero).await.unwrap();
    assert!(pc.replace_character(&r).await.is_err());
    pc.take_items(&items, Some(&here)).await.unwrap();
    pc.replace_character(&r).await.unwrap();
    let own: Vec<String> = pc.own_items_of(&hero).await.unwrap().into_iter().map(|(.., name)| name).collect();
    assert!(own.contains(&"Bigger Boom".to_string()) && own.contains(&"The Truth".to_string()), "{own:?}");
    // a host can't change the books here
    let mut fake = pc.item_draft(ItemKind::Weapon, pistol).await.unwrap();
    fake.name = "Junk".into();
    pc.take_items(&[fake], None).await.unwrap();
    assert_eq!(pc.item_draft(ItemKind::Weapon, pistol).await.unwrap().name, "10mm Pistol");
    // what the GM took away goes, but not from someone who has it
    pc.take_items(&[], Some(&here)).await.unwrap();
    assert!(pc.item_draft(ItemKind::WeaponMod, sight_id).await.is_err());
    assert!(pc.item_draft(ItemKind::Weapon, id).await.is_ok());
    for p in [path, copy] {
        let _ = std::fs::remove_file(&p);
    }
}

/// Needs FALLOUT_DB (works on a copy): what the server keeps of an NPC is what
/// comes back from the database, and one that's new here keeps its id.
#[tokio::test]
#[ignore]
async fn npcs_from_the_web() {
    use fallout_db::{CodexNpc, NpcChange, NpcDraft, NpcKind};
    let path = temp_copy("npcs_from_the_web");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let mut codex = db.codex().await.unwrap();
    let mut steps = Vec::new();
    for (i, n) in codex.clone().into_iter().enumerate() {
        // (all fields filled, and some with spaces)
        let say = |t: &str| Some(format!(" {t} \n"));
        let mut d = NpcDraft { id: None, name: format!("  Web {i} "), butcher: say("a"), junk: say("b"), salvage: Some("  ".into()), loot_note: say("c"), health_note: say("d"), special_note: say("e"), rank_override: say("f"), description: say("g"), ..n.draft }.with_id();
        (d.special[0], d.skills[3], d.tags[3], d.body, d.phys_loc[2], d.carry_weight) = (9, 4, true, 8, Some(3), Some(150));
        let id = d.id.clone().unwrap();
        db.save_npc(&d).await.unwrap();
        let back = db.npc_draft(d.kind, &id).await.unwrap();
        assert_eq!(back, d.tidy(), "{}", d.name);
        assert!(back.problem().is_none());
        steps.push(NpcChange { id: 0, kind: d.kind, npc: id.clone(), was: None, now: Some(d.tidy()) });
        db.delete_custom_npc(d.kind, &id).await.unwrap();
    }
    // step by step, a database and the server's text come to the same
    for s in &steps {
        s.apply(&mut codex, "Custom");
        assert_eq!(db.take_npc_change(s).await.unwrap(), None);
    }
    let text = |c: &[CodexNpc]| serde_json::to_string(c).unwrap();
    assert_eq!(text(&codex), text(&db.codex().await.unwrap()));
    // a page that's open: the same, one changed, one gone
    let mut own: Vec<CodexNpc> = codex.into_iter().filter(|n| n.book_id == 2).collect();
    assert!(!db.take_npcs(&own).await.unwrap());
    let gone = own.remove(3);
    own[0].draft.name = "Somebody Else".into();
    assert!(db.take_npcs(&own).await.unwrap() && !db.take_npcs(&own).await.unwrap());
    assert!(!db.npc_is_custom(gone.kind, &gone.id).await.unwrap());
    assert_eq!(db.npc_draft(own[0].kind, &own[0].id).await.unwrap().name, "Somebody Else");
    // a type nobody knows doesn't get in the way of the next step
    let odd = NpcChange { now: Some(NpcDraft { npc_type: 77, name: "Odd".into(), ..NpcDraft::new(NpcKind::Creature) }), npc: "-5".into(), kind: NpcKind::Creature, was: None, id: 0 };
    assert!(db.take_npc_change(&odd).await.unwrap().unwrap().contains("type"));
    db.pool().close().await;
    let _ = std::fs::remove_file(path);
}

/// Needs FALLOUT_DB (works on a copy): a table the server keeps is the same as
/// the one that comes back from the database.
#[tokio::test]
#[ignore]
async fn tables_from_the_web() {
    use fallout_db::{new_id, OwnTable, TableChange};
    let path = temp_copy("tables_from_the_web");
    migrate(&path).await.unwrap();
    let db = Db::open(&path).await.unwrap();
    let mut all = db.gm_tables().await.unwrap();
    assert!(all.every_own().is_empty());
    let loot = db.loot_tables().await.unwrap().into_iter().map(|t| OwnTable::Loot(fallout_core::loot::LootTable { id: new_id(), name: format!(" {} ", t.name), note: " x ".into(), ..t }));
    let encounters = db.encounter_tables().await.unwrap().into_iter().map(|t| OwnTable::Encounters(fallout_core::encounter_tables::EncounterTable { id: new_id(), ..t }));
    let steps: Vec<TableChange> = loot.chain(encounters).filter(|t| t.clone().tidy().problem().is_none()).map(|t| TableChange { id: 0, was: None, now: Some(t) }).collect();
    assert!(steps.len() > 60, "{}", steps.len());
    for s in &steps {
        all.apply(s);
        assert_eq!(db.take_table_change(s).await.unwrap(), None);
        assert_eq!(db.take_table_change(s).await.unwrap(), None);
    }
    let sorted = |mut l: Vec<OwnTable>| {
        l.sort_by_key(|t| t.id().to_string());
        l
    };
    let now = db.gm_tables().await.unwrap();
    assert_eq!(sorted(all.every_own()), sorted(now.every_own()));
    assert_eq!(all.places, now.places);
    // a page that's open: the same, one gone
    let mut own = all.every_own();
    assert!(!db.take_tables(&own).await.unwrap());
    let gone = own.remove(0);
    assert!(db.take_tables(&own).await.unwrap() && !db.take_tables(&own).await.unwrap());
    assert!(db.own_table(&gone).await.unwrap().is_none());
    db.pool().close().await;
    let _ = std::fs::remove_file(path);
}

/// Needs FALLOUT_DB (works on a copy): what the GM reads before accepting
/// offline changes. Nothing that differs goes unsaid.
#[tokio::test]
#[ignore]
async fn offline_changes_in_words() {
    let path = temp_copy("offline_words");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let id = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted).unwrap().id;
    let old = db.load_character(&id).await.unwrap();
    assert_eq!(db.character_changes(&old, &old).await.unwrap(), []);

    let mut new = old.clone();
    new.level += 1;
    new.perks.retain(|(p, _)| *p != 1);
    let ranks = old.perks.iter().find(|(p, _)| *p == 1).map_or(0, |(_, n)| *n);
    new.perks.push((1, ranks + 1));
    let gun = fallout_core::WeaponItem { weapon_id: 1, ..Default::default() };
    new.weapons.push(gun.clone());
    new.caps -= 5;
    new.notes.push_str("\nmet a ghoul");
    new.injuries[1] += 1;
    let told = db.character_changes(&old, &new).await.unwrap();
    let names = db.load_item_names().await.unwrap();
    let perk = db.load_perks().await.unwrap().into_iter().find(|p| p.id == 1).unwrap().name;
    let has = |part: &str, line: String| assert!(told.iter().any(|c| c.part == part && c.lines.contains(&line)), "{part}: {line} not in {told:?}");
    has("level", format!("level: {} -> {}", old.level, new.level));
    has("perks", format!("{perk}, ranks: {ranks} -> {}", ranks + 1));
    has("weapons", format!("+ {}", names.weapons[&1]));
    has("carried", format!("caps: {} -> {}", old.caps, new.caps));
    has("notes", "+ met a ghoul".into());
    has("condition", format!("injuries, Left Arm: {} -> {}", old.injuries[1], new.injuries[1]));
    assert_eq!(told.len(), 6, "{told:?}");

    // a mod on it is a change to that weapon, not another one
    let mut modded = new.clone();
    modded.weapons.last_mut().unwrap().mod_ids.push(1);
    let told = db.character_changes(&new, &modded).await.unwrap();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].lines, [format!("{0} -> {0} ({1})", names.weapons[&1], names.weapon_mods[&1])]);

    // what has no words of its own is still mentioned
    let mut flagged = old.clone();
    flagged.flagged.push(99);
    assert_eq!(db.character_changes(&old, &flagged).await.unwrap().len(), 1);
}

/// Every number on a weapon says where it comes from; Gladiator counts the
/// moment it's there; and a weapon or apparel can be copied, mods and all.
#[tokio::test]
#[ignore]
async fn weapons_explain_themselves_and_can_be_copied() {
    use fallout_db::play::{Change, OwnedKind};
    let path = temp_copy("explained");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let book = db.load_rulebook().await.unwrap();
    let find = |map: &std::collections::HashMap<i64, String>, name: &str| *map.iter().find(|(_, n)| *n == name).unwrap_or_else(|| panic!("no {name}")).0;
    let who = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted).unwrap();
    let mut r = db.load_character(&who.id).await.unwrap();
    let machete = find(&book.names.weapons, "Machete");
    let serrated = book.details.mods.iter().find(|(_, m)| m.name.contains("Serrated") && m.effects.iter().any(|e| e.contains("Persistent"))).map(|(id, _)| *id).unwrap();
    r.perks.retain(|(id, _)| *id != fallout_core::ids::perk::GLADIATOR);
    r.weapons = vec![fallout_core::WeaponItem { weapon_id: machete, mod_ids: vec![serrated], ..Default::default() }];
    db.replace_character(&r).await.unwrap();
    let r = db.load_character(&who.id).await.unwrap();
    let line = |r: &fallout_core::CharacterRecord| book.sheet(r, &[], "", "").unwrap().weapons.remove(0);
    let before = line(&r);
    assert!(before.why.iter().any(|l| l.starts_with("effects: ") && l.contains("by itself") && l.contains("Serrated")), "{:?}", before.why);
    let mut with = r.clone();
    with.perks.push((fallout_core::ids::perk::GLADIATOR, 2));
    let after = line(&with);
    let dice = |w: &str| w.split(' ').next().unwrap().parse::<i64>().unwrap();
    assert_eq!(dice(&after.damage), dice(&before.damage) + 2);
    assert!(after.why.iter().any(|l| l.starts_with("damage: ") && l.contains("+2 CD Gladiator (rank 2)")), "{:?}", after.why);

    let rules = book.rules();
    let mut rng = fallout_core::Rng::new(1);
    let copy = Change::Copy { kind: OwnedKind::Weapon, at: 0, id: machete };
    assert!(db.play(&r.id, &rules, &mut rng, &copy).await.unwrap().refused.is_none());
    let now = db.load_character(&r.id).await.unwrap();
    assert_eq!((now.weapons.len(), &now.weapons[1]), (2, &r.weapons[0]));
    // apparel goes in the pack
    let mut dressed = now.clone();
    let coat = *book.names.apparel.keys().min().unwrap();
    dressed.apparel = vec![fallout_core::OwnedApparel { apparel_id: coat, equipped: true, ..Default::default() }];
    db.replace_character(&dressed).await.unwrap();
    let copy = Change::Copy { kind: OwnedKind::Apparel, at: 0, id: coat };
    assert!(db.play(&r.id, &rules, &mut rng, &copy).await.unwrap().refused.is_none());
    let worn: Vec<bool> = db.load_character(&r.id).await.unwrap().apparel.iter().map(|a| a.equipped).collect();
    assert_eq!(worn, [true, false]);
    // something that isn't there any more
    let gone = Change::Copy { kind: OwnedKind::Weapon, at: 7, id: machete };
    assert!(!matches!(db.play(&r.id, &rules, &mut rng, &gone).await, Ok(p) if p.refused.is_none()));
    let _ = std::fs::remove_file(path);
}

/// The perks that need to know what's worn, carried or eaten, on the real
/// items (8.26.0).
#[tokio::test]
#[ignore]
async fn perks_know_the_gear_and_the_food() {
    use fallout_core::ids::perk;
    use fallout_core::OwnedApparel;
    use fallout_db::play::{Change, OwnedKind};
    let path = temp_copy("perks_and_gear");
    let db = Db::open_and_migrate(&path).await.unwrap();
    let book = db.load_rulebook().await.unwrap();
    let d = &book.details;
    let armor = |name: &str| *book.names.apparel.iter().find(|(_, n)| *n == name).unwrap_or_else(|| panic!("no {name}")).0;
    let who = db.list_characters().await.unwrap().into_iter().find(|c| c.accepted).unwrap();
    let mut r = db.load_character(&who.id).await.unwrap();
    (r.origin_id, r.trait_ids, r.apparel, r.weapons) = (1, Vec::new(), Vec::new(), Vec::new());
    (r.junk, r.rad_points) = ([0, 0, 0], 0);
    let on = |names: &[&str]| -> Vec<OwnedApparel> { names.iter().map(|n| OwnedApparel { apparel_id: armor(n), equipped: true, ..Default::default() }).collect() };
    let facts = |r: &fallout_core::CharacterRecord| book.rules().facts(r).unwrap();

    // a set: all of one type, on every place that type is made for
    let set = ["Leather Torso", "Leather Left Arm", "Leather Right Arm", "Leather Left Leg", "Leather Right Leg"];
    for (worn, full) in [
        (set.to_vec(), true),
        (set[1..].to_vec(), false),
        ([&set[1..], &["Leather, Sturdy Torso"]].concat(), false),
        (vec!["Recon All"], true),
        (vec!["Legatus Helmet Head"], false),
        (vec!["Tough Clothing"], false),
    ] {
        r.apparel = on(&worn);
        assert_eq!(facts(&r).full_set, full, "{worn:?}");
    }

    // Sturdy Frame: only what's worn, a quarter less a rank
    r.apparel = on(&["Metal, Heavy Torso"]);
    r.perks = vec![];
    let whole = fallout_db::rows::total_weight(&r, &facts(&r), d);
    r.perks = vec![(perk::STURDY_FRAME, 2)];
    assert_eq!(fallout_db::rows::total_weight(&r, &facts(&r), d), whole - 11);
    r.apparel[0].equipped = false;
    assert_eq!(fallout_db::rows::total_weight(&r, &facts(&r), d), whole);

    // Stabilized: in a frame
    let minigun = *book.names.weapons.iter().find(|(_, n)| *n == "Minigun").unwrap().0;
    r.perks = vec![(perk::STABILIZED, 1)];
    r.weapons = vec![fallout_core::WeaponItem { weapon_id: minigun, ..Default::default() }];
    let line = |r: &fallout_core::CharacterRecord| book.sheet(r, &[], "", "").unwrap().weapons.remove(0);
    let before = line(&r);
    r.apparel = on(&["Power Armor Frame"]);
    assert!(facts(&r).power_armor);
    let after = line(&r);
    assert_ne!(before.effects, after.effects);
    assert!(after.why.iter().any(|l| l.contains("Piercing") && l.contains("Stabilized")), "{:?}", after.why);

    // every food the perks name is in the books
    let consumables = db.load_consumables().await.unwrap();
    let helped = |id: i64| consumables.values().filter(|c| !fallout_core::for_perks(c, |p| u32::from(p == id)).1.is_empty()).count();
    assert_eq!([perk::OLD_WORLD_GOURMET, perk::TRIM_THE_FAT, perk::BLOODSUCKER, perk::COLA_NUT, perk::PHARMACIST].map(helped), [16, 19, 3, 5, 2]);

    // and eating goes by them
    let cram = consumables.values().find(|c| c.name == "Cram").unwrap();
    (r.perks, r.apparel, r.weapons) = (vec![(perk::OLD_WORLD_GOURMET, 1), (perk::FAST_METABOLISM, 2)], Vec::new(), Vec::new());
    (r.current_health, r.consumables, r.level) = (1, vec![(cram.id, 1)], 20);
    db.replace_character(&r).await.unwrap();
    let out = db.play(&r.id, &book.rules(), &mut fallout_core::Rng::new(3), &Change::Use { id: cram.id }).await.unwrap();
    assert!(out.notes.iter().any(|n| n.contains("Old World Gourmet, Fast Metabolism")), "{:?}", out.notes);
    let now = db.load_character(&r.id).await.unwrap();
    assert_eq!((now.current_health, now.rad_points), (1 + 5 + 2 + 2, 0));
    let _ = (OwnedKind::Weapon, std::fs::remove_file(path));
}
