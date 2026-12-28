//! The GM's desktop app and a server that starts empty, over a real connection:
//! `FALLOUT_DB=path cargo test -p fallout_server -- --ignored`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use fallout_core::CharacterRecord;
use fallout_db::{Db, StackKind, NIL_ID};
use fallout_net::gm_sync::{GmSync, Wire};
use fallout_net::player_sync::{PlayerSync, Refused};
use fallout_net::web::{CharacterDoc, Save, Saved};
use fallout_net::web_sync::{Missing, WebSync};
use fallout_server::config::Config;
use fallout_server::{accounts, router, store, App, Shared};
use serde_json::{json, Value};
use tokio::runtime::Runtime;

struct Pair {
    rt: Runtime,
    /// The GM's own database.
    desk: Db,
    app: Shared,
    sync: Option<WebSync>,
    address: String,
    key: String,
    party: String,
    player: String,
    /// The GM's session on the web.
    cookie: String,
    http: reqwest::Client,
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fallout_sync_test_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

impl Pair {
    fn new(name: &str) -> Pair {
        let rt = Runtime::new().unwrap();
        let dir = folder(name);
        let desk_file = dir.join("desk.db");
        std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB to the path of fallout_2d20.db"), &desk_file).unwrap();
        let (desk, app, address) = rt.block_on(async {
            let desk = Db::open_and_migrate(&desk_file).await.unwrap();
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = format!("http://localhost:{}", listener.local_addr().unwrap().port());
            let config = Config {
                data: dir.join("server"),
                web: dir.join("web"),
                books: dir.join("books"),
                listen: String::new(),
                public_url: address.parse().unwrap(),
                google: None,
                ip_header: None,
                source_url: String::new(),
            };
            let app = Arc::new(App {
                accounts: store::open_accounts(&config.data).await.unwrap(),
                game: store::open_game(&config.data).await.unwrap().into(),
                config,
                game_data: Default::default(),
                rulebook: Default::default(),
                own_items: Default::default(),
            books: Default::default(),
                gm_book: Default::default(),
                played: Default::default(),
                throttle: Default::default(),
                http: reqwest::Client::new(),
                writing: Default::default(),
            });
            let service = router(app.clone());
            tokio::spawn(async move { axum::serve(listener, service).await });
            (desk, app, address)
        });
        let chars = rt.block_on(desk.list_characters()).unwrap();
        let c = chars.iter().find(|c| c.party_id != NIL_ID && c.player_id != NIL_ID && c.accepted).expect("a character with a player and a party");
        let (party, player) = (c.party_id.clone(), c.player_id.clone());
        let http = reqwest::Client::new();
        let (cookie, key) = rt.block_on(async {
            let link = accounts::first_gm_link(&app).await.unwrap().unwrap();
            let accept = json!({"token": link.split_once('#').unwrap().1, "username": "overseer", "password": "war never changes"});
            let answer = http.post(format!("{address}/api/invite/accept")).header("origin", &address).json(&accept).send().await.unwrap();
            let cookie = answer.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_string();
            let made: Value = http.post(format!("{address}/api/gm/keys")).header("origin", &address).header("cookie", &cookie).json(&json!({"name": "pc"})).send().await.unwrap().json().await.unwrap();
            (cookie, made["key"].as_str().unwrap().to_string())
        });
        let mut pair = Pair { rt, desk, app, sync: None, address, key, party, player, cookie, http };
        pair.connect();
        pair.until("the first round", |p| p.settled());
        pair
    }

    fn connect(&mut self) {
        let parties = HashSet::from([self.party.clone()]);
        self.sync = Some(WebSync::start(&self.rt, self.desk.clone(), &self.address, &self.key, parties, Duration::from_millis(60)).unwrap());
    }

    /// The server's database.
    /// Whatever it was doing is done after this.
    fn disconnect(&mut self) {
        if let Some(sync) = self.sync.take() {
            self.rt.block_on(sync.finish());
        }
    }

    fn web(&self) -> Db {
        self.rt.block_on(self.app.game()).unwrap()
    }

