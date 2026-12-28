//! A campaign on two sides (8.23.0): the campaign builder's, and the GM's
//! browser. Row by row, as they're saved: what was changed on one side only is
//! taken over, and for what both changed this side's counts, answer by answer.
//! Something deleted on one side but changed on the other stays.
//!
//! Also for the builder itself, when the database changed under it.

use std::collections::BTreeSet;

use fallout_core::campaign::{Node, Outline};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::pieces::Kinds;
use crate::web_places::{picked, together, PlaceKind};
use crate::{Db, DbError};

const KINDS: Kinds = Kinds { whole: &["fight"], sums: &[], lists: &["entries"] };

pub fn campaign_text(o: &Outline) -> String {
    let mut o = o.clone();
    o.tidy();
    serde_json::to_string(&o).unwrap_or_default()
}

/// Only a party's goes to the server.
pub fn campaign_from_text(text: &str) -> Result<Outline, DbError> {
    let no = |why: &str| DbError::Invalid(format!("that isn't a campaign: {why}"));
    let mut o: Outline = serde_json::from_str(text).map_err(|e| no(&e.to_string()))?;
    o.campaign.name = o.campaign.name.trim().to_string();
    if o.campaign.id.is_empty() || o.campaign.name.is_empty() {
        return Err(no("it has no name"));
    }
    if o.campaign.party_id.as_deref().is_none_or(str::is_empty) {
        return Err(no("it's for no party"));
    }
    if !sound(&o) {
        return Err(no("a part of it is in something that isn't there"));
    }
    o.tidy();
    Ok(o)
}

/// Whether everything is somewhere, and nothing is inside itself.
fn sound(o: &Outline) -> bool {
    let ids: BTreeSet<&str> = o.nodes.iter().map(|n| n.id.as_str()).collect();
    ids.len() == o.nodes.len()
        && o.nodes.iter().all(|n| o.lineage(&n.id).last().is_some_and(|top| top.parent.is_none()))
        && o.links.iter().all(|l| ids.contains(l.from.as_str()) && ids.contains(l.to.as_str()))
        && o.log.iter().all(|l| l.node.as_deref().is_none_or(|n| ids.contains(n)))
}

fn rows<T: Serialize + DeserializeOwned + Clone + PartialEq>(id: impl Fn(&T) -> &str, here: &[T], was: &[T], there: &[T]) -> Vec<T> {
    let find = |list: &[T], i: &str| list.iter().find(|x| id(x) == i).cloned();
    let ids: BTreeSet<&str> = here.iter().chain(there).map(&id).collect();
    let one = |i: &str| match (find(here, i), find(was, i), find(there, i)) {
        (Some(h), Some(w), Some(t)) => Some(together(&KINDS, &h, &w, &t)),
        (Some(h), None, _) => Some(h),
        (None, None, t) => t,
        // deleted on one side: gone, unless the other went on with it
        (Some(x), w, None) | (None, w, Some(x)) => Some(x).filter(|x| Some(x) != w.as_ref()),
        (None, _, None) => None,
    };
    ids.into_iter().filter_map(one).collect()
}

