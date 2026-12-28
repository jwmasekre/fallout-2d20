//! `fallout_server` - the web version's server (8.0.0): accounts, and the
//! players' characters.
//!
//! * `accounts.db` has the accounts, sessions and old versions of characters;
//!   `game.db` is a game database like the desktop app's.
//! * Every request that needs an account takes a [`session::User`] or
//!   [`session::Gm`]; who may touch a character is decided in one place,
//!   [`characters::may_touch`].
//! * Changes have to come from the site's own pages (`Origin`).

pub mod accounts;
pub mod books;
pub mod browser;
pub mod characters;
pub mod config;
pub mod factions;
pub mod fights;
pub mod finds;
pub mod gm;
pub mod gm_app;
pub mod google;
pub mod items;
pub mod making;
pub mod models;
pub mod npcs;
pub mod tables;
pub mod pages;
pub mod places;
pub mod rolls;
pub mod scavenging;
pub mod party;
pub mod people;
pub mod secrets;
pub mod session;
pub mod sheet;
pub mod shops;
pub mod store;
pub mod sync;

use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use fallout_db::{Db, DbError};
pub use fallout_net::merge;
use fallout_net::web::Problem;
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};

use config::Config;

/// A character is a few KB.
const BODY_LIMIT: usize = 1024 * 1024;
/// The game data is about 3 MB.
const GAME_LIMIT: usize = 64 * 1024 * 1024;

pub struct App {
    pub config: Config,
    pub accounts: sqlx::SqlitePool,
    /// None until the GM's app has sent it.
    pub game: tokio::sync::RwLock<Option<Db>>,
    /// The game data as it goes to browsers, with its revision.
    pub game_data: tokio::sync::Mutex<Option<(String, axum::body::Bytes)>>,
    /// The game data as the sheet pages need it, with its revision.
    pub rulebook: tokio::sync::Mutex<Option<(String, Arc<fallout_db::play::Rulebook>)>>,
    /// The GM's own items out of it, for the open browsers (8.17.0).
    pub own_items: tokio::sync::Mutex<Option<Vec<fallout_db::ItemDraft>>>,
    /// The last changes from sheet pages, to know one that's sent again,
    /// and what was answered.
    pub played: tokio::sync::Mutex<std::collections::VecDeque<sheet::Remembered>>,
    /// All that the GM's pages roll on, and which versions it was made from.
    pub gm_book: tokio::sync::Mutex<Option<((Option<String>, Option<String>), Arc<finds::GmBook>)>>,
    /// Which of the GM's books are there, and when that was looked at.
    pub books: books::Found,
    pub throttle: secrets::Throttle,
    pub http: reqwest::Client,
    /// Held from reading a character to writing it.
    pub writing: tokio::sync::Mutex<()>,
}

pub type Shared = Arc<App>;

impl App {
    pub async fn game(&self) -> Result<Db, Error> {
        self.game
            .read()
            .await
            .clone()
            .ok_or_else(|| Error(StatusCode::SERVICE_UNAVAILABLE, "the GM hasn't connected their game yet".into()))
    }
}

/// What went wrong, for the person using it.
#[derive(Debug)]
pub struct Error(pub StatusCode, pub String);

pub type Answer<T> = Result<T, Error>;

pub fn bad(text: impl Into<String>) -> Error {
    Error(StatusCode::BAD_REQUEST, text.into())
}

pub fn not_found() -> Error {
    Error(StatusCode::NOT_FOUND, "that doesn't exist, or it isn't yours".into())
}

fn broken(e: impl std::fmt::Display) -> Error {
    eprintln!("error: {e}");
    Error(StatusCode::INTERNAL_SERVER_ERROR, "something went wrong on the server".into())
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        broken(e)
    }
}

impl From<DbError> for Error {
    fn from(e: DbError) -> Self {
        match e {
            DbError::Invalid(what) => bad(what),
            DbError::NotFound(_) => not_found(),
            e => broken(e),
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (self.0, Json(Problem { error: self.1 })).into_response()
    }
}

/// A page on another site can make a browser send requests here with the
/// person's cookie, but not with this site's `Origin`.
async fn same_origin(State(app): State<Shared>, request: Request, next: Next) -> Response {
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    let origin = request.headers().get(header::ORIGIN).and_then(|o| o.to_str().ok());
    if !reads && origin != Some(app.config.origin().as_str()) {
        return Error(StatusCode::FORBIDDEN, "that request didn't come from this site".into()).into_response();
    }
    next.run(request).await
}

async fn headers(State(app): State<Shared>, request: Request, next: Next) -> Response {
    let api = request.uri().path().starts_with("/api/") || request.uri().path().starts_with("/auth/");
    // (the book beside the app)
    let beside = request.uri().path() == pages::BOOK;
    let mut response = next.run(request).await;
    let h = response.headers_mut();
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static(if beside { "SAMEORIGIN" } else { "DENY" }));
    if api && !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    if app.config.secure() {
        h.insert(header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static("max-age=31536000"));
    }
    response
}

