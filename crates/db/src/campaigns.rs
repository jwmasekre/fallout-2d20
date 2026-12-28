//! Campaigns being written (7.4.0). Everything is saved row by row, so that
//! the builder and the main program can be open at the same time.

use std::collections::BTreeMap;

use fallout_core::campaign::{Campaign, Entry, EntryKind, Kind, Link, LinkKind, LogKind, LogLine, Node, Outline, Status};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection};

use crate::{Db, DbError, Encounter, NpcKind};

fn read<T: serde::de::DeserializeOwned>(r: &SqliteRow, column: &str) -> Result<T, DbError> {
    serde_json::from_str(&r.try_get::<String, _>(column)?).map_err(|e| DbError::Invalid(format!("the campaign's {column} can't be read: {e}")))
}

fn write<T: serde::Serialize>(v: &T) -> Result<String, DbError> {
    serde_json::to_string(v).map_err(|e| DbError::Invalid(e.to_string()))
}

fn word<T>(r: &SqliteRow, column: &str, from: impl Fn(&str) -> Option<T>) -> Result<T, DbError> {
    let text: String = r.try_get(column)?;
    from(&text).ok_or_else(|| DbError::Invalid(format!("\"{text}\" isn't a {column} this version knows")))
}

fn row_to_campaign(r: &SqliteRow) -> Result<Campaign, DbError> {
    Ok(Campaign {
        id: r.try_get("id")?,
        party_id: r.try_get("party_id")?,
        name: r.try_get("name")?,
        template: r.try_get("template")?,
        start_level: r.try_get("start_level")?,
        characters: r.try_get("characters")?,
        end_level: r.try_get("end_level")?,
        milestones: r.try_get("milestones")?,
        session: r.try_get("session")?,
        slots: read::<BTreeMap<String, String>>(r, "slots")?,
    })
}

fn row_to_node(r: &SqliteRow) -> Result<Node, DbError> {
    let (x, y): (Option<f64>, Option<f64>) = (r.try_get("map_x")?, r.try_get("map_y")?);
    Ok(Node {
        id: r.try_get("id")?,
        parent: r.try_get("parent")?,
        kind: word(r, "kind", Kind::from_text)?,
        sort: r.try_get("sort")?,
        title: r.try_get("title")?,
        guide: r.try_get("guide")?,
        optional: r.try_get("optional")?,
        expected: r.try_get("expected")?,
        major: r.try_get("major")?,
        level: r.try_get("level")?,
        level_to: r.try_get("level_to")?,
        milestone: r.try_get("milestone")?,
        allowance: r.try_get("allowance")?,
        status: word(r, "status", Status::from_text)?,
        slots: read(r, "slots")?,
        fight: read(r, "fight")?,
        entries: read(r, "entries")?,
        place: x.zip(y).map(|(x, y)| (x as f32, y as f32)),
    })
}

async fn put_campaign(c: &mut SqliteConnection, v: &Campaign) -> Result<(), DbError> {
    if v.name.trim().is_empty() {
        return Err(DbError::Invalid("give the campaign a name".into()));
    }
    sqlx::query(
        "INSERT INTO campaigns (id, party_id, name, template, start_level, characters, end_level, milestones, session, slots)
         VALUES (?1, (SELECT id FROM parties WHERE id = ?2), ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT (id) DO UPDATE SET party_id = excluded.party_id, name = ?3, template = ?4, start_level = ?5, characters = ?6,
            end_level = ?7, milestones = ?8, session = ?9, slots = ?10",
    )
    .bind(&v.id)
    .bind(&v.party_id)
    .bind(v.name.trim())
    .bind(&v.template)
    .bind(v.start_level)
    .bind(v.characters)
    .bind(v.end_level)
    .bind(v.milestones)
    .bind(v.session)
    .bind(write(&v.slots)?)
    .execute(c)
    .await?;
    Ok(())
}

async fn put_node(c: &mut SqliteConnection, campaign: &str, n: &Node) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO campaign_nodes (id, campaign_id, parent, kind, sort, title, guide, optional, expected, major, level, level_to,
            milestone, allowance, status, slots, fight, entries, map_x, map_y)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
         ON CONFLICT (id) DO UPDATE SET parent = ?3, kind = ?4, sort = ?5, title = ?6, guide = ?7, optional = ?8, expected = ?9,
            major = ?10, level = ?11, level_to = ?12, milestone = ?13, allowance = ?14, status = ?15, slots = ?16, fight = ?17,
            entries = ?18, map_x = ?19, map_y = ?20",
    )
    .bind(&n.id)
    .bind(campaign)
    .bind(&n.parent)
    .bind(n.kind.as_str())
    .bind(n.sort)
    .bind(&n.title)
    .bind(&n.guide)
    .bind(n.optional)
    .bind(n.expected)
    .bind(n.major)
    .bind(n.level)
    .bind(n.level_to)
    .bind(n.milestone)
    .bind(n.allowance)
    .bind(n.status.as_str())
    .bind(write(&n.slots)?)
    .bind(write(&n.fight)?)
    .bind(write(&n.entries)?)
    .bind(n.place.map(|p| f64::from(p.0)))
    .bind(n.place.map(|p| f64::from(p.1)))
    .execute(c)
    .await?;
    Ok(())
}