/// `here`, with what was done to it elsewhere between `was` and `there`.
pub fn with_pages(here: &Outline, was: &Outline, there: &Outline) -> Outline {
    let mut campaign = together(&KINDS, &here.campaign, &was.campaign, &there.campaign);
    campaign.party_id = picked(&here.campaign.party_id, &was.campaign.party_id, &there.campaign.party_id);
    let mut o = Outline {
        campaign,
        nodes: rows(|n| &n.id, &here.nodes, &was.nodes, &there.nodes),
        links: rows(|l| &l.id, &here.links, &was.links, &there.links),
        entries: rows(|e| &e.id, &here.entries, &was.entries, &there.entries),
        log: rows(|l| &l.id, &here.log, &was.log, &there.log),
    };
    // each was moved into the other: as they are here
    let round = |o: &Outline, n: &Node| o.lineage(&n.id).last().is_some_and(|top| top.parent.as_deref().is_some_and(|p| o.node(p).is_some()));
    let lost: Vec<String> = o.nodes.iter().filter(|n| round(&o, n)).map(|n| n.id.clone()).collect();
    for id in lost {
        if let (Some(n), Some(h)) = (o.node_mut(&id), here.node(&id)) {
            n.parent = h.parent.clone();
        }
    }
    // what somebody went on with keeps what it's in
    while let Some(id) = o.nodes.iter().filter_map(|n| n.parent.as_deref()).find(|p| o.node(p).is_none()).map(str::to_string) {
        match [here, there, was].iter().find_map(|x| x.node(&id)) {
            Some(n) => o.nodes.push(n.clone()),
            None => return here.clone(),
        }
    }
    let ids: BTreeSet<String> = o.nodes.iter().map(|n| n.id.clone()).collect();
    o.links.retain(|l| ids.contains(&l.from) && ids.contains(&l.to));
    for l in &mut o.log {
        l.node.take_if(|n| !ids.contains(n));
    }
    let cast: BTreeSet<String> = o.entries.iter().map(|e| e.id.clone()).collect();
    for n in &mut o.nodes {
        n.entries.retain(|e| cast.contains(e));
    }
    o.tidy();
    if sound(&o) { o } else { here.clone() }
}