/// Not the PDFs: parts of them couldn't be asked for.
fn packable() -> impl Predicate {
    DefaultPredicate::new().and(NotForContentType::const_new("application/pdf"))
}

pub fn router(app: Shared) -> Router {
    let api = Router::new()
        .route("/api/me", get(accounts::me))
        .route("/api/login", post(accounts::login))
        .route("/api/logout", post(accounts::logout))
        .route("/api/invite", post(accounts::look_at_invite))
        .route("/api/invite/accept", post(accounts::accept_invite))
        .route("/api/account/password", post(accounts::change_password))
        .route("/api/account/google", delete(accounts::remove_google))
        .route("/api/account/theme", put(accounts::set_theme))
        .route("/api/account/sessions", delete(accounts::sign_out_others))
        .route("/api/google/start", post(google::start))
        .route("/auth/google/callback", get(google::callback))
        .route("/api/parties", get(characters::parties))
        .route("/api/app", get(browser::state))
        .route("/api/game-data", get(browser::game_data))
        .route("/api/item-requests", post(browser::ask_item))
        .route("/api/item-requests/{id}", delete(browser::drop_item))
        .route("/api/characters", get(characters::list).post(characters::create))
        .route("/api/characters/{id}", get(characters::read).put(characters::save).delete(characters::remove))
        .route("/api/books", get(books::list))
        .route("/api/pages", get(books::pages))
        .route("/api/books/{id}", get(books::read))
        .route("/api/gm/books/{id}", put(books::set_offset))
        .route("/api/items", get(sheet::items))
        .route("/api/items/{kind}/{id}", get(sheet::fits))
        .route("/api/characters/{id}/level", post(sheet::level))
        .route("/api/characters/{id}/making", get(making::read).post(making::go_on))
        .route("/api/characters/{id}/again", get(making::again))
        .route("/api/characters/{id}/sheet", get(sheet::read).post(sheet::play))
        .route("/api/characters/{id}/stores", get(shops::list))
        .route("/api/characters/{id}/stores/{store}", get(shops::read).post(shops::ask))
        .route("/api/characters/{id}/trades/{trade}", delete(shops::cancel))
        .route("/api/characters/{id}/revisions", get(characters::revisions))
        .route("/api/characters/{id}/revisions/{revision}/restore", post(characters::restore))
        .route("/api/gm/accounts", get(gm::accounts))
        .route("/api/gm/accounts/{id}", put(gm::change_account).delete(gm::delete_account))
        .route("/api/gm/accounts/{id}/reset", post(gm::reset_link))
        .route("/api/gm/invites", post(gm::invite))
        .route("/api/gm/invites/{id}", delete(gm::cancel_invite))
        .route("/api/gm/keys", post(gm::new_key))
        .route("/api/gm/keys/{id}", delete(gm::delete_key))
        .route("/api/gm/players", get(gm::players).post(people::add_player))
        .route("/api/gm/players/{id}", put(people::change_player).delete(people::remove_player))
        .route("/api/gm/people", get(people::list))
        .route("/api/gm/parties", post(people::add_party))
        .route("/api/gm/parties/{id}", get(party::read).post(party::play).put(people::change_party).delete(people::remove_party))
        .route("/api/gm/parties/{id}/fights", get(fights::list).post(fights::create))
        .route("/api/gm/fights/{id}", get(fights::read).post(fights::play).delete(fights::remove))
        .route("/api/gm/codex", get(fights::codex))
        .route("/api/gm/tables", get(rolls::tables))
        .route("/api/gm/parties/{id}/rolls", get(rolls::read).post(rolls::play))
        .route("/api/gm/parties/{id}/scavenging", get(scavenging::list).post(scavenging::create))
        .route("/api/gm/scavenging/{id}", get(scavenging::read).post(scavenging::play).delete(scavenging::remove))
        .route("/api/gm/parties/{id}/places", get(places::list))
        .route("/api/gm/parties/{id}/settlements", post(places::create))
        .route("/api/gm/settlements/{id}", get(places::read).post(places::play).delete(places::remove))
        .route("/api/gm/settlements/{id}/plan", get(places::plan))
        .route("/api/gm/settlements/{id}/bag/{character}", get(places::bag))
        .route("/api/gm/parties/{id}/factions", post(factions::create))
        .route("/api/gm/factions/{id}", get(factions::read).post(factions::play).delete(factions::remove))
        .route("/api/gm/trades", get(shops::requests))
        .route("/api/gm/trades/{id}", post(shops::answer))
        .route("/api/gm/characters/{id}/place", put(gm::place))
        .route("/api/gm/characters/{id}/outside/{party}", get(gm::outside))
        .route("/api/gm/app", get(gm_app::list))
        .route("/api/gm/app/ap/{id}", put(gm_app::put_ap))
        .route("/api/gm/app/{kind}/{id}", get(gm_app::read).put(gm_app::put))
        .route("/api/gm/app/{kind}/{id}/{rev}", delete(gm_app::remove))
        .route("/api/gm/items", put(items::save))
        .route("/api/gm/own-tables", get(tables::list).put(tables::save))
        .route("/api/gm/own-tables/{kind}/{id}", delete(tables::remove))
        .route("/api/gm/own-models", get(models::list).put(models::save))
        .route("/api/gm/own-models/{kind}/{id}", delete(models::remove))
        .route("/api/gm/party-rules/{id}", put(models::rule))
        .route("/api/gm/npcs", get(npcs::list).put(npcs::save))
        .route("/api/gm/npcs/{kind}/{id}", delete(npcs::remove))
        .route("/api/gm/items/{kind}/{id}", delete(items::remove))
        .route("/api/gm/item-requests/{id}", post(items::answer))
        .route("/api/gm/game-data", get(gm_app::game_data))
        .route("/api/gm/deleted", get(gm::deleted))
        .route("/api/gm/deleted/{id}/restore", post(gm::restore_deleted))
        .layer(middleware::from_fn_with_state(app.clone(), same_origin))
        .layer(DefaultBodyLimit::max(BODY_LIMIT));
    // with a key, which a browser never sends by itself, so any Origin will do
    let sync = Router::new()
        .route("/api/sync", get(sync::info))
        .route("/api/sync/game", put(sync::game).layer(DefaultBodyLimit::max(GAME_LIMIT)))
        .route("/api/sync/gm-game", put(gm_app::take).layer(DefaultBodyLimit::max(GAME_LIMIT)))
        .route("/api/sync/owners", put(sync::owners))
        .route("/api/sync/characters", get(sync::list))
        .route("/api/sync/characters/{id}", get(sync::read).put(sync::save).delete(sync::remove))
        .route("/api/sync/characters/{id}/place", put(sync::place))
        .route("/api/sync/stores/{id}", get(sync::store).put(sync::put_store))
        .route("/api/sync/stores/{id}/{rev}", delete(sync::remove_store))
        .route("/api/sync/companions/{id}", get(sync::companion).put(sync::put_companion))
        .route("/api/sync/companions/{id}/{rev}", delete(sync::remove_companion))
        .route("/api/sync/vehicles/{id}", get(sync::vehicle).put(sync::put_vehicle))
        .route("/api/sync/vehicles/{id}/{rev}", delete(sync::remove_vehicle))
        .route("/api/sync/travels/{id}", get(sync::travel).put(sync::put_travel))
        .route("/api/sync/travels/{id}/{rev}", delete(sync::remove_travel))
        .route("/api/sync/tests/{id}", get(sync::test).put(sync::put_test))
        .route("/api/sync/tests/{id}/{rev}", delete(sync::remove_test))
        .route("/api/sync/campaigns/{id}", get(sync::campaign).put(sync::put_campaign))
        .route("/api/sync/campaigns/{id}/{rev}", delete(sync::remove_campaign))
        .route("/api/sync/ap/{id}", put(sync::put_ap))
        .route("/api/sync/fights/{id}", get(sync::fight).put(sync::put_fight))
        .route("/api/sync/fights/{id}/{rev}", delete(sync::remove_fight))
        .route("/api/sync/settlements/{id}", get(sync::settlement).put(sync::put_settlement))
        .route("/api/sync/settlements/{id}/{rev}", delete(sync::remove_settlement))
        .route("/api/sync/factions/{id}", get(sync::faction).put(sync::put_faction))
        .route("/api/sync/factions/{id}/{rev}", delete(sync::remove_faction))
        .route("/api/sync/locations/{id}", get(sync::location).put(sync::put_location))
        .route("/api/sync/locations/{id}/{rev}", delete(sync::remove_location))
        .route("/api/sync/decks/{id}", get(sync::deck).put(sync::put_deck))
        .route("/api/sync/decks/{id}/{rev}", delete(sync::remove_deck))
        .route("/api/sync/tables", put(sync::tables).layer(DefaultBodyLimit::max(GAME_LIMIT)))
        .route("/api/sync/codex", put(sync::codex).layer(DefaultBodyLimit::max(GAME_LIMIT)))
        .route("/api/sync/trades/{id}", post(sync::trade))
        .route("/api/sync/table-changes", put(sync::have_tables))
        .route("/api/sync/gm-changes", put(sync::have_gm_changes))
        .route("/api/sync/npc-changes", put(sync::have_npcs))
        .route("/api/sync/item-changes", put(sync::have_items))
        .route("/api/sync/item-requests/{id}", post(sync::item_request))
        .layer(DefaultBodyLimit::max(BODY_LIMIT));
    Router::new()
        .merge(api)
        .merge(sync)
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/{*rest}", axum::routing::any(|| async { not_found() }))
        .fallback_service(pages::service(&app.config))
        .layer(tower_http::compression::CompressionLayer::new().compress_when(packable()))
        .layer(middleware::from_fn_with_state(app.clone(), headers))
        .with_state(app)
}