async fn put_link(c: &mut SqliteConnection, campaign: &str, l: &Link) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO campaign_links (id, campaign_id, from_node, to_node, kind, label, likely) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (id) DO UPDATE SET from_node = ?3, to_node = ?4, kind = ?5, label = ?6, likely = ?7",
    )
    .bind(&l.id)
    .bind(campaign)
    .bind(&l.from)
    .bind(&l.to)
    .bind(l.kind.as_str())
    .bind(&l.label)
    .bind(l.likely)
    .execute(c)
    .await?;
    Ok(())
}

async fn put_entry(c: &mut SqliteConnection, campaign: &str, e: &Entry) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO campaign_entries (id, campaign_id, kind, name, notes, source_kind, source_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (id) DO UPDATE SET kind = ?3, name = ?4, notes = ?5, source_kind = ?6, source_id = ?7",
    )
    .bind(&e.id)
    .bind(campaign)
    .bind(e.kind.as_str())
    .bind(&e.name)
    .bind(&e.notes)
    .bind(e.source.as_ref().map(|s| &s.0))
    .bind(e.source.as_ref().map(|s| &s.1))
    .execute(c)
    .await?;
    Ok(())
}

async fn put_log(c: &mut SqliteConnection, campaign: &str, l: &LogLine) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO campaign_log (id, campaign_id, session, date, node, kind, text) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (id) DO UPDATE SET session = ?3, date = ?4, node = ?5, kind = ?6, text = ?7",
    )
    .bind(&l.id)
    .bind(campaign)
    .bind(l.session)
    .bind(&l.date)
    .bind(&l.node)
    .bind(l.kind.as_str())
    .bind(&l.text)
    .execute(c)
    .await?;
    Ok(())
}

impl Db {
    pub async fn campaigns(&self) -> Result<Vec<Campaign>, DbError> {
        let rows = sqlx::query("SELECT * FROM campaigns ORDER BY id DESC").fetch_all(self.pool()).await?;
        rows.iter().map(row_to_campaign).collect()
    }

    /// The ones for a party.
    pub async fn campaign_ids(&self, party_id: &str) -> Result<Vec<String>, DbError> {
        Ok(sqlx::query_scalar("SELECT id FROM campaigns WHERE party_id = ?1 ORDER BY id").bind(party_id).fetch_all(self.pool()).await?)
    }

    /// And those that aren't for one, or not any more.
    pub async fn campaigns_without_party(&self) -> Result<Vec<String>, DbError> {
        Ok(sqlx::query_scalar("SELECT id FROM campaigns WHERE party_id IS NULL ORDER BY id").fetch_all(self.pool()).await?)
    }

    /// A campaign with everything in it.
    pub async fn campaign_outline(&self, id: &str) -> Result<Outline, DbError> {
        // one moment in time, with the other program open
        let mut tx = self.pool().begin().await?;
        Self::outline_in(&mut tx, id).await
    }