impl Db {
    /// Notes what one is at `host`, and saves it as it became here, if it's
    /// still as it was (`None`: not here): both or neither.
    pub async fn agree_campaign(&self, id: &str, host: &str, agreed: &str, now: Option<(Option<&Outline>, &Outline)>) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        Self::note_agreed(&mut tx, PlaceKind::Campaign, id, host, agreed).await?;
        if let Some((was, now)) = now {
            // (written already, so nobody else does)
            let here = Self::outline_in(&mut tx, id).await;
            let before = here.as_ref().ok().cloned().unwrap_or_default();
            Self::still(was, here)?;
            Self::save_campaign_in(&mut tx, &before, now).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Takes over one from the other side, whatever was here.
    pub async fn put_campaign(&self, o: &Outline) -> Result<(), DbError> {
        let mut tx = self.pool().begin().await?;
        let before = match Self::outline_in(&mut tx, &o.campaign.id).await {
            Err(DbError::NotFound(_)) => Outline::default(),
            before => before?,
        };
        Self::save_campaign_in(&mut tx, &before, o).await?;
        tx.commit().await?;
        Ok(())
    }

    /// On the server, once their party isn't there any more.
    pub async fn drop_campaigns_without_party(&self) -> Result<(), DbError> {
        sqlx::query("DELETE FROM campaigns WHERE party_id IS NULL").execute(self.pool()).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fallout_core::campaign::{Campaign, Entry, Kind, Link, LogLine, Status};

    fn node(id: &str, parent: Option<&str>, kind: Kind) -> Node {
        Node { parent: parent.map(str::to_string), ..Node::new(id.into(), kind, id) }
    }

    fn outline() -> Outline {
        Outline {
            campaign: Campaign { id: "c".into(), party_id: Some("p".into()), name: "Test".into(), ..Default::default() },
            nodes: vec![node("1", None, Kind::Chapter), node("2", None, Kind::Chapter), node("q", Some("1"), Kind::Quest), node("r", Some("2"), Kind::Quest)],
            links: vec![Link { id: "l".into(), from: "q".into(), to: "r".into(), ..Default::default() }],
            entries: vec![Entry { id: "e".into(), name: "Bob".into(), ..Default::default() }],
            log: Vec::new(),
        }
    }

    #[test]
    fn text_and_back() {
        let mut o = outline();
        o.nodes[2].place = Some((1.1, -2.3));
        o.nodes[2].status = Status::Active;
        o.nodes[2].slots.insert("goal".into(), "a \"well\"".into());
        o.tidy();
        assert_eq!(campaign_from_text(&campaign_text(&o)).unwrap(), o);
        assert!(campaign_text(&o).contains("\"status\":\"active\""));
        for broken in [
            Outline { campaign: Campaign { party_id: None, ..o.campaign.clone() }, ..o.clone() },
            Outline { nodes: vec![node("q", Some("gone"), Kind::Quest)], links: vec![], ..o.clone() },
            Outline { nodes: vec![node("a", Some("b"), Kind::Quest), node("b", Some("a"), Kind::Quest)], links: vec![], ..o.clone() },
            Outline { nodes: vec![], ..o.clone() },
        ] {
            assert!(campaign_from_text(&campaign_text(&broken)).is_err());
        }
        assert!(campaign_from_text("{}").is_err() && campaign_from_text(&campaign_text(&o).replace("active", "sleeping")).is_err());
    }

    #[test]
    fn both_sides_write() {
        let was = outline();
        let (mut here, mut there) = (was.clone(), was.clone());
        let set = |o: &mut Outline, key: &str, text: &str| drop(o.node_mut("q").unwrap().slots.insert(key.into(), text.into()));
        set(&mut here, "goal", "here");
        set(&mut here, "both", "here");
        set(&mut there, "stakes", "there");
        set(&mut there, "both", "there");
        there.node_mut("q").unwrap().status = Status::Done;
        here.node_mut("q").unwrap().entries.push("e".into());
        here.campaign.session = 2;
        there.campaign.name = "Renamed".into();
        here.log.push(LogLine { id: "h".into(), session: 1, ..Default::default() });
        there.log.push(LogLine { id: "t".into(), session: 1, ..Default::default() });
        let o = with_pages(&here, &was, &there);
        let q = o.node("q").unwrap();
        assert_eq!((q.slot("goal"), q.slot("stakes"), q.slot("both"), q.status, q.entries.len()), ("here", "there", "here", Status::Done, 1));
        assert_eq!((o.campaign.session, o.campaign.name.as_str(), o.log.len()), (2, "Renamed", 2));
        // nothing on one side: exactly the other's
        let mut theirs = there.clone();
        theirs.tidy();
        assert_eq!(with_pages(&was, &was, &there), theirs);
    }

    #[test]
    fn deleted_here_and_changed_there() {
        let was = outline();
        let (mut here, mut there) = (was.clone(), was.clone());
        here.remove("1");
        // nobody touched it there: gone, with its link
        there.node_mut("r").unwrap().title = "changed".into();
        let o = with_pages(&here, &was, &there);
        assert_eq!((o.nodes.len(), o.links.len(), o.node("r").unwrap().title.as_str()), (2, 0, "changed"));
        // a quest in it was changed: it stays, and the chapter for it
        there.node_mut("q").unwrap().title = "still here".into();
        for o in [with_pages(&here, &was, &there), with_pages(&there, &was, &here)] {
            assert!(o.node("1").is_some() && o.node("q").unwrap().parent.as_deref() == Some("1"));
        }
        // somebody in the cast is gone: from the scenes as well
        let (mut here, mut there) = (was.clone(), was.clone());
        here.entries.clear();
        there.node_mut("q").unwrap().entries.push("e".into());
        let o = with_pages(&here, &was, &there);
        assert!(o.entries.is_empty() && o.node("q").unwrap().entries.is_empty());
    }

    #[test]
    fn nothing_ends_up_inside_itself() {
        let was = outline();
        let (mut here, mut there) = (was.clone(), was.clone());
        here.node_mut("1").unwrap().parent = Some("2".into());
        there.node_mut("2").unwrap().parent = Some("1".into());
        let o = with_pages(&here, &was, &there);
        assert!(sound(&o));
        assert_eq!((o.node("1").unwrap().parent.as_deref(), o.node("2").unwrap().parent.as_deref()), (Some("2"), None));
    }
}