    fn until(&self, what: &str, done: impl Fn(&Pair) -> bool) {
        let start = Instant::now();
        while !done(self) {
            // (the first round sends everything, and all these tests run at once)
            assert!(start.elapsed() < Duration::from_secs(45), "{what}: {:?}", self.sync.as_ref().map(|s| s.state()));
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    fn online(&self, db: &Db) -> Vec<CharacterRecord> {
        let list = self.rt.block_on(db.list_characters()).unwrap();
        list.iter().filter(|c| c.party_id == self.party).map(|c| self.rt.block_on(db.load_character(&c.id)).unwrap()).collect()
    }

    /// Connected, and both sides the same.
    fn settled(&self) -> bool {
        self.sync.as_ref().unwrap().state().connected && self.rt.block_on(self.app.game()).is_ok() && {
            // what's in the sheet and whose it is, not which version wrote it
            let read = |db| self.online(db).iter().map(|r| (r.id.clone(), r.player_id.clone(), fallout_db::sync_text(r))).collect::<Vec<_>>();
            let (a, b) = (read(&self.desk), read(&self.web()));
            !a.is_empty() && a == b
        }
    }

    fn log(&self) -> String {
        self.sync.as_ref().unwrap().state().log.join("\n")
    }

    fn one(&self) -> CharacterRecord {
        self.online(&self.desk).into_iter().find(|c| c.player_id == self.player).unwrap()
    }

    fn here(&self, id: &str) -> CharacterRecord {
        self.rt.block_on(self.desk.load_character(id)).unwrap()
    }

    fn there_is(&self, id: &str) -> bool {
        self.rt.block_on(self.web().load_character(id)).is_ok()
    }

    fn there(&self, id: &str) -> CharacterRecord {
        self.rt.block_on(self.web().load_character(id)).unwrap()
    }

    /// As from a browser, signed in as the GM.
    fn ask(&self, method: &str, path: &str, body: Value) -> Value {
        self.rt.block_on(async {
            let request = self.http.request(method.parse().unwrap(), format!("{}{path}", self.address));
            let answer = request.header("origin", &self.address).header("cookie", &self.cookie).json(&body).send().await.unwrap();
            let status = answer.status();
            let value: Value = answer.json().await.unwrap();
            assert_eq!(status, 200, "{method} {path}: {value}");
            value
        })
    }

    /// Changed by a player on the web.
    fn change(&self, id: &str, change: impl FnOnce(&mut CharacterRecord)) -> Saved {
        self.rt.block_on(async {
            let _writing = self.app.writing.lock().await;
            let db = self.app.game().await.unwrap();
            let current = db.load_character(id).await.unwrap();
            let text = fallout_db::sync_text(&current);
            let mut r = current.clone();
            change(&mut r);
            let save = Save { text: fallout_db::sync_text(&r), base_rev: fallout_server::merge::rev(&text) };
            fallout_server::characters::store(&self.app, &db, &current, &save.text, &save.base_rev, "owner", false).await.unwrap()
        })
    }
}

#[test]
#[ignore]
fn first_connection_and_both_ways() {
    let p = Pair::new("first_connection_and_both_ways");
    // everything of the party that's online, and nothing else
    let all = p.rt.block_on(p.web().list_characters()).unwrap();
    assert!(all.iter().all(|c| c.party_id == p.party));
    assert_eq!(p.rt.block_on(p.web().load_parties()).unwrap().len(), 2);
    assert_eq!(p.rt.block_on(p.web().load_players()).unwrap().len(), p.rt.block_on(p.desk.load_players()).unwrap().len());
    assert_eq!(p.rt.block_on(p.web().list_npcs()).unwrap().len(), 0);

    let c = p.one();
    p.rt.block_on(p.desk.set_caps(&c.id, 4321)).unwrap();
    p.until("caps to the web", |p| p.there(&c.id).caps == 4321);
    p.change(&c.id, |r| r.notes = "from the phone".into());
    p.until("notes from the web", |p| p.here(&c.id).notes == "from the phone");
    // (open pages hear of it just after it is written)
    p.until("word of the change", |_| fallout_net::changed_after(&c.id, 0));
    p.until("the same", |p| p.settled());

    // it stays quiet when nothing changes
    let count = |p: &Pair| p.rt.block_on(async { sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM character_revisions").fetch_one(&p.app.accounts).await.unwrap() });
    let versions = count(&p);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(count(&p), versions);

    // a new item of the GM's arrives before the character that has it
    p.rt.block_on(async { sqlx::query("INSERT INTO gear (id, name) VALUES (900002, 'Snow globe')").execute(p.desk.pool()).await }).unwrap();
    p.rt.block_on(p.desk.set_stack(&c.id, StackKind::Gear, 900002, 1)).unwrap();
    p.until("the snow globe", |p| p.there(&c.id).gear.contains(&(900002, 1)) && p.settled());
}

#[test]
#[ignore]
fn changes_while_disconnected_are_put_together() {
    let mut p = Pair::new("changes_while_disconnected_are_put_together");
    let c = p.one();
    p.disconnect();
    p.rt.block_on(p.desk.set_xp(&c.id, 777)).unwrap();
    p.rt.block_on(p.desk.set_caps(&c.id, 10)).unwrap();
    p.change(&c.id, |r| {
        r.caps = 99;
        r.notes = "written on the train".into();
    });
    p.connect();
    p.until("both", |p| p.settled() && p.here(&c.id).xp == 777);
    let r = p.here(&c.id);
    // the GM's caps, and the player's notes
    assert_eq!((r.caps, r.notes.as_str()), (10, "written on the train"));

    // another player on both sides: the desktop's counts
    let one = p.rt.block_on(p.desk.add_player("Someone")).unwrap();
    p.until("the player", |p| p.rt.block_on(p.web().load_players()).unwrap().iter().any(|x| x.id == one));
    p.disconnect();
    p.rt.block_on(p.desk.set_character_owner(&c.id, &one, &p.party)).unwrap();
    p.ask("PUT", &format!("/api/gm/characters/{}/place", c.id), json!({"player_id": NIL_ID, "party_id": p.party}));
    p.connect();
    p.until("the desktop's player", |p| p.settled() && p.there(&c.id).player_id == one);
}

#[test]
#[ignore]
fn new_moved_and_deleted_characters() {
    let p = Pair::new("new_moved_and_deleted_characters");
    let c = p.one();
    let sheet = p.ask("GET", &format!("/api/characters/{}", c.id), Value::Null)["text"].clone();

    // made on the web, in the party and in none: both come here and stay in step
    for party in [p.party.as_str(), NIL_ID] {
        let id = fallout_db::new_id();
        p.ask("POST", "/api/characters", json!({"id": id, "party_id": party, "text": sheet}));
        p.until("a new one from the web", |p| p.rt.block_on(p.desk.load_character(&id)).is_ok());
        p.rt.block_on(p.desk.set_caps(&id, 5)).unwrap();
        p.until("its caps", |p| p.there(&id).caps == 5);

        // deleted there: kept here, out of the party
        p.ask("DELETE", &format!("/api/characters/{id}"), Value::Null);
        p.until("the word of it", |p| p.log().contains("was deleted on the web by overseer") && p.here(&id).party_id == NIL_ID);
        std::thread::sleep(Duration::from_millis(300));
        assert!(p.rt.block_on(p.web().load_character(&id)).is_err());
        // back in the party, it's online again
        if party != NIL_ID {
            p.rt.block_on(p.desk.set_character_owner(&id, &p.player, &p.party)).unwrap();
            p.until("back online", |p| p.rt.block_on(p.web().load_character(&id)).is_ok() && p.settled());
        }
    }

    // another player here: also there
    p.rt.block_on(p.desk.set_character_owner(&c.id, NIL_ID, &p.party)).unwrap();
    p.until("the move", |p| p.there(&c.id).player_id == NIL_ID);

    // another player on the web: also here, and it stays that way
    let place = format!("/api/gm/characters/{}/place", c.id);
    p.ask("PUT", &place, json!({"player_id": p.player, "party_id": p.party}));
    p.until("the player from the web", |p| p.here(&c.id).player_id == p.player);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!((p.here(&c.id).player_id, p.there(&c.id).player_id), (p.player.clone(), p.player.clone()));
    // to no party and back; and what's changed here still goes there
    for party in [NIL_ID, p.party.as_str()] {
        p.ask("PUT", &place, json!({"player_id": p.player, "party_id": party}));
        p.until("the party from the web", |p| p.here(&c.id).party_id == party);
    }
    p.rt.block_on(p.desk.set_caps(&c.id, 77)).unwrap();
    p.until("caps after the move", |p| p.there(&c.id).caps == 77 && p.settled());

    // a link from before 8.6: a first player is taken over, another isn't
    let forget = || p.rt.block_on(async { sqlx::query("UPDATE remote_links SET remote_player_id = '' WHERE character_id = ?1").bind(&c.id).execute(p.desk.pool()).await }).unwrap();
    p.until("the player noted", |p| p.rt.block_on(p.desk.remote_links()).unwrap().iter().any(|l| l.character_id == c.id && l.remote_player_id == p.player));
    forget();
    p.until("noted again", |p| p.rt.block_on(p.desk.remote_links()).unwrap().iter().any(|l| l.character_id == c.id && l.remote_player_id == p.player));

    // out of the party that's online: off the web, still here
    let other = p.rt.block_on(p.desk.add_party("Somewhere else", &[])).unwrap();
    p.rt.block_on(p.desk.set_character_owner(&c.id, NIL_ID, &other)).unwrap();
    p.until("taken offline", |p| p.rt.block_on(p.web().load_character(&c.id)).is_err());
    assert_eq!(p.here(&c.id).party_id, other);
}

#[test]
#[ignore]
fn the_database_remembers_which_parties_are_online() {
    let mut p = Pair::new("the_database_remembers_which_parties_are_online");
    let c = p.one();
    let remembered = |p: &Pair| fallout_net::web_sync::remembered_parties(&p.rt, &p.desk, &p.address);
    assert_eq!(remembered(&p), HashSet::from([p.party.clone()]));
    assert!(fallout_net::web_sync::remembered_parties(&p.rt, &p.desk, "https://other.example").is_empty());
    // moved away while disconnected: that doesn't put the other party online
    p.disconnect();
    let other = p.rt.block_on(p.desk.add_party("Somewhere else", &[])).unwrap();
    p.rt.block_on(p.desk.set_character_owner(&c.id, &c.player_id, &other)).unwrap();
    assert_eq!(remembered(&p), HashSet::from([p.party.clone()]));
    p.connect();
    p.until("taken offline", |p| p.rt.block_on(p.web().load_character(&c.id)).is_err() && p.settled());
    assert_eq!(remembered(&p), HashSet::from([p.party.clone()]));
}

#[test]
#[ignore]
fn deleted_here_asks_first() {
    let p = Pair::new("deleted_here_asks_first");
    let c = p.one();
    for (what, left) in [(Missing::GetBack, true), (Missing::DeleteThere, false)] {
        p.rt.block_on(p.desk.delete_character(&c.id)).unwrap();
        p.until("the question", |p| p.sync.as_ref().unwrap().state().missing.iter().any(|(id, _)| *id == c.id));
        assert!(p.rt.block_on(p.web().load_character(&c.id)).is_ok());
        p.sync.as_ref().unwrap().decide(&c.id, what);
        p.until("the answer", |p| {
            p.rt.block_on(p.web().load_character(&c.id)).is_ok() == left && p.rt.block_on(p.desk.load_character(&c.id)).is_ok() == left
        });
    }
}

#[test]
#[ignore]
fn an_older_copy_of_the_database_loses_nothing() {
    let mut p = Pair::new("an_older_copy_of_the_database_loses_nothing");
    let c = p.one();
    // a copy from before the first connection: no links
    p.disconnect();
    p.change(&c.id, |r| r.notes = "newer, on the web".into());
    p.rt.block_on(p.desk.remove_remote_link(&c.id)).unwrap();
    p.rt.block_on(p.desk.set_notes(&c.id, "older, here")).unwrap();
    p.connect();
    p.until("the web's", |p| p.settled() && p.here(&c.id).notes == "newer, on the web");
    let copies = p.rt.block_on(p.desk.list_characters()).unwrap();
    let copy = copies.iter().find(|x| x.name.ends_with("(copy)") && x.party_id == NIL_ID).expect("the one from here is kept");
    assert_eq!(p.here(&copy.id).notes, "older, here");
}

#[test]
#[ignore]
fn only_with_a_key_and_the_same_version() {
    let mut p = Pair::new("only_with_a_key_and_the_same_version");
    let status = |key: Option<&str>, method: &str, path: &str| {
        p.rt.block_on(async {
            let mut request = p.http.request(method.parse().unwrap(), format!("{}{path}", p.address)).json(&json!({}));
            if let Some(k) = key {
                request = request.bearer_auth(k);
            }
            request.send().await.unwrap().status().as_u16()
        })
    };
    let paths = ["", "/characters", "/characters/x"].map(|x| ("GET", x));
    let changes = [("PUT", "/game"), ("PUT", "/owners"), ("PUT", "/characters/x"), ("PUT", "/characters/x/place"), ("DELETE", "/characters/x")];
    for (method, path) in paths.into_iter().chain(changes) {
        for key in [None, Some(""), Some("wrong"), Some(&*p.cookie)] {
            assert_eq!(status(key, method, &format!("/api/sync{path}")), 401, "{method} {path}");
        }
    }
    // the key is for syncing only
    assert_eq!(status(Some(&p.key), "GET", "/api/gm/accounts"), 401);
    // not a game database, and one with characters in it
    let send = |bytes: Vec<u8>| p.rt.block_on(async { p.http.put(format!("{}/api/sync/game", p.address)).bearer_auth(&p.key).body(bytes).send().await.unwrap().status().as_u16() });
    assert_eq!(send(b"hello".to_vec()), 400);
    let whole = std::env::temp_dir().join("fallout_sync_test_whole.db");
    let _ = std::fs::remove_file(&whole);
    p.rt.block_on(p.desk.copy_to(&whole)).unwrap();
    assert_eq!(send(std::fs::read(&whole).unwrap()), 400);
    assert!(p.settled());

    // an app that's a version ahead is told so, and sends nothing
    p.sync = None;
    p.rt.block_on(async { sqlx::query("INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (9999, '', 1, x'00', 0)").execute(p.desk.pool()).await }).unwrap();
    p.connect();
    p.until("the version", |p| p.sync.as_ref().unwrap().state().error.is_some_and(|e| e.contains("update the server")));

    // a deleted key ends it
    p.rt.block_on(async { sqlx::query("DELETE FROM sync_keys").execute(&p.app.accounts).await }).unwrap();
    p.until("the key", |p| p.sync.as_ref().unwrap().state().error.is_some_and(|e| e.contains("key")));
}

#[test]
#[ignore]
fn stores_and_trades_both_ways() {
    use fallout_core::store::{Stock, StoreKind, StoreSize};
    use fallout_db::{Deal, Store};
    let mut p = Pair::new("stores");
    let who = p.one();
    let caps = |p: &Pair, n: i64| p.rt.block_on(sqlx::query("UPDATE characters SET caps = ?1 WHERE id = ?2").bind(n).bind(&who.id).execute(p.desk.pool())).map(|_| ()).unwrap();
    caps(&p, 100);
    let line = |label: &str, quantity| Stock { kind: "text".into(), label: label.into(), quantity, price: Some(10), ..Default::default() };
    let mut moe = Store::new(&p.party, "Moe's", StoreKind::General, StoreSize::Shop);
    (moe.caps, moe.notes, moe.free) = (50, "a synth".into(), true);
    moe.stock = vec![line("Rope", 5), line("Lamp", 2)];
    let save = |p: &Pair, s: &Store| p.rt.block_on(p.desk.save_store(s)).unwrap();
    let here = |p: &Pair| p.rt.block_on(p.desk.store(&moe.id)).unwrap();
    let there = |p: &Pair| p.rt.block_on(p.web().store(&moe.id)).ok();
    let have = |s: &Store, label: &str| s.stock.iter().filter(|l| l.label == label).map(|l| l.quantity).sum::<u32>();
    let same = |p: &Pair| there(p).is_some_and(|t| fallout_db::store_text(&t) == fallout_db::store_text(&here(p)));

    // one that's closed goes up too, for the GM (8.15.0): no player sees it
    save(&p, &moe);
    p.until("the closed store", |p| p.settled() && same(p));
    let listed = |p: &Pair| p.ask("GET", &format!("/api/characters/{}/stores", who.id), Value::Null)["stores"].to_string();
    assert!(!there(&p).unwrap().visible && !listed(&p).contains("Moe's"));
    save(&p, &Store { visible: true, ..here(&p) });
    p.until("the store", |p| same(p) && there(p).unwrap().visible);
    assert!(listed(&p).contains("Moe's") && !p.ask("GET", &format!("/api/characters/{}/stores/{}", who.id, moe.id), Value::Null).to_string().contains("synth"));

    // bought on the web
    let shop = format!("/api/characters/{}/stores/{}", who.id, moe.id);
    let buy = |p: &Pair, n: u32, once: &str| {
        let list = json!([[line("Rope", 1).key(), n]]);
        let sum = p.ask("POST", &shop, json!({"buy": list}));
        p.ask("POST", &shop, json!({"buy": list, "once": once, "caps": sum["caps"]}));
        sum["caps"].as_i64().unwrap()
    };
    let paid = buy(&p, 2, "a");
    p.until("the trade here", |p| have(&here(p), "Rope") == 3 && p.here(&who.id).caps == 100 - paid);
    assert_eq!((here(&p).caps, here(&p).notes.as_str()), (50 + paid, "a synth"));

    // while the GM is away both sides change
    p.disconnect();
    let more = buy(&p, 1, "b");
    let mut s = here(&p);
    (s.caps, s.stock) = (s.caps - 20, vec![line("Rope", 13), line("Hat", 1)]);
    save(&p, &s);
    p.connect();
    p.until("both changes", |p| have(&here(p), "Rope") == 12 && same(p));
    let now = here(&p);
    assert_eq!((now.caps, have(&now, "Lamp"), have(&now, "Hat")), (50 + paid + more - 20, 0, 1));
    // and only once
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(here(&p), now);

    // asked for on the web, answered in the app
    save(&p, &Store { free: false, ..here(&p) });
    p.until("no longer free", |p| there(p).is_some_and(|t| !t.free));
    let ask = |p: &Pair, once: &str| p.ask("POST", &shop, json!({"buy": [[line("Rope", 1).key(), 1]], "once": once, "note": "please"}));
    ask(&p, "c");
    p.until("the request", |p| !p.sync.as_ref().unwrap().pending_trades().is_empty());
    let t = p.sync.as_ref().unwrap().pending_trades().remove(0);
    assert_eq!((t.character_id.as_str(), t.note.as_str(), t.store.as_str()), (who.id.as_str(), "please", "Moe's"));
    let had = p.here(&who.id).caps;
    let deal = Deal { store_id: moe.id.clone(), character_id: who.id.clone(), buy: t.buy.clone(), sell: vec![], caps: 7 };
    let answer = |p: &Pair, id, deal: Option<&Deal>| p.sync.as_ref().unwrap().answer_trade(&p.rt, id, deal, "fine");
    answer(&p, t.id, Some(&deal)).unwrap();
    assert!(answer(&p, t.id, Some(&deal)).unwrap_err().contains("answered"));
    p.until("the answer here", |p| have(&here(p), "Rope") == 11 && p.here(&who.id).caps == had - 7);

    // closed: no longer listed, what waited is declined
    ask(&p, "d");
    save(&p, &Store { visible: false, ..here(&p) });
    p.until("closed", |p| there(p).is_some_and(|t| !t.visible));
    assert!(!listed(&p).contains("Moe's"));
    let told = p.ask("GET", &format!("/api/characters/{}/stores", who.id), Value::Null);
    assert_eq!(told["trades"][0]["message"], "the store has closed");
    assert_eq!(have(&here(&p), "Rope"), 11);
}

#[test]
#[ignore]
fn companions_and_vehicles_go_along() {
    use fallout_core::store::Stock;
    use fallout_core::vehicle::Vehicle;
    use fallout_db::{companion_text, NpcDraft, NpcKind, NpcRole, PartyNpc, Reputation};
    let mut p = Pair::new("companions");
    let who = p.one();
    p.rt.block_on(sqlx::query("DELETE FROM party_npcs WHERE party_id = ?1").bind(&p.party).execute(p.desk.pool())).unwrap();
    p.rt.block_on(sqlx::query("DELETE FROM party_vehicles WHERE party_id = ?1").bind(&p.party).execute(p.desk.pool())).unwrap();
    let party = p.party.clone();
    let npc = |name: &str, role, owner: Option<&String>| {
        let mut d = NpcDraft::new(NpcKind::Creature);
        (d.name, d.level, d.body, d.mind) = (name.into(), 1, 5, 4);
        d.apply_derived();
        PartyNpc { notes: "a synth".into(), ..PartyNpc::new(&party, d, Some("Dogmeat".into()), role, owner.cloned()) }
    };
    let rex = npc("Rex", NpcRole::Companion, Some(&who.id));
    let boss = npc("Kellogg", NpcRole::Npc, None);
    let save = |p: &Pair, n: &PartyNpc| p.rt.block_on(p.desk.save_party_npc(n)).unwrap();
    let here = |p: &Pair| p.rt.block_on(p.desk.party_npc(&rex.id)).unwrap();
    let there = |p: &Pair, id: &str| p.rt.block_on(p.web().companion(id)).ok();
    let same = |p: &Pair| there(p, &rex.id).is_some_and(|t| {
        let of = |db: &Db| companion_text(&p.rt.block_on(db.fellow(&rex.id)).unwrap());
        t.id == rex.id && of(&p.web()) == of(&p.desk)
    });
    let max = rex.max_health();

    // it goes up with the GM's notes and what it thinks of them (8.15.0). One
    // that follows nobody does too, and no player sees any of that
    save(&p, &boss);
    save(&p, &rex);
    let thinks = Reputation { character_id: who.id.clone(), rank: 4, negative: 1, notes: "saved it from raiders".into() };
    p.rt.block_on(p.desk.set_npc_reputation(&rex.id, &thinks)).unwrap();
    p.until("the dog", same);
    assert_eq!(there(&p, &rex.id).unwrap().notes, "a synth");
    assert_eq!(p.rt.block_on(p.web().npc_reputation(&rex.id)).unwrap(), [thinks]);
    p.until("the boss", |p| there(p, &boss.id).is_some());
    let seen = p.ask("GET", &format!("/api/characters/{}/sheet", who.id), Value::Null)["companions"].to_string();
    assert!(seen.contains("Rex") && !seen.contains("Kellogg") && !seen.contains("synth") && !seen.contains("raiders"));

    // hit on the web
    let sheet = format!("/api/characters/{}/sheet", who.id);
    let hit = |p: &Pair, n: i64| p.ask("POST", &sheet, json!({"changes": [{"do": "companion_health", "id": rex.id, "by": -n}]}));
    hit(&p, 1);
    p.until("the hit here", |p| here(p).current_health == max - 1);
    assert_eq!((here(&p).notes.as_str(), here(&p).source.as_deref()), ("a synth", Some("Dogmeat")));

    // while the GM is away both sides change
    p.disconnect();
    hit(&p, 1);
    let mut n = here(&p);
    (n.current_health, n.draft.name) = (n.current_health - 2, "Rexie".into());
    save(&p, &n);
    p.connect();
    p.until("both changes", |p| here(p).current_health == max - 4 && same(p));
    assert_eq!(there(&p, &rex.id).unwrap().name(), "Rexie");
    // and only once
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(here(&p).current_health, max - 4);

    // two companions change places at once
    let (all, second) = (p.online(&p.desk), npc("Dora", NpcRole::Ally, Some(&who.id)));
    save(&p, &second);
    p.until("the second", |p| there(p, &second.id).is_some());
    let mut n = here(&p);
    n.role = NpcRole::Ally;
    save(&p, &n);
    let mut two = p.rt.block_on(p.desk.party_npc(&second.id)).unwrap();
    two.role = NpcRole::Companion;
    save(&p, &two);
    p.until("changed places", |p| there(p, &second.id).is_some_and(|t| t.role == NpcRole::Companion) && there(p, &rex.id).is_some_and(|t| t.role == NpcRole::Ally));
    p.until("no trouble", |p| p.sync.as_ref().unwrap().state().error.is_none());

    // one that follows somebody else now, if there is somebody; or nobody
    if let Some(o) = all.iter().find(|c| c.id != who.id) {
        n.owner_id = Some(o.id.clone());
        save(&p, &n);
        p.until("the other owner", |p| there(p, &rex.id).is_some_and(|t| t.owner_id.as_ref() == Some(&o.id)));
    }
    (n.role, n.owner_id) = (NpcRole::Npc, None);
    save(&p, &n);
    p.until("nobody's there", |p| there(p, &rex.id).is_some_and(|t| t.role == NpcRole::Npc && t.owner_id.is_none()));
    p.rt.block_on(p.desk.remove_party_npc(&boss.id)).unwrap();
    p.until("gone there", |p| there(p, &boss.id).is_none());
    assert_eq!(here(&p).current_health, max - 4);

    // a vehicle the players see, and one they don't
    let make = |name: &str| p.rt.block_on(p.desk.create_party_vehicle(&p.party, name, Vehicle { name: "Buggy".into(), ..Vehicle::blank() })).unwrap();
    let mut car = make("Old Betsy");
    let mut hidden = make("The surprise");
    hidden.visible = false;
    p.rt.block_on(p.desk.save_party_vehicle(&hidden)).unwrap();
    (car.owner_id, car.state.notes, car.state.fuel) = (Some(who.id.clone()), "rigged".into(), 3);
    car.state.injuries = vec!["Engine".into()];
    p.rt.block_on(p.desk.save_party_vehicle(&car)).unwrap();
    let mut trunk = p.rt.block_on(p.desk.store(&car.id)).unwrap();
    trunk.stock = vec![Stock { kind: "text".into(), label: "Rope".into(), quantity: 2, ..Default::default() }];
    p.rt.block_on(p.desk.save_store(&trunk)).unwrap();
    let shown = |p: &Pair| p.ask("GET", &sheet, Value::Null)["vehicles"].clone();
    p.until("the car", |p| shown(p)[0]["trunk"][0] == "Rope x2");
    let v = shown(&p);
    assert_eq!((v.as_array().unwrap().len(), v[0]["name"].as_str(), v[0]["owner"].as_str(), v[0]["fuel"].as_i64()), (1, Some("Old Betsy"), Some(who.name.as_str()), Some(3)));
    assert!(v[0]["places"].as_array().unwrap().iter().any(|x| x["name"] == "Engine" && x["injured"].is_string()));
    assert!(!v.to_string().contains("rigged"));
    p.rt.block_on(p.desk.delete_party_vehicle(&car.id)).unwrap();
    p.until("no car", |p| shown(p) == json!([]));
}

#[test]
#[ignore]
fn settlements_and_factions_go_along() {
    use fallout_core::faction::Faction;
    use fallout_core::settlement::{Resident, Settlement};
    use fallout_core::store::Stock;
    use fallout_db::FactionRecord;
    let p = Pair::new("places");
    let who = p.one();
    for table in ["settlements", "factions"] {
        p.rt.block_on(sqlx::query(&format!("DELETE FROM {table} WHERE party_id = ?1")).bind(&p.party).execute(p.desk.pool())).unwrap();
    }
    let sheet = format!("/api/characters/{}/sheet", who.id);
    let shown = |p: &Pair| p.ask("GET", &sheet, Value::Null);

    // a settlement the players see, and one they don't (both are on the server)
    let resident = |name: &str, about: &str| Resident { name: name.into(), about: about.into() };
    let state = Settlement {
        about: "By the river.".into(),
        notes: "the mayor is a synth".into(),
        attack_in: Some(3),
        people: 4,
        reputation: 3,
        residents: vec![resident("Trudy", "runs the diner"), resident("", "a stranger")],
        ..Default::default()
    };
    let mut town = p.rt.block_on(p.desk.create_settlement(&p.party, "Drumlin", &state)).unwrap();
    town.state.job_mut("hunt").who = vec![who.id.clone()];
    p.rt.block_on(p.desk.save_settlement(&town)).unwrap();
    let mut stockpile = p.rt.block_on(p.desk.store(&town.id)).unwrap();
    stockpile.stock = vec![Stock { kind: "text".into(), label: "Rope".into(), quantity: 2, ..Default::default() }];
    p.rt.block_on(p.desk.save_store(&stockpile)).unwrap();
    let mut hidden = p.rt.block_on(p.desk.create_settlement(&p.party, "The ambush", &state)).unwrap();
    hidden.visible = false;
    p.rt.block_on(p.desk.save_settlement(&hidden)).unwrap();

    // one faction knows this character, and somebody else, by themselves
    let mut f = FactionRecord::new(&p.party, "Minutemen", Faction { key: "minutemen".into(), about: "They hold the castle.".into(), notes: "a spy among them".into(), ..Default::default() });
    f.state.party.rank = 1;
    f.state.set_own(&who.id, true);
    f.state.set_own("somebody-else", true);
    f.state.standing_mut(Some(&who.id)).rank = 4;
    f.state.standing_mut(Some("somebody-else")).rank = 0;
    p.rt.block_on(p.desk.save_faction(&f)).unwrap();
    let secret = FactionRecord { visible: false, ..FactionRecord::new(&p.party, "The Institute", Faction::default()) };
    p.rt.block_on(p.desk.save_faction(&secret)).unwrap();

    p.until("both", |p| {
        let s = shown(p);
        s["settlements"][0]["stockpile"][0] == "Rope x2" && s["factions"][0]["own"].is_object()
    });
    let s = shown(&p);
    let t = &s["settlements"];
    assert_eq!((t.as_array().unwrap().len(), t[0]["name"].as_str(), t[0]["reputation"].as_str()), (1, Some("Drumlin"), Some("friendly")));
    assert!(t[0]["actions"].as_array().unwrap().iter().any(|a| a["who"] == json!([who.name])));
    assert_eq!(t[0]["residents"], json!([["Trudy", "runs the diner"]]));
    let f0 = &s["factions"];
    assert_eq!((f0.as_array().unwrap().len(), f0[0]["party"]["rank"].as_i64(), f0[0]["own"]["rank"].as_i64()), (1, Some(1), Some(4)));
    assert_eq!(f0[0]["own"]["meaning"], f.state.meaning(4));
    let all = s.to_string();
    for secret in ["synth", "attack_in", "stranger", "ambush", "spy", "Institute", "somebody-else"] {
        assert!(!format!("{t}{f0}").contains(secret), "{secret}: {all}");
    }

    // the hidden ones are there for the GM
    p.until("the hidden ones", |p| p.rt.block_on(p.web().town(&hidden.id)).is_ok() && p.rt.block_on(p.web().faction(&secret.id)).is_ok());
    let s = shown(&p);
    assert_eq!((s["settlements"].as_array().unwrap().len(), s["factions"].as_array().unwrap().len()), (1, 1));

    // nothing's sent again while nothing changes, and a day later it's there
    let rev = s["rev"].clone();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(shown(&p)["rev"], rev);
    town.state.day += 1;
    p.rt.block_on(p.desk.save_settlement(&town)).unwrap();
    p.until("the next day", |p| shown(p)["settlements"][0]["day"] == town.state.day);

    // hidden after all
    (town.visible, f.visible) = (false, false);
    p.rt.block_on(p.desk.save_settlement(&town)).unwrap();
    p.rt.block_on(p.desk.save_faction(&f)).unwrap();
    p.until("both gone", |p| shown(p)["settlements"] == json!([]) && shown(p)["factions"] == json!([]));
}

#[test]
#[ignore]
fn action_points_both_ways() {
    let mut p = Pair::new("ap");
    let path = format!("/api/gm/parties/{}", p.party);
    let here = |p: &Pair| p.rt.block_on(p.desk.load_party_ap(&p.party)).unwrap();
    let there = |p: &Pair| p.rt.block_on(p.web().load_party_ap(&p.party)).unwrap();
    let set = |p: &Pair, ap: (i64, i64)| p.rt.block_on(p.desk.set_party_ap(&p.party, ap.0, ap.1)).unwrap();
    let tap = |p: &Pair, what: &str, by: i64| p.ask("POST", &path, json!({"changes": [{"do": what, "by": by}]}));

    set(&p, (4, 2));
    p.until("up", |p| there(p) == (4, 2));
    tap(&p, "ap", -1);
    tap(&p, "gm_ap", 2);
    p.until("back", |p| here(p) == (3, 4));
    assert!(fallout_net::changed_after(&p.party, 0));

    // while they're apart both sides use them: everything counts, once
    p.disconnect();
    tap(&p, "ap", -2);
    tap(&p, "gm_ap", 1);
    set(&p, (5, 1));
    p.connect();
    p.until("both", |p| here(p) == (3, 2) && there(p) == (3, 2));
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!((here(&p), there(&p)), ((3, 2), (3, 2)));
}

#[test]
#[ignore]
fn fights_both_ways() {
    use fallout_db::{fight_text, NpcDraft, NpcKind};
    let mut p = Pair::new("fights");
    p.rt.block_on(sqlx::query("DELETE FROM combat_encounters WHERE party_id = ?1").bind(&p.party).execute(p.desk.pool())).unwrap();
    let who = p.one();
    let list = format!("/api/gm/parties/{}/fights", p.party);
    let here = |p: &Pair, id: &str| p.rt.block_on(p.desk.fight(id)).ok();
    let there = |p: &Pair, id: &str| p.rt.block_on(fallout_server::fights::stored(&p.app, id)).unwrap();
    let same = |p: &Pair, id: &str| here(p, id).is_some_and(|f| there(p, id) == Some(fight_text(&f)));
    let act = |p: &Pair, id: &str, changes: Value| {
        let now = p.ask("POST", &format!("/api/gm/fights/{id}"), json!({"changes": changes}));
        assert!(now["problem"].is_null() && now["played"].as_array().unwrap().iter().all(|d| d["refused"].is_null()), "{now}");
        now
    };
    let health = |p: &Pair, id: &str, name: &str| here(p, id).and_then(|f| f.combatants.iter().find(|c| c.name == name).map(|c| c.current_health));

    // the codex is there for the GM, and not in what the players' browsers get
    p.until("the codex", |p| p.ask("GET", "/api/gm/codex", Value::Null).as_array().unwrap().len() > 100);
    assert_eq!(p.rt.block_on(p.web().list_npcs()).unwrap().len(), 0);

    // made here
    let e = p.rt.block_on(p.desk.create_encounter(&p.party, "The ambush")).unwrap();
    let mut d = NpcDraft::new(NpcKind::Creature);
    (d.name, d.health, d.initiative) = ("Rat".into(), Some(20), Some(5));
    p.rt.block_on(p.desk.add_npcs(&e.id, d, "Rat", 2)).unwrap();
    p.until("up", |p| same(p, &e.id));
    // made there, with somebody from the codex and a character
    let new = p.ask("POST", &list, json!({"name": "At the ford"}))["id"].as_str().unwrap().to_string();
    let npc = p.ask("GET", "/api/gm/codex", Value::Null)[0].clone();
    act(&p, &new, json!([{"do": "add_npc", "kind": npc["kind"], "id": npc["id"], "count": 1, "grouped": false}, {"do": "add_characters", "who": [who.id], "followers": true},
        {"do": "add_zone", "name": "the ford"}, {"do": "start", "first": null}]));
    p.until("down", |p| same(p, &new));
    let f = here(&p, &new).unwrap();
    assert!(f.enc.started() && f.zones.len() == 1 && f.combatants.iter().any(|c| c.character() == Some(who.id.as_str())));
    assert!(fallout_net::changed_after(&p.party, 0));

    // apart: both hit the same rat, one gives it a name and the other a turn
    p.disconnect();
    let rat = here(&p, &e.id).unwrap().combatants[0].clone();
    act(&p, &e.id, json!([{"do": "health", "id": rat.id, "by": -3}, {"do": "injury", "id": rat.id, "place": "Head", "by": 1}, {"do": "start", "first": null}]));
    let mut mine = rat.clone();
    mine.current_health -= 4;
    p.rt.block_on(p.desk.save_combatant(&mine)).unwrap();
    let mut enc = p.rt.block_on(p.desk.encounter(&e.id)).unwrap();
    enc.name = "Rats".into();
    p.rt.block_on(p.desk.save_encounter(&enc)).unwrap();
    p.connect();
    p.until("both", |p| health(p, &e.id, "Rat 1") == Some(13) && same(p, &e.id));
    std::thread::sleep(Duration::from_millis(400));
    let f = here(&p, &e.id).unwrap();
    assert_eq!((f.combatants[0].current_health, f.combatants[0].injuries.join(","), f.enc.name.as_str(), f.enc.round), (13, "Head".into(), "Rats", 1));

    // deleted there, and here; one that went on here meanwhile stays
    p.ask("DELETE", &format!("/api/gm/fights/{new}"), Value::Null);
    p.until("gone here", |p| here(p, &new).is_none() && there(p, &new).is_none());
    p.disconnect();
    p.ask("DELETE", &format!("/api/gm/fights/{}", e.id), Value::Null);
    enc = p.rt.block_on(p.desk.encounter(&e.id)).unwrap();
    enc.notes = "they come back".into();
    p.rt.block_on(p.desk.save_encounter(&enc)).unwrap();
    p.connect();
    p.until("it stays", |p| same(p, &e.id));
    p.rt.block_on(p.desk.delete_encounter(&e.id)).unwrap();
    p.until("gone there", |p| there(p, &e.id).is_none());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(p.ask("GET", &list, Value::Null), json!([]));
    assert!(p.sync.as_ref().unwrap().state().error.is_none());
    assert!(p.rt.block_on(p.desk.agreed_fights(&format!("web:{}", p.address))).unwrap().is_empty());
}

#[test]
#[ignore]
fn places_both_ways() {
    use fallout_core::faction::Faction;
    use fallout_core::settlement::Settlement;
    use fallout_db::settle::{material, materials};
    use fallout_db::{FactionRecord, PlaceKind};
    let mut p = Pair::new("both_places");
    for table in ["settlements", "factions"] {
        p.rt.block_on(sqlx::query(&format!("DELETE FROM {table} WHERE party_id = ?1")).bind(&p.party).execute(p.desk.pool())).unwrap();
    }
    let gm = format!("/api/gm/parties/{}", p.party);
    let act = |p: &Pair, what: &str, id: &str, changes: Value| {
        let now = p.ask("POST", &format!("/api/gm/{what}/{id}"), json!({"changes": changes}));
        assert!(now["problem"].is_null() && now["played"].as_array().unwrap().iter().all(|d| d["refused"].is_null()), "{now}");
    };
    let town = |p: &Pair, db: &fallout_db::Db, id: &str| p.rt.block_on(db.town(id)).ok();
    let faction = |p: &Pair, db: &fallout_db::Db, id: &str| p.rt.block_on(db.faction(id)).ok();
    // the same on both sides, stockpile and all
    let same = |p: &Pair, id: &str| {
        let text = |db| town(p, db, id).map(|t| fallout_db::town_text(&t));
        text(&p.desk).is_some() && text(&p.desk) == text(&p.web())
    };

    // one of each made here, and there
    let here = p.rt.block_on(p.desk.create_settlement(&p.party, "Drumlin", &Settlement { people: 5, income: 4, ..Default::default() })).unwrap().id;
    let mut f = FactionRecord::new(&p.party, "Raiders", Faction::custom(false));
    p.rt.block_on(p.desk.save_faction(&f)).unwrap();
    p.until("up", |p| same(p, &here) && faction(p, &p.web(), &f.id).is_some());
    let there = p.ask("POST", &format!("{gm}/settlements"), json!({"name": "The farm", "start": 1}))["id"].as_str().unwrap().to_string();
    let club = p.ask("POST", &format!("{gm}/factions"), json!({"key": "", "name": "The club", "place": true}))["id"].as_str().unwrap().to_string();
    act(&p, "settlements", &there, json!([{"do": "materials", "slot": 0, "by": 10}]));
    p.until("down", |p| same(p, &there) && faction(p, &p.desk, &club).is_some());
    assert_eq!(material(&town(&p, &p.desk, &there).unwrap().stock.stock, 0), 10);
    assert!(fallout_net::changed_after(&p.party, 0));

    // apart: a day passes there, and here they earn something and get materials
    p.disconnect();
    act(&p, "settlements", &here, json!([{"do": "materials", "slot": 0, "by": 7}, {"do": "number", "what": "income", "by": 2}, {"do": "end_day", "day": 1}]));
    act(&p, "factions", &f.id, json!([{"do": "deed", "good": true, "what": "paid", "who": null}, {"do": "rank", "who": null, "to": 4}]));
    let web = town(&p, &p.web(), &here).unwrap();
    let mut mine = town(&p, &p.desk, &here).unwrap();
    mine.s.state.income += 3;
    mine.s.name = "Drumlin Diner".into();
    mine.stock.stock.push(materials(0, 5));
    p.rt.block_on(p.desk.save_town(&mine)).unwrap();
    f.state.deeds.push(fallout_core::faction::Deed { good: false, what: "stole".into(), who: None });
    p.rt.block_on(p.desk.save_faction(&f)).unwrap();
    p.connect();
    p.until("both", |p| same(p, &here) && town(p, &p.desk, &here).unwrap().s.state.day == 2);
    let now = town(&p, &p.desk, &here).unwrap();
    assert_eq!((now.s.name.as_str(), now.s.state.income, material(&now.stock.stock, 0)), ("Drumlin Diner", web.s.state.income + 3, material(&web.stock.stock, 0) + 5));
    p.until("the faction", |p| faction(p, &p.desk, &f.id) == faction(p, &p.web(), &f.id));
    let now = faction(&p, &p.desk, &f.id).unwrap().state;
    assert_eq!((now.deeds.len(), now.party.rank), (2, 4));

    // deleted on either side
    p.ask("DELETE", &format!("/api/gm/settlements/{there}"), Value::Null);
    p.ask("DELETE", &format!("/api/gm/factions/{club}"), Value::Null);
    p.until("gone here", |p| town(p, &p.desk, &there).is_none() && faction(p, &p.desk, &club).is_none());
    p.rt.block_on(p.desk.delete_settlement(&here)).unwrap();
    p.rt.block_on(p.desk.delete_faction(&f.id)).unwrap();
    p.until("gone there", |p| town(p, &p.web(), &here).is_none() && faction(p, &p.web(), &f.id).is_none());
    std::thread::sleep(Duration::from_millis(400));
    let host = format!("web:{}", p.address);
    for kind in [PlaceKind::Settlement, PlaceKind::Faction] {
        assert!(p.rt.block_on(p.desk.agreed_places(kind, &host)).unwrap().is_empty());
    }
    let left: i64 = p.rt.block_on(sqlx::query_scalar("SELECT COUNT(*) FROM deleted_places").fetch_one(&p.app.accounts)).unwrap();
    assert_eq!(left, 0);
    assert!(p.sync.as_ref().unwrap().state().error.is_none());
}

#[test]
#[ignore]
fn places_to_scavenge_both_ways() {
    use fallout_db::{Location, LootLine, PlaceKind};
    let mut p = Pair::new("scavenging");
    p.rt.block_on(sqlx::query("DELETE FROM locations WHERE party_id = ?1").bind(&p.party).execute(p.desk.pool())).unwrap();
    p.rt.block_on(p.desk.set_deck_out(&p.party, &[1, 2])).unwrap();
    let place = |p: &Pair, db: &Db, id: &str| p.rt.block_on(db.location(id)).ok();
    let same = |p: &Pair, id: &str| place(p, &p.desk, id).is_some() && place(p, &p.desk, id) == place(p, &p.web(), id);
    let deck = |p: &Pair, db: &Db| p.rt.block_on(db.deck_out(&p.party)).unwrap();
    let save = |p: &Pair, l: &Location| p.rt.block_on(p.desk.save_location(l)).unwrap();
    let make = format!("/api/gm/parties/{}/scavenging", p.party);
    let made = |p: &Pair, body: Value| p.ask("POST", &make, body)["id"].as_str().unwrap().to_string();

    // one with another inside it, made here; and one made there
    let mut outer = Location::new(&p.party, "Super Duper Mart");
    (outer.level, outer.scale) = (3, 2);
    outer.lines = vec![LootLine { table: "core_food".into(), min: 2, max: 6, ..Default::default() }];
    let mut inner = Location::new(&p.party, "safe");
    (inner.level, inner.parent) = (5, Some(outer.id.clone()));
    save(&p, &outer);
    save(&p, &inner);
    p.until("up", |p| same(p, &outer.id) && same(p, &inner.id) && deck(p, &p.web()) == [1, 2]);
    let there = made(&p, json!({"name": "Shack", "kind": "residential", "scale": 1, "degree": 1}));
    let nook = made(&p, json!({"inside": there}));
    p.until("down", |p| same(p, &there) && same(p, &nook));
    // the tables that only the GM's pages get
    p.until("the tables", |p| p.rt.block_on(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM gm_tables").fetch_one(&p.app.accounts)).unwrap() == 1);
    assert!(!p.ask("GET", "/api/gm/tables", Value::Null)["encounters"].as_array().unwrap().is_empty());

    // apart: they search there, and here it gets a name; cards come and go
    p.disconnect();
    let now = p.ask("POST", &format!("/api/gm/scavenging/{}", outer.id), json!({"changes": [{"do": "take", "searches": 0}]}));
    assert_eq!(now["finds"].as_array().unwrap().len(), 2, "{now}");
    p.ask("POST", &format!("/api/gm/parties/{}/rolls", p.party), json!({"changes": [{"do": "card", "card": 3, "out": true}, {"do": "card", "card": 1, "out": false}]}));
    outer.name = "Lexington Mart".into();
    outer.searches = 1;
    save(&p, &outer);
    p.rt.block_on(p.desk.set_deck_out(&p.party, &[1, 2, 9])).unwrap();
    p.connect();
    p.until("both", |p| same(p, &outer.id) && place(p, &p.web(), &outer.id).unwrap().name == "Lexington Mart");
    let l = place(&p, &p.desk, &outer.id).unwrap();
    assert_eq!((l.searches, l.lines[0].taken, l.haul.as_array().unwrap().len()), (2, 2, 2));
    let sorted = |mut d: Vec<u32>| { d.sort(); d };
    p.until("the deck", |p| sorted(deck(p, &p.desk)) == [2, 3, 9] && sorted(deck(p, &p.web())) == [2, 3, 9]);

    // deleted there with what's inside, but the GM went on with that here
    p.disconnect();
    p.ask("DELETE", &format!("/api/gm/scavenging/{}", outer.id), Value::Null);
    inner.name = "the good safe".into();
    save(&p, &inner);
    p.connect();
    p.until("only the inner one", |p| place(p, &p.desk, &outer.id).is_none() && same(p, &inner.id));
    let l = place(&p, &p.web(), &inner.id).unwrap();
    assert_eq!((l.name.as_str(), l.parent), ("the good safe", None));

    // deleted here with what's inside
    p.rt.block_on(p.desk.delete_location(&there)).unwrap();
    p.rt.block_on(p.desk.delete_location(&inner.id)).unwrap();
    p.until("gone there", |p| [&there, &nook, &inner.id].iter().all(|id| place(p, &p.web(), id).is_none()));
    std::thread::sleep(Duration::from_millis(400));
    assert!([&there, &nook, &inner.id].iter().all(|id| place(&p, &p.desk, id).is_none()));
    assert!(p.rt.block_on(p.desk.agreed_places(PlaceKind::Location, &format!("web:{}", p.address))).unwrap().is_empty());
    let left: i64 = p.rt.block_on(sqlx::query_scalar("SELECT COUNT(*) FROM deleted_places").fetch_one(&p.app.accounts)).unwrap();
    assert_eq!(left, 0);
    assert!(p.sync.as_ref().unwrap().state().error.is_none());
}

/// The GM's browser: a database of its own, filled from the server.
struct Browser {
    db: Db,
    characters: PlayerSync,
    table: GmSync,
    site: Site,
}

struct Site {
    http: reqwest::Client,
    address: String,
    cookie: String,
}

impl Wire for Site {
    async fn ask(&self, method: &'static str, path: String, body: Option<String>) -> Result<Vec<u8>, Refused> {
        let request = self.http.request(method.parse().unwrap(), format!("{}{path}", self.address)).header("origin", &self.address).header("cookie", &self.cookie);
        let answer = request.header("content-type", "application/json").body(body.unwrap_or_default()).send().await.unwrap();
        let (status, bytes) = (answer.status().as_u16(), answer.bytes().await.unwrap().to_vec());
        if status == 200 { Ok(bytes) } else { Err(Refused { status, error: String::from_utf8(bytes).unwrap() }) }
    }
}

impl Browser {
    fn open(p: &Pair, file: &str) -> Browser {
        p.rt.block_on(async {
            let site = Site { http: p.http.clone(), address: p.address.clone(), cookie: p.cookie.clone() };
            let path = p.app.config.data.join(file);
            std::fs::write(&path, site.ask("GET", "/api/gm/game-data".into(), None).await.unwrap()).unwrap();
            let db = Db::open(&path).await.unwrap();
            let state = serde_json::from_slice::<Option<_>>(&site.ask("GET", "/api/app".into(), None).await.unwrap()).unwrap().unwrap();
            let characters = PlayerSync::open(db.clone(), state).await.unwrap();
            let mut table = GmSync::new(db.clone());
            assert_eq!(table.news(&site).await.unwrap(), Vec::<String>::new());
            assert_eq!(table.waiting().await.unwrap(), 0);
            Browser { db, characters, table, site }
        })
    }

    async fn go(&mut self) -> Vec<String> {
        for u in self.characters.unsent().await.unwrap() {
            let r = u.request();
            let reply = self.site.ask(r.method, r.path, r.body).await.map(|b| u.read(&String::from_utf8(b).unwrap()).unwrap());
            self.characters.answered(&u, reply).await.unwrap();
        }
        let mut notes = self.table.send(&self.site).await.unwrap();
        let state: Option<_> = serde_json::from_slice(&self.site.ask("GET", format!("/api/app?rev={}", self.characters.rev), None).await.unwrap()).unwrap();
        if let Some(state) = state {
            self.characters.take(state).await.unwrap();
        }
        notes.extend(self.table.news(&self.site).await.unwrap());
        notes
    }
}

/// Lets the browser and the desktop app go on until `done`; what the browser
/// had to say.
fn both(p: &Pair, b: &mut Browser, what: &str, done: impl Fn(&Pair, &Db) -> bool) -> String {
    let start = Instant::now();
    let mut notes = Vec::new();
    loop {
        notes.extend(p.rt.block_on(b.go()));
        if done(p, &b.db) && p.rt.block_on(b.table.waiting()).unwrap() == 0 {
            return notes.join("\n");
        }
        assert!(start.elapsed() < Duration::from_secs(45), "{what}: {notes:?} {:?}", p.sync.as_ref().map(|s| s.state()));
        std::thread::sleep(Duration::from_millis(60));
    }
}

#[test]
#[ignore]
fn the_gm_s_browser_and_the_desktop_app() {
    use fallout_core::settlement::Settlement;
    use fallout_db::{fight_text, location_text, town_text, Location, NpcDraft, NpcKind, NpcRole, PartyNpc};
    let mut p = Pair::new("gm_browser");
    let party = p.party.clone();
    for table in ["combat_encounters", "locations", "party_npcs", "settlements", "factions"] {
        p.rt.block_on(sqlx::query(&format!("DELETE FROM {table} WHERE party_id = ?1")).bind(&party).execute(p.desk.pool())).unwrap();
    }
    p.rt.block_on(p.desk.set_party_ap(&party, 2, 3)).unwrap();
    let who = p.one();
    let mut d = NpcDraft::new(NpcKind::Creature);
    (d.name, d.level, d.body, d.mind) = ("Kellogg".into(), 1, 9, 4);
    d.apply_derived();
    let boss = PartyNpc { notes: "a synth".into(), ..PartyNpc::new(&party, d.clone(), None, NpcRole::Npc, None) };
    p.rt.block_on(p.desk.save_party_npc(&boss)).unwrap();
    let town = p.rt.block_on(p.desk.create_settlement(&party, "Drumlin", &Settlement { people: 5, ..Default::default() })).unwrap();
    let e = p.rt.block_on(p.desk.create_encounter(&party, "The ambush")).unwrap();
    (d.name, d.health) = ("Rat".into(), Some(20));
    p.rt.block_on(p.desk.add_npcs(&e.id, d, "Rat", 2)).unwrap();
    p.until("up", |p| {
        let web = p.web();
        let have = p.rt.block_on(async { (web.town(&town.id).await.is_ok(), web.companion(&boss.id).await.is_ok(), web.load_party_ap(&p.party).await.unwrap()) });
        have == (true, true, (2, 3)) && p.app.config.data.join("gm_game.db").exists() && p.rt.block_on(fallout_server::fights::stored(&p.app, &e.id)).unwrap().is_some()
    });

    // it opens with all of that, and what only a GM gets
    let mut b = Browser::open(&p, "tab.db");
    p.rt.block_on(async {
        assert_eq!(b.db.list_npcs().await.unwrap().len(), p.desk.list_npcs().await.unwrap().len());
        assert_eq!(b.db.load_party_ap(&party).await.unwrap(), (2, 3));
        assert_eq!(fight_text(&b.db.fight(&e.id).await.unwrap()), fight_text(&p.desk.fight(&e.id).await.unwrap()));
        assert_eq!(b.db.party_npc(&boss.id).await.unwrap().notes, "a synth");
    });

    // everything it does gets to the desktop app
    let new = p.rt.block_on(async {
        let mut rat = b.db.fight(&e.id).await.unwrap().combatants[0].clone();
        rat.current_health -= 3;
        b.db.save_combatant(&rat).await.unwrap();
        let mut n = b.db.party_npc(&boss.id).await.unwrap();
        n.current_health -= 2;
        b.db.save_party_npc(&n).await.unwrap();
        b.db.award(std::slice::from_ref(&who.id), 50, 7).await.unwrap();
        b.db.set_party_ap(&party, 4, 1).await.unwrap();
        b.db.set_deck_out(&party, &[5]).await.unwrap();
        let outer = Location::new(&party, "Super Duper Mart");
        let inner = Location { parent: Some(outer.id.clone()), ..Location::new(&party, "safe") };
        b.db.save_location(&outer).await.unwrap();
        b.db.save_location(&inner).await.unwrap();
        let made = b.db.create_settlement(&party, "Sanctuary", &Settlement::default()).await.unwrap();
        (outer, inner, made.id)
    });
    let same_place = |p: &Pair, web: &Db, id: &str| p.rt.block_on(async {
        match (p.desk.location(id).await, web.location(id).await) {
            (Ok(a), Ok(b)) => location_text(&a) == location_text(&b),
            _ => false,
        }
    });
    let same_town = |p: &Pair, web: &Db, id: &str| p.rt.block_on(async {
        match (p.desk.town(id).await, web.town(id).await) {
            (Ok(a), Ok(b)) => town_text(&a) == town_text(&b),
            _ => false,
        }
    });
    both(&p, &mut b, "down", |p, web| {
        same_place(p, web, &new.0.id) && same_place(p, web, &new.1.id) && same_town(p, web, &new.2)
            && p.here(&who.id).xp == who.xp + 50
            && p.rt.block_on(async {
                let n = p.desk.party_npc(&boss.id).await.unwrap();
                (n.current_health, n.notes.as_str()) == (boss.current_health - 2, "a synth")
                    && p.desk.load_party_ap(&p.party).await.unwrap() == (4, 1)
                    && p.desk.deck_out(&p.party).await.unwrap() == [5]
                    && p.desk.fight(&e.id).await.unwrap().combatants[0].current_health == 17
            })
    });
    assert_eq!(p.here(&who.id).caps, who.caps + 7);

    // apart, both change the same things
    p.disconnect();
    p.rt.block_on(async {
        for (db, people, name) in [(&p.desk, 2, "Drumlin Diner"), (&b.db, 3, "Drumlin")] {
            let mut t = db.town(&town.id).await.unwrap();
            t.s.state.people += people;
            t.s.name = name.into();
            db.save_town(&t).await.unwrap();
            let mut n = db.party_npc(&boss.id).await.unwrap();
            n.current_health -= 1;
            if name == "Drumlin Diner" {
                n.draft.name = "Conrad".into();
            }
            db.save_party_npc(&n).await.unwrap();
        }
    });
    p.rt.block_on(b.go());
    p.connect();
    let all = |p: &Pair, web: &Db| {
        same_town(p, web, &town.id) && p.rt.block_on(async {
            let (a, b) = (p.desk.party_npc(&boss.id).await.unwrap(), web.party_npc(&boss.id).await.unwrap());
            (a.current_health, a.draft.name.as_str()) == (boss.current_health - 4, "Conrad") && (b.current_health, b.draft.name.as_str()) == (a.current_health, "Conrad")
        })
    };
    both(&p, &mut b, "together", all);
    let t = p.rt.block_on(p.desk.town(&town.id)).unwrap();
    assert_eq!((t.s.state.people, t.s.name.as_str()), (10, "Drumlin Diner"));
    // and then it's quiet: nobody sends anything back and forth
    for _ in 0..6 {
        assert!(p.rt.block_on(b.go()).is_empty());
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(all(&p, &b.db) && p.rt.block_on(p.desk.town(&town.id)).unwrap() == t);

    // deleted in the browser, with what's inside: gone everywhere, for good
    p.rt.block_on(async {
        b.db.delete_location(&new.0.id).await.unwrap();
        b.db.delete_settlement(&new.2).await.unwrap();
        b.db.delete_encounter(&e.id).await.unwrap();
    });
    let gone = |p: &Pair, db: &Db| p.rt.block_on(async {
        db.location(&new.0.id).await.is_err() && db.location(&new.1.id).await.is_err() && db.settlement(&new.2).await.is_err() && db.fight(&e.id).await.is_err()
    });
    both(&p, &mut b, "deleted there", |p, web| gone(p, web) && gone(p, &p.desk));
    for _ in 0..5 {
        p.rt.block_on(b.go());
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(gone(&p, &b.db) && gone(&p, &p.desk) && gone(&p, &p.web()));

    // deleted here, where the browser went on with it, and where it didn't
    let second = p.rt.block_on(b.db.create_settlement(&party, "Abernathy", &Settlement::default())).unwrap();
    both(&p, &mut b, "one more", |p, web| same_town(p, web, &second.id));
    p.rt.block_on(async {
        p.desk.delete_settlement(&second.id).await.unwrap();
        p.desk.delete_settlement(&town.id).await.unwrap();
    });
    p.until("off the server", |p| {
        let web = p.web();
        p.rt.block_on(async { web.settlement(&town.id).await.is_err() && web.settlement(&second.id).await.is_err() })
    });
    p.rt.block_on(async {
        let mut t = b.db.town(&second.id).await.unwrap();
        t.s.state.notes = "still here".into();
        b.db.save_town(&t).await.unwrap();
    });
    let said = both(&p, &mut b, "one stays", |p, web| same_town(p, web, &second.id) && p.rt.block_on(web.settlement(&town.id)).is_err());
    assert_eq!(said, "Drumlin Diner was deleted elsewhere");

    // another tab, opened now, has the same
    let c = Browser::open(&p, "tab2.db");
    assert!(same_town(&p, &c.db, &second.id));
    assert!(p.sync.as_ref().unwrap().state().error.is_none(), "{}", p.log());
}

#[test]
#[ignore]
fn the_gm_s_browser_makes_party_npcs_and_stores() {
    use fallout_core::store::{Stock, StoreKind, StoreSize};
    use fallout_db::{companion_text, store_text, DogArmor, NpcDraft, NpcKind, NpcRole, PartyNpc, Reputation, Store};
    let mut p = Pair::new("gm_browser_stores");
    let party = p.party.clone();
    for table in ["party_npcs", "stores"] {
        p.rt.block_on(sqlx::query(&format!("DELETE FROM {table} WHERE party_id = ?1")).bind(&party).execute(p.desk.pool())).unwrap();
    }
    let who = p.one();
    p.rt.block_on(sqlx::query("UPDATE characters SET caps = 500 WHERE id = ?1").bind(&who.id).execute(p.desk.pool())).unwrap();
    let line = |label: &str, quantity, price| Stock { kind: "text".into(), label: label.into(), quantity, price: Some(price), ..Default::default() };
    let have = |s: &Store, label: &str| s.stock.iter().filter(|l| l.label == label).map(|l| l.quantity).sum::<u32>();
    p.until("the caps", |p| p.settled() && p.app.config.data.join("gm_game.db").exists() && p.rt.block_on(p.web().load_character(&who.id)).is_ok_and(|r| r.caps == 500));
    let mut b = Browser::open(&p, "stores.db");
    let armor: i64 = p.rt.block_on(sqlx::query_scalar("SELECT MIN(id) FROM apparel WHERE dog = 1").fetch_one(p.desk.pool())).unwrap();
    let worn = |p: &Pair, db: &Db| p.rt.block_on(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM character_apparel WHERE character_id = ?1 AND apparel_id = ?2").bind(&who.id).bind(armor).fetch_one(db.pool())).unwrap();
    let had = worn(&p, &p.desk);

    // made in the browser: a dog in armor that likes its owner, and a store it keeps
    let mut d = NpcDraft::new(NpcKind::Creature);
    (d.name, d.level, d.body, d.mind) = ("Rex".into(), 1, 5, 4);
    d.apply_derived();
    let mut rex = PartyNpc { notes: "a synth".into(), ..PartyNpc::new(&party, d, Some("Dogmeat".into()), NpcRole::Companion, Some(who.id.clone())) };
    rex.armor = vec![DogArmor { id: armor, name: "vest".into(), physical: 1, energy: 1, head: false }];
    let mut moe = Store::new(&party, "Moe's", StoreKind::General, StoreSize::Shop);
    (moe.caps, moe.notes, moe.free, moe.visible, moe.keeper_npc) = (50, "a front".into(), true, true, Some(format!("party:{}", rex.id)));
    moe.stock = vec![line("Rope", 5, 10), line("Lamp", 2, 10)];
    p.rt.block_on(async {
        b.db.save_party_npc(&rex).await.unwrap();
        b.db.set_npc_reputation(&rex.id, &Reputation { character_id: who.id.clone(), rank: 5, negative: 0, notes: "good boy".into() }).await.unwrap();
        b.db.save_store(&moe).await.unwrap();
    });
    let same = |p: &Pair, web: &Db| p.rt.block_on(async {
        let npc = match (p.desk.fellow(&rex.id).await, web.fellow(&rex.id).await) {
            (Ok(a), Ok(b)) => companion_text(&a) == companion_text(&b),
            _ => false,
        };
        let store = match (p.desk.store(&moe.id).await, web.store(&moe.id).await) {
            (Ok(a), Ok(b)) => store_text(&a) == store_text(&b),
            _ => false,
        };
        npc && store
    });
    both(&p, &mut b, "made", same);
    let here = p.rt.block_on(p.desk.fellow(&rex.id)).unwrap();
    assert_eq!((here.npc.notes.as_str(), here.reputation[0].rank), ("a synth", 5));
    let here = p.rt.block_on(p.desk.store(&moe.id)).unwrap();
    assert_eq!((here.notes.as_str(), here.visible), ("a front", true));

    // apart: a player buys, the GM changes the price in the browser and stocks
    // up in the desktop app, and all of them hit the dog
    p.disconnect();
    let shop = format!("/api/characters/{}/stores/{}", who.id, moe.id);
    let list = json!([[line("Rope", 1, 10).key(), 2]]);
    let caps = p.ask("POST", &shop, json!({"buy": list}))["caps"].clone();
    p.ask("POST", &shop, json!({"buy": list, "once": "a", "caps": caps}));
    p.ask("POST", &format!("/api/characters/{}/sheet", who.id), json!({"changes": [{"do": "companion_health", "id": rex.id, "by": -1}]}));
    p.rt.block_on(async {
        for db in [&p.desk, &b.db] {
            let mut n = db.party_npc(&rex.id).await.unwrap();
            n.current_health -= 1;
            db.save_party_npc(&n).await.unwrap();
        }
        let mut s = b.db.store(&moe.id).await.unwrap();
        (s.stock[0].price, s.name) = (Some(12), "Moe's Bats".into());
        b.db.save_store(&s).await.unwrap();
        let mut s = p.desk.store(&moe.id).await.unwrap();
        s.stock[0].quantity += 3;
        s.stock.push(line("Hat", 1, 4));
        p.desk.save_store(&s).await.unwrap();
        b.go().await;
    });
    p.connect();
    both(&p, &mut b, "together", |p, web| same(p, web) && p.rt.block_on(async {
        let s = web.store(&moe.id).await.unwrap();
        have(&s, "Rope") == 6 && have(&s, "Hat") == 1 && web.party_npc(&rex.id).await.unwrap().current_health == rex.current_health - 3
    }));
    let s = p.rt.block_on(p.desk.store(&moe.id)).unwrap();
    assert_eq!((s.name.as_str(), s.caps, s.stock[0].price), ("Moe's Bats", 50 + caps.as_i64().unwrap(), Some(12)));
    // and then it's quiet
    for _ in 0..6 {
        assert!(p.rt.block_on(b.go()).is_empty());
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(same(&p, &b.db) && p.rt.block_on(p.desk.store(&moe.id)).unwrap() == s);

    // deleted in the browser: gone everywhere, and the armor is back just once
    p.rt.block_on(async {
        b.db.remove_party_npc(&rex.id).await.unwrap();
        b.db.delete_store(&moe.id).await.unwrap();
    });
    let gone = |p: &Pair, db: &Db| p.rt.block_on(async { db.companion(&rex.id).await.is_err() && db.store(&moe.id).await.is_err() }) && worn(p, db) == had + 1;
    both(&p, &mut b, "deleted there", |p, web| gone(p, web) && gone(p, &p.desk) && gone(p, &p.web()));
    for _ in 0..5 {
        p.rt.block_on(b.go());
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(gone(&p, &b.db) && gone(&p, &p.desk) && gone(&p, &p.web()));
    let left: i64 = p.rt.block_on(sqlx::query_scalar("SELECT COUNT(*) FROM deleted_places").fetch_one(&p.app.accounts)).unwrap();
    assert_eq!(left, 0);

    // deleted in the desktop app: gone in the browser
    let two = Store { visible: false, ..Store::new(&party, "The back room", StoreKind::Weapons, StoreSize::Stand) };
    p.rt.block_on(p.desk.save_store(&two)).unwrap();
    both(&p, &mut b, "the second", |p, web| p.rt.block_on(web.store(&two.id)).is_ok());
    p.rt.block_on(p.desk.delete_store(&two.id)).unwrap();
    let said = both(&p, &mut b, "gone too", |p, web| p.rt.block_on(web.store(&two.id)).is_err());
    assert_eq!(said, "The back room was deleted elsewhere");
    assert!(p.sync.as_ref().unwrap().state().error.is_none(), "{}", p.log());
}

/// Asked for on the web, answered in the desktop app, and in an open browser
/// before the character that has it.
#[test]
#[ignore]
fn item_requests_both_ways() {
    use fallout_db::{AskState, ItemAsk, ItemDraft, ItemKind};

    let p = Pair::new("item_requests");
    let who = p.one();
    let draft = ItemDraft { name: "Lucky Rock".into(), ..ItemDraft::blank(ItemKind::Gear) };
    p.rt.block_on(p.web().ask_item(&p.party, &p.player, &ItemAsk { id: "one".into(), draft: draft.clone(), note: String::new() })).unwrap();
    p.rt.block_on(p.web().ask_item(&p.party, &p.player, &ItemAsk { id: "two".into(), draft, note: String::new() })).unwrap();
    // a player's page that's open already
    let state = || p.rt.block_on(async {
        let db = p.app.game().await.unwrap();
        let text = fallout_db::sync_text(&db.load_character(&who.id).await.unwrap());
        fallout_net::web::AppState {
            items: db.every_own_item().await.unwrap(),
            requests: db.item_requests_of(&p.player).await.unwrap(),
            characters: vec![CharacterDoc { rev: fallout_server::merge::rev(&text), id: who.id.clone(), player_id: p.player.clone(), party_id: p.party.clone(), text }],
            ..Default::default()
        }
    });
    let bytes = p.rt.block_on(p.desk.game_data(&p.app.config.data.join("page.db"))).unwrap();
    let file = p.app.config.data.join("open_page.db");
    std::fs::write(&file, bytes).unwrap();
    let page = p.rt.block_on(Db::open(&file)).unwrap();
    p.rt.block_on(async {
        page.put_player(&p.player, "them").await.unwrap();
        page.put_party(&p.party, "theirs", &[1], false, false).await.unwrap();
    });
    let mut open = p.rt.block_on(PlayerSync::open(page.clone(), state())).unwrap();

    let sync = p.sync.as_ref().unwrap();
    p.until("the requests", |_| sync.state().requests.len() == 2);
    let q = sync.state().requests.remove(0);
    let item = ItemDraft { party: Some(p.party.clone()), ..q.draft };
    let id = p.rt.block_on(p.desk.save_item(&item)).unwrap();
    sync.answer_item(&p.rt, "one", Some(&item), "yes").unwrap();
    sync.answer_item(&p.rt, "two", None, "one is enough").unwrap();
    assert!(sync.answer_item(&p.rt, "two", None, "").unwrap_err().contains("answered already"));
    p.until("the item", |p| p.rt.block_on(p.web().item_draft(ItemKind::Gear, id)).is_ok());
    assert!(p.rt.block_on(p.web().item_requests_of(&p.player)).unwrap().iter().all(|q| q.state != AskState::Waiting));
    // the answers outlive the game data that came after them, and the item is
    // the character's to have
    p.change(&who.id, |r| r.gear.push((id, 1)));
    p.until("the character with it", |p| p.here(&who.id).gear.contains(&(id, 1)));
    let notes = p.rt.block_on(open.take(state())).unwrap();
    assert!(notes.contains(&"the GM approved Lucky Rock: \"yes\"".to_string()) && notes.len() == 2, "{notes:?}");
    assert!(p.rt.block_on(page.load_character(&who.id)).unwrap().gear.contains(&(id, 1)));
    p.until("quiet", |p| p.settled());
}

/// Vehicles, journeys, camps and extended tests, between the desktop app, the
/// server and the GM's browser (8.18.0).
#[test]
#[ignore]
fn on_the_road_both_ways() {
    use fallout_core::camp::Camp;
    use fallout_core::journey::Journey;
    use fallout_core::store::Stock;
    use fallout_core::vehicle::Vehicle;
    use fallout_db::{car_text, fight_text, trial_text, trip_text, Attempt, Combatant, ExtendedTest, OnTheRoad};
    let mut p = Pair::new("road");
    let party = p.party.clone();
    for table in ["combat_encounters", "party_vehicles", "travels", "extended_tests"] {
        p.rt.block_on(sqlx::query(&format!("DELETE FROM {table} WHERE party_id = ?1")).bind(&party).execute(p.desk.pool())).unwrap();
    }
    let who = p.one();
    let model = Vehicle { name: "Buggy".into(), health: 30, max_fuel: 20, ..Vehicle::blank() };
    let mut car = p.rt.block_on(p.desk.create_party_vehicle(&party, "Betsy", model)).unwrap();
    (car.owner_id, car.state.notes) = (Some(who.id.clone()), "rigged".into());
    p.rt.block_on(p.desk.save_party_vehicle(&car)).unwrap();
    let way = p.rt.block_on(p.desk.create_travel(&party, &Journey { to: "Rivet City".into(), ..Default::default() })).unwrap();
    let camp = p.rt.block_on(p.desk.create_travel(&party, &Camp { name: "The overpass".into(), ..Default::default() })).unwrap();
    let test = p.rt.block_on(p.desk.create_extended_test(&ExtendedTest { participants: vec![who.id.clone()], ..ExtendedTest::example(&party) })).unwrap();
    let e = p.rt.block_on(p.desk.create_encounter(&party, "The chase")).unwrap();
    p.rt.block_on(p.desk.save_combatant(&Combatant::for_party_vehicle(&e.id, &car))).unwrap();

    let car_of = |p: &Pair, db: &Db| p.rt.block_on(db.car(&car.id)).ok().map(|c| car_text(&c));
    let trip_of = |p: &Pair, db: &Db, id: &str| p.rt.block_on(db.trip(id)).ok().map(|t| trip_text(&t));
    let test_of = |p: &Pair, db: &Db| p.rt.block_on(db.trial(&test.uid)).ok().map(|t| trial_text(&t));
    let fight_of = |p: &Pair, db: &Db| p.rt.block_on(db.fight(&e.id)).ok().map(|f| fight_text(&f));
    let health = |p: &Pair, db: &Db| p.rt.block_on(db.party_vehicle(&car.id)).unwrap().unwrap().state.health;
    let same = |p: &Pair, web: &Db| {
        car_of(p, &p.desk).is_some() && car_of(p, &p.desk) == car_of(p, web) && test_of(p, &p.desk) == test_of(p, web) && fight_of(p, &p.desk) == fight_of(p, web)
            && [&way, &camp].iter().all(|id| trip_of(p, &p.desk, id) == trip_of(p, web, id))
    };
    p.until("up", |p| {
        let web = p.web();
        p.app.config.data.join("gm_game.db").exists() && test_of(p, &web).is_some() && test_of(p, &web) == test_of(p, &p.desk) && car_of(p, &web) == car_of(p, &p.desk)
            && trip_of(p, &web, &camp).is_some() && trip_of(p, &web, &way).is_some() && p.rt.block_on(fallout_server::fights::stored(&p.app, &e.id)).unwrap().is_some()
    });
    let mut b = Browser::open(&p, "road.db");
    assert!(same(&p, &b.db));

    // what's done in the browser
    p.rt.block_on(async {
        let mut c = b.db.car(&car.id).await.unwrap();
        c.v.state.fuel -= 2;
        c.trunk.stock = vec![Stock { kind: "text".into(), label: "Rope".into(), quantity: 2, ..Default::default() }];
        b.db.save_car(&c).await.unwrap();
        // hit in a fight: that's the same vehicle
        let mut hit = b.db.fight(&e.id).await.unwrap().combatants[0].clone();
        assert_eq!((hit.current_health, hit.max_health), (30, 30));
        hit.current_health -= 4;
        b.db.save_combatant(&hit).await.unwrap();
        b.db.save_travel(&way, &Journey { to: "Rivet City".into(), done: 90, ..Default::default() }).await.unwrap();
        let mut t = b.db.trial(&test.uid).await.unwrap().test;
        let (damage, breakthroughs) = t.resolve(true, 7, 0);
        b.db.record_attempt(&t, &Attempt { who: who.name.clone(), character_id: Some(who.id.clone()), success: true, damage, breakthroughs, ..Default::default() }).await.unwrap();
    });
    both(&p, &mut b, "down", |p, web| same(p, web) && health(p, &p.desk) == 26);
    p.rt.block_on(async {
        let t = p.desk.trial(&test.uid).await.unwrap();
        assert_eq!((t.test.id, t.test.effort_left, t.test.achieved, t.attempts.len()), (test.id, 15, 1, 1));
        assert!(matches!(p.desk.trip(&way).await.unwrap().state, OnTheRoad::Journey(j) if j.done == 90));
        assert_eq!(p.desk.car(&car.id).await.unwrap().trunk.stock[0].quantity, 2);
    });

    // on the web's own fight page, by hand
    let now = p.ask("POST", &format!("/api/gm/fights/{}", e.id), json!({"changes": [{"do": "health", "id": p.rt.block_on(p.desk.fight(&e.id)).unwrap().combatants[0].id, "by": -1}]}));
    assert!(now["problem"].is_null(), "{now}");
    assert_eq!(health(&p, &p.web()), 25);
    both(&p, &mut b, "by hand", |p, web| same(p, web) && health(p, &p.desk) == 25);
    // every hit counts once, however long they go on
    for _ in 0..6 {
        p.rt.block_on(b.go());
        std::thread::sleep(Duration::from_millis(60));
    }
    assert_eq!([&p.desk, &p.web(), &b.db].map(|db| health(&p, db)), [25; 3]);
    // players see it, without the notes
    let seen = p.ask("GET", &format!("/api/characters/{}/sheet", who.id), Value::Null)["vehicles"].to_string();
    assert!(seen.contains("Betsy") && seen.contains("Rope x2") && seen.contains(&who.name) && !seen.contains("rigged"));

    // apart, both go on
    p.disconnect();
    p.rt.block_on(async {
        for (db, by, fuel, name) in [(&p.desk, 2, 1, "Old Betsy"), (&b.db, 3, 4, "Betsy")] {
            let mut hit = db.fight(&e.id).await.unwrap().combatants[0].clone();
            hit.current_health -= by;
            db.save_combatant(&hit).await.unwrap();
            let mut c = db.car(&car.id).await.unwrap();
            (c.v.state.fuel, c.v.name) = (c.v.state.fuel - fuel, name.into());
            db.save_car(&c).await.unwrap();
            let mut t = db.trial(&test.uid).await.unwrap().test;
            t.resolve(true, 2 + by, 0);
            db.record_attempt(&t, &Attempt { who: name.into(), success: true, damage: by, ..Default::default() }).await.unwrap();
        }
    });
    p.rt.block_on(b.go());
    p.connect();
    both(&p, &mut b, "together", |p, web| same(p, web) && health(p, &p.desk) == 20);
    let (c, t) = p.rt.block_on(async { (p.desk.car(&car.id).await.unwrap(), p.desk.trial(&test.uid).await.unwrap()) });
    assert_eq!((c.v.state.fuel, c.v.name.as_str(), t.test.effort_left, t.attempts.len()), (13, "Old Betsy", 10, 3));
    for _ in 0..6 {
        assert!(p.rt.block_on(b.go()).is_empty());
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(same(&p, &b.db) && health(&p, &p.desk) == 20);

    // new ones from the browser; deleted on either side
    let new = p.rt.block_on(async {
        b.db.delete_trial(&test.uid).await.unwrap();
        b.db.delete_travel(&camp).await.unwrap();
        p.desk.delete_party_vehicle(&car.id).await.unwrap();
        b.db.create_extended_test(&ExtendedTest::example(&party)).await.unwrap().uid
    });
    both(&p, &mut b, "gone", |p, web| {
        let old = |db: &Db| car_of(p, db).is_some() || test_of(p, db).is_some() || trip_of(p, db, &camp).is_some();
        !old(&p.desk) && !old(web) && !old(&p.web()) && p.rt.block_on(p.desk.trial(&new)).is_ok()
    });
    // (the fight still has what it was)
    assert_eq!(p.rt.block_on(p.desk.fight(&e.id)).unwrap().combatants.len(), 1);
    p.until("quiet", |p| p.sync.as_ref().unwrap().state().error.is_none());
}

/// Custom items made, changed, approved and deleted in the GM's browser
/// (8.19.0) get to the desktop app, whose game data doesn't undo them.
#[test]
#[ignore]
fn custom_items_from_the_browser() {
    use fallout_db::{AskState, ItemAsk, ItemDraft, ItemKind, Shots, What};

    let mut p = Pair::new("custom_items");
    let who = p.one();
    let gear = |name: &str| ItemDraft { name: name.into(), cost: 10, ..ItemDraft::blank(ItemKind::Gear) };
    let of = |p: &Pair, db: &Db, kind: ItemKind, id: i64| p.rt.block_on(db.item_draft(kind, id)).ok();
    let rock = p.rt.block_on(p.desk.save_item(&gear("Lucky Rock"))).unwrap();
    let bait = p.rt.block_on(p.desk.save_item(&gear("Bait"))).unwrap();
    p.until("up", |p| of(p, &p.web(), ItemKind::Gear, bait).is_some() && p.app.config.data.join("gm_game.db").exists());
    let ask = ItemAsk { id: "one".into(), draft: gear("Teddy"), note: "please".into() };
    p.rt.block_on(p.web().ask_item(&p.party, &p.player, &ask)).unwrap();
    let mut b = Browser::open(&p, "custom_items.db");
    assert_eq!((b.characters.asked.len(), b.characters.asked[0].note.as_str()), (1, "please"));

    // while the desktop app is off
    p.disconnect();
    let was = of(&p, &b.db, ItemKind::Gear, rock).unwrap();
    let ok = |v: Value| assert_eq!(v, json!({}));
    let no = |method: &str, path: &str, body: Value| {
        p.rt.block_on(async {
            let request = p.http.request(method.parse().unwrap(), format!("{}{path}", p.address)).header("origin", &p.address).header("cookie", &p.cookie);
            let answer = request.json(&body).send().await.unwrap();
            assert_eq!(answer.status().as_u16(), 400);
            answer.json::<Value>().await.unwrap()["error"].as_str().unwrap().to_string()
        })
    };
    ok(p.ask("PUT", "/api/gm/items", json!({"item": ItemDraft { weight: 3, cost: 50, ..was.clone() }, "was": was})));
    let mut holy = ItemDraft { name: "Holy Handful".into(), ..ItemDraft::blank(ItemKind::Weapon) }.with_id();
    let What::Weapon(w) = &mut holy.what else { panic!() };
    w.shots = Shots::Itself;
    // (sent twice, it's one)
    for _ in 0..2 {
        ok(p.ask("PUT", "/api/gm/items", json!({"item": holy, "was": null})));
    }
    let teddy = ItemDraft { party: Some(p.party.clone()), cost: 99, ..b.characters.asked[0].draft.clone() };
    ok(p.ask("POST", "/api/gm/item-requests/one", json!({"approved": teddy, "words": "enjoy"})));
    assert!(no("POST", "/api/gm/item-requests/one", json!({"approved": teddy})).contains("answered already"));
    ok(p.ask("DELETE", &format!("/api/gm/items/gear/{bait}"), Value::Null));
    assert!(no("PUT", "/api/gm/items", json!({"item": gear("lucky rock").with_id(), "was": null})).contains("another name"));
    assert!(no("PUT", "/api/gm/items", json!({"item": ItemDraft { party: Some("nowhere".into()), ..gear("X").with_id() }, "was": null})).contains("that campaign"));
    let (holy, teddy) = (holy.id.unwrap(), teddy.id.unwrap());
    let ammo = |p: &Pair, db: &Db| p.rt.block_on(sqlx::query_scalar::<_, Option<i64>>("SELECT ammo FROM weapons WHERE id = ?1").bind(holy).fetch_optional(db.pool())).unwrap().flatten();

    // the browser has it with the next news, and players can have it at once
    p.rt.block_on(b.go());
    assert!(b.characters.asked.is_empty() && of(&p, &b.db, ItemKind::Gear, bait).is_none());
    assert_eq!(of(&p, &b.db, ItemKind::Gear, rock).unwrap().cost, 50);
    assert_eq!(p.rt.block_on(p.web().item_requests_of(&p.player)).unwrap()[0].state, AskState::Approved);
    p.change(&who.id, |r| r.gear.push((teddy, 1)));

    // meanwhile, at the desktop
    let here = of(&p, &p.desk, ItemKind::Gear, rock).unwrap();
    p.rt.block_on(p.desk.save_item(&ItemDraft { cost: 20, rarity: 2, ..here })).unwrap();
    p.connect();
    let done = |p: &Pair| {
        let web = p.web();
        let all = |db: &Db| p.rt.block_on(db.every_own_item()).unwrap();
        all(&p.desk) == all(&web) && of(p, &p.desk, ItemKind::Weapon, holy).is_some() && p.here(&who.id).gear.contains(&(teddy, 1))
    };
    p.until("down", done);
    let now = of(&p, &p.desk, ItemKind::Gear, rock).unwrap();
    assert_eq!((now.weight, now.cost, now.rarity), (3, 20, 2));
    assert!(of(&p, &p.desk, ItemKind::Gear, bait).is_none());
    assert_eq!(of(&p, &p.desk, ItemKind::Gear, teddy).unwrap().cost, 99);
    // a thrown weapon's ammunition is the same one everywhere
    assert!(ammo(&p, &p.desk).is_some() && ammo(&p, &p.desk) == ammo(&p, &p.web()));

    // connected: someone at the desk has it, so it can't go
    let hero = p.rt.block_on(p.desk.list_characters()).unwrap().into_iter().find(|c| c.party_id != p.party).map(|c| c.id);
    if let Some(hero) = &hero {
        p.rt.block_on(sqlx::query("INSERT INTO character_gear (character_id, gear_id, quantity) VALUES (?1, ?2, 1)").bind(hero).bind(rock).execute(p.desk.pool())).unwrap();
    }
    ok(p.ask("DELETE", &format!("/api/gm/items/gear/{rock}"), Value::Null));
    ok(p.ask("DELETE", &format!("/api/gm/items/weapons/{holy}"), Value::Null));
    p.until("gone", |p| of(p, &p.desk, ItemKind::Weapon, holy).is_none() && of(p, &p.desk, ItemKind::Gear, rock).is_some() == hero.is_some() && of(p, &p.web(), ItemKind::Gear, rock).is_some() == hero.is_some());
    p.rt.block_on(b.go());
    assert_eq!(of(&p, &b.db, ItemKind::Gear, rock).is_some(), hero.is_some());
    assert!(of(&p, &b.db, ItemKind::Weapon, holy).is_none());
    p.until("quiet", |p| p.sync.as_ref().unwrap().state().error.is_none() && p.rt.block_on(fallout_server::items::changes(&p.app)).unwrap().is_empty() && p.settled());
}

/// The same for NPCs of the codex (8.20.0).
#[test]
#[ignore]
fn custom_npcs_from_the_browser() {
    use fallout_db::{NpcDraft, NpcKind};
    use fallout_net::web::NpcEdit;

    let mut p = Pair::new("custom_npcs");
    let npc = |kind, name: &str| NpcDraft { name: name.into(), health: Some(10), xp: Some(20), ..NpcDraft::new(kind) };
    let of = |p: &Pair, db: &Db, kind: NpcKind, id: &str| p.rt.block_on(db.npc_draft(kind, id)).ok();
    let rat = p.rt.block_on(p.desk.save_npc(&npc(NpcKind::Creature, "Lucky Rat"))).unwrap();
    let ghost = p.rt.block_on(p.desk.save_npc(&npc(NpcKind::Character, "Ghost"))).unwrap();
    let on_page = |p: &Pair, name: &str| p.ask("GET", "/api/gm/codex", Value::Null).as_array().unwrap().iter().any(|n| n["name"] == name);
    p.until("up", |p| on_page(p, "Ghost") && p.app.config.data.join("gm_game.db").exists());
    let mut b = Browser::open(&p, "custom_npcs.db");
    let opened = of(&p, &b.db, NpcKind::Creature, &rat).unwrap();
    assert_eq!(opened.name, "Lucky Rat");
    let edit = |npc: &NpcDraft, was: Option<&NpcDraft>| NpcEdit { id: npc.id.clone().unwrap(), npc: npc.clone(), was: was.cloned() };
    let no = |method: &str, path: &str, body: Value| {
        p.rt.block_on(async {
            let request = p.http.request(method.parse().unwrap(), format!("{}{path}", p.address)).header("origin", &p.address).header("cookie", &p.cookie);
            let answer = request.json(&body).send().await.unwrap();
            (answer.status().as_u16(), answer.json::<Value>().await.unwrap()["error"].as_str().unwrap().to_string())
        })
    };

    // while the desktop app is off
    if let Some(sync) = p.sync.take() {
        p.rt.block_on(sync.finish());
    }
    let save = |p: &Pair, all: &[NpcEdit]| assert_eq!(p.ask("PUT", "/api/gm/npcs", json!(all)), json!({}));
    save(&p, &[edit(&NpcDraft { name: "Unlucky Rat".into(), health: Some(30), ..opened.clone() }, Some(&opened))]);
    let (dog, boss) = (npc(NpcKind::Creature, " Web Dog ").with_id(), npc(NpcKind::Character, "Web Boss").with_id());
    // (sent twice, they're one each)
    for _ in 0..2 {
        save(&p, &[edit(&dog, None), edit(&boss, None)]);
    }
    assert_eq!(p.ask("DELETE", &format!("/api/gm/npcs/character/{ghost}"), Value::Null), json!({}));
    let (dog, boss) = (dog.id.unwrap(), boss.id.unwrap());
    // not a book's, not without a name, and not one that isn't there
    let book = p.rt.block_on(p.desk.list_npcs()).unwrap().into_iter().find(|n| n.sourcebook_id == 1 && n.kind == NpcKind::Creature).unwrap();
    let theirs = p.rt.block_on(p.desk.npc_draft(book.kind, &book.id)).unwrap();
    assert!(no("PUT", "/api/gm/npcs", json!([edit(&theirs, Some(&theirs))])).1.contains("a book's"));
    assert!(no("DELETE", &format!("/api/gm/npcs/creature/{}", book.id), Value::Null).1.contains("a book's"));
    assert!(no("PUT", "/api/gm/npcs", json!([edit(&npc(NpcKind::Creature, " ").with_id(), None)])).1.contains("a name"));
    assert_eq!(no("PUT", "/api/gm/npcs", json!([NpcEdit { id: "900".into(), npc: npc(NpcKind::Creature, "x"), was: None }])).0, 400);
    assert_eq!(no("DELETE", "/api/gm/npcs/creature/-1", Value::Null).0, 404);

    // on the web's own pages at once, and in the app with the next news
    assert!(on_page(&p, "Web Dog") && on_page(&p, "Unlucky Rat") && !on_page(&p, "Ghost") && !on_page(&p, "Lucky Rat"));
    p.rt.block_on(b.go());
    assert!(of(&p, &b.db, NpcKind::Character, &boss).is_some() && of(&p, &b.db, NpcKind::Character, &ghost).is_none());
    assert_eq!(of(&p, &b.db, NpcKind::Creature, &rat).unwrap().health, Some(30));
    // and in one that's opened now, though its game data is older
    let late = Browser::open(&p, "custom_npcs_late.db");
    assert!(of(&p, &late.db, NpcKind::Creature, &dog).is_some() && of(&p, &late.db, NpcKind::Character, &ghost).is_none());

    // meanwhile, at the desktop
    let here = of(&p, &p.desk, NpcKind::Creature, &rat).unwrap();
    p.rt.block_on(p.desk.save_npc(&NpcDraft { health: Some(12), body: 9, ..here })).unwrap();
    p.connect();
    let same = |p: &Pair| {
        let text = serde_json::to_string(&p.rt.block_on(p.desk.codex()).unwrap()).unwrap();
        let there = p.rt.block_on(fallout_server::fights::npcs(&p.app)).unwrap();
        text == serde_json::to_string(&there).unwrap() && p.rt.block_on(fallout_server::npcs::changes(&p.app)).unwrap().is_empty()
    };
    p.until("down", same);
    let now = of(&p, &p.desk, NpcKind::Creature, &rat).unwrap();
    assert_eq!((now.name.as_str(), now.health, now.body), ("Unlucky Rat", Some(12), 9));
    assert_eq!(of(&p, &p.desk, NpcKind::Creature, &dog).unwrap().name, "Web Dog");
    assert!(of(&p, &p.desk, NpcKind::Character, &boss).is_some() && of(&p, &p.desk, NpcKind::Character, &ghost).is_none());

    // connected: what was made there is used and deleted here
    p.rt.block_on(b.go());
    assert_eq!(of(&p, &b.db, NpcKind::Creature, &rat), Some(now));
    assert_eq!(p.ask("DELETE", &format!("/api/gm/npcs/creature/{dog}"), Value::Null), json!({}));
    p.until("gone", |p| of(p, &p.desk, NpcKind::Creature, &dog).is_none() && same(p));
    p.rt.block_on(p.desk.delete_custom_npc(NpcKind::Character, &boss)).unwrap();

    p.until("gone there", |p| !on_page(p, "Web Boss") && same(p));
    p.rt.block_on(b.go());
    assert!(of(&p, &b.db, NpcKind::Character, &boss).is_none());
    p.until("quiet", |p| p.sync.as_ref().unwrap().state().error.is_none() && p.settled());
}

/// The same for loot and encounter tables (8.21.0).
#[test]
#[ignore]
fn custom_tables_from_the_browser() {
    use fallout_core::encounter_tables::{EncounterRow, EncounterTable};
    use fallout_core::loot::{LootRow, LootTable};
    use fallout_db::OwnTable;
    use fallout_net::web::TableEdit;

    let mut p = Pair::new("custom_tables");
    let row = |label: &str, target: Option<&str>| LootRow { low: 1, high: 20, kind: if target.is_some() { "table" } else { "text" }.into(), label: label.into(), target: target.map(String::from), ..Default::default() };
    let loot = |name: &str, rows: Vec<LootRow>| OwnTable::Loot(LootTable { id: fallout_db::new_id(), name: name.into(), d20s: 1, rows, ..Default::default() }).tidy();
    let of = |p: &Pair, db: &Db, t: &OwnTable| p.rt.block_on(db.own_table(t)).unwrap();
    let (shelf, box_) = (loot("Shelf", vec![row("dust", None)]), loot("Box", vec![row("a cup", None)]));
    for t in [&shelf, &box_] {
        p.rt.block_on(p.desk.save_table_over(t, None)).unwrap();
    }
    let on_page = |p: &Pair, name: &str| {
        let all = p.ask("GET", "/api/gm/tables", Value::Null);
        ["loot", "encounters"].iter().any(|k| all[*k].as_array().unwrap().iter().any(|t| t["name"] == name))
    };
    p.until("up", |p| on_page(p, "Shelf") && p.app.config.data.join("gm_game.db").exists());
    let mut b = Browser::open(&p, "custom_tables.db");
    assert_eq!(of(&p, &b.db, &shelf).as_ref(), Some(&shelf));
    let no = |method: &str, path: &str, body: Value| {
        p.rt.block_on(async {
            let request = p.http.request(method.parse().unwrap(), format!("{}{path}", p.address)).header("origin", &p.address).header("cookie", &p.cookie);
            let answer = request.json(&body).send().await.unwrap();
            (answer.status().as_u16(), answer.json::<Value>().await.unwrap()["error"].as_str().unwrap().to_string())
        })
    };

    // while the desktop app is off
    if let Some(sync) = p.sync.take() {
        p.rt.block_on(sync.finish());
    }
    let url = "/api/gm/own-tables";
    let save = |p: &Pair, table: &OwnTable, was: Option<&OwnTable>| assert_eq!(p.ask("PUT", url, json!(TableEdit { table: table.clone(), was: was.cloned() })), json!({}));
    let OwnTable::Loot(mut t) = shelf.clone() else { panic!() };
    t.note = "in the kitchen".into();
    save(&p, &OwnTable::Loot(t), Some(&shelf));
    let room = loot("Room", vec![row("Shelf", Some(shelf.id()))]);
    let road = EncounterTable { id: fallout_db::new_id(), name: "Our road".into(), d20s: 1, rows: vec![EncounterRow { low: 1, high: 20, title: "a dog".into(), ..Default::default() }], ..Default::default() };
    let road = OwnTable::Encounters(road);
    // (sent twice, it's one)
    for _ in 0..2 {
        save(&p, &room, None);
        save(&p, &road, None);
    }
    assert_eq!(p.ask("DELETE", &format!("{url}/loot/{}", box_.id()), Value::Null), json!({}));
    // what's used, a book's, and what can't be rolled on
    assert!(no("DELETE", &format!("{url}/loot/{}", shelf.id()), Value::Null).1.contains("Room uses it"));
    let book = p.rt.block_on(p.desk.encounter_tables()).unwrap().into_iter().find(|t| t.sourcebook_id == 1).unwrap();
    assert_eq!(no("DELETE", &format!("{url}/encounters/{}", book.id), Value::Null).0, 404);
    assert!(no("PUT", url, json!({"table": OwnTable::Encounters(book), "was": null})).1.contains("a book's"));
    assert!(no("PUT", url, json!({"table": loot("Empty", vec![]), "was": null})).1.contains("results"));
    assert!(no("PUT", url, json!({"table": loot(" ", vec![row("x", None)]), "was": null})).1.contains("a name"));

    assert!(on_page(&p, "Room") && on_page(&p, "Our road") && !on_page(&p, "Box"));
    p.rt.block_on(b.go());
    assert!(of(&p, &b.db, &room).is_some() && of(&p, &b.db, &road).is_some() && of(&p, &b.db, &box_).is_none());
    // (and in one that's opened now)
    let late = Browser::open(&p, "custom_tables_late.db");
    assert!(of(&p, &late.db, &road).is_some() && of(&p, &late.db, &box_).is_none());

    // meanwhile, at the desktop
    assert_eq!(of(&p, &p.desk, &shelf).as_ref(), Some(&shelf));
    let OwnTable::Loot(mut t) = shelf.clone() else { panic!() };
    t.rows.push(row("a spoon", None));
    p.rt.block_on(p.desk.save_loot_table(&t)).unwrap();
    p.connect();
    let same = |p: &Pair| {
        let here = p.rt.block_on(p.desk.gm_tables()).unwrap();
        p.rt.block_on(fallout_server::tables::all(&p.app)).unwrap() == Some(here) && p.rt.block_on(fallout_server::tables::changes(&p.app)).unwrap().is_empty()
    };
    p.until("down", same);
    let Some(OwnTable::Loot(now)) = of(&p, &p.desk, &shelf) else { panic!() };
    assert_eq!((now.note.as_str(), now.rows.len()), ("in the kitchen", 2));
    assert!(of(&p, &p.desk, &room).is_some() && of(&p, &p.desk, &road).is_some() && of(&p, &p.desk, &box_).is_none());

    // connected
    assert_eq!(p.ask("DELETE", &format!("{url}/loot/{}", room.id()), Value::Null), json!({}));
    p.until("gone", |p| of(p, &p.desk, &room).is_none() && same(p));
    p.rt.block_on(p.desk.delete_own_table(&road)).unwrap();
    p.until("gone there", |p| !on_page(p, "Our road") && same(p));
    p.rt.block_on(b.go());
    assert!(of(&p, &b.db, &road).is_none() && of(&p, &b.db, &room).is_none());
    p.until("quiet", |p| p.sync.as_ref().unwrap().state().error.is_none() && p.settled());
}

/// And for vehicle models, mods and the parties' rules (8.22.0).
#[test]
#[ignore]
fn custom_vehicles_and_rules_from_the_browser() {
    use fallout_core::vehicle::{Mod, Vehicle};
    use fallout_db::{OwnModel, PartyRule};
    use fallout_net::web::{ModelEdit, RuleEdit};

    let mut p = Pair::new("custom_vehicles");
    let car = |id: &str, vehicle: Vehicle| OwnModel::Vehicle { id: id.into(), vehicle };
    let of = |p: &Pair, db: &Db, m: &OwnModel| p.rt.block_on(db.own_model(m)).unwrap();
    let model = p.rt.block_on(p.desk.vehicles()).unwrap().remove(0).vehicle;
    let (van_id, bike_id) = (fallout_db::new_id(), fallout_db::new_id());
    let van = car(&van_id, Vehicle { name: "Van".into(), ..model.clone() });
    let bike = car(&bike_id, Vehicle { name: "Bike".into(), ..model.clone() });
    for m in [&van, &bike] {
        p.rt.block_on(p.desk.save_model_over(m, None)).unwrap();
    }
    p.rt.block_on(async {
        p.desk.set_parched(&p.party, false).await.unwrap();
        p.desk.set_specific_junk(&p.party, false).await.unwrap();
    });
    let rules = |p: &Pair, db: &Db| p.rt.block_on(async { (db.parched(&p.party).await.unwrap(), db.specific_junk(&p.party).await.unwrap()) });
    p.until("up", |p| of(p, &p.web(), &bike).is_some() && rules(p, &p.web()) == (false, false) && p.app.config.data.join("gm_game.db").exists());
    let mut b = Browser::open(&p, "custom_vehicles.db");
    assert_eq!(of(&p, &b.db, &van).as_ref(), Some(&van));
    let no = |method: &str, path: &str, body: Value| {
        p.rt.block_on(async {
            let request = p.http.request(method.parse().unwrap(), format!("{}{path}", p.address)).header("origin", &p.address).header("cookie", &p.cookie);
            let answer = request.json(&body).send().await.unwrap();
            (answer.status().as_u16(), answer.json::<Value>().await.unwrap()["error"].as_str().unwrap().to_string())
        })
    };

    // while the desktop app is off
    if let Some(sync) = p.sync.take() {
        p.rt.block_on(sync.finish());
    }
    let url = "/api/gm/own-models";
    let save = |p: &Pair, model: &OwnModel, was: Option<&OwnModel>| assert_eq!(p.ask("PUT", url, json!(ModelEdit { model: model.clone(), was: was.cloned() })), json!({}));
    let rule = |p: &Pair, rule, on| p.ask("PUT", &format!("/api/gm/party-rules/{}", p.party), json!(RuleEdit { rule, on }));
    save(&p, &car(&van_id, Vehicle { name: "Van".into(), about: "with curtains".into(), ..model.clone() }), Some(&van));
    let horn = OwnModel::Mod { id: fallout_db::new_id(), data: Mod { name: "Horn".into(), effects: vec!["it honks".into()], cost: 5, ..Default::default() } };
    // (sent twice, it's one)
    for _ in 0..2 {
        save(&p, &horn, None);
        rule(&p, PartyRule::Parched, true);
    }
    rule(&p, PartyRule::SpecificJunk, true);
    assert_eq!(p.ask("DELETE", &format!("{url}/vehicle/{bike_id}"), Value::Null), json!({}));
    assert_eq!(p.rt.block_on(fallout_server::models::changes(&p.app)).unwrap().len(), 5);
    // a book's, and what isn't a vehicle
    let book = p.rt.block_on(p.desk.vehicles()).unwrap().remove(0);
    assert_eq!(no("DELETE", &format!("{url}/vehicle/{}", book.id), Value::Null).0, 404);
    assert_eq!(no("DELETE", &format!("{url}/mod/{van_id}"), Value::Null).0, 404);
    assert_eq!(no("PUT", url, json!({"model": car(&book.id, model.clone()), "was": null})).0, 400);
    assert!(no("PUT", url, json!({"model": car(&fallout_db::new_id(), Vehicle::default()), "was": null})).1.contains("a name"));
    assert!(no("PUT", url, json!({"model": car(&fallout_db::new_id(), Vehicle { mph: -1, ..model.clone() }), "was": null})).1.contains("a number"));

    let before = fallout_net::generation();
    p.rt.block_on(b.go());
    assert!(of(&p, &b.db, &horn).is_some() && of(&p, &b.db, &bike).is_none());
    assert_eq!(rules(&p, &b.db), (true, true));
    assert!(fallout_net::changed_after(&p.party, before) && fallout_net::changed_after(&p.one().id, before));
    // (and in one that's opened now)
    let late = Browser::open(&p, "custom_vehicles_late.db");
    assert!(of(&p, &late.db, &horn).is_some() && of(&p, &late.db, &bike).is_none() && rules(&p, &late.db) == (true, true));

    // meanwhile, at the desktop
    p.rt.block_on(p.desk.save_model_over(&car(&van_id, Vehicle { name: "Van".into(), health: 77, ..model.clone() }), Some(&van))).unwrap();
    p.connect();
    let same = |p: &Pair| {
        let models = |db: &Db| p.rt.block_on(db.own_models()).unwrap();
        models(&p.desk) == models(&p.web()) && rules(p, &p.desk) == rules(p, &p.web()) && p.rt.block_on(fallout_server::models::changes(&p.app)).unwrap().is_empty()
    };
    // (its own rules are the old ones, but they came first)
    p.until("down", |p| p.sync.as_ref().unwrap().state().connected && same(p));
    assert_eq!(rules(&p, &p.desk), (true, true));
    let Some(OwnModel::Vehicle { vehicle: now, .. }) = of(&p, &p.desk, &van) else { panic!() };
    assert_eq!((now.about.as_str(), now.health), ("with curtains", 77));
    assert!(of(&p, &p.desk, &horn).is_some() && of(&p, &p.desk, &bike).is_none());

    // connected
    rule(&p, PartyRule::SpecificJunk, false);
    assert_eq!(p.ask("DELETE", &format!("{url}/mod/{}", horn.id()), Value::Null), json!({}));
    p.until("gone", |p| of(p, &p.desk, &horn).is_none() && rules(p, &p.desk) == (true, false) && same(p));
    p.rt.block_on(async {
        p.desk.set_parched(&p.party, false).await.unwrap();
        p.desk.delete_model(&van).await.unwrap();
    });
    p.until("gone there", |p| of(p, &p.web(), &van).is_none() && same(p));
    p.rt.block_on(b.go());
    assert!(p.rt.block_on(b.db.own_models()).unwrap().is_empty() && rules(&p, &b.db) == (false, false));
    p.until("quiet", |p| p.sync.as_ref().unwrap().state().error.is_none() && p.settled());
}

/// Campaigns being written (8.23.0), between the builder's database, the
/// server and the GM's browser.
#[test]
#[ignore]
fn campaigns_both_ways() {
    use fallout_core::campaign::{templates, Campaign, LogLine, Outline, Status};
    use fallout_db::{campaign_text, new_id};
    let mut p = Pair::new("campaigns");
    let party = p.party.clone();
    p.rt.block_on(sqlx::query("DELETE FROM campaigns").execute(p.desk.pool())).unwrap();
    let away = p.rt.block_on(p.desk.create_party("At home", &[])).unwrap();
    let start = |name: &str, party: Option<&str>| {
        let c = Campaign { id: new_id(), name: name.into(), party_id: party.map(str::to_string), template: "prize".into(), ..Default::default() };
        templates::start(c, &mut new_id)
    };
    let (water, idea, other) = (start("Water", Some(&party)), start("An idea", None), start("Others", Some(&away)));
    for o in [&water, &idea, &other] {
        p.rt.block_on(p.desk.create_campaign(o)).unwrap();
    }
    let id = water.campaign.id.clone();
    let of = |p: &Pair, db: &Db, id: &str| p.rt.block_on(db.campaign_outline(id)).ok();
    let ids = |p: &Pair, db: &Db| p.rt.block_on(db.campaigns()).unwrap().into_iter().map(|c| c.id).collect::<Vec<_>>();
    let text = |p: &Pair, db: &Db, id: &str| of(p, db, id).map(|o| campaign_text(&o));
    let edit = |p: &Pair, db: &Db, id: &str, change: &dyn Fn(&mut Outline)| {
        let was = of(p, db, id).unwrap();
        let mut now = was.clone();
        change(&mut now);
        p.rt.block_on(db.save_campaign_changes(&was, &now)).unwrap();
    };
    // only the one for the party that's online, and not in the game data
    p.until("up", |p| p.app.config.data.join("gm_game.db").exists() && text(p, &p.web(), &id).is_some() && text(p, &p.web(), &id) == text(p, &p.desk, &id));
    assert_eq!(ids(&p, &p.web()), [id.clone()]);
    let mut b = Browser::open(&p, "campaigns.db");
    assert_eq!((ids(&p, &b.db), text(&p, &b.db, &id)), (vec![id.clone()], text(&p, &p.desk, &id)));

    // written in the browser, and a new one
    let quest = water.nodes.iter().find(|n| n.parent.is_some()).unwrap().id.clone();
    edit(&p, &b.db, &id, &|o| {
        o.node_mut(&quest).unwrap().slots.insert("goal".into(), "find the well".into());
        o.log.push(LogLine { id: new_id(), session: 1, date: "2026-12-28".into(), node: Some(quest.clone()), text: "they said yes".into(), ..Default::default() });
    });
    let new = start("From the browser", Some(&party));
    p.rt.block_on(b.db.create_campaign(&new)).unwrap();
    let made = new.campaign.id.clone();
    let same = |p: &Pair, web: &Db, id: &str| text(p, &p.desk, id).is_some() && text(p, &p.desk, id) == text(p, web, id) && text(p, &p.web(), id) == text(p, web, id);
    both(&p, &mut b, "down", |p, web| same(p, web, &id) && same(p, web, &made));
    let here = of(&p, &p.desk, &id).unwrap();
    assert_eq!((here.node(&quest).unwrap().slot("goal"), here.log.len()), ("find the well", 1));

    // apart, both write
    p.disconnect();
    edit(&p, &p.desk, &id, &|o| {
        o.node_mut(&quest).unwrap().slots.insert("stakes".into(), "thirst".into());
        o.node_mut(&quest).unwrap().title = "The well".into();
        o.campaign.session = 2;
    });
    edit(&p, &b.db, &id, &|o| {
        o.node_mut(&quest).unwrap().status = Status::Active;
        o.node_mut(&quest).unwrap().title = "A well".into();
    });
    p.rt.block_on(b.go());
    p.connect();
    both(&p, &mut b, "together", |p, web| same(p, web, &id) && of(p, web, &id).is_some_and(|o| o.campaign.session == 2));
    let n = of(&p, &p.desk, &id).unwrap().node(&quest).unwrap().clone();
    assert_eq!((n.slot("goal"), n.slot("stakes"), n.title.as_str(), n.status), ("find the well", "thirst", "The well", Status::Active));

    // to another party, or to none: off the web, but not from here; and what
    // was written there just before that isn't lost
    for party_now in [Some(away.clone()), None] {
        p.disconnect();
        let last = format!("before {party_now:?}");
        edit(&p, &b.db, &id, &|o| o.campaign.name = last.clone());
        p.rt.block_on(b.go());
        edit(&p, &p.desk, &id, &|o| o.campaign.party_id = party_now.clone());
        p.connect();
        both(&p, &mut b, "off", |p, web| ids(p, web) == [made.clone()] && ids(p, &p.web()) == [made.clone()]);
        let o = of(&p, &p.desk, &id).unwrap();
        assert_eq!((o.campaign.name, o.campaign.party_id, o.nodes.len()), (last, party_now, water.nodes.len()));
        edit(&p, &p.desk, &id, &|o| o.campaign.party_id = Some(party.clone()));
        both(&p, &mut b, "on again", |p, web| same(p, web, &id));
    }

    // deleted on either side
    p.rt.block_on(b.db.delete_campaign(&made)).unwrap();
    p.rt.block_on(p.desk.delete_campaign(&id)).unwrap();
    both(&p, &mut b, "gone", |p, web| ids(p, web).is_empty() && ids(p, &p.web()).is_empty() && ids(p, &p.desk).len() == 2);
    for o in [&idea, &other] {
        assert_eq!(text(&p, &p.desk, &o.campaign.id), Some(campaign_text(o)));
    }
    p.until("nothing left over", |p| p.rt.block_on(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM deleted_places").fetch_one(&p.app.accounts)).unwrap() == 0);
    p.until("quiet", |p| p.sync.as_ref().unwrap().state().error.is_none());
}

/// Players and parties made in a browser (8.24.0), also while the desktop app is
/// off, and both changing them.
#[test]
#[ignore]
fn players_and_parties_from_the_browser() {
    use fallout_net::web_sync::remembered_parties;
    let mut p = Pair::new("people");
    let id_of = |v: Value| v["id"].as_str().unwrap().to_string();
    let books: Vec<i64> = p.rt.block_on(p.desk.load_sourcebooks()).unwrap().into_iter().map(|b| b.id).collect();
    let card = |p: &Pair, db: &Db, id: &str| p.rt.block_on(db.party_card(id)).unwrap();
    let name = |p: &Pair, db: &Db, id: &str| p.rt.block_on(db.player_name(id)).unwrap();
    let heard = |p: &Pair| p.rt.block_on(fallout_server::models::changes(&p.app)).unwrap().is_empty();
    // (as the app does it)
    let again = |p: &mut Pair| {
        let parties = remembered_parties(&p.rt, &p.desk, &p.address);
        p.sync = Some(WebSync::start(&p.rt, p.desk.clone(), &p.address, &p.key, parties, Duration::from_millis(60)).unwrap());
    };
    p.until("ready", |p| p.app.config.data.join("gm_game.db").exists());
    let mut b = Browser::open(&p, "people.db");

    // connected: a party with a fight in it, and a character moved there, whose player is new
    let party = id_of(p.ask("POST", "/api/gm/parties", json!({"name": "Night shift", "sourcebooks": [books[0], books[1]]})));
    let player = id_of(p.ask("POST", "/api/gm/players", json!({"name": "Nora"})));
    let fight = id_of(p.ask("POST", &format!("/api/gm/parties/{party}/fights"), json!({"name": "Rats"})));
    let hero = p.one();
    let place = |p: &Pair, player: &str, party: &str| p.ask("PUT", &format!("/api/gm/characters/{}/place", hero.id), json!({"player_id": player, "party_id": party}));
    place(&p, &player, &party);
    p.until("all of it at the desktop", |p| {
        let h = p.here(&hero.id);
        (h.player_id.as_str(), h.party_id.as_str()) == (&player, &party) && p.rt.block_on(p.desk.encounter(&fight)).is_ok() && heard(p)
    });
    assert_eq!(p.sync.as_ref().unwrap().made_there(), [party.clone()]);
    assert!(p.sync.as_ref().unwrap().made_there().is_empty());
    assert_eq!(card(&p, &p.desk, &party), card(&p, &p.web(), &party));
    assert!(p.log().contains("the party Night shift: from the web") && p.log().contains("the player Nora: from the web"), "{}", p.log());
    let before = fallout_net::generation();
    p.rt.block_on(b.go());
    assert!(card(&p, &b.db, &party).is_some() && fallout_net::changed_after(fallout_net::OWNERS, before));

    // the desktop app is off: it's online there again without the settings,
    // and what both sides changed is put together
    p.disconnect();
    assert!(remembered_parties(&p.rt, &p.desk, &p.address).contains(&party));
    let second = id_of(p.ask("POST", "/api/gm/parties", json!({"name": "Twins", "sourcebooks": []})));
    let empty = id_of(p.ask("POST", "/api/gm/parties", json!({"name": "Nobody's", "sourcebooks": []})));
    let extra = id_of(p.ask("POST", "/api/gm/players", json!({"name": "Shaun"})));
    p.ask("PUT", &format!("/api/gm/parties/{party}"), json!({"name": "Day shift", "sourcebooks": [books[1], books[2]]}));
    p.ask("PUT", &format!("/api/gm/players/{player}"), json!({"name": "Nate"}));
    let theirs = p.rt.block_on(async {
        // (the same names, at the desktop; "Nate" too)
        let theirs = p.desk.add_party("Twins", &[]).await.unwrap();
        p.desk.add_player("Nate").await.unwrap();
        p.desk.set_party_sourcebooks(&party, &[books[0], books[1], books[3]]).await.unwrap();
        theirs
    });
    again(&mut p);
    p.until("together", |p| heard(p) && card(p, &p.desk, &party) == card(p, &p.web(), &party) && name(p, &p.web(), &player).as_deref() == Some("Nora"));
    let c = card(&p, &p.desk, &party).unwrap();
    assert_eq!((c.name.as_str(), c.sourcebooks), ("Day shift", vec![books[1], books[2], books[3]]));
    p.until("another name there too", |p| card(p, &p.web(), &second).is_some_and(|c| c.name == "Twins (2)"));
    assert_eq!((card(&p, &p.desk, &second).unwrap().name.as_str(), card(&p, &p.desk, &theirs).unwrap().name.as_str()), ("Twins (2)", "Twins"));
    // (that one was never online)
    assert!(card(&p, &p.web(), &theirs).is_none() && card(&p, &p.web(), &empty).is_some());
    assert!(p.log().contains("'Nate' is already used"), "{}", p.log());

    // deleted there; but one that got a character here stays
    p.disconnect();
    for path in [format!("parties/{second}"), format!("parties/{empty}"), format!("players/{extra}")] {
        p.ask("DELETE", &format!("/api/gm/{path}"), Value::Null);
    }
    let copy = p.rt.block_on(p.desk.duplicate_character(&hero.id)).unwrap();
    p.rt.block_on(p.desk.set_character_owner(&copy, &extra, &second)).unwrap();
    again(&mut p);
    p.until("one of them gone", |p| heard(p) && card(p, &p.desk, &empty).is_none() && p.there_is(&copy));
    assert!(card(&p, &p.web(), &second).is_some() && name(&p, &p.web(), &extra).is_some() && card(&p, &p.web(), &empty).is_none());
    assert_eq!(p.there(&copy).party_id, second);

    // empty again, it goes on both sides with its fight, and from the page
    place(&p, &hero.player_id, &hero.party_id);
    p.until("moved back", |p| p.here(&hero.id).party_id == hero.party_id);
    p.ask("DELETE", &format!("/api/gm/parties/{party}"), Value::Null);
    p.until("gone", |p| card(p, &p.desk, &party).is_none() && heard(p) && p.rt.block_on(p.desk.encounter(&fight)).is_err());
    p.rt.block_on(b.go());
    assert!(card(&p, &b.db, &party).is_none() && card(&p, &b.db, &second).is_some());
    p.until("quiet", |p| p.sync.as_ref().unwrap().state().error.is_none() && p.settled());
    assert!(card(&p, &p.web(), &party).is_none());

    // taken offline by hand, it isn't remembered
    p.sync.as_ref().unwrap().set_parties(HashSet::from([p.party.clone()]));
    p.until("offline", |p| !remembered_parties(&p.rt, &p.desk, &p.address).contains(&second) && !p.there_is(&copy));
}
