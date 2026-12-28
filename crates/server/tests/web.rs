//! The whole server, on a copy of the real database:
//! `FALLOUT_DB=path cargo test -p fallout_server -- --ignored`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use fallout_db::{Db, NIL_ID};
use fallout_server::config::{Config, Google};
use fallout_server::{accounts, router, store, App, Shared};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

const SITE: &str = "https://fallout.test";
const PASSWORD: &str = "war never changes";

struct Site {
    app: Shared,
    router: Router,
    db: Db,
    dir: PathBuf,
}

/// One browser: it keeps its cookies.
#[derive(Clone, Default)]
struct Browser(Arc<Mutex<Vec<(String, String)>>>);

impl Site {
    async fn new(name: &str, google: Option<Google>) -> Site {
        let source = std::env::var("FALLOUT_DB").expect("set FALLOUT_DB to the path of fallout_2d20.db");
        let dir = std::env::temp_dir().join(format!("fallout_server_test_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(source, store::game_path(&dir)).unwrap();
        let config = Config {
            data: dir.clone(),
            web: dir.join("web"),
            books: dir.join("books"),
            listen: String::new(),
            public_url: SITE.parse().unwrap(),
            google,
            ip_header: Some("x-test-ip".into()),
            source_url: "https://example.org/source".into(),
        };
        let accounts = store::open_accounts(&dir).await.unwrap();
        let db = store::open_game(&dir).await.unwrap().unwrap();
        let app = Arc::new(App {
            config,
            accounts,
            game: Some(db.clone()).into(),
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
        Site { router: router(app.clone()), app, db, dir }
    }

    async fn send(&self, who: &Browser, request: axum::http::request::Builder, body: Option<Value>) -> (StatusCode, Value, axum::http::HeaderMap) {
        let request = request.header(header::COOKIE, cookies(who)).header(header::CONTENT_TYPE, "application/json");
        let body = body.map(|b| Body::from(b.to_string())).unwrap_or_default();
        let answer = self.router.clone().oneshot(request.body(body).unwrap()).await.unwrap();
        for c in answer.headers().get_all(header::SET_COOKIE) {
            let text = c.to_str().unwrap();
            assert!(text.contains("HttpOnly") && text.contains("Secure") && text.contains("SameSite=Lax"), "{text}");
            let (name, value) = text.split(';').next().unwrap().split_once('=').unwrap();
            assert!(name.starts_with("__Host-"));
            let mut mine = who.0.lock().unwrap();
            mine.retain(|(k, _)| k != name);
            if !value.is_empty() {
                mine.push((name.into(), value.into()));
            }
        }
        let (status, headers) = (answer.status(), answer.headers().clone());
        let bytes = answer.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null), headers)
    }

    async fn ask(&self, who: &Browser, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let request = Request::builder().method(method).uri(path).header(header::ORIGIN, SITE);
        let (status, value, _) = self.send(who, request, (!body.is_null()).then_some(body)).await;
        (status, value)
    }

    async fn ok(&self, who: &Browser, method: &str, path: &str, body: Value) -> Value {
        let (status, value) = self.ask(who, method, path, body).await;
        assert_eq!(status, 200, "{method} {path}: {value}");
        value
    }

    async fn accept(&self, url: &str, username: &str) -> Browser {
        let who = Browser::default();
        self.ok(&who, "POST", "/api/invite/accept", json!({"token": token(url), "username": username, "password": PASSWORD})).await;
        who
    }

    async fn first_gm(&self) -> Browser {
        let link = accounts::first_gm_link(&self.app).await.unwrap().unwrap();
        self.accept(&link, "overseer").await
    }

    /// Two players who have characters: (their ids, one character of each).
    async fn two_players(&self) -> [(String, String); 2] {
        let mut out: Vec<(String, String)> = Vec::new();
        for c in self.db.list_characters().await.unwrap() {
            if c.player_id != NIL_ID && c.accepted && !out.iter().any(|(p, _)| *p == c.player_id) {
                out.push((c.player_id, c.id));
            }
        }
        out.truncate(2);
        out.try_into().expect("two players with characters")
    }

    async fn player(&self, gm: &Browser, player_id: &str, username: &str) -> Browser {
        let url = self.ok(gm, "POST", "/api/gm/invites", json!({"player_id": player_id})).await;
        self.accept(url["url"].as_str().unwrap(), username).await
    }
}

fn cookies(who: &Browser) -> String {
    who.0.lock().unwrap().iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
}

fn token(url: &str) -> String {
    let (site, token) = url.split_once("/invite#").unwrap();
    assert_eq!(site, SITE);
    token.to_string()
}

fn change(text: &Value, change: impl FnOnce(&mut Value)) -> String {
    let mut doc: Value = serde_json::from_str(text.as_str().unwrap()).unwrap();
    change(&mut doc["character"]);
    doc.to_string()
}

#[tokio::test]
#[ignore]
async fn every_route_refuses_whoever_it_should() {
    let s = Site::new("routes", None).await;
    let gm = s.first_gm().await;
    let [(a, his), (b, _)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let other = s.player(&gm, &b, "other").await;
    let nobody = Browser::default();
    let doc = s.ok(&owner, "GET", &format!("/api/characters/{his}"), Value::Null).await;
    let save = json!({"text": doc["text"], "base_rev": doc["rev"]});
    let new = json!({"id": NIL_ID, "party_id": NIL_ID, "text": ""});
    let account = json!({"gm": true, "disabled": false, "player_id": null, "parties": []});
    let c = format!("/api/characters/{his}");
    let party = s.db.load_parties().await.unwrap().into_iter().find(|p| p.id != NIL_ID).unwrap().id;
    let fight = s.ok(&gm, "POST", &format!("/api/gm/parties/{party}/fights"), json!({"name": ""})).await["id"].as_str().unwrap().to_string();
    let town = s.ok(&gm, "POST", &format!("/api/gm/parties/{party}/settlements"), json!({"name": "", "start": 1})).await["id"].as_str().unwrap().to_string();
    let faction = s.ok(&gm, "POST", &format!("/api/gm/parties/{party}/factions"), json!({"key": "", "name": "Them", "place": true})).await["id"].as_str().unwrap().to_string();
    let ruin = json!({"name": "Ruin", "kind": "residential", "scale": 2, "degree": 0});
    let site = s.ok(&gm, "POST", &format!("/api/gm/parties/{party}/scavenging"), ruin.clone()).await["id"].as_str().unwrap().to_string();
    // method, path, body, then what nobody, another player, the owner and a GM get
    let table: Vec<(&str, String, Value, [u16; 4])> = vec![
        ("GET", "/api/me".into(), Value::Null, [200; 4]),
        ("GET", "/api/characters".into(), Value::Null, [401, 200, 200, 200]),
        ("GET", "/api/parties".into(), Value::Null, [401, 200, 200, 200]),
        ("GET", "/api/app".into(), Value::Null, [401, 200, 200, 200]),
        ("GET", "/api/game-data".into(), Value::Null, [401, 200, 200, 200]),
        ("GET", c.clone(), Value::Null, [401, 404, 200, 200]),
        ("PUT", c.clone(), save, [401, 404, 200, 200]),
        ("GET", format!("{c}/revisions"), Value::Null, [401, 404, 200, 200]),
        ("GET", "/api/items".into(), Value::Null, [401, 200, 200, 200]),
        ("GET", "/api/items/weapon/1".into(), Value::Null, [401, 200, 200, 200]),
        ("GET", format!("/api/items?character={his}"), Value::Null, [401, 404, 200, 200]),
        ("GET", format!("/api/items/weapon/1?character={his}"), Value::Null, [401, 404, 200, 200]),
        // (nobody's campaign; and the GM has no player)
        ("POST", "/api/item-requests".into(), json!({"party_id": NIL_ID, "ask": {"id": "x", "draft": fallout_db::ItemDraft::blank(fallout_db::ItemKind::Gear)}}), [401, 400, 400, 400]),
        ("DELETE", "/api/item-requests/none".into(), Value::Null, [401, 200, 200, 200]),
        ("PUT", "/api/gm/items".into(), json!({"item": fallout_db::ItemDraft::blank(fallout_db::ItemKind::Gear), "was": null}), [401, 403, 403, 400]),
        ("DELETE", "/api/gm/items/gear/-1".into(), Value::Null, [401, 403, 403, 404]),
        ("DELETE", "/api/gm/items/players/1".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", "/api/gm/npcs".into(), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/own-tables".into(), Value::Null, [401, 403, 403, 200]),
        // (without the desktop app's tables there's nothing to change)
        ("PUT", "/api/gm/own-tables".into(), json!({"table": {"loot": {"id": "x", "name": "x", "category": "", "sourcebook_id": 2, "page": null, "d20s": 1, "note": "", "rows": []}}, "was": null}), [401, 403, 403, 400]),
        ("DELETE", "/api/gm/own-tables/loot/x".into(), Value::Null, [401, 403, 403, 400]),
        ("GET", "/api/gm/own-models".into(), Value::Null, [401, 403, 403, 200]),
        ("PUT", "/api/gm/own-models".into(), json!({"model": {"mod": {"id": "tune_up", "data": {"name": "x"}}}, "was": null}), [401, 403, 403, 400]),
        ("DELETE", "/api/gm/own-models/mod/tune_up".into(), Value::Null, [401, 403, 403, 404]),
        ("PUT", "/api/gm/party-rules/none".into(), json!({"rule": "parched", "on": true}), [401, 403, 403, 404]),
        // (without a codex there's nothing to change)
        ("PUT", "/api/gm/npcs".into(), json!([]), [401, 403, 403, 400]),
        ("DELETE", "/api/gm/npcs/creature/1".into(), Value::Null, [401, 403, 403, 400]),
        ("POST", "/api/gm/item-requests/none".into(), json!({"approved": null}), [401, 403, 403, 400]),
        ("GET", format!("{c}/sheet"), Value::Null, [401, 404, 200, 200]),
        // (they may see it, but haven't the xp)
        ("POST", format!("{c}/level"), json!({"up": true, "skill": null, "picks": []}), [401, 404, 400, 400]),
        ("POST", format!("{c}/sheet"), json!({"changes": [{"do": "caps", "by": 1}]}), [401, 404, 200, 200]),
        // (finished already)
        ("GET", format!("{c}/making"), Value::Null, [401, 404, 400, 400]),
        ("POST", format!("{c}/making"), json!({"party_id": NIL_ID, "draft": {}, "step": "origin"}), [401, 404, 400, 400]),
        ("GET", format!("{c}/again"), Value::Null, [401, 404, 200, 200]),
        ("POST", format!("/api/characters/{}/making", fallout_db::new_id()), json!({"party_id": NIL_ID, "draft": {}, "step": "origin", "from": his}), [401, 404, 200, 200]),
        ("POST", format!("/api/characters/{}/making", fallout_db::new_id()), json!({"party_id": NIL_ID, "draft": {}, "step": "origin", "player_id": a}), [401, 400, 400, 200]),
        ("GET", "/api/pages".into(), Value::Null, [401, 200, 200, 200]),
        ("GET", "/api/books".into(), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/books/1".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", "/api/books/..%2Faccounts.db".into(), Value::Null, [401, 400, 400, 400]),
        ("PUT", "/api/gm/books/1".into(), json!({"offset": 2}), [401, 403, 403, 200]),
        ("PUT", "/api/gm/books/1".into(), json!({"offset": 2000}), [401, 403, 403, 400]),
        ("PUT", "/api/gm/books/77".into(), json!({"offset": 2}), [401, 403, 403, 404]),
        ("GET", "/api/gm/players".into(), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/people".into(), Value::Null, [401, 403, 403, 200]),
        ("POST", "/api/gm/players".into(), json!({"name": " "}), [401, 403, 403, 400]),
        ("PUT", format!("/api/gm/players/{NIL_ID}"), json!({"name": "x"}), [401, 403, 403, 404]),
        // (has a character, and an account)
        ("DELETE", format!("/api/gm/players/{a}"), Value::Null, [401, 403, 403, 409]),
        ("POST", "/api/gm/parties".into(), json!({"name": "x", "sourcebooks": [-5]}), [401, 403, 403, 400]),
        ("PUT", format!("/api/gm/parties/{party}"), json!({}), [401, 403, 403, 200]),
        ("DELETE", format!("/api/gm/parties/{NIL_ID}"), Value::Null, [401, 403, 403, 404]),
        ("GET", format!("/api/gm/parties/{party}"), Value::Null, [401, 403, 403, 200]),
        ("POST", format!("/api/gm/parties/{party}"), json!({"changes": [{"do": "ap", "by": 1}]}), [401, 403, 403, 200]),
        ("GET", format!("/api/gm/parties/{NIL_ID}"), Value::Null, [401, 403, 403, 404]),
        ("POST", "/api/gm/parties/none".into(), json!({"changes": []}), [401, 403, 403, 404]),
        ("GET", format!("/api/gm/parties/{party}/fights"), Value::Null, [401, 403, 403, 200]),
        ("GET", format!("/api/gm/parties/{NIL_ID}/fights"), Value::Null, [401, 403, 403, 404]),
        ("POST", format!("/api/gm/parties/{party}/fights"), json!({"name": "x"}), [401, 403, 403, 200]),
        ("POST", "/api/gm/parties/none/fights".into(), json!({"name": "x"}), [401, 403, 403, 404]),
        ("GET", format!("/api/gm/fights/{fight}"), Value::Null, [401, 403, 403, 200]),
        ("POST", format!("/api/gm/fights/{fight}"), json!({"changes": [{"do": "end"}]}), [401, 403, 403, 200]),
        ("DELETE", format!("/api/gm/fights/{fight}"), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/fights/none".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", "/api/gm/codex".into(), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/game-data".into(), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/app".into(), Value::Null, [401, 403, 403, 200]),
        ("GET", format!("/api/gm/app/settlements/{town}"), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/app/players/none".into(), Value::Null, [401, 403, 403, 404]),
        ("PUT", "/api/gm/app/companions/none".into(), json!({"text": "{}", "base_rev": null}), [401, 403, 403, 400]),
        ("PUT", format!("/api/gm/app/ap/{party}"), json!({"was": [90, 90], "now": [1, 1]}), [401, 403, 403, 409]),
        ("DELETE", format!("/api/gm/app/settlements/{town}/old"), Value::Null, [401, 403, 403, 409]),
        ("DELETE", "/api/gm/app/companions/none/old".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", "/api/gm/app/vehicles/none".into(), Value::Null, [401, 403, 403, 404]),
        ("PUT", "/api/gm/app/vehicles/none".into(), json!({"text": "{}", "base_rev": null}), [401, 403, 403, 400]),
        ("DELETE", "/api/gm/app/vehicles/none/old".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", "/api/gm/app/travels/none".into(), Value::Null, [401, 403, 403, 404]),
        ("PUT", "/api/gm/app/travels/none".into(), json!({"text": "{}", "base_rev": null}), [401, 403, 403, 400]),
        ("DELETE", "/api/gm/app/travels/none/old".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", "/api/gm/app/tests/none".into(), Value::Null, [401, 403, 403, 404]),
        ("PUT", "/api/gm/app/tests/none".into(), json!({"text": "{}", "base_rev": null}), [401, 403, 403, 400]),
        ("DELETE", "/api/gm/app/tests/none/old".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", "/api/gm/app/campaigns/none".into(), Value::Null, [401, 403, 403, 404]),
        ("PUT", "/api/gm/app/campaigns/none".into(), json!({"text": "{}", "base_rev": null}), [401, 403, 403, 400]),
        ("DELETE", "/api/gm/app/campaigns/none/old".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", "/api/gm/app/stores/none".into(), Value::Null, [401, 403, 403, 404]),
        ("PUT", "/api/gm/app/stores/none".into(), json!({"text": "{}", "base_rev": null}), [401, 403, 403, 400]),
        ("DELETE", "/api/gm/app/stores/none/old".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", "/api/gm/tables".into(), Value::Null, [401, 403, 403, 200]),
        ("GET", format!("/api/gm/parties/{party}/rolls"), Value::Null, [401, 403, 403, 200]),
        ("GET", format!("/api/gm/parties/{NIL_ID}/rolls"), Value::Null, [401, 403, 403, 404]),
        ("POST", format!("/api/gm/parties/{party}/rolls"), json!({"changes": [{"do": "shuffle"}]}), [401, 403, 403, 200]),
        ("POST", "/api/gm/parties/none/rolls".into(), json!({"changes": []}), [401, 403, 403, 404]),
        ("GET", format!("/api/gm/parties/{party}/scavenging"), Value::Null, [401, 403, 403, 200]),
        ("GET", format!("/api/gm/parties/{NIL_ID}/scavenging"), Value::Null, [401, 403, 403, 404]),
        ("POST", format!("/api/gm/parties/{party}/scavenging"), ruin.clone(), [401, 403, 403, 200]),
        ("POST", format!("/api/gm/parties/{NIL_ID}/scavenging"), ruin, [401, 403, 403, 404]),
        ("GET", format!("/api/gm/scavenging/{site}"), Value::Null, [401, 403, 403, 200]),
        ("POST", format!("/api/gm/scavenging/{site}"), json!({"changes": []}), [401, 403, 403, 200]),
        ("DELETE", format!("/api/gm/scavenging/{site}"), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/scavenging/none".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", format!("/api/gm/parties/{party}/places"), Value::Null, [401, 403, 403, 200]),
        ("GET", format!("/api/gm/parties/{NIL_ID}/places"), Value::Null, [401, 403, 403, 404]),
        ("POST", format!("/api/gm/parties/{party}/settlements"), json!({"name": "x", "start": 0}), [401, 403, 403, 200]),
        ("POST", format!("/api/gm/parties/{NIL_ID}/settlements"), json!({"name": "x", "start": 0}), [401, 403, 403, 404]),
        ("GET", format!("/api/gm/settlements/{town}"), Value::Null, [401, 403, 403, 200]),
        ("GET", format!("/api/gm/settlements/{town}/plan?object=crop&count=1"), Value::Null, [401, 403, 403, 200]),
        ("GET", format!("/api/gm/settlements/{town}/bag/none"), Value::Null, [401, 403, 403, 404]),
        ("POST", format!("/api/gm/settlements/{town}"), json!({"changes": []}), [401, 403, 403, 200]),
        ("DELETE", format!("/api/gm/settlements/{town}"), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/settlements/none".into(), Value::Null, [401, 403, 403, 404]),
        ("POST", format!("/api/gm/parties/{party}/factions"), json!({"key": "", "name": "x", "place": false}), [401, 403, 403, 200]),
        ("GET", format!("/api/gm/factions/{faction}"), Value::Null, [401, 403, 403, 200]),
        ("POST", format!("/api/gm/factions/{faction}"), json!({"changes": []}), [401, 403, 403, 200]),
        ("DELETE", format!("/api/gm/factions/{faction}"), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/factions/none".into(), Value::Null, [401, 403, 403, 404]),
        ("GET", format!("{c}/stores"), Value::Null, [401, 404, 200, 200]),
        ("GET", format!("{c}/stores/none"), Value::Null, [401, 404, 404, 404]),
        ("POST", format!("{c}/stores/none"), json!({"buy": [], "sell": []}), [401, 404, 404, 404]),
        ("DELETE", format!("{c}/trades/1"), Value::Null, [401, 404, 409, 409]),
        ("GET", "/api/gm/trades".into(), Value::Null, [401, 403, 403, 200]),
        ("POST", "/api/gm/trades/1".into(), json!({"caps": null}), [401, 403, 403, 409]),
        ("GET", format!("/api/gm/characters/{his}/outside/{NIL_ID}"), Value::Null, [401, 403, 403, 200]),
        ("PUT", format!("/api/gm/characters/{his}/place"), json!({"player_id": a, "party_id": NIL_ID}), [401, 403, 403, 200]),
        ("POST", format!("{c}/revisions/999999/restore"), Value::Null, [401, 404, 404, 404]),
        ("POST", "/api/characters".into(), new, [401, 400, 400, 400]),
        ("GET", "/api/gm/accounts".into(), Value::Null, [401, 403, 403, 200]),
        ("PUT", "/api/gm/accounts/none".into(), account, [401, 403, 403, 404]),
        ("DELETE", "/api/gm/accounts/none".into(), Value::Null, [401, 403, 403, 404]),
        ("POST", "/api/gm/accounts/none/reset".into(), Value::Null, [401, 403, 403, 404]),
        ("POST", "/api/gm/invites".into(), json!({"gm": true}), [401, 403, 403, 200]),
        ("DELETE", "/api/gm/invites/none".into(), Value::Null, [401, 403, 403, 200]),
        ("POST", "/api/gm/keys".into(), json!({"name": "pc"}), [401, 403, 403, 200]),
        ("DELETE", "/api/gm/keys/none".into(), Value::Null, [401, 403, 403, 200]),
        ("GET", "/api/gm/deleted".into(), Value::Null, [401, 403, 403, 200]),
        ("POST", "/api/gm/deleted/none/restore".into(), Value::Null, [401, 403, 403, 404]),
        ("DELETE", "/api/account/sessions".into(), Value::Null, [401, 200, 200, 200]),
        ("DELETE", "/api/account/google".into(), Value::Null, [401, 200, 200, 200]),
        ("PUT", "/api/account/theme".into(), json!({"theme": "mojave"}), [401, 200, 200, 200]),
        ("POST", "/api/account/password".into(), json!({"new": "x"}), [401, 403, 403, 403]),
        ("GET", "/api/unknown".into(), Value::Null, [404; 4]),
        // last: the owner may
        ("DELETE", c.clone(), Value::Null, [401, 404, 200, 404]),
        ("POST", "/api/logout".into(), Value::Null, [401, 200, 200, 200]),
    ];
    // the desktop app's routes take its key: signing in isn't enough
    for (method, path, body) in [
        ("GET", "/api/sync/stores/none", Value::Null),
        ("PUT", "/api/sync/stores/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/stores/none/none", Value::Null),
        ("POST", "/api/sync/trades/1", json!({"deal": null})),
        ("POST", "/api/sync/item-requests/none", json!({"approved": null})),
        ("PUT", "/api/sync/item-changes", json!([1])),
        ("PUT", "/api/sync/npc-changes", json!([1])),
        ("PUT", "/api/sync/table-changes", json!([1])),
        ("PUT", "/api/sync/gm-changes", json!([1])),
        ("GET", "/api/sync/companions/none", Value::Null),
        ("PUT", "/api/sync/companions/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/companions/none/none", Value::Null),
        ("GET", "/api/sync/vehicles/none", Value::Null),
        ("PUT", "/api/sync/vehicles/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/vehicles/none/none", Value::Null),
        ("GET", "/api/sync/travels/none", Value::Null),
        ("PUT", "/api/sync/travels/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/travels/none/none", Value::Null),
        ("GET", "/api/sync/tests/none", Value::Null),
        ("PUT", "/api/sync/tests/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/tests/none/none", Value::Null),
        ("GET", "/api/sync/campaigns/none", Value::Null),
        ("PUT", "/api/sync/campaigns/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/campaigns/none/none", Value::Null),
        ("PUT", "/api/sync/gm-game", Value::Null),
        ("PUT", "/api/sync/ap/none", json!({"was": [0, 0], "now": [1, 1]})),
        ("GET", "/api/sync/fights/none", Value::Null),
        ("PUT", "/api/sync/fights/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/fights/none/none", Value::Null),
        ("PUT", "/api/sync/codex", json!([])),
        ("GET", "/api/sync/settlements/none", Value::Null),
        ("PUT", "/api/sync/settlements/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/settlements/none/none", Value::Null),
        ("GET", "/api/sync/factions/none", Value::Null),
        ("PUT", "/api/sync/factions/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/factions/none/none", Value::Null),
        ("GET", "/api/sync/locations/none", Value::Null),
        ("PUT", "/api/sync/locations/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/locations/none/none", Value::Null),
        ("GET", "/api/sync/decks/none", Value::Null),
        ("PUT", "/api/sync/decks/none", json!({"text": "", "base_rev": null})),
        ("DELETE", "/api/sync/decks/none/none", Value::Null),
        ("PUT", "/api/sync/tables", json!({})),
    ] {
        for who in [&nobody, &other, &owner, &gm] {
            let (status, value) = s.ask(who, method, path, body.clone()).await;
            assert_eq!((status.as_u16(), value["error"].as_str()), (401, Some("the server doesn't know that key")), "{method} {path}");
        }
    }
    for (method, path, body, want) in &table {
        for (name, who, want) in [("nobody", &nobody, want[0]), ("other", &other, want[1]), ("owner", &owner, want[2]), ("gm", &gm, want[3])] {
            let (status, value) = s.ask(who, method, path, body.clone()).await;
            assert_eq!(status.as_u16(), want, "{method} {path} as {name}: {value}");
            assert!(status != 401 || value["error"] == "sign in first");
        }
        // and nothing that changes something goes without the site's Origin
        if *method != "GET" {
            for origin in [None, Some("https://evil.example"), Some("null"), Some("https://fallout.test.evil.example")] {
                let mut request = Request::builder().method(*method).uri(path.as_str());
                if let Some(o) = origin {
                    request = request.header(header::ORIGIN, o);
                }
                assert_eq!(s.send(&gm, request, Some(body.clone())).await.0, 403, "{method} {path} from {origin:?}");
            }
        }
    }
}

#[tokio::test]
#[ignore]
async fn a_page_of_someone_else_gets_nothing() {
    let s = Site::new("someone_else", None).await;
    let gm = s.first_gm().await;
    let me = s.ok(&gm, "GET", "/api/me", Value::Null).await["user"]["id"].as_str().unwrap().to_string();
    for (id, want) in [(me.as_str(), 200), ("another", 401)] {
        for path in ["/api/app", "/api/characters/none", "/api/game-data"] {
            let request = Request::builder().uri(path).header("x-account", id);
            let want = if want == 200 && path.ends_with("none") { 404 } else { want };
            assert_eq!(s.send(&gm, request, None).await.0, want, "{path} {id}");
        }
    }
}

#[tokio::test]
#[ignore]
async fn a_player_sees_only_their_own() {
    let s = Site::new("own", None).await;
    let gm = s.first_gm().await;
    let [(a, _), _] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let all = s.db.list_characters().await.unwrap();
    let mine = s.ok(&owner, "GET", "/api/characters", Value::Null).await;
    let mine = mine.as_array().unwrap();
    assert_eq!(mine.len(), all.iter().filter(|c| c.player_id == a).count());
    assert!(mine.iter().all(|c| c["player"]["id"] == a.as_str()));
    assert_eq!(s.ok(&gm, "GET", "/api/characters", Value::Null).await.as_array().unwrap().len(), all.len());
    // a player without a player: nothing, not everyone's "no player"
    let me = s.ok(&owner, "GET", "/api/me", Value::Null).await;
    let id = me["user"]["id"].as_str().unwrap();
    s.ok(&gm, "PUT", &format!("/api/gm/accounts/{id}"), json!({"gm": false, "disabled": false, "player_id": null, "parties": []})).await;
    assert_eq!(s.ok(&owner, "GET", "/api/characters", Value::Null).await, json!([]));
    let nil = json!({"gm": false, "disabled": false, "player_id": NIL_ID, "parties": []});
    assert_eq!(s.ask(&gm, "PUT", &format!("/api/gm/accounts/{id}"), nil).await.0, 400);
}

#[tokio::test]
#[ignore]
async fn links_work_once_and_not_for_long() {
    let s = Site::new("links", None).await;
    let first = accounts::first_gm_link(&s.app).await.unwrap().unwrap();
    // restarted before it was used: only the newer one works
    let link = accounts::first_gm_link(&s.app).await.unwrap().unwrap();
    let anyone = Browser::default();
    assert_eq!(s.ask(&anyone, "POST", "/api/invite", json!({"token": token(&first)})).await.0, 404);
    let gm = s.accept(&link, "overseer").await;
    assert!(accounts::first_gm_link(&s.app).await.unwrap().is_none());
    assert_eq!(s.ask(&anyone, "POST", "/api/invite/accept", json!({"token": token(&link), "username": "two", "password": PASSWORD})).await.0, 404);

    let [(a, _), (b, _)] = s.two_players().await;
    let url = s.ok(&gm, "POST", "/api/gm/invites", json!({"player_id": a})).await;
    let t = token(url["url"].as_str().unwrap());
    // a problem with the form doesn't use it up
    for (username, password) in [("x", PASSWORD), ("own er", PASSWORD), ("owner", "short"), ("OVERSEER", PASSWORD)] {
        let (status, _) = s.ask(&anyone, "POST", "/api/invite/accept", json!({"token": t, "username": username, "password": password})).await;
        assert!(status == 400 || status == 409, "{username}: {status}");
    }
    let accept = |name: &str| json!({"token": t, "username": name, "password": PASSWORD});
    // two at once: one gets it
    let (x, y) = (Browser::default(), Browser::default());
    let (x, y) = tokio::join!(s.ask(&x, "POST", "/api/invite/accept", accept("one")), s.ask(&y, "POST", "/api/invite/accept", accept("two")));
    let mut both = [x.0.as_u16(), y.0.as_u16()];
    both.sort();
    assert_eq!(both, [200, 404]);
    assert_eq!(s.ask(&gm, "POST", "/api/gm/invites", json!({"player_id": a})).await.0, 409);

    let url = s.ok(&gm, "POST", "/api/gm/invites", json!({"player_id": b})).await;
    sqlx::query("UPDATE invites SET expires = 1").execute(&s.app.accounts).await.unwrap();
    assert_eq!(s.ask(&anyone, "POST", "/api/invite", json!({"token": token(url["url"].as_str().unwrap())})).await.0, 404);
    // what's kept can't be used as a link
    let kept: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM invites").fetch_all(&s.app.accounts).await.unwrap();
    assert!(kept.iter().all(|k| !url["url"].as_str().unwrap().contains(k)));
}

#[tokio::test]
#[ignore]
async fn passwords_sessions_and_guessing() {
    let s = Site::new("passwords", None).await;
    let gm = s.first_gm().await;
    let [(a, _), _] = s.two_players().await;
    let phone = s.player(&gm, &a, "Owner").await;
    let login = |username: &str, password: &str| json!({"username": username, "password": password});
    let from = |ip: &str| Request::builder().method("POST").uri("/api/login").header(header::ORIGIN, SITE).header("x-test-ip", ip);
    let pc = Browser::default();
    s.ok(&pc, "POST", "/api/login", login("owner", PASSWORD)).await;

    // a changed password signs the other devices out
    assert_eq!(s.ask(&pc, "POST", "/api/account/password", json!({"current": "wrong", "new": "patrolling the mojave"})).await.0, 403);
    s.ok(&pc, "POST", "/api/account/password", json!({"current": PASSWORD, "new": "patrolling the mojave"})).await;
    assert_eq!(s.ask(&phone, "GET", "/api/characters", Value::Null).await.0, 401);
    assert_eq!(s.ask(&pc, "GET", "/api/characters", Value::Null).await.0, 200);

    // the GM's reset link does too
    let id = s.ok(&pc, "GET", "/api/me", Value::Null).await["user"]["id"].as_str().unwrap().to_string();
    let url = s.ok(&gm, "POST", &format!("/api/gm/accounts/{id}/reset"), Value::Null).await;
    s.accept(url["url"].as_str().unwrap(), "").await;
    assert_eq!(s.ask(&pc, "GET", "/api/characters", Value::Null).await.0, 401);

    // signed out means the cookie is no good to anyone who kept it
    s.ok(&pc, "POST", "/api/login", login("owner", PASSWORD)).await;
    let copy = Browser(Arc::new(Mutex::new(pc.0.lock().unwrap().clone())));
    s.ok(&pc, "POST", "/api/logout", Value::Null).await;
    assert_eq!(s.ask(&copy, "GET", "/api/characters", Value::Null).await.0, 401);

    // wrong tries run out, for that address
    let thief = Browser::default();
    for _ in 0..6 {
        assert_eq!(s.send(&thief, from("203.0.113.9"), Some(login("owner", "a wrong password"))).await.0, 401);
    }
    assert_eq!(s.send(&thief, from("203.0.113.9"), Some(login("owner", PASSWORD))).await.0, 429);
    assert_eq!(s.send(&pc, from("203.0.113.10"), Some(login("owner", PASSWORD))).await.0, 200);
    // the same answer for a name that doesn't exist
    let (status, answer, _) = s.send(&thief, from("203.0.113.11"), Some(login("nobody", "a wrong password"))).await;
    assert_eq!((status.as_u16(), answer["error"].as_str().unwrap()), (401, "wrong username or password"));

    // disabled: out at once, and not back in
    s.ok(&gm, "PUT", &format!("/api/gm/accounts/{id}"), json!({"gm": false, "disabled": true, "player_id": a, "parties": []})).await;
    assert_eq!(s.ask(&pc, "GET", "/api/characters", Value::Null).await.0, 401);
    assert_eq!(s.ask(&pc, "POST", "/api/login", login("owner", PASSWORD)).await.0, 401);
    // the last GM stays one
    let me = s.ok(&gm, "GET", "/api/me", Value::Null).await["user"]["id"].as_str().unwrap().to_string();
    assert_eq!(s.ask(&gm, "PUT", &format!("/api/gm/accounts/{me}"), json!({"gm": false, "disabled": false, "player_id": null, "parties": []})).await.0, 400);
    assert_eq!(s.ask(&gm, "DELETE", &format!("/api/gm/accounts/{me}"), Value::Null).await.0, 400);
    s.ok(&gm, "GET", "/api/gm/accounts", Value::Null).await;

    // an old session ends by itself
    sqlx::query("UPDATE sessions SET last_seen = last_seen - 31 * 86400").execute(&s.app.accounts).await.unwrap();
    assert_eq!(s.ask(&gm, "GET", "/api/characters", Value::Null).await.0, 401);
}

#[tokio::test]
#[ignore]
async fn saving_merging_and_going_back() {
    let s = Site::new("saving", None).await;
    let gm = s.first_gm().await;
    let [(a, id), (_, others)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let path = format!("/api/characters/{id}");
    let start = s.ok(&owner, "GET", &path, Value::Null).await;
    let caps = |text: &Value| serde_json::from_str::<Value>(text.as_str().unwrap()).unwrap()["character"]["caps"].clone();

    // nothing changed: the same revision, no new version
    let same = s.ok(&owner, "PUT", &path, json!({"text": start["text"], "base_rev": start["rev"]})).await;
    assert_eq!((&same["rev"], &same["text"]), (&start["rev"], &Value::Null));

    // the GM gives caps while the player writes a note
    let text = change(&start["text"], |c| c["caps"] = json!(1234));
    let by_gm = s.ok(&gm, "PUT", &path, json!({"text": text, "base_rev": start["rev"]})).await;
    let text = change(&start["text"], |c| c["notes"] = json!("owes Moe"));
    let merged = s.ok(&owner, "PUT", &path, json!({"text": text, "base_rev": start["rev"]})).await;
    assert_eq!(caps(&merged["text"]), 1234);
    assert_eq!(merged["kept_theirs"], json!([]));
    let now = s.ok(&gm, "GET", &path, Value::Null).await;
    assert_eq!(now["rev"], merged["rev"]);
    assert_ne!(now["rev"], by_gm["rev"]);
    assert!(now["text"].as_str().unwrap().contains("owes Moe"));

    // both change the caps: the GM's
    let text = change(&start["text"], |c| c["caps"] = json!(5));
    let lost = s.ok(&owner, "PUT", &path, json!({"text": text, "base_rev": start["rev"]})).await;
    assert_eq!((caps(&lost["text"]), &lost["kept_theirs"]), (json!(1234), &json!(["caps"])));

    // from a version nobody knows
    let odd = json!({"text": start["text"], "base_rev": "something"});
    assert_eq!(s.ask(&owner, "PUT", &path, odd).await.0, 409);

    // back to the start: as a new version
    let versions = s.ok(&owner, "GET", &format!("{path}/revisions"), Value::Null).await;
    let versions = versions.as_array().unwrap();
    assert!(versions.len() >= 3);
    assert!(versions.iter().any(|v| v["author"] == "overseer") && versions.iter().any(|v| v["author"] == "owner"));
    let first = versions.last().unwrap()["id"].as_i64().unwrap();
    let back = s.ok(&owner, "POST", &format!("{path}/revisions/{first}/restore"), Value::Null).await;
    assert_eq!(back["rev"], start["rev"]);
    // another character's version isn't this one's
    s.ok(&gm, "GET", &format!("/api/characters/{others}"), Value::Null).await;
    let text = s.ok(&gm, "GET", &format!("/api/characters/{others}"), Value::Null).await;
    s.ok(&gm, "PUT", &format!("/api/characters/{others}"), json!({"text": text["text"], "base_rev": text["rev"]})).await;
    let foreign: i64 = sqlx::query_scalar("SELECT id FROM character_revisions WHERE character_id = ?1").bind(&others).fetch_one(&s.app.accounts).await.unwrap();
    assert_eq!(s.ask(&owner, "POST", &format!("{path}/revisions/{foreign}/restore"), Value::Null).await.0, 404);

    // what this game doesn't have, and what isn't a character
    let now = s.ok(&owner, "GET", &path, Value::Null).await;
    let text = change(&now["text"], |c| c["gear"] = json!([[987654, 1]]));
    let (status, said) = s.ask(&owner, "PUT", &path, json!({"text": text, "base_rev": now["rev"]})).await;
    assert_eq!(status, 400, "{said}");
    assert_eq!(s.ask(&owner, "PUT", &path, json!({"text": "{}", "base_rev": now["rev"]})).await.0, 400);
    assert_eq!(s.ok(&owner, "GET", &path, Value::Null).await["rev"], now["rev"]);
    let big = "x".repeat(2 * 1024 * 1024);
    assert_eq!(s.ask(&owner, "PUT", &path, json!({"text": big, "base_rev": ""})).await.0, 413);
}

#[tokio::test]
#[ignore]
async fn making_deleting_and_bringing_back() {
    let s = Site::new("making", None).await;
    let gm = s.first_gm().await;
    let [(a, id), (_, others)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let text = s.ok(&owner, "GET", &format!("/api/characters/{id}"), Value::Null).await["text"].clone();
    let new = fallout_db::new_id();
    let mine = s.ok(&owner, "GET", "/api/parties", Value::Null).await;
    let foreign = s.db.load_parties().await.unwrap().into_iter().find(|p| !mine.as_array().unwrap().iter().any(|m| m["id"] == p.id.as_str()));
    let make = |id: &str, party: &str| json!({"id": id, "party_id": party, "text": text});
    if let Some(p) = foreign {
        assert_eq!(s.ask(&owner, "POST", "/api/characters", make(&new, &p.id)).await.0, 400);
        // until the GM lets them in
        let me = s.ok(&owner, "GET", "/api/me", Value::Null).await["user"]["id"].as_str().unwrap().to_string();
        s.ok(&gm, "PUT", &format!("/api/gm/accounts/{me}"), json!({"gm": false, "disabled": false, "player_id": a, "parties": [p.id]})).await;
        assert!(s.ok(&owner, "GET", "/api/parties", Value::Null).await.to_string().contains(&p.id));
    }
    let made = s.ok(&owner, "POST", "/api/characters", make(&new, NIL_ID)).await;
    // the answer got lost, so it's sent again
    assert_eq!(s.ok(&owner, "POST", "/api/characters", make(&new, NIL_ID)).await["rev"], made["rev"]);
    assert_eq!(s.db.load_character(&new).await.unwrap().player_id, a);
    // not over someone else's
    assert_eq!(s.ask(&owner, "POST", "/api/characters", make(&others, NIL_ID)).await.0, 409);

    s.ok(&owner, "DELETE", &format!("/api/characters/{new}"), Value::Null).await;
    assert_eq!(s.ask(&owner, "GET", &format!("/api/characters/{new}"), Value::Null).await.0, 404);
    // a phone that still had it doesn't bring it back
    assert_eq!(s.ask(&owner, "POST", "/api/characters", make(&new, NIL_ID)).await.0, 410);
    assert_eq!(s.ok(&gm, "GET", "/api/gm/deleted", Value::Null).await[0]["id"], new.as_str());
    s.ok(&gm, "POST", &format!("/api/gm/deleted/{new}/restore"), Value::Null).await;
    assert_eq!(s.ok(&owner, "GET", &format!("/api/characters/{new}"), Value::Null).await["rev"], made["rev"]);
}

#[tokio::test]
#[ignore]
async fn a_theme_is_kept_with_the_account() {
    let s = Site::new("themes", None).await;
    let gm = s.first_gm().await;
    let [(a, _), _] = s.two_players().await;
    let player = s.player(&gm, &a, "player").await;
    let of = |v: Value| v["user"]["theme"].clone();
    assert_eq!(of(s.ok(&player, "GET", "/api/me", Value::Null).await), Value::Null);
    // every one the pages have colors for, and no other
    let (css, list) = (include_str!("../../../web/src/app.css"), include_str!("../../../web/src/lib/theme.ts"));
    let colors = json!({"background": [1, 2, 3], "panel": [4, 5, 6], "text": [250, 251, 252], "dim_text": [9, 9, 9], "accent": [7, 7, 7], "border": [8, 8, 8], "tint": [0, 0, 0]});
    assert_eq!(s.ask(&player, "PUT", "/api/account/theme", json!({"theme": "custom"})).await.0, 400);
    assert_ne!(s.ask(&player, "PUT", "/api/account/theme", json!({"theme": "custom", "palette": {"text": "red"}})).await.0, 200);
    s.ok(&player, "PUT", "/api/account/theme", json!({"theme": "custom", "palette": colors})).await;
    let me = s.ok(&player, "GET", "/api/me", Value::Null).await;
    assert!(me["user"]["theme"] == "custom" && me["user"]["palette"] == colors);
    for theme in fallout_server::accounts::THEMES.into_iter().filter(|t| *t != "custom") {
        assert!(list.contains(&format!("'{theme}'")) && (theme == "capital" || css.contains(&format!("[data-theme='{theme}']"))), "{theme}");
        s.ok(&player, "PUT", "/api/account/theme", json!({"theme": theme})).await;
        assert_eq!(of(s.ok(&player, "GET", "/api/me", Value::Null).await), theme);
    }
    assert_eq!(s.ask(&player, "PUT", "/api/account/theme", json!({"theme": "x\"]{}"})).await.0, 400);
    // their own colors are still there
    s.ok(&player, "PUT", "/api/account/theme", json!({"theme": "custom"})).await;
    assert_eq!(s.ok(&player, "GET", "/api/me", Value::Null).await["user"]["palette"], colors);
    // nobody else's changed
    assert_eq!(of(s.ok(&gm, "GET", "/api/me", Value::Null).await), Value::Null);
}

#[tokio::test]
#[ignore]
async fn a_character_is_made() {
    let s = Site::new("created", None).await;
    let gm = s.first_gm().await;
    let [(a, id), (b, _)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let other = s.player(&gm, &b, "other").await;
    let new = fallout_db::new_id();
    let path = format!("/api/characters/{new}/making");
    // a finished one's choices are a draft for everything but its background
    let record = s.db.load_character(&id).await.unwrap();
    let mut draft = serde_json::to_value(s.db.load_rulebook().await.unwrap().draft_of(&record)).unwrap();
    draft["background"] = Value::Null;
    let body = |draft: &Value, step: &str, keep: &str| json!({"party_id": NIL_ID, "draft": draft, "step": step, "keep": keep, "roll": []});

    // looking saves nothing, and neither does a draft with no origin
    let first = s.ok(&owner, "POST", &path, body(&json!({}), "origin", "unfinished")).await;
    assert_eq!((first["saved"].as_bool(), first["done"][0].as_bool()), (Some(false), Some(false)));
    assert!(first["step"]["origins"].as_array().unwrap().len() > 15);
    // (the perks it doesn't have yet)
    loop {
        let at = s.ok(&owner, "POST", &path, body(&draft, "perks", "nothing")).await;
        let (count, picked) = (at["step"]["count"].as_u64().unwrap() as usize, at["draft"]["picks"].as_array().unwrap().len());
        draft = at["draft"].clone();
        if picked >= count {
            break;
        }
        let card = at["step"]["cards"].as_array().unwrap().iter().find(|c| c["ask"].is_null() && c["why"] == json!([])).unwrap();
        draft["picks"].as_array_mut().unwrap().push(json!({"id": card["id"], "detail": "none"}));
    }
    let seen = s.ok(&owner, "POST", &path, body(&draft, "background", "nothing")).await;
    assert_eq!(seen["done"], json!([true, true, true, true, false]), "{}", seen["notes"]);
    assert_eq!(s.ask(&owner, "GET", &path, Value::Null).await.0, 404);
    // not before every step is done, and not in a party they aren't in
    assert_eq!(s.ask(&owner, "POST", &path, body(&draft, "review", "finished")).await.0, 400);
    let mine = s.ok(&owner, "GET", "/api/parties", Value::Null).await;
    if let Some(p) = s.db.load_parties().await.unwrap().into_iter().find(|p| !mine.to_string().contains(&p.id)) {
        let mut there = body(&draft, "origin", "nothing");
        there["party_id"] = json!(p.id);
        assert_eq!(s.ask(&owner, "POST", &path, there).await.0, 400);
    }
    for bad in ["nonsense", NIL_ID] {
        assert_eq!(s.ask(&owner, "POST", &format!("/api/characters/{bad}/making"), body(&draft, "origin", "unfinished")).await.0, 400);
    }

    // no perk past its last rank, and none that isn't there
    let mut wrong = draft.clone();
    wrong["level"] = json!(30);
    wrong["picks"] = json!([{"id": 6, "detail": "none"}, {"id": 999999, "detail": "none"}]);
    wrong["picks"].as_array_mut().unwrap().extend(vec![json!({"id": 6, "detail": "none"}); 9]);
    let back = s.ok(&owner, "POST", &path, body(&wrong, "origin", "nothing")).await;
    let most = s.db.load_rulebook().await.unwrap().perks.iter().find(|p| p.id == 6).unwrap().ranks as usize;
    assert_eq!((back["draft"]["picks"].as_array().unwrap().len(), back["notes"].as_array().unwrap().len()), (most, 11 - most));

    // saved on the way: only its player and a GM can go on
    assert_eq!(s.ok(&owner, "POST", &path, body(&draft, "background", "unfinished")).await["saved"], true);
    assert_eq!(s.db.load_character(&new).await.unwrap().player_id, a);
    assert_eq!(s.ask(&other, "GET", &path, Value::Null).await.0, 404);
    assert_eq!(s.ask(&other, "POST", &path, body(&draft, "background", "unfinished")).await.0, 404);
    assert_eq!(s.ask(&owner, "GET", &format!("/api/characters/{new}/sheet"), Value::Null).await.0, 400);
    draft = s.ok(&gm, "GET", &path, Value::Null).await["draft"].clone();

    // the background: rolls stay as they are until they're made again
    let offers = seen["step"]["list"].as_array().unwrap().iter().filter(|o| o["allowed"] == true);
    draft["background"] = json!({"id": offers.last().unwrap()["id"]});
    let mut rolling = body(&draft, "background", "nothing");
    rolling["roll"] = json!((0..60).collect::<Vec<_>>());
    let mut at = s.ok(&owner, "POST", &path, rolling).await;
    for c in at["step"]["choices"].as_array().unwrap().clone() {
        at["draft"]["background"]["picks"][c["part"].as_u64().unwrap() as usize][c["at"].as_u64().unwrap() as usize] = json!(0);
    }
    let again = s.ok(&owner, "POST", &path, body(&at["draft"], "background", "nothing")).await;
    assert_eq!(again["step"]["rolls"], at["step"]["rolls"]);
    let review = s.ok(&owner, "POST", &path, body(&again["draft"], "review", "unfinished")).await;
    assert_eq!(review["done"], json!([true, true, true, true, true]));

    // reopened, its equipment is there; the GM finishing it doesn't take it over
    let open = s.ok(&owner, "GET", &path, Value::Null).await;
    assert_eq!(open["draft"]["background"]["kept"], true);
    s.ok(&gm, "POST", &path, body(&open["draft"], "review", "finished")).await;
    let sheet = s.ok(&owner, "GET", &format!("/api/characters/{new}/sheet"), Value::Null).await["sheet"].clone();
    for part in ["special", "skills", "weapons", "consumables", "caps", "max_health", "perks"] {
        assert_eq!(sheet[part], review["step"]["sheet"][part], "{part}");
    }
    assert_eq!(s.db.load_character(&new).await.unwrap().player_id, a);
    assert_eq!(s.ask(&owner, "POST", &path, body(&open["draft"], "review", "finished")).await.0, 400);
    // and it can be gone back to
    assert!(s.ok(&owner, "GET", &format!("/api/characters/{new}/revisions"), Value::Null).await.as_array().unwrap().len() > 1);
    // a deleted one doesn't come back
    s.ok(&owner, "DELETE", &format!("/api/characters/{new}"), Value::Null).await;
    assert_eq!(s.ask(&owner, "POST", &path, body(&open["draft"], "origin", "unfinished")).await.0, 410);
}

#[tokio::test]
#[ignore]
async fn a_new_version_and_another_player() {
    let s = Site::new("again", None).await;
    let gm = s.first_gm().await;
    let [(a, id), (b, _)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let other = s.player(&gm, &b, "other").await;
    let old = s.db.load_character(&id).await.unwrap();
    let begun = s.ok(&owner, "GET", &format!("/api/characters/{id}/again"), Value::Null).await;
    assert_eq!((begun["player_id"].as_str().unwrap(), begun["name"].as_str().unwrap()), (a.as_str(), old.name.as_str()));

    let new = fallout_db::new_id();
    let path = format!("/api/characters/{new}/making");
    let mut draft = begun["draft"].clone();
    draft["name"] = json!("Their twin");
    let body = |draft: &Value, step: &str, keep: &str| json!({"party_id": old.party_id, "draft": draft, "step": step, "keep": keep, "from": id});
    // nothing is saved on the way, and nothing is taken from someone else's
    assert_eq!(s.ok(&owner, "POST", &path, body(&draft, "special", "unfinished")).await["saved"], false);
    assert!(s.db.load_character(&new).await.is_err());
    assert_eq!(s.ask(&other, "POST", &path, body(&draft, "review", "finished")).await.0, 404);

    // whatever perks it has too few of are chosen, and it's a second one
    for _ in 0..20 {
        let at = s.ok(&owner, "POST", &path, body(&draft, "perks", "nothing")).await;
        draft = at["draft"].clone();
        if at["done"][3] == true || at["step"]["at"] == "early" {
            break;
        }
        let Some(card) = at["step"]["cards"].as_array().unwrap().iter().find(|c| c["ask"].is_null() && c["why"] == json!([])).cloned() else { break };
        draft["picks"].as_array_mut().unwrap().push(json!({"id": card["id"], "detail": "none"}));
    }
    // (this one may be from before backgrounds)
    let at = s.ok(&owner, "POST", &path, body(&draft, "background", "nothing")).await;
    if at["draft"]["background"].is_null() {
        let offer = at["step"]["list"].as_array().unwrap().iter().find(|o| o["allowed"] == true).unwrap();
        draft["background"] = json!({"id": offer["id"]});
    }
    let at = s.ok(&owner, "POST", &path, body(&draft, "review", "nothing")).await;
    assert_eq!(at["done"], json!([true, true, true, true, true]), "{at}");
    assert_eq!(s.ok(&owner, "POST", &path, body(&draft, "review", "finished")).await["saved"], true);
    let twin = s.db.load_character(&new).await.unwrap();
    assert_eq!((twin.name.as_str(), &twin.player_id, twin.accepted, twin.caps, &twin.weapons), ("Their twin", &a, true, old.caps, &old.weapons));
    assert_eq!(s.db.load_character(&id).await.unwrap(), old);
    // once is enough, and an unfinished one can't be made again
    assert_eq!(s.ask(&owner, "POST", &path, body(&draft, "review", "finished")).await.0, 400);

    // a GM makes one for a player: also when it isn't done, and changes that
    let third = fallout_db::new_id();
    let path = format!("/api/characters/{third}/making");
    let making = |player: &str| json!({"party_id": NIL_ID, "draft": {"origin": old.origin_id, "traits": begun["draft"]["traits"]}, "step": "origin", "keep": "unfinished", "player_id": player});
    assert_eq!(s.ask(&gm, "POST", &path, making("nobody")).await.0, 400);
    assert_eq!(s.ok(&gm, "POST", &path, making(NIL_ID)).await["saved"], true);
    assert_eq!(s.ask(&other, "GET", &path, Value::Null).await.0, 404);
    s.ok(&gm, "POST", &path, making(&b)).await;
    assert_eq!(s.ok(&other, "GET", &path, Value::Null).await["player_id"], json!(b));
    assert_eq!(s.ask(&other, "GET", &format!("/api/characters/{third}/again"), Value::Null).await.0, 400);
    assert_eq!(s.ask(&other, "POST", &path, making(&a)).await.0, 400);

    // a finished one goes to another player, who sees it instead of the first
    let place = format!("/api/gm/characters/{new}/place");
    for (player, party) in [("nobody", NIL_ID), (b.as_str(), "nowhere")] {
        assert_eq!(s.ask(&gm, "PUT", &place, json!({"player_id": player, "party_id": party})).await.0, 400);
    }
    s.ok(&gm, "PUT", &place, json!({"player_id": b, "party_id": old.party_id})).await;
    assert_eq!(s.ask(&owner, "GET", &format!("/api/characters/{new}/sheet"), Value::Null).await.0, 404);
    s.ok(&other, "GET", &format!("/api/characters/{new}/sheet"), Value::Null).await;
    assert_eq!(s.ask(&gm, "PUT", &format!("/api/gm/characters/{}/place", fallout_db::new_id()), json!({"player_id": b, "party_id": NIL_ID})).await.0, 404);
    assert_eq!(s.ok(&gm, "GET", &format!("/api/gm/characters/{new}/outside/{NIL_ID}"), Value::Null).await, json!([]));
}

#[tokio::test]
#[ignore]
async fn the_gm_s_books() {
    let s = Site::new("books", None).await;
    let folder = &s.app.config.books;
    std::fs::create_dir_all(folder.join("packs")).unwrap();
    let pdf: Vec<u8> = (0..5000u32).map(|n| (n % 251) as u8).collect();
    std::fs::write(folder.join("Core Rulebook.pdf"), &pdf).unwrap();
    std::fs::write(folder.join("packs/Rust Devils.pdf"), b"devils").unwrap();
    std::fs::write(folder.join("my diary.pdf"), b"secret").unwrap();
    let gm = s.first_gm().await;
    let [(a, _), _] = s.two_players().await;
    let player = s.player(&gm, &a, "reader").await;
    let read = |who: &Browser, id: i64, range: Option<&str>| {
        let mut request = Request::builder().method("GET").uri(format!("/api/books/{id}")).header(header::ACCEPT_ENCODING, "gzip").header(header::COOKIE, cookies(who));
        if let Some(r) = range {
            request = request.header(header::RANGE, r);
        }
        s.router.clone().oneshot(request.body(Body::empty()).unwrap())
    };

    // what the names say they are, and nothing else
    let list = s.ok(&gm, "GET", "/api/books", Value::Null).await;
    let books = list["books"].as_array().unwrap();
    assert_eq!(books.iter().map(|b| (b["id"].as_i64().unwrap(), b["offset"].as_i64().unwrap())).collect::<Vec<_>>(), [(1, 2), (10, 0)]);
    assert!(books[0]["file"] == "Core Rulebook.pdf" && list["folder"].is_string());
    s.ok(&gm, "PUT", "/api/gm/books/10", json!({"offset": -3})).await;
    assert_eq!(s.ok(&gm, "GET", "/api/app", Value::Null).await["books"], json!([{"id": 1, "offset": 2}, {"id": 10, "offset": -3}]));

    // a part of the file, as it is
    let part = read(&gm, 1, Some("bytes=1000-1999")).await.unwrap();
    assert_eq!((part.status().as_u16(), part.headers()["content-range"].to_str().unwrap()), (206, "bytes 1000-1999/5000"));
    assert_eq!(part.into_body().collect().await.unwrap().to_bytes(), pdf[1000..2000]);
    let whole = read(&gm, 1, None).await.unwrap();
    let h = whole.headers().clone();
    assert!(!h.contains_key("content-encoding") && h["accept-ranges"] == "bytes" && h["content-length"] == "5000");
    assert!(h["content-type"] == "application/pdf" && h["cache-control"] == "private, no-cache");
    assert_eq!(read(&gm, 3, None).await.unwrap().status(), 404);

    // a player only with the GM's tick, and no longer than that
    let line = s.ok(&gm, "GET", "/api/gm/accounts", Value::Null).await["accounts"].as_array().unwrap().iter().find(|x| x["player_id"] == a.as_str()).unwrap().clone();
    let account = format!("/api/gm/accounts/{}", line["id"].as_str().unwrap());
    let tick = |books: Value| json!({"gm": false, "disabled": false, "player_id": a, "parties": [], "books": books});
    for (books, may) in [(json!(false), false), (json!(true), true), (Value::Null, true), (json!(false), false)] {
        s.ok(&gm, "PUT", &account, tick(books)).await;
        assert_eq!(read(&player, 1, None).await.unwrap().status().as_u16(), if may { 200 } else { 403 });
        assert_eq!(s.ok(&player, "GET", "/api/me", Value::Null).await["user"]["books"], may);
        // where things are is no secret, but the GM's NPCs are
        let pages = s.ok(&player, "GET", "/api/pages", Value::Null).await;
        assert_eq!(pages["open"], if may { json!([1, 10]) } else { json!([]) });
        assert!(pages["titles"]["1"] == "Core Rulebook" && pages["pages"]["perks"]["1"][1].is_i64());
        assert!(pages["pages"].as_object().unwrap().keys().all(|k| !k.starts_with("npc")));
        let app = s.ok(&player, "GET", "/api/app", Value::Null).await;
        assert_eq!(app["books"].as_array().unwrap().len(), if may { 2 } else { 0 });
        if may {
            let list = s.ok(&player, "GET", "/api/books", Value::Null).await;
            assert!(list["folder"].is_null() && list["books"][0]["file"].is_null());
        }
    }
}

#[tokio::test]
#[ignore]
async fn the_gm_s_players_and_parties() {
    let s = Site::new("people", None).await;
    let gm = s.first_gm().await;
    let [(a, id), _] = s.two_players().await;
    s.player(&gm, &a, "owner").await;
    let steps = || async { fallout_server::models::changes(&s.app).await.unwrap() };
    let books = s.ok(&gm, "GET", "/api/gm/people", Value::Null).await["sourcebooks"].as_array().unwrap().iter().map(|b| b["id"].clone()).collect::<Vec<_>>();
    let before = steps().await.len();
    let made = |v: Value| v["id"].as_str().unwrap().to_string();
    let party = made(s.ok(&gm, "POST", "/api/gm/parties", json!({"name": " Night shift ", "sourcebooks": [books[1], books[0], books[0]]})).await);
    let player = made(s.ok(&gm, "POST", "/api/gm/players", json!({"name": "Nora"})).await);
    let people = s.ok(&gm, "GET", "/api/gm/people", Value::Null).await;
    let of = |v: &Value, kind: &str, id: &str| v[kind].as_array().unwrap().iter().find(|p| p["id"] == id).cloned();
    assert_eq!(of(&people, "parties", &party).unwrap(), json!({"id": party, "name": "Night shift", "sourcebooks": [books[0], books[1]]}));
    assert_eq!(of(&people, "players", &player).unwrap()["account"], false);
    assert_eq!(of(&people, "players", &a).unwrap()["account"], true);

    // a name that's taken, or too long, and nothing else is saved with it
    for (path, name) in [(format!("/api/gm/parties/{party}"), "x".repeat(101)), (format!("/api/gm/players/{player}"), " ".into()), ("/api/gm/players/none".into(), "x".into())] {
        let no = s.ask(&gm, "PUT", &path, json!({"name": name, "sourcebooks": []})).await.0;
        assert_eq!(no, if path.ends_with("none") { 404 } else { 400 });
    }
    assert_eq!(s.ask(&gm, "POST", "/api/gm/players", json!({"name": "nora"})).await.0, 400);
    s.ok(&gm, "PUT", &format!("/api/gm/parties/{party}"), json!({"sourcebooks": [books[1]]})).await;
    s.ok(&gm, "PUT", &format!("/api/gm/parties/{party}"), json!({"name": "Day shift"})).await;
    // (the same again is no change)
    s.ok(&gm, "PUT", &format!("/api/gm/parties/{party}"), json!({"name": "Day shift", "sourcebooks": [books[1]]})).await;
    assert_eq!(steps().await.len(), before + 4);

    // not while there are characters, or an account
    let was = s.db.load_character(&id).await.unwrap();
    s.ok(&gm, "PUT", &format!("/api/gm/characters/{id}/place"), json!({"player_id": player, "party_id": party})).await;
    for path in [format!("/api/gm/parties/{party}"), format!("/api/gm/players/{player}")] {
        let (status, why) = s.ask(&gm, "DELETE", &path, Value::Null).await;
        assert!(status == 409 && why["error"].as_str().unwrap().contains("still has characters"), "{why}");
    }
    s.ok(&gm, "PUT", &format!("/api/gm/characters/{id}/place"), json!({"player_id": was.player_id, "party_id": was.party_id})).await;

    // what an account and a link say about them goes with them
    let account = s.ok(&gm, "GET", "/api/gm/accounts", Value::Null).await["accounts"].as_array().unwrap().iter().find(|x| x["player_id"] == a.as_str()).unwrap().clone();
    let path = format!("/api/gm/accounts/{}", account["id"].as_str().unwrap());
    s.ok(&gm, "PUT", &path, json!({"gm": false, "disabled": false, "player_id": a, "parties": [party]})).await;
    s.ok(&gm, "POST", "/api/gm/invites", json!({"player_id": player, "party_id": party})).await;
    s.ok(&gm, "DELETE", &format!("/api/gm/parties/{party}"), Value::Null).await;
    let left = s.ok(&gm, "GET", "/api/gm/accounts", Value::Null).await;
    assert!(!left.to_string().contains(&party) && left["invites"].as_array().unwrap().len() == 1);
    s.ok(&gm, "DELETE", &format!("/api/gm/players/{player}"), Value::Null).await;
    assert_eq!(s.ok(&gm, "GET", "/api/gm/accounts", Value::Null).await["invites"], json!([]));
    let people = s.ok(&gm, "GET", "/api/gm/people", Value::Null).await;
    assert!(of(&people, "parties", &party).is_none() && of(&people, "players", &player).is_none());
    assert_eq!(steps().await.len(), before + 6);
}

#[tokio::test]
#[ignore]
async fn players_trade_in_stores() {
    use fallout_core::store::{Stock, StoreKind, StoreSize};
    use fallout_db::Store;
    let s = Site::new("trades", None).await;
    let gm = s.first_gm().await;
    let [(a, id), (b, his)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let other = s.player(&gm, &b, "other").await;
    let party = s.db.load_parties().await.unwrap().into_iter().find(|p| p.id != NIL_ID).unwrap().id;
    s.ok(&gm, "PUT", &format!("/api/gm/characters/{id}/place"), json!({"player_id": a, "party_id": party})).await;
    s.ok(&gm, "PUT", &format!("/api/gm/characters/{his}/place"), json!({"player_id": b, "party_id": NIL_ID})).await;
    sqlx::query("UPDATE characters SET caps = 100 WHERE id = ?1").bind(&id).execute(s.db.pool()).await.unwrap();
    let good = |label: &str, quantity, price| Stock { kind: "text".into(), label: label.into(), quantity, price: Some(price), ..Default::default() };
    let stim: i64 = sqlx::query_scalar("SELECT id FROM consumables WHERE name = 'Stimpak'").fetch_one(s.db.pool()).await.unwrap();
    let mut moe = Store::new(&party, "Moe's", StoreKind::General, StoreSize::Shop);
    (moe.visible, moe.free, moe.caps, moe.notes) = (true, true, 200, "Moe is a synth".into());
    moe.stock = vec![good("Rope", 5, 10), Stock { kind: "consumables".into(), item: Some(stim), quantity: 3, price: Some(20), ..Default::default() }];
    let hidden = Store { visible: false, ..Store::new(&party, "Back room", StoreKind::General, StoreSize::Shop) };
    s.db.save_store(&moe).await.unwrap();
    s.db.save_store(&hidden).await.unwrap();

    // only what's open to the party, without the GM's notes
    let base = format!("/api/characters/{id}");
    let list = s.ok(&owner, "GET", &format!("{base}/stores"), Value::Null).await;
    assert_eq!(list["stores"].as_array().unwrap().iter().filter(|x| x["name"] == "Moe's").count(), 1);
    assert!(!list.to_string().contains("Back room"));
    let shop = format!("{base}/stores/{}", moe.id);
    let inside = s.ok(&owner, "GET", &shop, Value::Null).await;
    assert!(!inside.to_string().contains("synth"));
    assert_eq!(s.ask(&owner, "GET", &format!("{base}/stores/{}", hidden.id), Value::Null).await.0, 404);
    assert_eq!(s.ask(&owner, "POST", &format!("{base}/stores/{}", hidden.id), json!({"buy": [], "once": "x"})).await.0, 404);
    // another party's
    assert_eq!(s.ask(&other, "GET", &format!("/api/characters/{his}/stores/{}", moe.id), Value::Null).await.0, 404);

    // looking at the sum changes nothing; buying does, and once
    let (rope, stimpak) = (moe.stock[0].key(), moe.stock[1].key());
    let caps = || async { s.db.load_character(&id).await.unwrap().caps };
    let sum = s.ok(&owner, "POST", &shop, json!({"buy": [[rope, 2]]})).await;
    let pay = sum["caps"].as_i64().unwrap();
    assert!(sum["free"] == true && sum["trade"].is_null() && (18..=20).contains(&pay), "{sum}");
    assert_eq!(caps().await, 100);
    let buy = json!({"buy": [[rope, 1], [rope, 1]], "once": "one", "caps": pay});
    for _ in 0..2 {
        assert_eq!(s.ok(&owner, "POST", &shop, buy.clone()).await["trade"]["state"], "approved");
        assert_eq!(caps().await, 100 - pay);
        assert_eq!(s.db.store(&moe.id).await.unwrap().stock[0].quantity, 3);
    }
    // another price than was shown, too much, more than there is, a name that isn't one
    assert_eq!(s.ask(&owner, "POST", &shop, json!({"buy": [[rope, 1]], "once": "two", "caps": 1})).await.0, 409);
    let dear = json!({"buy": [[rope, 3], [stimpak, 3]]});
    assert_eq!(s.ok(&owner, "POST", &shop, dear.clone()).await["problem"], "not enough caps");
    let mut bought = dear;
    bought["once"] = json!("three");
    assert_eq!(s.ask(&owner, "POST", &shop, bought).await.0, 400);
    for list in [json!([[rope, 4]]), json!([[rope, u32::MAX], [rope, u32::MAX]]), json!([["nothing", 1]])] {
        assert_eq!(s.ask(&owner, "POST", &shop, json!({"buy": list, "once": "four", "caps": 0})).await.0, 409);
    }
    assert_eq!(s.ask(&owner, "POST", &shop, json!({"buy": [], "once": "five"})).await.0, 400);
    assert_eq!(caps().await, 100 - pay);

    // selling waits for the GM; asking again replaces it
    s.db.play(&id, &s.db.load_rulebook().await.unwrap().rules(), &mut fallout_core::Rng::new(1), &serde_json::from_value(json!({"do": "stack", "kind": "consumable", "id": stim, "by": 2})).unwrap()).await.unwrap();
    let mine = s.ok(&owner, "GET", &shop, Value::Null).await["mine"].clone();
    let sold = mine.as_array().unwrap().iter().find(|m| m["name"] == "Stimpak").unwrap()["key"].clone();
    for once in ["six", "seven"] {
        let asked = s.ok(&owner, "POST", &shop, json!({"sell": [[sold, 1]], "note": "it's  clean\n", "once": once})).await;
        assert_eq!((asked["trade"]["state"].as_str(), asked["free"].as_bool()), (Some("pending"), Some(false)));
    }
    let waiting = s.ok(&gm, "GET", "/api/gm/trades", Value::Null).await;
    let [t] = waiting.as_array().unwrap().as_slice() else { panic!("{waiting}") };
    assert_eq!((t["store"].as_str(), t["note"].as_str(), t["prices"].as_array().unwrap().len()), (Some("Moe's"), Some("it's  clean"), 4));
    let (answer, number) = (format!("/api/gm/trades/{}", t["id"]), t["id"].clone());
    assert_eq!(s.ask(&owner, "POST", &answer, json!({"caps": -5})).await.0, 403);
    // (more than the store has)
    assert_eq!(s.ask(&gm, "POST", &answer, json!({"caps": -5000})).await.0, 400);
    let before = caps().await;
    s.ok(&gm, "POST", &answer, json!({"caps": -12, "message": "deal"})).await;
    assert_eq!(caps().await, before + 12);
    assert_eq!(s.ask(&gm, "POST", &answer, json!({"caps": -12})).await.0, 409);
    assert_eq!(s.ask(&owner, "DELETE", &format!("{base}/trades/{number}"), Value::Null).await.0, 409);
    let told = s.ok(&owner, "GET", &format!("{base}/stores"), Value::Null).await["trades"][0].clone();
    assert_eq!((told["state"].as_str(), told["caps"].as_i64(), told["message"].as_str()), (Some("approved"), Some(-12), Some("deal")));

    // taken back, and declined
    let ask = |once: &str| json!({"sell": [[sold, 1]], "once": once});
    let back = s.ok(&owner, "POST", &shop, ask("eight")).await["trade"]["id"].clone();
    assert_eq!(s.ask(&other, "DELETE", &format!("/api/characters/{his}/trades/{back}"), Value::Null).await.0, 409);
    s.ok(&owner, "DELETE", &format!("{base}/trades/{back}"), Value::Null).await;
    assert_eq!(s.ok(&gm, "GET", "/api/gm/trades", Value::Null).await, json!([]));
    let no = s.ok(&owner, "POST", &shop, ask("nine")).await["trade"]["id"].clone();
    s.ok(&gm, "POST", &format!("/api/gm/trades/{no}"), json!({"message": "no"})).await;
    assert_eq!(s.ok(&owner, "GET", &shop, Value::Null).await["trades"][0]["state"], "declined");
    assert_eq!(caps().await, before + 12);
    // both sides of it are among the character's versions
    let versions = s.ok(&owner, "GET", &format!("{base}/revisions"), Value::Null).await;
    assert!(versions.as_array().unwrap().len() >= 3, "{versions}");
}

#[tokio::test]
#[ignore]
async fn backups_are_whole_and_don_t_pile_up() {
    let s = Site::new("backups", None).await;
    s.first_gm().await;
    let dir = s.dir.join("backups");
    std::fs::create_dir_all(&dir).unwrap();
    for day in 1..=20 {
        std::fs::write(dir.join(format!("game-2020-01-{day:02}.db")), "old").unwrap();
    }
    std::fs::write(dir.join("game-mine.db"), "kept by hand").unwrap();
    store::back_up(&s.app).await.unwrap();
    store::back_up(&s.app).await.unwrap();
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(names.iter().filter(|n| n.starts_with("game-2")).count(), 14);
    assert!(names.contains(&"game-mine.db".to_string()));
    let newest = names.iter().filter(|n| n.starts_with("game-2")).max().unwrap();
    let copy = Db::open(dir.join(newest)).await.unwrap();
    assert_eq!(copy.list_characters().await.unwrap().len(), s.db.list_characters().await.unwrap().len());
}

#[tokio::test]
#[ignore]
async fn a_backup_comes_back_whole() {
    let s = Site::new("restore", None).await;
    s.first_gm().await;
    store::back_up(&s.app).await.unwrap();
    let c = s.db.list_characters().await.unwrap().remove(0).id;
    let before = s.db.load_character(&c).await.unwrap().caps;
    s.db.set_caps(&c, before + 100).await.unwrap();
    let today: String = sqlx::query_scalar("SELECT date('now')").fetch_one(&s.app.accounts).await.unwrap();
    assert!(store::restore(&s.dir, "../../etc").await.unwrap_err().contains(&today));
    // not under a running server
    assert!(store::restore(&s.dir, &today).await.unwrap_err().contains("still running"));
    assert_eq!(s.db.load_character(&c).await.unwrap().caps, before + 100);
    s.app.accounts.close().await;
    s.db.close().await;
    store::restore(&s.dir, &today).await.unwrap();
    let db = store::open_game(&s.dir).await.unwrap().unwrap();
    assert_eq!(db.load_character(&c).await.unwrap().caps, before);
    let accounts = store::open_accounts(&s.dir).await.unwrap();
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users").fetch_one(&accounts).await.unwrap(), 1);
    let replaced = Db::open(s.dir.join("game.db.replaced")).await.unwrap();
    assert_eq!(replaced.load_character(&c).await.unwrap().caps, before + 100);
}

// ------------------------------------------------------------------- Google

/// Stands in for Google: answers with whatever claims it's given, and
/// remembers what it was asked.
async fn fake_google() -> (Google, Arc<Mutex<Value>>, Arc<Mutex<String>>) {
    let claims = Arc::new(Mutex::new(Value::Null));
    let asked = Arc::new(Mutex::new(String::new()));
    let (c, a) = (claims.clone(), asked.clone());
    let answer = move |body: String| {
        *a.lock().unwrap() = body;
        let token = format!("e30.{}.sig", URL_SAFE_NO_PAD.encode(c.lock().unwrap().to_string()));
        async move { axum::Json(json!({ "id_token": token })) }
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, Router::new().route("/token", axum::routing::post(answer))).await });
    let google = Google {
        client_id: "client".into(),
        client_secret: "secret".into(),
        auth_url: "https://accounts.google.test/auth".into(),
        token_url: format!("http://{address}/token"),
    };
    (google, claims, asked)
}

#[tokio::test]
#[ignore]
async fn google_signs_in_only_whom_it_should() {
    let (google, claims, asked) = fake_google().await;
    let s = Site::new("google", Some(google)).await;
    let gm = s.first_gm().await;
    let [(a, _), (b, _)] = s.two_players().await;

    // goes to Google and comes back as `sub`; where that leads
    let trip = |who: Browser, body: Value, sub: &'static str, meddle: fn(&mut String, &mut Value)| {
        let (s, claims) = (&s, &claims);
        async move {
            let url: url::Url = s.ok(&who, "POST", "/api/google/start", body).await["url"].as_str().unwrap().parse().unwrap();
            let get = |k: &str| url.query_pairs().find(|(n, _)| n == k).unwrap().1.into_owned();
            assert_eq!((get("redirect_uri").as_str(), get("code_challenge_method").as_str()), ("https://fallout.test/auth/google/callback", "S256"));
            let mut state = get("state");
            let mut said = json!({"iss": "https://accounts.google.com", "aud": "client", "exp": store::now() + 60, "nonce": get("nonce"), "sub": sub, "email": "someone@example.org"});
            meddle(&mut state, &mut said);
            *claims.lock().unwrap() = said;
            let back = Request::builder().uri(format!("/auth/google/callback?state={state}&code=abc"));
            let (status, _, headers) = s.send(&who, back, None).await;
            assert_eq!(status, 303);
            (headers[header::LOCATION].to_str().unwrap().to_string(), state, get("code_challenge"))
        }
    };
    let fine: fn(&mut String, &mut Value) = |_, _| {};

    // an account nobody invited, though its address is known
    let stranger = Browser::default();
    assert_eq!(trip(stranger.clone(), json!({}), "1", fine).await.0, "/signin?problem=unknown");
    assert_eq!(s.ask(&stranger, "GET", "/api/characters", Value::Null).await.0, 401);

    // accepting an invite with it, then signing in with it elsewhere
    let url = s.ok(&gm, "POST", "/api/gm/invites", json!({"player_id": a})).await;
    let invite = json!({"invite": token(url["url"].as_str().unwrap())});
    let phone = Browser::default();
    let (to, state, challenge) = trip(phone.clone(), invite, "1", fine).await;
    assert_eq!(to, "/");
    assert_eq!(s.ok(&phone, "GET", "/api/me", Value::Null).await["user"]["player_id"], a.as_str());
    let form = asked.lock().unwrap().clone();
    let verifier = form.split('&').find_map(|p| p.strip_prefix("code_verifier=")).unwrap().to_string();
    assert_eq!(fallout_server::secrets::hash(&verifier), challenge);
    let pc = Browser::default();
    assert_eq!(trip(pc.clone(), json!({}), "1", fine).await.0, "/");
    assert_eq!(s.ask(&pc, "GET", "/api/characters", Value::Null).await.0, 200);

    // the same answer a second time, and in another browser
    let again = Request::builder().uri(format!("/auth/google/callback?state={state}&code=abc"));
    assert_eq!(s.send(&phone, again, None).await.2[header::LOCATION], "/signin?problem=google");
    let url: url::Url = s.ok(&phone, "POST", "/api/google/start", json!({})).await["url"].as_str().unwrap().parse().unwrap();
    let state = url.query_pairs().find(|(n, _)| n == "state").unwrap().1.into_owned();
    let elsewhere = Browser::default();
    let back = Request::builder().uri(format!("/auth/google/callback?state={state}&code=abc"));
    assert_eq!(s.send(&elsewhere, back, None).await.2[header::LOCATION], "/signin?problem=google");

    let wrong: [fn(&mut String, &mut Value); 5] = [
        |state, _| *state = "x".into(),
        |_, c| c["nonce"] = json!("x"),
        |_, c| c["aud"] = json!("another site"),
        |_, c| c["iss"] = json!("https://evil.example"),
        |_, c| c["exp"] = json!(1),
    ];
    for meddle in wrong {
        let who = Browser::default();
        assert_eq!(trip(who.clone(), json!({}), "1", meddle).await.0, "/signin?problem=google");
        assert_eq!(s.ask(&who, "GET", "/api/characters", Value::Null).await.0, 401);
    }

    // it can't be used by two accounts; added to one, it signs in to that one
    let other = s.player(&gm, &b, "other").await;
    assert_eq!(trip(other.clone(), json!({"add": true}), "1", fine).await.0, "/signin?problem=taken");
    assert_eq!(trip(other.clone(), json!({"add": true}), "2", fine).await.0, "/account");
    let tablet = Browser::default();
    assert_eq!(trip(tablet.clone(), json!({}), "2", fine).await.0, "/");
    assert_eq!(s.ok(&tablet, "GET", "/api/me", Value::Null).await["user"]["player_id"], b.as_str());

    // without a password, Google is the only way in, so it stays
    assert_eq!(s.ask(&phone, "DELETE", "/api/account/google", Value::Null).await.0, 400);
    s.ok(&phone, "POST", "/api/account/password", json!({"username": "owner", "new": PASSWORD})).await;
    s.ok(&phone, "DELETE", "/api/account/google", Value::Null).await;
    assert_eq!(trip(Browser::default(), json!({}), "1", fine).await.0, "/signin?problem=unknown");
}

/// The sheet page: what it shows, and that each button does what the rules
/// say, once.
#[tokio::test]
#[ignore]
async fn the_sheet_is_played_with() {
    let s = Site::new("sheet", None).await;
    let gm = s.first_gm().await;
    let [(a, his), _] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let mut r = s.db.load_character(&his).await.unwrap();
    // one of everything
    let details = s.db.load_item_details().await.unwrap();
    let (gun, usual) = details.weapons.values().find_map(|w| w.ammo_id.filter(|a| details.ammo_variants.get(a).is_some_and(|v| !v.is_empty())).map(|a| (w.id, a))).unwrap();
    let all = s.db.load_consumables().await.unwrap();
    let addictive = all.values().find(|c| c.addiction > 0 && !fallout_core::is_alcoholic(&c.effects)).unwrap();
    let stimpak = all.values().find(|c| c.heals > 0 && c.addiction == 0 && c.rads == 0).unwrap();
    r.weapons = vec![fallout_core::WeaponItem { weapon_id: gun, ..Default::default() }];
    r.ammo = vec![(usual, 10)];
    r.consumables = vec![(stimpak.id, 2), (addictive.id, 1)];
    (r.apparel, r.modules, r.addictions, r.diseases) = Default::default();
    (r.current_health, r.rad_points, r.caps, r.junk, r.notes) = (1, 0, 50, [1, 0, 0], "old".into());
    r.materials.clear();
    s.db.replace_character(&r).await.unwrap();

    let path = format!("/api/characters/{his}/sheet");
    let first = s.ok(&owner, "GET", &path, Value::Null).await;
    let sheet = &first["sheet"];
    assert_eq!((&sheet["health"], &sheet["caps"], &sheet["weapons"][0]["have"]), (&json!(1), &json!(50), &json!(10)));
    assert_eq!((sheet["special"].as_array().unwrap().len(), sheet["skills"].as_array().unwrap().len()), (7, 17));
    assert!(sheet["limbs"].as_array().unwrap().len() >= 5 && sheet["weapons"][0]["fits"].as_array().unwrap().len() > 1);
    let max = sheet["max_health"].as_i64().unwrap();
    // nothing new: nothing sent
    assert_eq!(s.ok(&owner, "GET", &format!("{path}?rev={}", first["rev"].as_str().unwrap()), Value::Null).await, Value::Null);

    let play = |changes: Value, once: &str| json!({"changes": changes, "once": once});
    let all_at_once = play(
        json!([{"do": "health", "by": 3}, {"do": "caps", "by": -20}, {"do": "ammo", "id": usual, "by": -4}, {"do": "injury", "slot": 0, "by": 1}, {"do": "junk", "slot": 1, "by": 2}]),
        "one",
    );
    // sent twice, done once
    for _ in 0..2 {
        let now = s.ok(&owner, "POST", &path, all_at_once.clone()).await;
        let sheet = &now["sheet"];
        assert_eq!((&sheet["health"], &sheet["caps"], &sheet["weapons"][0]["have"], &sheet["junk"]), (&json!(4), &json!(30), &json!(6), &json!([1, 2, 0])));
        assert_eq!(now["problem"], Value::Null);
    }
    // never past the limits, and rads take health with them
    let now = s.ok(&owner, "POST", &path, play(json!([{"do": "health", "by": i64::MAX}, {"do": "rads", "by": 2}, {"do": "luck", "by": i64::MIN}]), "two")).await;
    assert_eq!((&now["sheet"]["health"], &now["sheet"]["max_health"], &now["sheet"]["luck"]), (&json!(max - 2), &json!(max - 2), &json!(0)));

    // another kind of ammunition
    let other = sheet["weapons"][0]["fits"][1]["id"].as_i64().unwrap();
    let now = s.ok(&owner, "POST", &path, play(json!([{"do": "load", "at": 0, "id": gun, "ammo": other}]), "three")).await;
    assert_eq!((&now["sheet"]["weapons"][0]["loaded"], &now["sheet"]["weapons"][0]["have"]), (&json!(other), &json!(0)));

    // an addictive one is asked about, rolled, and only then remembered
    // (and asked again when the first answer got lost)
    for _ in 0..2 {
        let now = s.ok(&owner, "POST", &path, play(json!([{"do": "use", "id": addictive.id}]), "four")).await;
        assert_eq!(now["played"][0]["addictive"]["id"], json!(addictive.id), "{now}");
    }
    let now = s.ok(&owner, "POST", &path, play(json!([{"do": "roll_addiction", "id": addictive.id, "doses": 3}]), "")).await;
    assert!(now["played"][0]["rolled"]["faces"].as_array().unwrap().len() <= 3 && now["sheet"]["addictions"] == json!([]));
    let now = s.ok(&owner, "POST", &path, play(json!([{"do": "addicted", "id": addictive.id}]), "five")).await;
    assert_eq!(now["sheet"]["addictions"].as_array().unwrap().len(), 1);

    // notes changed somewhere else are safe
    let now = s.ok(&owner, "POST", &path, play(json!([{"do": "notes", "was": "older", "text": "mine"}]), "six")).await;
    assert!(now["played"][0]["refused"].is_string() && now["sheet"]["notes"] == "old");
    let now = s.ok(&owner, "POST", &path, play(json!([{"do": "notes", "was": "old", "text": "mine"}]), "seven")).await;
    assert_eq!(now["sheet"]["notes"], "mine");

    // it stops at what isn't there, and the rest isn't done
    let now = s.ok(&owner, "POST", &path, play(json!([{"do": "caps", "by": 1}, {"do": "wear", "at": 5, "id": 1, "on": true}, {"do": "caps", "by": 1}]), "eight")).await;
    assert!(now["problem"].as_str().unwrap().contains("isn't there") && now["sheet"]["caps"] == json!(31), "{now}");
    let (status, _) = s.ask(&owner, "POST", &path, play(json!([{"do": "become a god"}]), "nine")).await;
    assert!(status.is_client_error());
    // all of it is in the history, by name
    let history = s.ok(&owner, "GET", &format!("/api/characters/{his}/revisions"), Value::Null).await;
    assert!(history[0]["author"].as_str().unwrap().contains("owner"), "{history}");

    // every finished character has a sheet
    for c in s.db.list_characters().await.unwrap() {
        let (status, value) = s.ask(&gm, "GET", &format!("/api/characters/{}/sheet", c.id), Value::Null).await;
        assert_eq!(status, if c.accepted { 200 } else { 400 }, "{}: {value}", c.name);
    }
}

/// A level up as the page does it, each perk decision, and back down.
#[tokio::test]
#[ignore]
async fn a_level_up_and_down() {
    use fallout_core::{derived::xp_for_level, ids::perk, Attribute, Skill};
    let s = Site::new("level", None).await;
    let gm = s.first_gm().await;
    let [(a, his), (b, _)] = s.two_players().await;
    let (owner, other) = (s.player(&gm, &a, "owner").await, s.player(&gm, &b, "other").await);
    let mut r = s.db.load_character(&his).await.unwrap();
    // a plain level 1 human, ready for level 2
    let mut special = fallout_core::Special::default();
    Attribute::ALL.into_iter().for_each(|a| special[a] = 6);
    (r.level, r.xp, r.origin_id, r.special, r.skill_ranks) = (1, xp_for_level(2), 1, Some(special), Some(Default::default()));
    (r.trait_ids, r.perks, r.flagged, r.perk_choices, r.trained, r.tags, r.skilled) = Default::default();
    // (the one they were made with)
    let had = s.db.load_perks().await.unwrap().into_iter().find(|p| p.level_req == 1 && p.ranks == 1 && p.requirements.is_empty() && p.limits.is_empty() && !p.needs_choice()).unwrap().id;
    r.perks = vec![(had, 1)];
    let start = r.clone();
    let (level, sheet) = (format!("/api/characters/{his}/level"), format!("/api/characters/{his}/sheet"));
    let body = |up: bool, skill: Option<&str>, picks: &[(i64, Value)]| json!({"up": up, "skill": skill, "picks": picks.iter().map(|(id, d)| json!({"id": id, "detail": d})).collect::<Vec<_>>()});
    let play = async |change: Value| s.ok(&owner, "POST", &sheet, json!({"changes": [change]})).await;
    let card = |now: &Value, id: i64| now["perks"].as_array().unwrap().iter().find(|p| p["id"] == json!(id)).unwrap().clone();

    // every kind of decision: offered by one answer, sent back in the next
    for id in [perk::INTENSE_TRAINING, perk::SKILLED, perk::TAG, perk::BLACK_WIDOW_LADY_KILLER] {
        // (at a level where all of them can be had, with the perks for it)
        let mut r = start.clone();
        (r.level, r.xp) = (9, xp_for_level(10));
        let fill = s.db.load_perks().await.unwrap().into_iter().filter(|p| ![perk::INTENSE_TRAINING, perk::SKILLED, perk::TAG, perk::BLACK_WIDOW_LADY_KILLER].contains(&p.id) && p.level_req <= 9 && p.limits.is_empty() && p.requirements.iter().all(|q| matches!(q, fallout_core::perks::Requirement::Attribute(_, n) if *n <= 6)));
        r.perks = fill.take(9).map(|p| (p.id, 1)).collect();
        assert_eq!(r.perks.len(), 9);
        s.db.replace_character(&r).await.unwrap();
        let before = s.db.load_character(&his).await.unwrap();

        let now = s.ok(&owner, "POST", &level, body(true, Some("sneak"), &[])).await;
        assert_eq!((&now["from"], &now["to"], &now["count"]), (&json!(9), &json!(10), &json!(1)), "{now}");
        let offered = card(&now, id);
        assert_eq!(offered["why"], json!([]), "{offered}");
        let choices = offered["ask"]["choices"].as_array().unwrap();
        assert!(!choices.is_empty());
        for c in choices {
            let done = s.ok(&owner, "POST", &level, body(true, Some("sneak"), &[(id, c["detail"].clone())])).await;
            assert!(done["problem"].is_null() && done["perks"] == json!([]) && done["changes"].as_array().unwrap().len() >= 2, "{done}");
        }
        let picks = [(id, choices[0]["detail"].clone())];
        let done = play(json!({"do": "level", "from": 9, "change": body(true, Some("sneak"), &picks)})).await;
        assert_eq!((&done["played"][0]["refused"], &done["sheet"]["level"]), (&Value::Null, &json!(10)));
        // the same again isn't a second level
        let again = play(json!({"do": "level", "from": 9, "change": body(true, Some("sneak"), &picks)})).await;
        assert!(again["played"][0]["refused"].is_string() && again["sheet"]["level"] == json!(10));

        // not down while the xp is there
        let (status, _) = s.ask(&owner, "POST", &level, body(false, None, &[])).await;
        assert_eq!(status, 400);
        play(json!({"do": "xp", "by": -1})).await;
        let now = s.ok(&owner, "POST", &level, body(false, Some("sneak"), &[])).await;
        let last = card(&now, id)["ask"]["choices"].as_array().unwrap().last().unwrap()["detail"].clone();
        let done = play(json!({"do": "level", "from": 10, "change": body(false, Some("sneak"), &[(id, last)])})).await;
        assert_eq!((&done["played"][0]["refused"], &done["sheet"]["level"]), (&Value::Null, &json!(9)), "{done}");
        // all as it was
        let after = s.db.load_character(&his).await.unwrap();
        assert_eq!((after.special, after.skill_ranks, after.tags, after.skilled, after.trained, after.perks, after.perk_choices), (before.special, before.skill_ranks, before.tags, before.skilled, before.trained, before.perks, before.perk_choices));
    }

    s.db.replace_character(&start).await.unwrap();
    // why not is said, and what isn't allowed is refused
    let now = s.ok(&owner, "POST", &level, body(true, Some("sneak"), &[])).await;
    let shut = now["perks"].as_array().unwrap().iter().find(|p| p["why"] != json!([])).unwrap().clone();
    let plain = now["perks"].as_array().unwrap().iter().find(|p| p["why"] == json!([]) && p["ask"].is_null() && p["ranks"] == json!(1)).unwrap()["id"].as_i64().unwrap();
    let none = json!("none");
    for (from, skill, picks) in [
        (1, Some("sneak"), vec![(shut["id"].as_i64().unwrap(), none.clone())]),
        (1, Some("sneak"), vec![]),
        (1, Some("sneak"), vec![(plain, none.clone()), (plain, none.clone())]),
        (1, Some("sneak"), vec![(plain, json!({"tag": "barter"}))]),
        (1, None, vec![(plain, none.clone())]),
        (3, Some("sneak"), vec![(plain, none.clone())]),
    ] {
        let now = play(json!({"do": "level", "from": from, "change": body(true, skill, &picks)})).await;
        assert!(now["played"][0]["refused"].is_string() && now["sheet"]["level"] == json!(1), "{from} {skill:?} {picks:?}: {now}");
    }
    // flags are kept through a level
    let marked = shut["id"].as_i64().unwrap();
    play(json!({"do": "flag", "id": marked, "on": true})).await;
    let done = play(json!({"do": "level", "from": 1, "change": body(true, Some("sneak"), &[(plain, none)])})).await;
    assert_eq!(done["sheet"]["level"], json!(2), "{done}");
    let after = s.db.load_character(&his).await.unwrap();
    assert_eq!((after.flagged, after.skill_ranks.unwrap()[Skill::Sneak]), (vec![marked], 1));
    assert!(after.perks.len() == 2 && after.perks.contains(&(plain, 1)) && after.perks.contains(&(had, 1)));
    let now = play(json!({"do": "flag", "id": -1, "on": true})).await;
    assert!(now["problem"].is_string());
    // nobody else's business
    let (status, _) = s.ask(&other, "POST", &level, body(true, None, &[])).await;
    assert_eq!(status, 404);
}

/// What's read is used up, and its perk can be had at the next level.
#[tokio::test]
#[ignore]
async fn publications_are_read_and_learned() {
    use fallout_core::{derived::xp_for_level, Attribute};
    const BOXING_TIMES: (i64, i64) = (231, 226);
    const DRESS_TO_SURVIVE: (i64, i64) = (310, 188);
    const MASTER_INFILTRATOR: i64 = 190;
    let s = Site::new("reading", None).await;
    let gm = s.first_gm().await;
    let [(a, his), _] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let mut r = s.db.load_character(&his).await.unwrap();
    let mut special = fallout_core::Special::default();
    Attribute::ALL.into_iter().for_each(|a| special[a] = 6);
    (r.level, r.xp, r.origin_id, r.special, r.skill_ranks) = (1, xp_for_level(3), 1, Some(special), Some(Default::default()));
    (r.trait_ids, r.perks, r.flagged, r.perk_choices, r.trained, r.tags, r.skilled) = Default::default();
    r.party_id = fallout_db::NIL_ID.into();
    r.consumables = vec![(BOXING_TIMES.0, 1), (DRESS_TO_SURVIVE.0, 2)];
    r.effects = Some(Vec::new());
    s.db.replace_character(&r).await.unwrap();
    let (level, sheet) = (format!("/api/characters/{his}/level"), format!("/api/characters/{his}/sheet"));
    let play = async |change: Value| s.ok(&owner, "POST", &sheet, json!({"changes": [change]})).await;
    let up = |picks: &[i64]| json!({"up": true, "skill": "sneak", "picks": picks.iter().map(|id| json!({"id": id, "detail": "none"})).collect::<Vec<_>>()});
    let why = async |id: i64| {
        let now = s.ok(&owner, "POST", &level, up(&[])).await;
        now["perks"].as_array().unwrap().iter().find(|p| p["id"] == json!(id)).map(|p| p["why"].clone())
    };

    // unread: the magazine isn't in the way, the book says what it needs
    assert_eq!(why(BOXING_TIMES.1).await, None);
    assert!(why(DRESS_TO_SURVIVE.1).await.unwrap().to_string().contains("book"));

    // the magazine still works once by itself, the book doesn't
    let now = play(json!({"do": "use", "id": BOXING_TIMES.0})).await;
    assert!(now["played"][0]["notes"][0].as_str().unwrap().contains("next level up"), "{now}");
    let now = play(json!({"do": "use", "id": DRESS_TO_SURVIVE.0})).await;
    assert!(now["played"][0]["notes"][0].as_str().unwrap().contains("Funky Duds can be learned from level 7"), "{now}");
    assert_eq!(now["sheet"]["effects"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Boxing Times"]);
    assert_eq!(now["sheet"]["consumables"].as_array().unwrap().len(), 1);
    let read = now["sheet"]["reading"].as_array().unwrap();
    assert_eq!(read.iter().map(|x| (x["name"].as_str().unwrap(), x["state"].as_str().unwrap())).collect::<Vec<_>>(), [("Boxing Times", "open"), ("Dress to Survive", "open")]);

    // what the list's filter for publications goes by
    let now = s.ok(&owner, "POST", &level, up(&[])).await;
    let theirs: Vec<_> = now["perks"].as_array().unwrap().iter().filter(|p| p["read"] == json!(true) && p["why"] == json!([])).map(|p| p["id"].clone()).collect();
    assert_eq!(theirs, [json!(BOXING_TIMES.1)]);

    // (they owe two perks, but it's one level) the magazine's is offered
    assert_eq!(why(BOXING_TIMES.1).await, Some(json!([])));
    let shut = why(DRESS_TO_SURVIVE.1).await.unwrap().to_string();
    assert!(shut.contains("level 7") && !shut.contains("book"), "{shut}");
    let before = s.db.load_character(&his).await.unwrap();
    let plain: Vec<i64> = s.ok(&owner, "POST", &level, up(&[])).await["perks"].as_array().unwrap().iter()
        .filter(|p| p["why"] == json!([]) && p["ask"].is_null() && p["id"] != json!(BOXING_TIMES.1)).map(|p| p["id"].as_i64().unwrap()).take(2).collect();

    let done = play(json!({"do": "level", "from": 1, "change": up(&[BOXING_TIMES.1, plain[0]])})).await;
    assert_eq!((&done["played"][0]["refused"], &done["sheet"]["reading"][0]["state"]), (&Value::Null, &json!("learned")), "{done}");

    // passed over, it's forgotten; read again, it isn't
    s.db.replace_character(&before).await.unwrap();
    let done = play(json!({"do": "level", "from": 1, "change": up(&plain)})).await;
    assert_eq!((&done["played"][0]["refused"], &done["sheet"]["reading"][0]["state"], &done["sheet"]["reading"][1]["state"]), (&Value::Null, &json!("forgotten"), &json!("open")), "{done}");
    assert_eq!(why(BOXING_TIMES.1).await, None);
    let now = play(json!({"do": "read", "id": BOXING_TIMES.1, "on": true})).await;
    assert_eq!(now["sheet"]["reading"][0]["state"], "open");

    // by hand: what no book teaches, and what isn't one at all
    let now = play(json!({"do": "read", "id": MASTER_INFILTRATOR, "on": true})).await;
    assert_eq!(now["sheet"]["reading"].as_array().unwrap().len(), 3);
    let now = play(json!({"do": "read", "id": MASTER_INFILTRATOR, "on": false})).await;
    assert_eq!(now["sheet"]["reading"].as_array().unwrap().len(), 2);
    assert!(play(json!({"do": "read", "id": plain[0], "on": true})).await["problem"].is_string());
    let all = s.ok(&owner, "GET", "/api/items", Value::Null).await;
    assert_eq!(all["publications"].as_array().unwrap().len(), 116);
}

/// Adding, removing, mods, legendary effects, power armor, own things.
#[tokio::test]
#[ignore]
async fn the_inventory_is_changed() {
    let s = Site::new("things", None).await;
    let gm = s.first_gm().await;
    let [(a, his), _] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let mut r = s.db.load_character(&his).await.unwrap();
    (r.weapons, r.apparel, r.modules, r.weapon_mods, r.apparel_mods, r.gear, r.misc) = Default::default();
    s.db.replace_character(&r).await.unwrap();
    let d = s.db.load_item_details().await.unwrap();
    let path = format!("/api/characters/{his}/sheet");
    // every change is answered with the sheet; `ok` ones have no problem
    let play = async |change: Value| s.ok(&owner, "POST", &path, json!({"changes": [change]})).await;
    let fine = async |change: Value| {
        let now = play(change.clone()).await;
        assert_eq!((&now["problem"], &now["played"][0]["refused"]), (&Value::Null, &Value::Null), "{change}");
        now
    };
    let fails = async |change: Value| {
        let now = play(change.clone()).await;
        assert!(now["problem"].is_string() || now["played"][0]["refused"].is_string(), "{change}");
    };

    // the catalog has everything, in groups
    let all = s.ok(&owner, "GET", "/api/items", Value::Null).await;
    let kinds: Vec<&str> = all["shelves"].as_array().unwrap().iter().map(|x| x["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["weapon", "apparel", "consumable", "ammo", "gear", "module"]);
    let listed: usize = all["shelves"][0]["groups"].as_array().unwrap().iter().map(|g| g["items"].as_array().unwrap().len()).sum();
    assert_eq!(listed, d.weapons.len());

    // a weapon with a slot that another slot's mod opens
    let mut guns: Vec<i64> = d.weapon_mod_slots.keys().copied().collect();
    guns.sort();
    let (gun, shut, muzzle, opener) = guns
        .iter()
        .find_map(|w| {
            let slots = &d.weapon_mod_slots[w];
            let shut = *fallout_db::rows::closed_weapon_slots(&d, *w, &[]).first()?;
            let muzzle = *slots.iter().find(|s| s.slot_id == shut)?.mods.first()?;
            let opener = slots.iter().flat_map(|s| &s.mods).find(|m| !fallout_db::rows::closed_weapon_slots(&d, *w, &[**m]).contains(&shut))?;
            Some((*w, shut, muzzle, *opener))
        })
        .expect("a weapon with a closed slot");
    let fits = s.ok(&owner, "GET", &format!("/api/items/weapon/{gun}"), Value::Null).await;
    assert!(fits["slots"].as_array().unwrap().iter().any(|x| x["id"] == json!(shut) && x["needs"] != json!([])));
    fine(json!({"do": "add", "kind": "weapon", "id": gun})).await;
    let carry = |id: i64, by: i64| json!({"do": "carried_mod", "kind": "weapon", "id": id, "for_id": gun, "by": by});
    fine(carry(muzzle, 1)).await;
    fine(carry(opener, 2)).await;
    fails(json!({"do": "carried_mod", "kind": "weapon", "id": muzzle, "for_id": -1, "by": 1})).await;
    let attach = |id: i64| json!({"do": "attach", "kind": "weapon", "at": 0, "id": gun, "mod_id": id, "for_id": gun});
    let slot = |now: &Value, id: i64| now["sheet"]["weapons"][0]["slots"].as_array().unwrap().iter().find(|x| x["id"] == json!(id)).unwrap().clone();
    let now = play(attach(muzzle)).await;
    assert!(now["played"][0]["refused"].as_str().unwrap().contains("closed") && slot(&now, shut)["closed"] == json!(true), "{now}");
    let now = fine(attach(opener)).await;
    assert_eq!((&slot(&now, shut)["closed"], &now["played"][0]["at"]), (&json!(false), &json!(0)));
    let now = fine(attach(muzzle)).await;
    assert_eq!(slot(&now, shut)["on"]["id"], json!(muzzle));
    // taking the opener off takes the other along, back into the inventory
    let now = fine(json!({"do": "detach", "kind": "weapon", "at": 0, "id": gun, "mod_id": opener})).await;
    assert_eq!(slot(&now, shut)["on"], Value::Null);
    let have = |now: &Value, id: i64| now["sheet"]["mods"].as_array().unwrap().iter().find(|m| m["id"] == json!(id)).map_or(0, |m| m["have"].as_i64().unwrap());
    assert_eq!((have(&now, muzzle), have(&now, opener)), (1, 2));
    // not one of this weapon's
    let strange = *d.mods.keys().find(|m| !d.weapon_mod_slots[&gun].iter().any(|x| x.mods.contains(m))).unwrap();
    fails(attach(strange)).await;

    // legendary: only what fits
    let fitting = d.legendary_options(true, gun);
    let set = |l: Value| json!({"do": "legendary", "kind": "weapon", "at": 0, "id": gun, "legendary": l});
    let now = fine(set(json!(fitting[0].id))).await;
    assert_eq!(now["sheet"]["weapons"][0]["legendary"]["name"], json!(fitting[0].name));
    fails(set(json!(-5))).await;
    assert_eq!(fine(set(Value::Null)).await["sheet"]["weapons"][0]["legendary"], Value::Null);

    // power armor: a piece goes on, another one takes its place
    let frame = *d.frames.iter().min().unwrap();
    let mut pieces: Vec<i64> = d.apparel.values().filter(|p| p.kind == fallout_core::ApparelKind::PowerArmor && !d.frames.contains(&p.id) && p.covers == [fallout_core::Limb::Torso]).map(|p| p.id).collect();
    pieces.sort();
    let (one, two) = (pieces[0], pieces[1]);
    for id in [one, frame, two] {
        fine(json!({"do": "add", "kind": "apparel", "id": id})).await;
    }
    let on = |at: usize, id: i64, frame: usize| json!({"do": "on_frame", "at": at, "id": id, "frame": frame});
    fails(on(0, one, 2)).await;
    fails(on(1, frame, 1)).await;
    fine(on(0, one, 1)).await;
    let now = fine(on(2, two, 1)).await;
    let frames = |now: &Value| now["sheet"]["apparel"].as_array().unwrap().iter().map(|x| x["on_frame"].clone()).collect::<Vec<_>>();
    assert_eq!(frames(&now), [Value::Null, Value::Null, json!(1)]);
    let max = now["sheet"]["apparel"][2]["max"].as_i64().unwrap();
    fine(json!({"do": "piece", "at": 2, "id": two, "by": -2})).await;
    let now = fine(json!({"do": "repair_frame", "at": 1, "id": frame})).await;
    assert_eq!(now["sheet"]["apparel"][2]["health"], json!(max));
    // the frame goes, the pieces stay
    let now = fine(json!({"do": "remove", "kind": "apparel", "at": 1, "id": frame})).await;
    assert_eq!(frames(&now), [Value::Null, Value::Null]);
    fails(json!({"do": "remove", "kind": "apparel", "at": 0, "id": two})).await;
    fails(json!({"do": "add", "kind": "module", "id": -1})).await;

    // stacks and their own things
    let gear = *s.db.load_item_names().await.unwrap().gear.keys().min().unwrap();
    fine(json!({"do": "stack", "kind": "gear", "id": gear, "by": 3})).await;
    let now = fine(json!({"do": "stack", "kind": "gear", "id": gear, "by": -1})).await;
    assert_eq!(now["sheet"]["gear"][0]["have"], json!(2));
    fails(json!({"do": "stack", "kind": "gear", "id": -1, "by": 3})).await;
    fails(json!({"do": "add_misc", "text": "  "})).await;
    fine(json!({"do": "add_misc", "text": "rope x2"})).await;
    fails(json!({"do": "remove_misc", "at": 0, "text": "string"})).await;
    let now = fine(json!({"do": "remove_misc", "at": 0, "text": "rope x2"})).await;
    assert_eq!(now["sheet"]["misc"], json!([]));

    // specific junk: say what it is, and break something down
    s.db.set_specific_junk(&r.party_id, true).await.unwrap();
    for slot in 0..3 {
        s.db.set_junk(&his, slot, 0).await.unwrap();
    }
    s.db.set_junk(&his, 0, 5).await.unwrap();
    let now = fine(json!({"do": "identify", "name": "Steel", "n": 2})).await;
    assert_eq!((&now["sheet"]["generic"], &now["sheet"]["junk"], &now["sheet"]["materials"][0]["name"]), (&json!([3, 0, 0]), &json!([5, 0, 0]), &json!("Steel")));
    fails(json!({"do": "identify", "name": "Steel", "n": 9})).await;
    let now = fine(json!({"do": "guess", "slot": 0})).await;
    assert_eq!((&now["sheet"]["generic"], &now["sheet"]["junk"]), (&json!([0, 0, 0]), &json!([5, 0, 0])));
    fine(json!({"do": "material", "name": "Steel", "by": -999})).await;
    let item = ["desk fan", "hot plate", "typewriter", "toy car", "alarm clock"].into_iter().find(|n| fallout_core::junk::is_junk_item(n)).expect("a junk item");
    let now = fine(json!({"do": "add_misc", "text": item})).await;
    assert!(!now["sheet"]["misc"][0]["ways"].as_array().unwrap().is_empty());
    let now = fine(json!({"do": "break_down", "at": 0, "text": item, "way": 0})).await;
    assert!(now["sheet"]["misc"] == json!([]) && now["played"][0]["notes"][0].is_string(), "{now}");
}

#[tokio::test]
#[ignore]
async fn companions_go_with_their_character() {
    use fallout_db::{NpcDraft, NpcKind, NpcRole, PartyNpc};
    let s = Site::new("companions", None).await;
    let gm = s.first_gm().await;
    let [(a, id), (b, his)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let other = s.player(&gm, &b, "other").await;
    let party = s.db.load_parties().await.unwrap().into_iter().find(|p| p.id != NIL_ID).unwrap().id;
    for (who, c) in [(&a, &id), (&b, &his)] {
        s.ok(&gm, "PUT", &format!("/api/gm/characters/{c}/place"), json!({"player_id": who, "party_id": party})).await;
    }
    sqlx::query("DELETE FROM party_npcs WHERE owner_id IN (?1, ?2)").bind(&id).bind(&his).execute(s.db.pool()).await.unwrap();
    sqlx::query("UPDATE characters SET level = 5 WHERE id = ?1").bind(&id).execute(s.db.pool()).await.unwrap();
    let npc = |name: &str, kind, role, owner: Option<&String>| {
        let mut d = NpcDraft::new(kind);
        (d.name, d.level, d.body, d.mind) = (name.into(), 1, 5, 4);
        d.hit_table = (kind == NpcKind::Creature).then(|| "quadruped".into());
        d.apply_derived();
        PartyNpc { notes: "a synth".into(), ..PartyNpc::new(&party, d, None, role, owner.cloned()) }
    };
    let dog = npc("Rex", NpcKind::Creature, NpcRole::Companion, Some(&id));
    let ally = npc("Preston", NpcKind::Character, NpcRole::Ally, Some(&id));
    let theirs = npc("Codsworth", NpcKind::Character, NpcRole::Companion, Some(&his));
    let boss = npc("Kellogg", NpcKind::Character, NpcRole::Npc, None);
    for n in [&dog, &ally, &theirs, &boss] {
        s.db.save_party_npc(n).await.unwrap();
    }

    // only their own, without the GM's notes
    let sheet = format!("/api/characters/{id}/sheet");
    let now = s.ok(&owner, "GET", &sheet, Value::Null).await;
    let names: Vec<&str> = now["companions"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"Rex") && names.contains(&"Preston"));
    assert!(!now["companions"].to_string().contains("synth"));
    assert_eq!(now["vehicles"], json!([]));

    let play = |who: Browser, path: String, once: &'static str, changes: Value| {
        let s = &s;
        async move { s.ok(&who, "POST", &path, json!({"once": once, "changes": changes})).await }
    };
    let rex = |v: &Value| v["companions"].as_array().unwrap().iter().find(|c| c["name"] == "Rex").unwrap().clone();
    let max = dog.max_health();
    let hurt = json!([{"do": "companion_health", "id": dog.id, "by": -2}, {"do": "companion_luck", "id": dog.id, "by": 1},
        {"do": "companion_injury", "id": dog.id, "place": "Head", "by": 1}]);
    // sent again it counts once
    for _ in 0..2 {
        let now = play(owner.clone(), sheet.clone(), "one", hurt.clone()).await;
        assert!(now["problem"].is_null(), "{now}");
        let r = rex(&now);
        assert_eq!((r["health"].as_i64(), r["luck"].as_i64(), &r["injuries"]), (Some(max - 2), Some(dog.luck_points + 1), &json!(["Head"])));
        assert_eq!(r["level_to"], 5);
    }
    // the page hears of it by the revision
    let rev = s.ok(&owner, "GET", &sheet, Value::Null).await["rev"].as_str().unwrap().to_string();
    assert!(s.ok(&owner, "GET", &format!("{sheet}?rev={rev}"), Value::Null).await.is_null());
    let healed = play(owner.clone(), sheet.clone(), "two", json!([{"do": "companion_injury", "id": dog.id, "place": "Head", "by": -1}, {"do": "companion_health", "id": dog.id, "by": 50}])).await;
    assert_eq!((rex(&healed)["health"].as_i64(), &rex(&healed)["injuries"]), (Some(max), &json!([])));
    // a dog has no arms (8.8.1)
    assert_eq!(rex(&healed)["places"], json!(["Head", "Torso", "Left Front Leg", "Right Front Leg", "Left Hind Leg", "Right Hind Leg"]));
    let odd = play(owner.clone(), sheet.clone(), "arm", json!([{"do": "companion_injury", "id": dog.id, "place": "Left Arm", "by": 1}])).await;
    assert_eq!(rex(&odd)["injuries"], json!([]));
    assert_ne!(healed["rev"], rev.as_str());

    // up to its owner's level, and what that brings
    let up = play(owner.clone(), sheet.clone(), "three", json!([{"do": "companion_level", "id": dog.id}, {"do": "companion_level", "id": dog.id}])).await;
    let r = rex(&up);
    assert_eq!((r["max_health"].as_i64(), r["attribute_points"].as_i64(), r["perk_points"].as_i64()), (Some(max + 4), Some(2), Some(1)));
    let perk = r["perks"][0]["name"].clone();
    let spend = json!([{"do": "companion_attribute", "id": dog.id, "at": 1}, {"do": "companion_attribute", "id": dog.id, "at": 1}, {"do": "companion_attribute", "id": dog.id, "at": 1},
        {"do": "companion_perk", "id": dog.id, "name": perk}, {"do": "companion_perk", "id": dog.id, "name": perk}]);
    let spent = play(owner.clone(), sheet.clone(), "four", spend).await;
    let refused: Vec<bool> = spent["played"].as_array().unwrap().iter().map(|p| p["refused"].is_string()).collect();
    assert_eq!(refused, [false, false, true, false, true]);
    assert_eq!((rex(&spent)["attributes"][1]["value"].as_i64(), rex(&spent)["perks"].clone()), (Some(6), json!([])));
    let kept = s.db.party_npc(&dog.id).await.unwrap();
    assert_eq!((kept.notes.as_str(), kept.companion_perks.len()), ("a synth", 1));

    // an ally doesn't level; nobody else's can be touched, whoever asks
    let no = play(owner.clone(), sheet.clone(), "five", json!([{"do": "companion_level", "id": ally.id}])).await;
    assert!(no["played"][0]["refused"].is_string());
    for n in [&theirs.id, &boss.id, &"none".to_string()] {
        let no = play(owner.clone(), sheet.clone(), "", json!([{"do": "companion_health", "id": n, "by": -1}])).await;
        assert!(no["problem"].as_str().unwrap().contains("isn't with them"), "{no}");
    }
    assert_eq!(s.db.party_npc(&theirs.id).await.unwrap(), theirs);
    assert_eq!(s.ask(&other, "POST", &sheet, json!({"changes": [{"do": "companion_health", "id": dog.id, "by": -1}]})).await.0, 404);
}

#[tokio::test]
#[ignore]
async fn the_gm_runs_a_party() {
    let s = Site::new("party", None).await;
    let gm = s.first_gm().await;
    let [(a, one), (b, two)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let party = fallout_db::new_id();
    s.db.put_party(&party, "The Table", &[], false, false).await.unwrap();
    for (who, c) in [(&a, &one), (&b, &two)] {
        s.ok(&gm, "PUT", &format!("/api/gm/characters/{c}/place"), json!({"player_id": who, "party_id": party})).await;
        sqlx::query("UPDATE characters SET xp = 100, caps = 10, rad_points = 0 WHERE id = ?1").bind(c).execute(s.db.pool()).await.unwrap();
        sqlx::query("DELETE FROM character_perks WHERE character_id = ?1 AND perk_id = ?2").bind(c).bind(fallout_core::ids::perk::INSPIRATIONAL).execute(s.db.pool()).await.unwrap();
    }
    // somebody of another party
    let stranger = s.db.list_characters().await.unwrap().into_iter().find(|c| c.party_id != party).unwrap().id;
    let caps = |id: String| {
        let db = s.db.clone();
        async move { db.load_character(&id).await.unwrap().caps }
    };
    let strangers = caps(stranger.clone()).await;
    let path = format!("/api/gm/parties/{party}");
    let play = |once: &'static str, changes: Value| s.ok(&gm, "POST", &path, json!({"once": once, "changes": changes}));
    // (futures in a closure borrow it: one at a time)
    let of = |t: &Value, id: &str| t["members"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap().clone();

    let now = s.ok(&gm, "GET", &path, Value::Null).await;
    assert_eq!((now["name"].as_str(), now["ap"].as_i64(), now["max_ap"].as_i64(), now["members"].as_array().unwrap().len()), (Some("The Table"), Some(0), Some(6), 2));
    let rev = now["rev"].as_str().unwrap();
    assert_eq!(s.ok(&gm, "GET", &format!("{path}?rev={rev}"), Value::Null).await, Value::Null);

    // xp and caps for both; sent again, it's the same one
    let hand_out = json!([{"who": [one, two], "do": "xp", "by": 50}, {"who": [one, two], "do": "caps", "by": 25}]);
    for _ in 0..2 {
        let t = play("x", hand_out.clone()).await;
        for id in [&one, &two] {
            let m = of(&t, id);
            assert_eq!((m["xp"].as_i64(), m["caps"].as_i64()), (Some(150), Some(35)));
        }
    }
    // it's in the character's history, by the gm
    let versions = s.ok(&owner, "GET", &format!("/api/characters/{one}/revisions"), Value::Null).await;
    assert!(versions[0]["author"].as_str().unwrap().contains("overseer"), "{versions}");
    // hurt and healed, not past what they have
    let t = play("h", json!([{"who": [one], "do": "health", "by": -9999}])).await;
    assert_eq!(of(&t, &one)["health"], 0);
    let t = play("h2", json!([{"who": [one], "do": "health", "by": 9999}])).await;
    assert_eq!(of(&t, &one)["health"], of(&t, &one)["max_health"]);
    // a thing
    let t = play("t", json!([{"who": [two], "do": "add_misc", "text": "a holotape"}])).await;
    assert!(of(&t, &two)["things"].to_string().contains("a holotape"));
    assert!(!of(&t, &one)["things"].to_string().contains("a holotape"));

    // a stranger, and somebody who's gone, don't hold up the others
    let t = play("s", json!([{"who": [stranger, "none", one], "do": "caps", "by": 5}])).await;
    assert_eq!(of(&t, &one)["caps"], 40);
    let why = t["played"][0]["refused"].as_str().unwrap();
    assert!(why.contains("isn't playing in this party") && why.contains("gone"), "{why}");
    assert_eq!(caps(stranger).await, strangers);

    // action points: six at most, seven when somebody's inspirational
    let t = play("a", json!([{"do": "ap", "by": 9}, {"do": "gm_ap", "by": 3}])).await;
    assert_eq!((t["ap"].as_i64(), t["gm_ap"].as_i64()), (Some(6), Some(3)));
    sqlx::query("INSERT INTO character_perks (character_id, perk_id, rank) VALUES (?1, ?2, 1)").bind(&one).bind(fallout_core::ids::perk::INSPIRATIONAL).execute(s.db.pool()).await.unwrap();
    let t = play("a2", json!([{"do": "ap", "by": 9}, {"do": "gm_ap", "by": -9}])).await;
    assert_eq!((t["ap"].as_i64(), t["max_ap"].as_i64(), t["gm_ap"].as_i64()), (Some(7), Some(7), Some(0)));
    // the player sees theirs, and not the gm's
    let sheet = s.ok(&owner, "GET", &format!("/api/characters/{one}/sheet"), Value::Null).await;
    assert_eq!(sheet["ap"], json!([7, 7]));
    assert!(sheet.get("gm_ap").is_none());

    // too much, and nonsense
    let many: Vec<Value> = (0..51).map(|_| json!({"do": "ap", "by": 1})).collect();
    assert_eq!(s.ask(&gm, "POST", &path, json!({"changes": many})).await.0, 400);
    assert_eq!(s.ask(&gm, "POST", &path, json!({"changes": [{"do": "caps", "by": 1}]})).await.0, 422);
}

#[tokio::test]
#[ignore]
async fn the_gm_runs_a_fight() {
    use fallout_db::{CodexNpc, NpcAttack, NpcDraft, NpcKind, NpcRole, PartyNpc};
    let s = Site::new("fight", None).await;
    let gm = s.first_gm().await;
    let [(a, one), (b, two)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let party = fallout_db::new_id();
    s.db.put_party(&party, "The Table", &[], false, false).await.unwrap();
    for (who, c) in [(&a, &one), (&b, &two)] {
        s.ok(&gm, "PUT", &format!("/api/gm/characters/{c}/place"), json!({"player_id": who, "party_id": party})).await;
        let clean = fallout_db::INJURY_COLUMNS.map(|i| format!("{i} = 0")).join(", ");
        sqlx::query(&format!("UPDATE characters SET rad_points = 0, current_health = 1, {clean} WHERE id = ?1")).bind(c).execute(s.db.pool()).await.unwrap();
    }
    sqlx::query("DELETE FROM party_npcs WHERE owner_id IN (?1, ?2)").bind(&one).bind(&two).execute(s.db.pool()).await.unwrap();
    let mut d = NpcDraft::new(NpcKind::Creature);
    (d.name, d.body, d.mind, d.level) = ("Rex".into(), 5, 4, 1);
    d.apply_derived();
    let dog = PartyNpc::new(&party, d.clone(), None, NpcRole::Companion, Some(one.clone()));
    let boss = PartyNpc::new(&party, NpcDraft { name: "Kellogg".into(), ..d }, None, NpcRole::Npc, None);
    s.db.save_party_npc(&dog).await.unwrap();
    s.db.save_party_npc(&boss).await.unwrap();
    // the codex, as the GM's app sends it
    let mut rat = NpcDraft::new(NpcKind::Creature);
    (rat.name, rat.health, rat.initiative, rat.phys_dr, rat.xp, rat.defense) = ("Mole Rat".into(), Some(8), Some(1), Some(1), Some(10), Some(2));
    rat.hit_table = Some("quadruped".into());
    rat.attacks = vec![NpcAttack { name: "Bite".into(), tn: Some(20), damage: 4, dtype: "Ph".into(), ..Default::default() }];
    let codex = serde_json::to_string(&[CodexNpc { kind: NpcKind::Creature, id: "7".into(), book: "Core".into(), book_id: 1, draft: rat }]).unwrap();
    sqlx::query("INSERT INTO codex (id, rev, npcs) VALUES (1, 'x', ?1)").bind(&codex).execute(&s.app.accounts).await.unwrap();
    assert_eq!(s.ok(&gm, "GET", "/api/gm/codex", Value::Null).await[0]["name"], "Mole Rat");

    let fights = format!("/api/gm/parties/{party}/fights");
    let id = s.ok(&gm, "POST", &fights, json!({"name": "Ambush"})).await["id"].as_str().unwrap().to_string();
    let path = format!("/api/gm/fights/{id}");
    let play = |changes: Value| {
        let (s, gm, path) = (&s, &gm, &path);
        async move {
            let now = s.ok(gm, "POST", path, json!({"changes": changes})).await;
            assert!(now["problem"].is_null(), "{changes}: {now}");
            now
        }
    };
    let named = |t: &Value, n: &str| t["who"].as_array().unwrap().iter().find(|c| c["name"] == n).unwrap_or_else(|| panic!("{n}: {t}")).clone();
    let of = |t: &Value, c: &str| t["who"].as_array().unwrap().iter().find(|x| x["character"] == c).unwrap().clone();
    let refused = |t: &Value| t["played"][0]["refused"].is_string();
    let id_of = |v: &Value| v["id"].as_str().unwrap().to_string();

    // everybody comes in: the dog with its owner, the rats as a group and one alone
    let t = s.ok(&gm, "GET", &path, Value::Null).await;
    assert_eq!((t["characters"].as_array().unwrap().len(), t["npcs"].as_array().unwrap().len(), t["state"].as_str()), (2, 2, Some("not started")));
    let t = play(json!([{"do": "add_characters", "who": [one, two], "followers": true}, {"do": "add_characters", "who": [one], "followers": true},
        {"do": "add_npc", "kind": "creature", "id": "7", "count": 2, "grouped": true}, {"do": "add_npc", "kind": "creature", "id": "7", "count": 1, "grouped": false}])).await;
    let (ann, bob) = (of(&t, &one), of(&t, &two));
    assert_eq!((t["who"].as_array().unwrap().len(), t["characters"].as_array().unwrap().len(), t["npcs"].as_array().unwrap().len()), (6, 0, 1));
    assert_eq!((named(&t, "Rex")["with"].clone(), named(&t, "Mole Rat 2")["with"].clone()), (ann["id"].clone(), named(&t, "Mole Rat 1")["id"].clone()));
    assert!(t["budget"].as_str().unwrap().starts_with("30 XP"));
    let (rat, alone) = (id_of(&named(&t, "Mole Rat 1")), id_of(&named(&t, "Mole Rat 3")));
    assert!(refused(&play(json!([{"do": "add_npc", "kind": "creature", "id": "8", "count": 1, "grouped": false}])).await));

    // zones, and the first turn to whoever began it
    let t = play(json!([{"do": "add_zone", "name": "the bank"}, {"do": "add_zone", "name": ""}])).await;
    let (bank, ford) = (t["zones"][0][0].clone(), t["zones"][1][0].clone());
    let t = play(json!([{"do": "zone", "id": rat, "zone": bank}, {"do": "zone", "id": ann["id"], "zone": ford}, {"do": "apart", "a": ford, "b": bank, "zones": 3},
        {"do": "start", "first": alone}])).await;
    // (followers and the rest of a group come along)
    assert_eq!((&named(&t, "Mole Rat 2")["zone"], &named(&t, "Rex")["zone"], &t["apart"][0][2]), (&bank, &ford, &json!(3)));
    assert_eq!((t["round"].as_i64(), t["turn"]["name"].as_str()), (Some(0), Some("Mole Rat 3")));
    let next = |t: &Value| json!([{"do": "next", "round": t["round"], "current": t["turn"]["id"]}]);
    let first = next(&t);
    let t = play(first.clone()).await;
    assert_eq!(t["round"], 1);
    let up = t["turn"]["id"].clone();
    assert!([&ann["id"], &bob["id"]].contains(&&up), "{t}");
    // another device that hadn't seen it yet doesn't skip anybody
    assert_eq!(play(first).await["turn"]["id"], up);
    // on somebody's turn there's what they can attack with, and how hard it is
    let mut t = t;
    while t["turn"]["id"] != rat.as_str() {
        t = play(next(&t)).await;
    }
    assert_eq!((t["turn"]["group"][0].as_i64(), t["turn"]["actors"].as_array().unwrap().len()), (Some(2), 1));
    let bite = &t["turn"]["actors"][0]["weapons"][0];
    assert_eq!((bite["name"].as_str(), bite["target"].as_i64(), bite["at"].as_array().unwrap().len()), (Some("Bite"), Some(20), 5));

    // rolls
    let swing = json!({"do": "hit", "who": rat, "at": 0, "weapon": "Bite", "target": ann["id"], "dice": 2, "more": 0, "critical": null, "ammo": true});
    let t = play(json!([swing])).await;
    assert_eq!(t["played"][0]["roll"]["dice"].as_array().unwrap().len(), 2);
    let t = play(json!([{"do": "damage", "who": rat, "at": 0, "weapon": "Bite", "target": ann["id"], "extra": 9, "more": 1, "ammo": true, "paid": 0}])).await;
    let roll = &t["played"][0]["roll"];
    assert_eq!((roll["dice"].as_array().unwrap().len(), roll["damage"][1].as_i64()), (5, Some(0)));
    assert!(ann["places"].as_array().unwrap().contains(&roll["place"]), "{roll}");
    assert!(refused(&play(json!([{"do": "damage", "who": rat, "at": 0, "weapon": "Claw", "target": null, "extra": 0, "more": 0, "ammo": true, "paid": 0}])).await));

    // a rat is hit: resistance counts, 5 or more hurts it, and at 0 it's defeated. Sent again it's the same hit
    let hit = json!({"once": "hit", "changes": [{"do": "strike", "target": rat, "amount": 6, "kind": 0, "piercing": 0, "place": "Head"}]});
    for _ in 0..2 {
        let t = s.ok(&gm, "POST", &path, hit.clone()).await;
        let r = named(&t, "Mole Rat 1");
        assert_eq!((r["health"].as_i64(), r["injuries"][0]["place"].as_str(), r["out"].as_bool()), (Some(3), Some("Head"), Some(false)), "{t}");
        assert!(t["played"][0]["struck"].as_str().unwrap().contains("DR 1"));
    }
    let t = play(json!([{"do": "health", "id": rat, "by": -99}, {"do": "injury", "id": rat, "place": "Head", "by": -1}])).await;
    let r = named(&t, "Mole Rat 1");
    assert_eq!((r["health"].as_i64(), r["out"].as_bool(), &r["injuries"]), (Some(0), Some(true), &json!([])));
    assert!(refused(&play(json!([{"do": "injury", "id": rat, "place": "Left Arm", "by": 1}])).await));
    assert!(refused(&play(json!([{"do": "strike", "target": rat, "amount": 1, "kind": 0, "piercing": 0, "place": "Left Arm"}])).await));

    play(json!([{"do": "health", "id": ann["id"], "by": 999}, {"do": "health", "id": bob["id"], "by": 999}])).await;
    // a character goes down: it's on their sheet, in their history, and they're dying
    let t = play(json!([{"do": "strike", "target": ann["id"], "amount": 500, "kind": 0, "piercing": 0, "place": "Torso"}])).await;
    let now = of(&t, &one);
    assert_eq!((now["health"].as_i64(), now["dying"].as_bool()), (Some(0), Some(true)), "{t}");
    assert!(!now["injuries"].as_array().unwrap().is_empty());
    let sheet = s.ok(&owner, "GET", &format!("/api/characters/{one}/sheet"), Value::Null).await;
    assert_eq!(sheet["sheet"]["health"], 0);
    let versions = s.ok(&owner, "GET", &format!("/api/characters/{one}/revisions"), Value::Null).await;
    assert!(versions[0]["author"].as_str().unwrap().contains("overseer"), "{versions}");
    let t = play(json!([{"do": "health", "id": ann["id"], "by": 3}, {"do": "health", "id": bob["id"], "by": -1}])).await;
    assert_eq!((of(&t, &one)["dying"].as_bool(), of(&t, &two)["health"].as_i64()), (Some(false), Some(bob["max_health"].as_i64().unwrap() - 1)));
    // radiation is rads (unless they're immune)
    let t = play(json!([{"do": "strike", "target": bob["id"], "amount": 40, "kind": 2, "piercing": 0, "place": "Torso"}])).await;
    assert!(t["played"][0]["struck"].as_str().unwrap().contains("as rads"), "{t}");
    // the dog's stay with the dog
    play(json!([{"do": "health", "id": id_of(&named(&t, "Rex")), "by": -1}, {"do": "luck", "id": id_of(&named(&t, "Rex")), "by": 2}])).await;
    let kept = s.db.party_npc(&dog.id).await.unwrap();
    assert_eq!((kept.current_health, kept.luck_points), (dog.current_health - 1, dog.luck_points + 2));

    // the group's leader leaves: the other goes on in its place
    let t = play(json!([{"do": "remove", "id": rat}])).await;
    assert_eq!((t["turn"]["name"].as_str(), &named(&t, "Mole Rat 2")["with"]), (Some("Mole Rat 2"), &Value::Null));
    // whose turn it is leaves: the next one's
    let now = t["turn"]["id"].clone();
    let t = play(json!([{"do": "remove", "id": now}])).await;
    assert!(t["turn"]["id"].is_string() && t["turn"]["id"] != now, "{t}");
    // variable initiative for somebody who joins
    let t = play(json!([{"do": "variable", "on": true, "advantage": "party"}, {"do": "add_party_npc", "id": boss.id}])).await;
    assert!(named(&t, "Kellogg")["roll"].is_i64());

    // by pairs
    let t = play(json!([{"do": "pairs", "on": true}, {"do": "range", "a": ann["id"], "b": bob["id"], "band": 2}])).await;
    assert_eq!((t["ranges"].as_array().unwrap().len(), t["ranges"][0][2].as_i64()), (1, Some(2)));
    // notes don't overwrite others
    play(json!([{"do": "notes", "was": "", "text": "by the river"}])).await;
    assert!(refused(&play(json!([{"do": "notes", "was": "", "text": "at the ford"}])).await));

    let t = play(json!([{"do": "end"}])).await;
    assert_eq!((t["ended"].as_bool(), &t["turn"]), (Some(true), &Value::Null));
    let list = s.ok(&gm, "GET", &fights, Value::Null).await;
    assert_eq!((list[0]["name"].as_str(), list[0]["state"].as_str()), (Some("Ambush"), Some("ended")));
    let rev = t["rev"].as_str().unwrap();
    assert!(s.ok(&gm, "GET", &format!("{path}?rev={rev}"), Value::Null).await.is_null());
    s.ok(&gm, "DELETE", &path, Value::Null).await;
    assert_eq!(s.ask(&gm, "GET", &path, Value::Null).await.0, 404);
    assert_eq!(s.ok(&gm, "GET", &fights, Value::Null).await, json!([]));
    // no player hears of any of it
    let sheet = s.ok(&owner, "GET", &format!("/api/characters/{one}/sheet"), Value::Null).await.to_string();
    assert!(!sheet.contains("Kellogg") && !sheet.contains("Mole Rat"));
}

/// A party of two who have nothing wrong with them.
async fn a_table(s: &Site, gm: &Browser) -> (String, String, String) {
    let [(a, one), (b, two)] = s.two_players().await;
    let party = fallout_db::new_id();
    s.db.put_party(&party, "The Table", &[], false, false).await.unwrap();
    for (who, c) in [(&a, &one), (&b, &two)] {
        s.ok(gm, "PUT", &format!("/api/gm/characters/{c}/place"), json!({"player_id": who, "party_id": party})).await;
        sqlx::query("UPDATE characters SET caps = 50 WHERE id = ?1").bind(c).execute(s.db.pool()).await.unwrap();
    }
    (party, one, two)
}

#[tokio::test]
#[ignore]
async fn the_gm_runs_a_settlement() {
    let s = Site::new("town", None).await;
    let gm = s.first_gm().await;
    let (party, one, two) = a_table(&s, &gm).await;
    let places = format!("/api/gm/parties/{party}/places");
    let list = s.ok(&gm, "GET", &places, Value::Null).await;
    assert_eq!((list["settlements"].clone(), list["ruins"].as_array().unwrap().len()), (json!([]), 4));
    let id = s.ok(&gm, "POST", &format!("/api/gm/parties/{party}/settlements"), json!({"name": " Drumlin ", "start": 1})).await["id"].as_str().unwrap().to_string();
    let path = format!("/api/gm/settlements/{id}");
    let play = |changes: Value| {
        let (s, gm, path) = (&s, &gm, &path);
        async move {
            let now = s.ok(gm, "POST", path, json!({"changes": changes})).await;
            assert!(now["problem"].is_null(), "{changes}: {now}");
            now
        }
    };
    let refused = |t: &Value| t["played"][0]["refused"].is_string();
    let have = |t: &Value, name: &str| t["stock"].as_array().unwrap().iter().filter(|x| x["name"].as_str().unwrap().to_lowercase().contains(name)).map(|x| x["quantity"].as_i64().unwrap()).sum::<i64>();
    let number = |t: &Value, name: &str| t["numbers"].as_array().unwrap().iter().find(|n| n[0] == name).unwrap()[1].as_i64().unwrap();

    // the old farmstead, with people, and work for them
    let t = play(json!([{"do": "number", "what": "people", "by": 6}, {"do": "settlers", "action": "scavenge", "by": 2}, {"do": "settlers", "action": "guard", "by": 1}, {"do": "settlers", "action": "guard", "by": -5},
        {"do": "materials", "slot": 0, "by": 30}, {"do": "leader", "name": "", "who": one}])).await;
    assert_eq!((t["name"].as_str(), number(&t, "people"), t["busy"].as_i64(), have(&t, "common")), (Some("Drumlin"), 6, Some(2), 30));
    assert!(!t["leader"].as_str().unwrap().is_empty());
    assert!(refused(&play(json!([{"do": "number", "what": "luck", "by": 6}])).await));
    // something to build
    let plan = s.ok(&gm, "GET", &format!("{path}/plan?object=guard_post&count=2"), Value::Null).await;
    assert_eq!(plan["short"], false, "{plan}");
    let t = play(json!([{"do": "build", "object": "guard_post", "label": "the gate", "count": 2, "half": true}])).await;
    assert_eq!(t["sites"][0]["name"], "Guard post x2");
    let left = have(&t, "common");
    assert!(left < 30);
    let t = play(json!([{"do": "does", "who": one, "action": null, "project": 0}, {"do": "builders", "at": 0, "object": "guard_post", "by": 3}, {"do": "does", "who": two, "action": "hunt", "project": null}])).await;
    assert!(t["sites"][0]["who"].as_array().unwrap().len() == 1 && t["characters"].as_array().unwrap().iter().any(|c| c["does"] == "hunt and gather"));
    assert!(refused(&play(json!([{"do": "builders", "at": 0, "object": "crop", "by": 3}])).await));
    assert!(refused(&play(json!([{"do": "does", "who": two, "action": "caravan", "project": null}])).await));

    // the day ends once, also when two devices say so, or the answer got lost
    let end = json!({"once": "end", "changes": [{"do": "end_day", "day": 1}]});
    s.ok(&gm, "POST", &path, end.clone()).await;
    let t = s.ok(&gm, "POST", &path, end).await;
    assert_eq!((t["day"].as_i64(), t["log"].as_array().unwrap().len()), (Some(2), 1));
    let t = play(json!([{"do": "end_day", "day": 1}])).await;
    assert_eq!(t["day"], 2);
    assert!(have(&t, "common") >= left);

    // a character takes some of it, and puts it back: it's in their history
    // (however little they scavenged)
    assert_eq!(t["day"], 2);
    let t = play(json!([{"do": "materials", "slot": 0, "by": 10}])).await;
    let key = t["stock"].as_array().unwrap().iter().find(|x| x["name"] == "Common materials").unwrap()["key"].clone();
    let before = have(&t, "common");
    let t = play(json!([{"do": "take", "who": one, "key": key, "n": 4}])).await;
    assert!(t["played"][0]["refused"].is_null(), "{t}");
    assert_eq!(have(&t, "common"), before - 4);
    let bag = s.ok(&gm, "GET", &format!("{path}/bag/{one}"), Value::Null).await;
    assert!(bag.as_array().unwrap().iter().any(|x| x["key"] == key));
    let versions = s.ok(&gm, "GET", &format!("/api/characters/{one}/revisions"), Value::Null).await;
    assert!(versions[0]["author"].as_str().unwrap().contains("overseer"));
    let t = play(json!([{"do": "put", "who": one, "key": key, "n": 1}])).await;
    assert_eq!(have(&t, "common"), before - 3);
    assert!(refused(&play(json!([{"do": "take", "who": one, "key": key, "n": 999}])).await));

    // trade, and caps for a character
    let t = play(json!([{"do": "number", "what": "income", "by": 999}, {"do": "number", "what": "income", "by": -989}])).await;
    let income = number(&t, "income");
    let t = play(json!([{"do": "trade", "food": 0, "water": 0, "for_food": 2, "for_water": 1, "away": null}])).await;
    assert_eq!(number(&t, "income"), income - 3);
    assert!(t["kept"][0].as_i64().unwrap() > 0);
    assert!(refused(&play(json!([{"do": "trade", "food": 0, "water": 0, "for_food": 999, "for_water": 0, "away": null}])).await));
    let t = play(json!([{"do": "ask_cash", "who": one, "dice": 2}])).await;
    assert_eq!(t["played"][0]["roll"]["dice"].as_array().unwrap().len(), 2);
    let t = play(json!([{"do": "cash", "who": one, "income": 2}])).await;
    assert_eq!(number(&t, "income"), income - 5);
    assert!(s.db.load_character(&one).await.unwrap().caps >= 50 + 6);
    let t = play(json!([{"do": "standing", "good": 3, "bad": 0}])).await;
    assert_eq!((t["played"][0]["roll"]["dice"].as_array().unwrap().len(), t["reputation"].as_i64()), (5, Some(3)));

    // what's there, who lives there, and what players see of it
    let store = t["built"].as_array().unwrap()[0].clone();
    play(json!([{"do": "working", "at": store["at"], "object": store["object"], "on": false}, {"do": "resident", "at": null, "was": "", "name": "Trudy", "about": "runs the diner"},
        {"do": "about", "was": t["about"], "text": "By the river."}, {"do": "notes", "was": t["notes"], "text": "a spy"}])).await;
    assert!(refused(&play(json!([{"do": "notes", "was": "", "text": "no spy"}])).await));
    let seen = s.ok(&gm, "GET", &format!("/api/characters/{one}/sheet"), Value::Null).await["settlements"].clone();
    assert_eq!((seen[0]["about"].as_str(), seen[0]["residents"][0][0].as_str()), (Some("By the river."), Some("Trudy")));
    assert!(!seen.to_string().contains("a spy"));
    play(json!([{"do": "visible", "on": false}])).await;
    assert_eq!(s.ok(&gm, "GET", &format!("/api/characters/{one}/sheet"), Value::Null).await["settlements"], json!([]));
    // it isn't a store to trade with
    assert_eq!(s.ask(&gm, "GET", &format!("/api/characters/{one}/stores/{id}"), Value::Null).await.0, 404);

    // an attack: a fight with everybody
    let t = play(json!([{"do": "attack"}])).await;
    let fight = s.ok(&gm, "GET", &format!("/api/gm/fights/{}", t["played"][0]["fight"].as_str().unwrap()), Value::Null).await;
    assert!(fight["name"] == "attack on Drumlin" && fight["who"].as_array().unwrap().len() >= 2);

    let rev = t["rev"].as_str().unwrap();
    assert!(s.ok(&gm, "GET", &format!("{path}?rev={rev}"), Value::Null).await.is_null());
    s.ok(&gm, "DELETE", &path, Value::Null).await;
    assert_eq!(s.ask(&gm, "GET", &path, Value::Null).await.0, 404);
    assert_eq!(s.ok(&gm, "GET", &places, Value::Null).await["settlements"], json!([]));
}

#[tokio::test]
#[ignore]
async fn the_gm_runs_a_faction() {
    let s = Site::new("faction", None).await;
    let gm = s.first_gm().await;
    let (party, one, two) = a_table(&s, &gm).await;
    let make = format!("/api/gm/parties/{party}/factions");
    let known = json!({"key": "brotherhood", "name": "", "place": false});
    let id = s.ok(&gm, "POST", &make, known.clone()).await["id"].as_str().unwrap().to_string();
    assert_eq!(s.ask(&gm, "POST", &make, known).await.0, 400);
    assert_eq!(s.ask(&gm, "POST", &make, json!({"key": "", "name": " ", "place": false})).await.0, 400);
    let places = s.ok(&gm, "GET", &format!("/api/gm/parties/{party}/places"), Value::Null).await;
    assert!(places["factions"].as_array().unwrap().len() == 1 && !places["known"].as_array().unwrap().iter().any(|k| k["key"] == "brotherhood"));
    let path = format!("/api/gm/factions/{id}");
    let play = |changes: Value| {
        let (s, gm, path) = (&s, &gm, &path);
        async move {
            let now = s.ok(gm, "POST", path, json!({"changes": changes})).await;
            assert!(now["problem"].is_null(), "{changes}: {now}");
            now
        }
    };
    let refused = |t: &Value| t["played"][0]["refused"].is_string();

    // ranks: the party's, and one's own
    let t = play(json!([{"do": "rank", "who": null, "to": 3}, {"do": "own", "who": one, "on": true}, {"do": "rank", "who": one, "to": 1}])).await;
    assert_eq!((t["sides"][0]["rank"].as_i64(), t["sides"][1]["rank"].as_i64(), t["log"].as_array().unwrap().len()), (Some(3), Some(1), 2));
    assert!(refused(&play(json!([{"do": "rank", "who": "somebody", "to": 5}])).await));
    // nothing done, nothing to roll
    assert!(refused(&play(json!([{"do": "test", "who": null, "harder": 0}])).await));
    let t = play(json!([{"do": "deed", "good": true, "what": t["good"][0], "who": null}, {"do": "deed", "good": true, "what": "paid them", "who": two}, {"do": "deed", "good": false, "what": "stole", "who": one}])).await;
    assert_eq!((t["deeds"].as_array().unwrap().len(), t["sides"][0]["can_roll"].as_bool()), (3, Some(true)));
    // (what one with their own rank did counts for them only)
    assert!(t["sides"][0]["test"].as_str().unwrap().starts_with("2d20") && t["sides"][1]["test"].as_str().unwrap().starts_with("1d20"), "{t}");
    let t = play(json!([{"do": "test", "who": null, "harder": 1}])).await;
    let roll = &t["played"][0]["roll"];
    assert_eq!((roll["dice"].as_array().unwrap().len(), t["sides"][0]["rank"].as_i64()), (2, Some(3)));
    let t = play(json!([{"do": "settle", "who": null, "to": 4}, {"do": "undo", "at": 2, "what": "stole"}])).await;
    assert_eq!((t["sides"][0]["rank"].as_i64(), t["deeds"].as_array().unwrap().len()), (Some(4), 2));
    assert!(refused(&play(json!([{"do": "undo", "at": 2, "what": "stole"}])).await));

    // help at a cost, paid with a rank; and turning them down
    let t = play(json!([{"do": "ask", "who": one, "supplies": false, "offers": false, "by_rank": true, "dice": 3}, {"do": "at_cost", "who": one}])).await;
    assert_eq!((t["played"][0]["roll"]["dice"].as_array().unwrap().len(), t["sides"][1]["owes"].as_bool()), (3, Some(true)));
    let t = play(json!([{"do": "pay", "who": one}, {"do": "refuse", "who": two}, {"do": "clear"}])).await;
    assert_eq!((t["sides"][1]["rank"].as_i64(), t["sides"][1]["owes"].as_bool(), t["sides"][0]["rank"].as_i64(), t["deeds"].clone()), (Some(0), Some(false), Some(3), json!([])));
    assert!(refused(&play(json!([{"do": "pay", "who": one}])).await));

    // a character sees their own rank and the party's, and nothing else
    play(json!([{"do": "notes", "was": "", "text": "a spy"}])).await;
    let of = |c: &str| format!("/api/characters/{c}/sheet");
    let seen = s.ok(&gm, "GET", &of(&one), Value::Null).await["factions"].clone();
    assert_eq!((seen[0]["party"]["rank"].as_i64(), seen[0]["own"]["rank"].as_i64()), (Some(3), Some(0)));
    assert!(!seen.to_string().contains("a spy") && s.ok(&gm, "GET", &of(&two), Value::Null).await["factions"][0]["own"].is_null());

    s.ok(&gm, "DELETE", &path, Value::Null).await;
    assert_eq!(s.ask(&gm, "GET", &path, Value::Null).await.0, 404);
}

/// What the GM's app sends for their pages, from the same database.
async fn gm_things(s: &Site) {
    let tables = serde_json::to_string(&s.db.gm_tables().await.unwrap()).unwrap();
    sqlx::query("INSERT INTO gm_tables (id, rev, tables) VALUES (1, 'x', ?1)").bind(&tables).execute(&s.app.accounts).await.unwrap();
    let codex = serde_json::to_string(&s.db.codex().await.unwrap()).unwrap();
    sqlx::query("INSERT INTO codex (id, rev, npcs) VALUES (1, 'x', ?1)").bind(&codex).execute(&s.app.accounts).await.unwrap();
}

#[tokio::test]
#[ignore]
async fn the_gm_rolls_on_the_tables() {
    let s = Site::new("rolls", None).await;
    let gm = s.first_gm().await;
    let (party, one, _) = a_table(&s, &gm).await;
    // before the GM's app sent anything: the books' loot is there
    let t = s.ok(&gm, "GET", "/api/gm/tables", Value::Null).await;
    assert!(!t["loot"].as_array().unwrap().is_empty() && t["encounters"] == json!([]));
    gm_things(&s).await;
    let t = s.ok(&gm, "GET", "/api/gm/tables", Value::Null).await;
    assert!(t["encounters"].as_array().unwrap().iter().any(|t| t["deck"] == true) && t["encounters"].as_array().unwrap().iter().any(|t| t["check"] == true));

    let path = format!("/api/gm/parties/{party}/rolls");
    let play = |changes: Value| {
        let (s, gm, path) = (&s, &gm, &path);
        async move {
            let now = s.ok(gm, "POST", path, json!({"changes": changes})).await;
            assert!(now["problem"].is_null(), "{changes}: {now}");
            now
        }
    };
    let refused = |t: &Value| t["played"][0]["refused"].is_string();
    let loot = |table: &str, times: u32| json!([{"do": "loot", "table": table, "times": times}]);
    let finds = |act: Value| json!([{"do": "finds", "act": act}]);

    // every table can be rolled on, and what's kept is shown the same again
    for table in t["loot"].as_array().unwrap() {
        play(loot(table["id"].as_str().unwrap(), 2)).await;
    }
    play(finds(json!({"do": "clear"}))).await;
    assert!(refused(&play(loot("nothing", 1)).await));
    let t = play(loot("core_food", 3)).await;
    assert_eq!(t["finds"].as_array().unwrap().len(), 3);
    assert_eq!(s.ok(&gm, "GET", &path, Value::Null).await["finds"], t["finds"]);

    // moved for a Luck point, as far as the table goes
    let mut now = t.clone();
    while now["finds"][0]["up"] == true {
        now = play(finds(json!({"do": "move", "at": 2, "table": "core_food", "by": 1}))).await;
    }
    assert!(now["finds"][0]["roll"].as_str().unwrap().starts_with("40") && now["finds"][1] == t["finds"][1]);
    assert!(refused(&play(finds(json!({"do": "move", "at": 2, "table": "core_food", "by": 1}))).await));

    // a character gets some: it's in their things and their history
    let before = s.db.load_character(&one).await.unwrap();
    play(finds(json!({"do": "clear"}))).await;
    play(loot("core_food", 1)).await;
    let t = play(finds(json!({"do": "number", "at": 0, "table": "core_food", "item": 0, "n": 4}))).await;
    assert_eq!(t["finds"][0]["items"][0]["quantity"], 4);
    let give = finds(json!({"do": "give", "at": 0, "table": "core_food", "item": 0, "who": one}));
    let t = play(give.clone()).await;
    assert!(t["finds"][0]["items"][0]["given"].is_string());
    let after = s.db.load_character(&one).await.unwrap();
    let many = |r: &fallout_core::CharacterRecord| r.consumables.iter().map(|(_, n)| *n as i64).sum::<i64>();
    assert_eq!(many(&after), many(&before) + 4);
    assert!(s.ok(&gm, "GET", &format!("/api/characters/{one}/revisions"), Value::Null).await.as_array().unwrap().len() >= 2);
    // once
    assert!(refused(&play(give).await));
    assert_eq!(many(&s.db.load_character(&one).await.unwrap()), many(&after));
    // sent twice, done once
    let twice = json!({"once": "abcdef", "changes": loot("core_food", 1)});
    s.ok(&gm, "POST", &path, twice.clone()).await;
    assert_eq!(s.ok(&gm, "POST", &path, twice).await["finds"].as_array().unwrap().len(), 2);

    // encounters: every table, then one that's used as it is
    let all = s.ok(&gm, "GET", "/api/gm/tables", Value::Null).await["encounters"].as_array().unwrap().clone();
    for t in all.iter().filter(|t| t["deck"] == false) {
        play(json!([{"do": "encounter", "table": t["id"], "keep": false, "check": false, "draws": 1}])).await;
    }
    let deck = all.iter().find(|t| t["deck"] == true).unwrap();
    play(json!([{"do": "quiet"}, {"do": "shuffle"}])).await;
    let t = play(json!([{"do": "encounter", "table": deck["id"], "keep": false, "check": false, "draws": 3}])).await;
    assert_eq!(s.db.deck_out(&party).await.unwrap().len(), 3);
    let card = t["scene"].as_array().unwrap().iter().find_map(|x| x["card"].as_u64()).unwrap();
    play(json!([{"do": "card", "card": card, "out": false}])).await;
    assert_eq!(s.db.deck_out(&party).await.unwrap().len(), 2);
    play(json!([{"do": "shuffle"}, {"do": "quiet"}])).await;
    assert!(s.db.deck_out(&party).await.unwrap().is_empty());

    // a result with somebody in it becomes a fight, and then there are more
    let mut t = Value::Null;
    'found: for table in all.iter().filter(|t| t["deck"] == false) {
        for row in table["rows"].as_array().unwrap() {
            t = play(json!([{"do": "use", "table": table["id"], "value": row["value"]}])).await;
            if t["fighting"] == true && t["scene"].as_array().unwrap().len() == 1 {
                break 'found;
            }
        }
    }
    let scene = t["scene"][0].clone();
    let who = scene["who"].as_array().unwrap().iter().position(|w| w["on"] == true).unwrap();
    let alone: Vec<Value> = (0..scene["who"].as_array().unwrap().len()).map(|i| json!({"do": "cast", "at": 0, "title": scene["title"], "who": i, "on": i == who, "n": 2})).collect();
    let t = play(json!(alone)).await;
    assert_eq!((t["scene"][0]["who"][who]["n"].as_u64(), t["fights"].clone()), (Some(2), json!([])));
    let t = play(json!([{"do": "fight", "into": null, "with_party": true}])).await;
    let fight = t["played"][0]["fight"].as_str().unwrap().to_string();
    let there = |f: Value| f["who"].as_array().unwrap().len();
    let first = there(s.ok(&gm, "GET", &format!("/api/gm/fights/{fight}"), Value::Null).await);
    assert!(first >= 4 && t["fights"][0][0] == fight);
    play(json!([{"do": "fight", "into": fight, "with_party": true}])).await;
    // (the party is there already)
    assert_eq!(there(s.ok(&gm, "GET", &format!("/api/gm/fights/{fight}"), Value::Null).await), first + 2);
    // one that's gone, or somebody else's
    let gone = s.ok(&gm, "POST", &path, json!({"changes": [{"do": "fight", "into": "none", "with_party": false}]})).await;
    assert!(gone["problem"].is_string() && gone["fights"].as_array().unwrap().len() == 1);
}

#[tokio::test]
#[ignore]
async fn the_gm_runs_a_place_to_scavenge() {
    let s = Site::new("scavenge", None).await;
    let gm = s.first_gm().await;
    let (party, one, two) = a_table(&s, &gm).await;
    gm_things(&s).await;
    let make = format!("/api/gm/parties/{party}/scavenging");
    let made = |body: Value| {
        let (s, gm, make) = (&s, &gm, &make);
        async move { s.ok(gm, "POST", make, body).await["id"].as_str().unwrap().to_string() }
    };
    let id = made(json!({"name": " Super Duper Mart ", "kind": "residential", "scale": 2, "degree": 0, "problems": true})).await;
    assert_eq!(s.ask(&gm, "POST", &make, json!({"kind": "nothing"})).await.0, 400);
    let path = format!("/api/gm/scavenging/{id}");
    let play = |changes: Value| {
        let (s, gm, path) = (&s, &gm, &path);
        async move {
            let now = s.ok(gm, "POST", path, json!({"changes": changes})).await;
            assert!(now["problem"].is_null(), "{changes}: {now}");
            now
        }
    };
    let refused = |t: &Value| t["played"][0]["refused"].is_string();
    let l = s.ok(&gm, "GET", &path, Value::Null).await;
    assert_eq!((l["name"].as_str(), l["problems"].as_array().unwrap().len(), l["difficulty"].as_u64(), l["finds"].clone()), (Some("Super Duper Mart"), 1, Some(0), json!([])));
    assert!(!l["lines"].as_array().unwrap().is_empty() && l["left"].as_u64().unwrap() > 0);

    // the search: dice that stay, and one that's rolled again
    let search = |dice: Value, help: Value| json!([{"do": "search", "leader": one, "dice": dice, "help": help}]);
    let t = play(search(json!([1, 1]), json!([[two, 1]]))).await;
    let r = &t["played"][0]["search"];
    assert_eq!((r["dice"].clone(), r["passed"].as_bool(), r["help"][0][2].as_u64()), (json!([1, 1]), Some(true), Some(1)));
    // (both dice are critical, and so is the help)
    assert_eq!(r["ap"], 6);
    let t = play(search(json!([20, null]), json!([]))).await;
    assert!(t["played"][0]["search"]["dice"][0] == 20 && t["played"][0]["search"]["complications"].as_u64().unwrap() >= 1);
    assert_eq!(s.ask(&gm, "POST", &path, json!({"changes": search(json!([21, 1]), json!([]))})).await.1["problem"].is_string(), true);

    // taken once, even from two devices
    let left = l["left"].as_u64().unwrap() as usize;
    let t = play(json!([{"do": "take", "searches": 0}])).await;
    assert_eq!((t["finds"].as_array().unwrap().len(), t["searches"].as_u64()), (left, Some(1)));
    assert!(refused(&play(json!([{"do": "take", "searches": 0}])).await));
    let at = t["lines"].as_array().unwrap().iter().position(|x| x["taken"].as_u64() < x["max"].as_u64());
    if let Some(at) = at {
        let now = play(json!([{"do": "more", "at": at, "table": t["lines"][at]["table"]}])).await;
        assert_eq!((now["finds"].as_array().unwrap().len(), now["lines"][at]["taken"].as_u64()), (left + 1, t["lines"][at]["taken"].as_u64().map(|n| n + 1)));
    }
    let t = play(json!([{"do": "finds", "act": {"do": "give_all", "who": one}}])).await;
    assert!(t["finds"].as_array().unwrap().iter().flat_map(|f| f["items"].as_array().unwrap()).all(|i| i["given"].is_string() || i["can"] == false), "{t}");
    let kept = s.db.location(&id).await.unwrap();
    assert!(kept.haul.as_array().unwrap().len() >= left && kept.searches == 1);
    let t = play(json!([{"do": "closed", "on": true}, {"do": "fresh"}])).await;
    assert_eq!((t["closed"].as_bool(), t["searches"].as_u64(), t["left"].as_u64()), (Some(false), Some(0), Some(left as u64)));

    // what's in the way
    let first = l["problems"][0]["title"].clone();
    let t = play(json!([{"do": "take_out", "at": 0, "title": first}, {"do": "is", "difficulty": 3, "minutes": 60}, {"do": "problem", "from": "hazards", "which": 0}, {"do": "problem", "from": "listed", "which": 0}, {"do": "problem", "from": "residents", "which": 0}])).await;
    assert_eq!((t["problems"].as_array().unwrap().len(), t["difficulty"].as_u64(), t["minutes"].as_u64()), (3, Some(3), Some(60)));
    let title = |i: usize| t["problems"][i]["title"].clone();
    let now = play(json!([{"do": "strike", "at": 1, "title": title(1)}])).await;
    assert!(now["played"][0]["roll"]["text"].as_str().unwrap().contains("damage"));
    let now = play(json!([{"do": "who", "at": 2, "title": title(2), "who": 0, "n": 3}, {"do": "solved", "at": 1, "title": title(1), "on": true}, {"do": "fight", "at": 2, "title": title(2)}])).await;
    assert_eq!((now["problems"][2]["who"][0]["n"].as_u64(), now["problems"][1]["done"].as_bool()), (Some(3), Some(true)));
    let fight = now["played"][2]["fight"].as_str().unwrap();
    assert!(s.ok(&gm, "GET", &format!("/api/gm/fights/{fight}"), Value::Null).await["who"].as_array().unwrap().len() >= 5);
    assert!(refused(&play(json!([{"do": "take_out", "at": 0, "title": "Something else"}])).await));

    // inside it, beside it, and from the books; deleting takes what's inside along
    let inner = made(json!({"inside": id})).await;
    let safe = made(json!({"inside": inner})).await;
    assert_eq!(s.ask(&gm, "POST", &make, json!({"inside": safe})).await.0, 400);
    let copy = made(json!({"copy": id})).await;
    let list = s.ok(&gm, "GET", &make, Value::Null).await;
    assert_eq!(list["places"].as_array().unwrap().len(), 6);
    let depth = |id: &str| list["places"].as_array().unwrap().iter().find(|p| p["id"] == id).unwrap()["depth"].as_u64();
    assert_eq!((depth(&id), depth(&inner), depth(&safe), depth(&copy)), (Some(0), Some(1), Some(2), Some(0)));
    for b in list["books"].as_array().unwrap() {
        let from = made(json!({"book": b["key"]})).await;
        let l = s.ok(&gm, "GET", &format!("/api/gm/scavenging/{from}"), Value::Null).await;
        assert!(l["level"].as_i64().unwrap() > 0, "{l}");
    }
    s.ok(&gm, "DELETE", &path, Value::Null).await;
    for id in [&id, &inner, &safe] {
        assert_eq!(s.ask(&gm, "GET", &format!("/api/gm/scavenging/{id}"), Value::Null).await.0, 404);
    }
    let gone: Vec<String> = sqlx::query_scalar("SELECT id FROM deleted_places WHERE kind = 'location' ORDER BY rowid").fetch_all(&s.app.accounts).await.unwrap();
    assert_eq!(gone, [safe, inner, id]);
    // the books' own can't be changed or deleted
    if let Some(book) = s.db.book_locations().await.unwrap().first() {
        assert_eq!(s.ask(&gm, "DELETE", &format!("/api/gm/scavenging/{}", book.id), Value::Null).await.0, 404);
    }
}

/// What a player makes waits for the GM; approved, an open browser hears of it.
#[tokio::test]
#[ignore]
async fn a_player_makes_an_item() {
    use fallout_db::{ItemDraft, ItemKind};
    let s = Site::new("item_requests", None).await;
    let gm = s.first_gm().await;
    let [(a, id), (b, his)] = s.two_players().await;
    let owner = s.player(&gm, &a, "owner").await;
    let other = s.player(&gm, &b, "other").await;
    let party = s.db.load_parties().await.unwrap().into_iter().find(|p| p.id != NIL_ID).unwrap().id;
    s.ok(&gm, "PUT", &format!("/api/gm/characters/{id}/place"), json!({"player_id": a, "party_id": party})).await;
    for c in s.db.list_characters().await.unwrap().into_iter().filter(|c| c.player_id == b) {
        s.ok(&gm, "PUT", &format!("/api/gm/characters/{}/place", c.id), json!({"player_id": b, "party_id": NIL_ID})).await;
    }
    let draft = ItemDraft { name: "Lucky Rock".into(), ..ItemDraft::blank(ItemKind::Gear) };
    let new = |id: &str| json!({"party_id": party, "ask": {"id": id, "draft": draft, "note": "found it"}});
    // someone else's campaign isn't theirs to ask in
    assert_eq!(s.ask(&other, "POST", "/api/item-requests", new("x")).await.0, 400);
    s.ok(&owner, "POST", "/api/item-requests", new("one")).await;
    s.ok(&owner, "POST", "/api/item-requests", new("one")).await;
    assert_eq!(s.ask(&other, "POST", "/api/item-requests", new("one")).await.0, 400);
    s.ok(&other, "DELETE", "/api/item-requests/one", Value::Null).await;
    let state = s.ok(&owner, "GET", "/api/app", Value::Null).await;
    assert_eq!((state["requests"].as_array().unwrap().len(), &state["requests"][0]["state"]), (1, &json!("waiting")));
    // what others ask for is for a GM
    assert_eq!(state["asked"], json!([]));
    assert!(!s.ok(&other, "GET", "/api/app", Value::Null).await.to_string().contains("Lucky Rock"));
    assert!(!s.ok(&owner, "GET", &format!("/api/items?character={id}"), Value::Null).await.to_string().contains("Lucky Rock"));

    // the GM's app approves, and sends the game data
    let key = s.ok(&gm, "POST", "/api/gm/keys", json!({"name": "pc"})).await["key"].as_str().unwrap().to_string();
    let q = s.db.waiting_item_requests().await.unwrap().remove(0);
    let item = ItemDraft { party: Some(party.clone()), ..q.draft };
    let nobody = Browser::default();
    let request = Request::builder().method("POST").uri("/api/sync/item-requests/one").header(header::AUTHORIZATION, format!("Bearer {key}"));
    let (status, value, _) = s.send(&nobody, request, Some(json!({"approved": item, "words": "ok"}))).await;
    assert_eq!(status, 200, "{value}");
    let gave = s.db.save_item(&item).await.unwrap();
    s.app.own_items.lock().await.take();
    s.app.rulebook.lock().await.take();
    let state = s.ok(&owner, "GET", &format!("/api/app?rev={}", state["rev"].as_str().unwrap()), Value::Null).await;
    assert_eq!((&state["requests"][0]["state"], &state["requests"][0]["answer"]), (&json!("approved"), &json!("ok")));
    assert!(state["items"].as_array().unwrap().iter().any(|i| i["id"] == json!(gave)));
    // for that campaign's characters, and nobody else's
    assert!(s.ok(&owner, "GET", &format!("/api/items?character={id}"), Value::Null).await.to_string().contains("Lucky Rock"));
    assert!(s.ok(&gm, "GET", &format!("/api/items?party={party}"), Value::Null).await.to_string().contains("Lucky Rock"));
    assert!(!s.ok(&other, "GET", &format!("/api/items?character={his}"), Value::Null).await.to_string().contains("Lucky Rock"));
    assert!(!s.ok(&owner, "GET", "/api/items", Value::Null).await.to_string().contains("Lucky Rock"));
}
