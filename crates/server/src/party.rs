//! A party at the table (8.10.0): the GM sees every character on one page,
//! changes what changes in play, and hands out XP, caps and things. The
//! changes are the sheet's own (`fallout_db::play`), with the same history.

use axum::extract::{Path, Query, State};
use axum::Json;
use fallout_core::encounter_tables::party_level;
use fallout_core::rewards::{challenge_xp, quest_xp};
use fallout_core::{adjust, CharacterRecord};
use fallout_db::play::{Change, LimbLine, Played, Rulebook, Sheet, SkillLine, Special, Told};
use fallout_db::{Db, NIL_ID};
use serde::{Deserialize, Serialize};

use crate::session::{Gm, User};
use crate::sheet::{change, remember, remembered, rulebook, Known, AT_ONCE};
use crate::{bad, not_found, secrets, Answer, App, Shared};

/// What a finished quest is worth to this party.
#[derive(Serialize)]
struct Reward {
    name: &'static str,
    xp: i64,
    text: &'static str,
}

#[derive(Serialize)]
struct Fellow {
    id: String,
    name: String,
    role: &'static str,
    health: i64,
    max_health: i64,
    luck: i64,
    injuries: Vec<String>,
}

/// A character as the GM needs them at a glance; the rest is on their sheet.
#[derive(Serialize)]
struct Member {
    id: String,
    name: String,
    player: String,
    origin: String,
    level: u32,
    xp: u64,
    xp_left: i64,
    caps: i64,
    health: i64,
    max_health: i64,
    full_health: i64,
    luck: i64,
    max_luck: i64,
    rads: i64,
    defense: i32,
    initiative: i32,
    melee: i32,
    poison: String,
    fatigue: i64,
    /// Addictions, diseases, what's active and which perks are at work.
    states: Vec<Told>,
    special: Vec<Special>,
    skills: Vec<SkillLine>,
    limbs: Vec<LimbLine>,
    weapons: Vec<Told>,
    /// "ammo": ".38 x20, 10mm x5"
    things: Vec<Told>,
    companions: Vec<Fellow>,
}

#[derive(Serialize)]
pub struct Table {
    /// Of all this, as on a sheet.
    rev: String,
    id: String,
    name: String,
    ap: i64,
    max_ap: i64,
    gm_ap: i64,
    level: i64,
    rewards: Vec<Reward>,
    members: Vec<Member>,
    /// Characters that aren't finished yet.
    unfinished: Vec<String>,
}

fn told(name: &str, text: String) -> Told {
    Told { name: name.into(), text, of: None }
}

fn member(s: Sheet, companions: Vec<Fellow>) -> Member {
    let mut states = [s.addictions, s.diseases, s.effects].concat();
    states.extend(s.states.into_iter().map(|t| told(&t, String::new())));
    let weapons = s.weapons.iter().map(|w| {
        let mut text = format!("{} {}, {} TN {}", w.damage, w.kind, w.skill, w.target);
        if !w.range.is_empty() {
            text.push_str(&format!(", {}", w.range));
        }
        if w.loaded.is_some() {
            text.push_str(&format!(", {} {}", w.have, w.ammo));
        }
        told(&w.name, text)
    });
    let list = |of: &[fallout_db::play::Stack]| of.iter().map(|x| if x.have == 1 { x.name.clone() } else { format!("{} x{}", x.name, x.have) }).collect::<Vec<_>>();
    let things = [
        ("worn", s.apparel.iter().filter(|a| a.on).map(|a| a.name.clone()).collect()),
        ("ammo", list(&s.ammo)),
        ("consumables", list(&s.consumables)),
        ("gear", list(&s.gear)),
        ("misc", s.misc.iter().map(|m| m.text.clone()).collect()),
        ("junk", ["common", "uncommon", "rare"].iter().zip(s.junk).filter(|(_, n)| *n > 0).map(|(k, n)| format!("{n} {k}")).collect()),
    ];
    Member {
        weapons: weapons.collect(),
        things: things.into_iter().filter(|(_, l): &(_, Vec<String>)| !l.is_empty()).map(|(k, l)| told(k, l.join(", "))).collect(),
        id: s.id,
        name: s.name,
        player: s.player,
        origin: s.origin.name,
        level: s.level,
        xp: s.xp,
        xp_left: s.xp_left,
        caps: s.caps,
        health: s.health,
        max_health: s.max_health,
        full_health: s.full_health,
        luck: s.luck,
        max_luck: s.max_luck,
        rads: s.rads,
        defense: s.defense,
        initiative: s.initiative,
        melee: s.melee,
        poison: s.poison,
        fatigue: s.fatigue,
        states,
        special: s.special,
        skills: s.skills,
        limbs: s.limbs,
        companions,
    }
}

pub async fn members(db: &Db, party: &str) -> Answer<Vec<CharacterRecord>> {
    let mut out = Vec::new();
    for c in db.list_characters().await?.into_iter().filter(|c| c.party_id == party) {
        out.push(db.load_character(&c.id).await?);
    }
    Ok(out)
}

