// sqlx::migrate! embeds the migrations folder at compile time; without this,
// adding a new .sql file doesn't trigger a rebuild and the binary would ship
// without it.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
