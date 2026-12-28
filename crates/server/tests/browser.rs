//! The browser app's syncing against the real server, without the browser:
//! `FALLOUT_DB=path cargo test -p fallout_server -- --ignored`.

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, HeaderMap, Request as Http};
use axum::Router;
use fallout_db::{Db, StackKind, NIL_ID};
use fallout_net::player_sync::{leftover, Leftover, PlayerSync, Refused, Reply, Unsent};
use fallout_net::web::AppState;
use fallout_server::config::Config;
use fallout_server::{accounts, router, store, App, Shared};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

const SITE: &str = "https://fallout.test";

struct Site {
    dir: PathBuf,
    app: Shared,
    router: Router,
    db: Db,
    gm: String,
    owner: String,
    /// The owner's character, in a party.
    id: String,
}

/// One open page.
struct Page {
    db: Db,
    sync: PlayerSync,
}

impl Site {
    async fn new(name: &str) -> Site {
        let dir = std::env::temp_dir().join(format!("fallout_browser_test_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(std::env::var("FALLOUT_DB").expect("set FALLOUT_DB to the path of fallout_2d20.db"), store::game_path(&dir)).unwrap();
        let config = Config {
            data: dir.clone(),
            web: dir.join("web"),
            books: dir.join("books"),
            listen: String::new(),
            public_url: SITE.parse().unwrap(),
            google: None,
            ip_header: None,
            source_url: String::new(),
        };
        let db = store::open_game(&dir).await.unwrap().unwrap();
        let app = Arc::new(App {
            accounts: store::open_accounts(&dir).await.unwrap(),
            game: Some(db.clone()).into(),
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
        let c = db.list_characters().await.unwrap().into_iter().find(|c| c.player_id != NIL_ID && c.party_id != NIL_ID && c.accepted).unwrap();
        let mut s = Site { router: router(app.clone()), dir, app, db, gm: String::new(), owner: String::new(), id: c.id };
        let link = accounts::first_gm_link(&s.app).await.unwrap().unwrap();
        s.gm = s.accept(&link, "overseer").await;
        let gm = s.gm.clone();
        let made: Value = serde_json::from_slice(&s.send(&gm, "POST", "/api/gm/invites", Some(json!({"player_id": c.player_id}).to_string())).await.2).unwrap();
        s.owner = s.accept(made["url"].as_str().unwrap(), "owner").await;
        s
    }

    async fn send(&self, cookie: &str, method: &str, path: &str, body: Option<String>) -> (u16, HeaderMap, Vec<u8>) {
        let request = Http::builder().method(method).uri(path).header(header::ORIGIN, SITE).header(header::COOKIE, cookie).header(header::CONTENT_TYPE, "application/json");
        let answer = self.router.clone().oneshot(request.body(body.map(Body::from).unwrap_or_default()).unwrap()).await.unwrap();
        let (status, headers) = (answer.status().as_u16(), answer.headers().clone());
        (status, headers, answer.into_body().collect().await.unwrap().to_bytes().to_vec())
    }

    async fn accept(&self, link: &str, name: &str) -> String {
        let body = json!({"token": link.split_once('#').unwrap().1, "username": name, "password": "war never changes"}).to_string();
        let (status, headers, _) = self.send("", "POST", "/api/invite/accept", Some(body)).await;
        assert_eq!(status, 200);
        headers[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().into()
    }

    async fn state(&self, cookie: &str, rev: &str) -> Option<AppState> {
        let (status, _, body) = self.send(cookie, "GET", &format!("/api/app?rev={rev}"), None).await;
        assert_eq!(status, 200);
        serde_json::from_slice(&body).unwrap()
    }

    /// As the app starts: from what the server sends, nothing else.
    async fn page(&self, cookie: &str, name: &str) -> Page {
        let (status, _, bytes) = self.send(cookie, "GET", "/api/game-data", None).await;
        assert_eq!(status, 200);
        let file = self.dir.join(format!("page_{name}.db"));
        std::fs::write(&file, bytes).unwrap();
        let db = Db::open(&file).await.unwrap();
        assert!(db.list_characters().await.unwrap().is_empty());
        let sync = PlayerSync::open(db.clone(), self.state(cookie, "").await.unwrap()).await.unwrap();
        assert_eq!(sync.unsent().await.unwrap(), []);
        Page { db, sync }
    }

    async fn deliver(&self, cookie: &str, u: &Unsent) -> Reply {
        let r = u.request();
        let (status, _, body) = self.send(cookie, r.method, &r.path, r.body).await;
        let body = String::from_utf8(body).unwrap();
        if status == 200 {
            return Ok(u.read(&body).unwrap());
        }
        let error = serde_json::from_str::<Value>(&body).unwrap()["error"].as_str().unwrap_or_default().to_string();
        Err(Refused { status, error })
    }

    /// Sends what's new and looks for news; what it says about it.
    async fn round(&self, cookie: &str, p: &mut Page) -> Vec<String> {
        let mut notes = Vec::new();
        for u in p.sync.unsent().await.unwrap() {
            if p.sync.sendable(&u) {
                let reply = self.deliver(cookie, &u).await;
                notes.extend(p.sync.answered(&u, reply).await.unwrap());
            }
        }
        if let Some(news) = self.state(cookie, &p.sync.rev).await {
            notes.extend(p.sync.take(news).await.unwrap());
        }
        notes
    }
}

#[tokio::test]
#[ignore]
async fn a_page_has_its_own_characters_and_saves_them() {
    let s = Site::new("own").await;
    let mut p = s.page(&s.owner, "own").await;
    let mine: Vec<String> = s.db.list_characters().await.unwrap().into_iter().filter(|c| c.player_id == p.sync.player_id()).map(|c| c.id).collect();
    let mut here: Vec<String> = p.db.list_characters().await.unwrap().into_iter().map(|c| c.id).collect();
    here.sort();
    assert!(!mine.is_empty() && mine.iter().all(|id| here.contains(id)) && mine.len() == here.len());
    // the books' loot tables, to make a character with
    assert!(!p.db.load_loot_tables().await.unwrap().tables.is_empty());
    // the same party, with its books
    let party = |db: &Db| {
        let (db, id) = (db.clone(), s.id.clone());
        async move {
            let r = db.load_character(&id).await.unwrap();
            let all = db.load_parties().await.unwrap();
            all.into_iter().find(|p| p.id == r.party_id).map(|p| (p.name, p.sourcebook_ids))
        }
    };
    assert_eq!(party(&p.db).await, party(&s.db).await);

    p.db.set_caps(&s.id, 1234).await.unwrap();
    assert!(s.round(&s.owner, &mut p).await.is_empty());
    assert_eq!(s.db.load_character(&s.id).await.unwrap().caps, 1234);
    // then it's quiet
    s.round(&s.owner, &mut p).await;
    assert_eq!(p.sync.unsent().await.unwrap(), []);
    assert!(s.state(&s.owner, &p.sync.rev).await.is_none());

    // the GM's change arrives, and open pages hear of it
    let mut gm = s.page(&s.gm, "gm").await;
    let before = fallout_net::generation();
    gm.db.set_xp(&s.id, 4321).await.unwrap();
    s.round(&s.gm, &mut gm).await;
    s.round(&s.owner, &mut p).await;
    assert_eq!(p.db.load_character(&s.id).await.unwrap().xp, 4321);
    assert!(fallout_net::changed_after(&s.id, before));
}

#[tokio::test]
#[ignore]
async fn changes_at_the_same_time_are_put_together() {
    let s = Site::new("both").await;
    let (mut a, mut gm) = (s.page(&s.owner, "a").await, s.page(&s.gm, "b").await);
    gm.db.set_caps(&s.id, 50).await.unwrap();
    s.round(&s.gm, &mut gm).await;
    a.db.set_caps(&s.id, 7).await.unwrap();
    a.db.set_notes(&s.id, "mine").await.unwrap();
    // and once more while the first is on its way
    let sent = a.sync.unsent().await.unwrap().remove(0);
    let reply = s.deliver(&s.owner, &sent).await;
    a.db.set_xp(&s.id, 99).await.unwrap();
    let note = a.sync.answered(&sent, reply).await.unwrap().unwrap();
    assert!(note.contains("caps"), "{note}");
    let r = a.db.load_character(&s.id).await.unwrap();
    assert_eq!((r.caps, r.notes.as_str(), r.xp), (50, "mine", 99));
    s.round(&s.owner, &mut a).await;
    s.round(&s.gm, &mut gm).await;
    for db in [&s.db, &a.db, &gm.db] {
        let r = db.load_character(&s.id).await.unwrap();
        assert_eq!((r.caps, r.notes.as_str(), r.xp), (50, "mine", 99));
    }
}

#[tokio::test]
#[ignore]
async fn changes_wait_for_the_connection_and_for_the_next_visit() {
    let s = Site::new("wait").await;
    let mut p = s.page(&s.owner, "wait").await;
    p.db.set_notes(&s.id, "in a tunnel").await.unwrap();
    let u = p.sync.unsent().await.unwrap().remove(0);
    for status in [0, 401, 503] {
        assert_eq!(p.sync.answered(&u, Err(Refused { status, error: String::new() })).await.unwrap(), None);
        assert_eq!(p.sync.unsent().await.unwrap(), [u.clone()]);
        assert!(p.sync.sendable(&u));
    }
    // news doesn't overwrite it
    let mut gm = s.page(&s.gm, "wait_gm").await;
    gm.db.set_caps(&s.id, 77).await.unwrap();
    s.round(&s.gm, &mut gm).await;
    p.sync.take(s.state(&s.owner, "").await.unwrap()).await.unwrap();
    assert_eq!(p.db.load_character(&s.id).await.unwrap().notes, "in a tunnel");
    // the page is closed; the next one sends it first
    let u: Unsent = serde_json::from_str(&serde_json::to_string(&u).unwrap()).unwrap();
    let reply = s.deliver(&s.owner, &u).await;
    assert_eq!(leftover(&u, &reply), Leftover::Done(None));
    let r = s.page(&s.owner, "next").await.db.load_character(&s.id).await.unwrap();
    assert_eq!((r.notes.as_str(), r.caps), ("in a tunnel", 77));
}

#[tokio::test]
#[ignore]
async fn new_deleted_moved_and_lost_characters() {
    let s = Site::new("life").await;
    let mut p = s.page(&s.owner, "life").await;
    let new = p.db.duplicate_character(&s.id).await.unwrap();
    assert_eq!(s.round(&s.owner, &mut p).await, Vec::<String>::new());
    assert_eq!(s.db.load_character(&new).await.unwrap().player_id, p.sync.player_id());
    assert_eq!(p.sync.unsent().await.unwrap(), []);

    // the GM moves it to another party
    s.db.set_character_owner(&new, p.sync.player_id(), NIL_ID).await.unwrap();
    s.round(&s.owner, &mut p).await;
    assert_eq!(p.db.load_character(&new).await.unwrap().party_id, NIL_ID);

    // deleted here
    p.db.delete_character(&new).await.unwrap();
    assert!(s.round(&s.owner, &mut p).await.is_empty());
    assert!(s.db.load_character(&new).await.is_err());
    assert_eq!(p.sync.unsent().await.unwrap(), []);

    // deleted by the GM, while changed here
    p.db.set_caps(&s.id, 3).await.unwrap();
    assert_eq!(s.send(&s.gm, "DELETE", &format!("/api/characters/{}", s.id), None).await.0, 200);
    let notes = s.round(&s.owner, &mut p).await;
    assert!(notes.len() == 1 && notes[0].contains("deleted elsewhere"), "{notes:?}");
    assert!(p.db.load_character(&s.id).await.is_err());
    assert_eq!(p.sync.unsent().await.unwrap(), []);
}

#[tokio::test]
#[ignore]
async fn what_the_server_does_not_take_is_kept_and_said() {
    let s = Site::new("refused").await;
    let mut p = s.page(&s.owner, "refused").await;
    // an item only this page has
    sqlx::query("INSERT INTO gear (id, name) VALUES (900003, 'Ghost')").execute(p.db.pool()).await.unwrap();
    p.db.set_stack(&s.id, StackKind::Gear, 900003, 1).await.unwrap();
    s.round(&s.owner, &mut p).await;
    let u = p.sync.unsent().await.unwrap().remove(0);
    assert!(!p.sync.sendable(&u) && p.sync.refused().next().unwrap().contains("isn't saved"));
    p.db.set_stack(&s.id, StackKind::Gear, 900003, 0).await.unwrap();
    p.db.set_caps(&s.id, 8).await.unwrap();
    s.round(&s.owner, &mut p).await;
    assert_eq!(p.sync.refused().count(), 0);
    assert_eq!(s.db.load_character(&s.id).await.unwrap().caps, 8);

    // made from a version nobody remembers: both are kept
    p.db.set_caps(&s.id, 9).await.unwrap();
    sqlx::query("DELETE FROM character_revisions").execute(&s.app.accounts).await.unwrap();
    s.db.set_caps(&s.id, 10).await.unwrap();
    let notes = s.round(&s.owner, &mut p).await;
    assert!(notes[0].contains("copy"), "{notes:?}");
    s.round(&s.owner, &mut p).await;
    let mut caps = Vec::new();
    for db in [&p.db, &s.db] {
        let all = db.list_characters().await.unwrap();
        let copy = all.iter().find(|c| c.name.ends_with("(copy)")).unwrap();
        caps.push((db.load_character(&s.id).await.unwrap().caps, db.load_character(&copy.id).await.unwrap().caps));
    }
    assert_eq!(caps, [(10, 9), (10, 9)]);
}

#[tokio::test]
#[ignore]
async fn game_data_is_only_sent_again_when_it_changed() {
    let s = Site::new("etag").await;
    let get = |tag: String| {
        let (router, cookie) = (s.router.clone(), s.owner.clone());
        async move {
            let request = Http::builder().uri("/api/game-data").header(header::COOKIE, cookie).header(header::IF_NONE_MATCH, tag).header(header::ACCEPT_ENCODING, "gzip");
            let answer = router.oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
            let (status, h) = (answer.status().as_u16(), answer.headers().clone());
            (status, h, answer.into_body().collect().await.unwrap().to_bytes().len())
        }
    };
    let (status, h, size) = get(String::new()).await;
    assert_eq!((status, h[header::CONTENT_ENCODING].to_str().unwrap()), (200, "gzip"));
    assert!(size < 1_500_000, "{size}");
    assert!(h[header::CACHE_CONTROL].to_str().unwrap().contains("private"));
    let (status, h, size) = get(h[header::ETAG].to_str().unwrap().into()).await;
    assert_eq!((status, size), (304, 0));
    assert!(h[header::CACHE_CONTROL].to_str().unwrap().contains("private"));
}