    pub(crate) async fn outline_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, id: &str) -> Result<Outline, DbError> {
        let row = sqlx::query("SELECT * FROM campaigns WHERE id = ?1").bind(id).fetch_optional(&mut **tx).await?;
        let campaign = row_to_campaign(&row.ok_or_else(|| DbError::NotFound("that campaign".into()))?)?;
        let nodes = sqlx::query("SELECT * FROM campaign_nodes WHERE campaign_id = ?1 ORDER BY sort, id").bind(id).fetch_all(&mut **tx).await?;
        let links = sqlx::query("SELECT * FROM campaign_links WHERE campaign_id = ?1 ORDER BY id").bind(id).fetch_all(&mut **tx).await?;
        let entries = sqlx::query("SELECT * FROM campaign_entries WHERE campaign_id = ?1 ORDER BY id").bind(id).fetch_all(&mut **tx).await?;
        let log = sqlx::query("SELECT * FROM campaign_log WHERE campaign_id = ?1 ORDER BY session, id").bind(id).fetch_all(&mut **tx).await?;
        Ok(Outline {
            campaign,
            nodes: nodes.iter().map(row_to_node).collect::<Result<_, _>>()?,
            links: links
                .iter()
                .map(|r| {
                    Ok(Link {
                        id: r.try_get("id")?,
                        from: r.try_get("from_node")?,
                        to: r.try_get("to_node")?,
                        kind: word(r, "kind", LinkKind::from_text)?,
                        label: r.try_get("label")?,
                        likely: r.try_get("likely")?,
                    })
                })
                .collect::<Result<_, DbError>>()?,
            entries: entries
                .iter()
                .map(|r| {
                    Ok(Entry {
                        id: r.try_get("id")?,
                        kind: word(r, "kind", EntryKind::from_text)?,
                        name: r.try_get("name")?,
                        notes: r.try_get("notes")?,
                        source: r.try_get::<Option<String>, _>("source_kind")?.zip(r.try_get("source_id")?),
                    })
                })
                .collect::<Result<_, DbError>>()?,
            log: log
                .iter()
                .map(|r| {
                    Ok(LogLine {
                        id: r.try_get("id")?,
                        session: r.try_get("session")?,
                        date: r.try_get("date")?,
                        node: r.try_get("node")?,
                        kind: word(r, "kind", LogKind::from_text)?,
                        text: r.try_get("text")?,
                    })
                })
                .collect::<Result<_, DbError>>()?,
        })
    }

    /// Everything in it goes too.
    pub async fn delete_campaign(&self, id: &str) -> Result<(), DbError> {
        sqlx::query("DELETE FROM campaigns WHERE id = ?1").bind(id).execute(self.pool()).await?;
        Ok(())
    }

    /// A campaign that was just made.
    pub async fn create_campaign(&self, o: &Outline) -> Result<(), DbError> {
        self.save_campaign_changes(&Outline::default(), o).await
    }

    /// Writes what's different between two versions of a campaign, all of it
    /// or none.
    pub async fn save_campaign_changes(&self, before: &Outline, now: &Outline) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::save_campaign_in(&mut tx, before, now).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn save_campaign_in(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, before: &Outline, now: &Outline) -> Result<(), DbError> {
        let id = now.campaign.id.as_str();
        if before.campaign != now.campaign {
            put_campaign(&mut *tx, &now.campaign).await?;
        }
        // a new one inside another new one comes after it
        let mut nodes: Vec<&Node> = now.nodes.iter().filter(|n| before.node(&n.id) != Some(n)).collect();
        nodes.sort_by_cached_key(|n| now.lineage(&n.id).len());
        for n in nodes {
            put_node(&mut *tx, id, n).await?;
        }
        for l in now.links.iter().filter(|l| !before.links.contains(l)) {
            put_link(&mut *tx, id, l).await?;
        }
        for e in now.entries.iter().filter(|e| !before.entries.contains(e)) {
            put_entry(&mut *tx, id, e).await?;
        }
        for l in now.log.iter().filter(|l| !before.log.contains(l)) {
            put_log(&mut *tx, id, l).await?;
        }
        // what moved out of a deleted node has moved by now
        let gone = [
            ("campaign_log", before.log.iter().map(|l| &l.id).filter(|i| now.log.iter().all(|l| l.id != **i)).collect::<Vec<_>>()),
            ("campaign_entries", before.entries.iter().map(|e| &e.id).filter(|i| now.entry(i).is_none()).collect()),
            ("campaign_links", before.links.iter().map(|l| &l.id).filter(|i| now.links.iter().all(|l| l.id != **i)).collect()),
            ("campaign_nodes", before.nodes.iter().map(|n| &n.id).filter(|i| now.node(i).is_none()).collect()),
        ];
        for (table, ids) in gone {
            for i in ids {
                sqlx::query(&format!("DELETE FROM {table} WHERE id = ?1")).bind(i).execute(&mut **tx).await?;
            }
        }
        Ok(())
    }

    /// Today's date where they are ("2026-12-23").
    pub async fn today(&self) -> Result<String, DbError> {
        Ok(sqlx::query_scalar("SELECT date('now', 'localtime')").fetch_one(self.pool()).await?)
    }

    /// An encounter with these NPCs in it, waiting in the party's list:
    /// (kind, id in the codex, name, how many). One that can't be read
    /// anymore stops it before anything is made.
    pub async fn stage_fight(&self, party_id: &str, name: &str, notes: &str, npcs: &[(NpcKind, String, String, i64)]) -> Result<Encounter, DbError> {
        let mut drafts = Vec::new();
        for (kind, id, called, count) in npcs {
            let draft = self.npc_draft(*kind, id).await.map_err(|e| DbError::Invalid(format!("{called}: {e}")))?;
            drafts.push((draft, called, *count));
        }
        let mut enc = self.create_encounter(party_id, name).await?;
        enc.notes = notes.to_string();
        self.save_encounter(&enc).await?;
        for (draft, called, count) in drafts {
            self.add_npcs(&enc.id, draft, called, count).await?;
        }
        Ok(enc)
    }
}
