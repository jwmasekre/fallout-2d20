use std::fmt;

#[derive(Debug)]
pub enum DbError {
    Sqlx(sqlx::Error),
    Migrate(sqlx::migrate::MigrateError),
    /// `PRAGMA foreign_key_check` found broken references after migrating.
    ForeignKeyViolations(usize),
    NotFound(String),
    /// A file or value that is not a usable character.
    Invalid(String),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Sqlx(e) => write!(f, "database error: {e}"),
            DbError::Migrate(e) => write!(f, "migration error: {e}"),
            DbError::ForeignKeyViolations(n) => {
                write!(f, "{n} foreign key violation(s) after migrating")
            }
            DbError::NotFound(what) => write!(f, "not found: {what}"),
            DbError::Invalid(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for DbError {}

impl From<sqlx::Error> for DbError {
    fn from(e: sqlx::Error) -> Self {
        DbError::Sqlx(e)
    }
}

impl From<sqlx::migrate::MigrateError> for DbError {
    fn from(e: sqlx::migrate::MigrateError) -> Self {
        DbError::Migrate(e)
    }
}
