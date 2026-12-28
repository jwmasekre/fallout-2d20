use std::net::SocketAddr;
use std::sync::Arc;

use fallout_server::{accounts, config::Config, router, store, App};

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run().await,
        ["health"] => health().await,
        ["restore", day] => restore(day).await,
        [other, ..] => Err(format!("{other}? It can do \"restore 2026-12-31\", or run without anything: see docs/web.md")),
    };
    if let Err(e) = done {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_env()?;
    let accounts = store::open_accounts(&config.data).await?;
    let game = store::open_game(&config.data).await?;
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let app = Arc::new(App { config, accounts, game: game.into(), game_data: Default::default(), rulebook: Default::default(), own_items: Default::default(), books: Default::default(), gm_book: Default::default(), played: Default::default(), throttle: Default::default(), http, writing: Default::default() });
    if let Some(link) = accounts::first_gm_link(&app).await.map_err(|e| e.1)? {
        println!("There is no GM yet. Open this link within 2 days to make the first account:\n\n  {link}\n");
    }
    tokio::spawn(store::keep_backing_up(app.clone()));
    let listener = tokio::net::TcpListener::bind(&app.config.listen).await.map_err(|e| format!("{}: {e}", app.config.listen))?;
    println!("listening on {}, for {}", app.config.listen, app.config.origin());
    axum::serve(listener, router(app).into_make_service_with_connect_info::<SocketAddr>()).with_graceful_shutdown(stopped()).await.map_err(|e| e.to_string())
}

/// `fallout_server health`: is the one on this computer running? For Docker,
/// whose image has no other program to ask with.
async fn health() -> Result<(), String> {
    let listen = Config::from_env()?.listen;
    let port = listen.rsplit(':').next().unwrap_or_default();
    let answer = reqwest::get(format!("http://127.0.0.1:{port}/api/health")).await.map_err(|e| e.to_string())?;
    answer.error_for_status().map(|_| ()).map_err(|e| e.to_string())
}

async fn restore(day: &str) -> Result<(), String> {
    store::restore(&Config::from_env()?.data, day).await?;
    println!("the backup of {day} is in place; what was there is in *.db.replaced");
    Ok(())
}

/// Ctrl+C, or what `docker stop` sends.
async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