async fn table(db: &Db, book: &Rulebook, id: &str) -> Answer<Table> {
    let titles: std::collections::HashMap<String, String> = db.party_npcs(id).await?.iter().map(|n| (n.id.clone(), n.title())).collect();
    let party = db.load_parties().await?.into_iter().find(|p| p.id == id && id != NIL_ID).ok_or_else(not_found)?;
    let players = db.load_players().await?;
    let all = members(db, id).await?;
    let level = party_level(&all.iter().map(|r| i64::from(r.level)).collect::<Vec<_>>());
    let (mut out, mut unfinished) = (Vec::new(), Vec::new());
    for r in &all {
        if !r.accepted {
            unfinished.push(r.name.clone());
            continue;
        }
        let player = players.iter().find(|p| p.id == r.player_id && p.id != NIL_ID).map(|p| p.username.as_str()).unwrap_or_default();
        let fellows = db.companions(r).await?.into_iter().map(|c| Fellow {
            // (only the GM gets this page: it can say what they are)
            name: titles.get(&c.id).cloned().unwrap_or(c.name),
            id: c.id,
            role: c.role,
            health: c.health,
            max_health: c.max_health,
            luck: c.luck,
            injuries: c.injuries,
        });
        out.push(member(book.sheet(r, &db.load_effects(&r.id).await?, player, &party.name)?, fellows.collect()));
    }
    let reward = |name, xp, text| Reward { name, xp, text };
    let without = "overcome without a fight";
    let (ap, gm_ap) = db.load_party_ap(id).await?;
    let mut now = Table {
        rev: String::new(),
        id: party.id,
        name: party.name,
        ap,
        max_ap: db.party_ap_max(id).await?,
        gm_ap,
        level,
        rewards: vec![
            reward("a minor quest", quest_xp(level, false), "one or two sessions"),
            reward("a major quest", quest_xp(level, true), "three to five sessions"),
            reward("a challenge, difficulty 3", challenge_xp(level, 3), without),
            reward("a challenge, difficulty 4", challenge_xp(level, 4), without),
            reward("a challenge, difficulty 5", challenge_xp(level, 5), without),
        ],
        members: out,
        unfinished,
    };
    now.rev = secrets::hash(&serde_json::to_string(&now).map_err(crate::broken)?)[..22].to_string();
    Ok(now)
}

pub async fn read(State(app): State<Shared>, _: Gm, Path(id): Path<String>, Query(known): Query<Known>) -> Answer<Json<Option<Table>>> {
    let db = app.game().await?;
    let now = table(&db, &*rulebook(&app, &db).await?, &id).await?;
    Ok(Json((now.rev != known.rev).then_some(now)))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Pool {
    Ap,
    GmAp,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Done {
    /// The same for each of them.
    Each {
        who: Vec<String>,
        #[serde(flatten)]
        change: Change,
    },
    Pool {
        #[serde(rename = "do")]
        pool: Pool,
        by: i64,
    },
}

#[derive(Deserialize)]
pub struct Play {
    changes: Vec<Done>,
    /// As on a sheet: sent again, it's the same one.
    #[serde(default)]
    once: String,
}

#[derive(Serialize)]
pub struct Answered {
    #[serde(flatten)]
    table: Table,
    played: serde_json::Value,
    problem: Option<String>,
}

/// One change for everybody in it. The ones it can't be made for don't hold up
/// the others.
async fn each(app: &App, db: &Db, book: &Rulebook, user: &User, party: &str, who: &[String], what: &Change) -> Answer<Played> {
    let mut out = Played::default();
    let mut not: Vec<String> = Vec::new();
    for id in who {
        let r = match db.load_character(id).await {
            Ok(r) if r.party_id == party && r.accepted => r,
            Ok(r) => {
                not.push(format!("{} isn't playing in this party", r.name));
                continue;
            }
            Err(fallout_db::DbError::NotFound(_)) => {
                not.push("one of them is gone".into());
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let (played, problem) = change(app, db, book, user, &r, std::slice::from_ref(what)).await?;
        let name = |text: String| if who.len() > 1 { format!("{}: {text}", r.name) } else { text };
        not.extend(problem.map(name));
        for p in played {
            out.notes.extend(p.notes.into_iter().map(name));
            not.extend(p.refused.map(name));
        }
    }
    out.refused = (!not.is_empty()).then(|| not.join("; "));
    Ok(out)
}

pub async fn play(State(app): State<Shared>, Gm(user): Gm, Path(id): Path<String>, Json(p): Json<Play>) -> Answer<Json<Answered>> {
    let taps: usize = p.changes.iter().map(|c| if let Done::Each { who, .. } = c { who.len() } else { 1 }).sum();
    if p.changes.len() > AT_ONCE || taps > AT_ONCE * 4 {
        return Err(bad("that's too much at once"));
    }
    if p.once.len() > 64 {
        return Err(bad("that isn't a name for a change"));
    }
    let _writing = app.writing.lock().await;
    let db = app.game().await?;
    let book = rulebook(&app, &db).await?;
    // (is there such a party?)
    table(&db, &book, &id).await?;
    let once = format!("{} party {id} {}", user.id, p.once);
    if !p.once.is_empty() {
        if let Some((_, played, problem)) = remembered(&app, &once).await {
            return Ok(Json(Answered { table: table(&db, &book, &id).await?, played, problem }));
        }
    }
    let mut played = Vec::new();
    for c in &p.changes {
        played.push(match c {
            Done::Each { who, change } => each(&app, &db, &book, &user, &id, who, change).await?,
            Done::Pool { pool, by } => {
                let (mut ap, mut gm) = db.load_party_ap(&id).await?;
                let by = (*by).clamp(-1000, 1000);
                match pool {
                    // (more than the most stays, until it's spent)
                    Pool::Ap => ap = adjust(ap, by, 0, db.party_ap_max(&id).await?.max(ap)),
                    Pool::GmAp => gm = adjust(gm, by, 0, 1000),
                }
                db.set_party_ap(&id, ap, gm).await?;
                Played::default()
            }
        });
    }
    let played = serde_json::to_value(played).map_err(crate::broken)?;
    if !p.once.is_empty() {
        remember(&app, (once, played.clone(), None)).await;
    }
    Ok(Json(Answered { table: table(&db, &book, &id).await?, played, problem: None }))
}
