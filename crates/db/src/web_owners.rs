//! Players and parties made, changed and deleted in a browser (8.24.0): what
//! the desktop app does with them, and the server again until it has.

use serde::{Deserialize, Serialize};

use crate::owners::name_problem;
use crate::{Db, DbError, NIL_ID};

/// A party as a GM writes it down.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PartyCard {
    pub name: String,
    pub sourcebooks: Vec<i64>,
}

impl PartyCard {
    /// `self`, with what became of `was` in `there`. A name changed on both
    /// sides stays; each sourcebook counts for itself.
    pub fn over(&self, was: &PartyCard, there: &PartyCard) -> PartyCard {
        let name = if self.name == was.name { &there.name } else { &self.name };
        let taken = |b: &i64| was.sourcebooks.contains(b) && !there.sourcebooks.contains(b);
        let mut sourcebooks: Vec<i64> = self.sourcebooks.iter().filter(|b| !taken(b)).copied().collect();
        sourcebooks.extend(there.sourcebooks.iter().filter(|b| !was.sourcebooks.contains(b)));
        sourcebooks.sort_unstable();
        sourcebooks.dedup();
        PartyCard { name: name.clone(), sourcebooks }
    }
}

/// `name`, or with a number when there's another of that name.
fn free(name: &str, taken: &[&str]) -> String {
    (2..).map(|n| format!("{name} ({n})")).find(|n| name_problem(n, taken).is_none()).filter(|_| name_problem(name, taken).is_some()).unwrap_or_else(|| name.to_string())
}

impl Db {
    pub async fn player_name(&self, id: &str) -> Result<Option<String>, DbError> {
        Ok(self.load_players().await?.into_iter().find(|p| p.id == id).map(|p| p.username))
    }

    pub async fn party_card(&self, id: &str) -> Result<Option<PartyCard>, DbError> {
        Ok(self.load_parties().await?.into_iter().find(|p| p.id == id).map(|p| PartyCard { name: p.name, sourcebooks: p.sourcebook_ids }))
    }

    /// How many characters a player has.
    pub async fn characters_of_player(&self, id: &str) -> Result<i64, DbError> {
        Ok(sqlx::query_scalar("SELECT COUNT(*) FROM characters WHERE player_id = ?1").bind(id).fetch_one(self.pool()).await?)
    }

    /// How many characters are in a party.
    pub async fn characters_in_party(&self, id: &str) -> Result<i64, DbError> {
        Ok(sqlx::query_scalar("SELECT COUNT(*) FROM characters WHERE party_id = ?1").bind(id).fetch_one(self.pool()).await?)
    }

    /// Done twice, it's the same as once. Why it stayed as it was, if it did.
    pub(crate) async fn take_player(&self, id: &str, was: Option<&str>, now: Option<&str>) -> Result<Option<String>, DbError> {
        let here = self.player_name(id).await?;
        match (here, was, now) {
            _ if id == NIL_ID => Ok(None),
            (None, None, Some(now)) => {
                let all = self.load_players().await?;
                let name = free(now, &all.iter().map(|p| p.username.as_str()).collect::<Vec<_>>());
                self.put_player(id, &name).await?;
                Ok((name != now).then(|| format!("{now} was added on the web, and is {name} now: there's a {now} already")))
            }
            (None, Some(_), Some(now)) => Ok(Some(format!("{now} was renamed on the web, but isn't here any more"))),
            (Some(here), _, None) if self.characters_of_player(id).await? > 0 => Ok(Some(format!("{here} was deleted on the web, but has characters here: the player stays"))),
            (Some(_), _, None) => self.delete_player(id).await.map(|_| None),
            (Some(here), Some(was), Some(now)) if here == was && here != now => why(self.rename_player(id, now).await),
            _ => Ok(None),
        }
    }

    pub(crate) async fn take_party(&self, id: &str, was: Option<&PartyCard>, now: Option<&PartyCard>) -> Result<Option<String>, DbError> {
        let here = self.party_card(id).await?;
        match (here, was, now) {
            _ if id == NIL_ID => Ok(None),
            (None, None, Some(now)) => {
                let all = self.load_parties().await?;
                let name = free(&now.name, &all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>());
                self.put_party(id, &name, &now.sourcebooks, false, false).await?;
                Ok((name != now.name).then(|| format!("{0} was made on the web, and is {name} now: there's a {0} already", now.name)))
            }
            (None, Some(_), Some(now)) => Ok(Some(format!("{} was changed on the web, but isn't here any more", now.name))),
            (Some(here), _, None) if self.characters_in_party(id).await? > 0 => Ok(Some(format!("{} was deleted on the web, but has characters here: it stays", here.name))),
            (Some(_), _, None) => self.delete_party(id).await.map(|_| None),
            (Some(here), Some(was), Some(now)) => {
                let both = here.over(was, now);
                if both.sourcebooks != here.sourcebooks {
                    self.set_party_sourcebooks(id, &both.sourcebooks).await?;
                }
                if both.name == here.name { Ok(None) } else { why(self.rename_party(id, &both.name).await) }
            }
            _ => Ok(None),
        }
    }
}

/// (a name that's taken here would be refused every time)
fn why(done: Result<(), DbError>) -> Result<Option<String>, DbError> {
    match done {
        Err(DbError::Invalid(why)) => Ok(Some(format!("a new name from the web: {why}"))),
        done => done.map(|_| None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_changes_to_a_party_stay() {
        let card = |name: &str, books: &[i64]| PartyCard { name: name.into(), sourcebooks: books.to_vec() };
        let was = card("A", &[1, 2, 3]);
        // (3 off and 5 on here, 1 off and 4 on there)
        assert_eq!(card("A", &[1, 2, 5]).over(&was, &card("B", &[2, 3, 4])), card("B", &[2, 4, 5]));
        assert_eq!(card("C", &[1]).over(&was, &card("B", &[1, 2, 3])), card("C", &[1]));
        assert_eq!(was.over(&was, &was), was);
    }

    #[test]
    fn a_name_that_s_taken_gets_a_number() {
        assert_eq!(free("Ann", &["Bob"]), "Ann");
        assert_eq!(free("Ann", &["ann", "Ann (2)"]), "Ann (3)");
    }
}
