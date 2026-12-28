//! The GM's sourcebook PDFs (8.25.0): files in a folder of the server, for GMs
//! and the accounts a GM ticked. Which book a file is, its name says.

use std::path::{Path as FsPath, PathBuf};
use std::time::{Duration, Instant};

use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use fallout_core::books::{book, find_below};
use fallout_net::web::BookOnline;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tower_http::services::ServeFile;

use crate::session::{Gm, User};
use crate::{bad, broken, not_found, Answer, App, Error, Shared};

/// Open pages ask every few seconds.
const LOOK_AGAIN: Duration = Duration::from_secs(30);

pub type Found = tokio::sync::Mutex<Option<(Instant, Vec<(i64, PathBuf)>)>>;

async fn files(app: &App) -> Answer<Vec<(i64, PathBuf)>> {
    let mut kept = app.books.lock().await;
    if let Some((_, files)) = kept.as_ref().filter(|(when, _)| when.elapsed() < LOOK_AGAIN) {
        return Ok(files.clone());
    }
    let folder = app.config.books.clone();
    let files = tokio::task::spawn_blocking(move || find_below(&folder)).await.map_err(broken)?;
    *kept = Some((Instant::now(), files.clone()));
    Ok(files)
}

async fn offset(app: &App, id: i64) -> Answer<i64> {
    let own: Option<i64> = sqlx::query_scalar("SELECT page_offset FROM book_offsets WHERE book_id = ?1").bind(id).fetch_optional(&app.accounts).await?;
    Ok(own.or(book(id).map(|b| b.offset)).unwrap_or(0))
}

/// The ones this person may open.
pub async fn online(app: &App, user: &User) -> Answer<Vec<BookOnline>> {
    let mut out = Vec::new();
    if user.books {
        for (id, _) in files(app).await? {
            out.push(BookOnline { id, offset: offset(app, id).await? });
        }
    }
    Ok(out)
}

#[derive(Serialize)]
struct Line {
    id: i64,
    title: &'static str,
    offset: i64,
    /// For the GM.
    file: Option<String>,
}

#[derive(Serialize)]
pub struct List {
    books: Vec<Line>,
    /// Where the server looks for them, for the GM.
    folder: Option<PathBuf>,
}

fn may(user: &User) -> Answer<()> {
    user.books.then_some(()).ok_or_else(|| Error(StatusCode::FORBIDDEN, "your GM hasn't opened the books for your account".into()))
}

fn name(path: &FsPath) -> Option<String> {
    path.file_name().map(|n| n.to_string_lossy().into_owned())
}

pub async fn list(State(app): State<Shared>, user: User) -> Answer<Json<List>> {
    may(&user)?;
    let mut books = Vec::new();
    for (id, path) in files(&app).await? {
        let Some(b) = book(id) else { continue };
        books.push(Line { id, title: b.title, offset: offset(&app, id).await?, file: name(&path).filter(|_| user.gm) });
    }
    Ok(Json(List { books, folder: user.gm.then(|| app.config.books.clone()) }))
}

/// The file, or the part of it that's asked for: a viewer reads only the pages
/// it shows. The address has the book's number, never a file's name.
pub async fn read(State(app): State<Shared>, user: User, Path(id): Path<i64>, request: Request) -> Answer<Response> {
    may(&user)?;
    let path = files(&app).await?.into_iter().find(|(b, _)| *b == id).map(|(_, p)| p).ok_or_else(not_found)?;
    let mut response = ServeFile::new(&path).try_call(request).await.map_err(broken)?.into_response();
    if response.status() == StatusCode::NOT_FOUND {
        return Err(not_found());
    }
    let h = response.headers_mut();
    // kept by the browser, but asked for each time: the account may have changed
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
    Ok(response)
}

#[derive(Deserialize)]
pub struct Offset {
    offset: i64,
}

/// The PDF's page number minus the printed one.
pub async fn set_offset(State(app): State<Shared>, _: Gm, Path(id): Path<i64>, Json(o): Json<Offset>) -> Answer<Json<Value>> {
    book(id).ok_or_else(not_found)?;
    if !(-50..=100).contains(&o.offset) {
        return Err(bad("the offset goes from -50 to 100"));
    }
    sqlx::query("INSERT INTO book_offsets (book_id, page_offset) VALUES (?1, ?2) ON CONFLICT (book_id) DO UPDATE SET page_offset = ?2")
        .bind(id)
        .bind(o.offset)
        .execute(&app.accounts)
        .await?;
    Ok(Json(json!({})))
}
