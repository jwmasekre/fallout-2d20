use std::marker::PhantomData;

use crate::value::SqliteRow;
use crate::{Decode, Encode, Error, Executor, Row, Sqlite, Value};

#[derive(Debug, Clone, Copy, Default)]
pub struct SqliteQueryResult {
    pub(crate) changes: u64,
    pub(crate) last_id: i64,
}

impl SqliteQueryResult {
    pub fn rows_affected(&self) -> u64 {
        self.changes
    }

    pub fn last_insert_rowid(&self) -> i64 {
        self.last_id
    }
}

/// `DB` is always `Sqlite`; it's there because sqlx's callers write
/// `query_scalar::<_, i64>`.
pub struct Query<DB> {
    sql: String,
    binds: Vec<Value>,
    db: PhantomData<DB>,
}

pub struct QueryAs<DB, O>(Query<DB>, PhantomData<O>);
pub struct QueryScalar<DB, O>(Query<DB>, PhantomData<O>);

pub fn query<DB>(sql: &str) -> Query<DB> {
    Query { sql: sql.to_string(), binds: Vec::new(), db: PhantomData }
}

pub fn query_as<DB, O>(sql: &str) -> QueryAs<DB, O> {
    QueryAs(query(sql), PhantomData)
}

pub fn query_scalar<DB, O>(sql: &str) -> QueryScalar<DB, O> {
    QueryScalar(query(sql), PhantomData)
}

impl Query<Sqlite> {
    pub fn bind<T: Encode>(mut self, value: T) -> Self {
        self.binds.push(value.encode());
        self
    }

    pub async fn execute<'c>(self, on: impl Executor<'c>) -> Result<SqliteQueryResult, Error> {
        on.shared().run(&self.sql, &self.binds, Some(0)).map(|(_, done)| done)
    }

    pub async fn fetch_all<'c>(self, on: impl Executor<'c>) -> Result<Vec<SqliteRow>, Error> {
        on.shared().run(&self.sql, &self.binds, None).map(|(rows, _)| rows)
    }

    pub async fn fetch_optional<'c>(self, on: impl Executor<'c>) -> Result<Option<SqliteRow>, Error> {
        on.shared().run(&self.sql, &self.binds, Some(1)).map(|(mut rows, _)| rows.pop())
    }

    pub async fn fetch_one<'c>(self, on: impl Executor<'c>) -> Result<SqliteRow, Error> {
        self.fetch_optional(on).await?.ok_or(Error::RowNotFound)
    }
}

/// A row as a tuple.
pub trait FromRow: Sized {
    fn from_row(row: &SqliteRow) -> Result<Self, Error>;
}

macro_rules! tuples {
    ($(($($t:ident $i:tt),+))*) => {$(
        impl<$($t: Decode),+> FromRow for ($($t,)+) {
            fn from_row(row: &SqliteRow) -> Result<Self, Error> {
                Ok(($(row.try_get::<$t, _>($i as usize)?,)+))
            }
        }
    )*};
}

tuples! { (A 0) (A 0, B 1) (A 0, B 1, C 2) (A 0, B 1, C 2, D 3) (A 0, B 1, C 2, D 3, E 4) (A 0, B 1, C 2, D 3, E 4, F 5) }

macro_rules! typed {
    ($name:ident, $bound:ident, $read:expr) => {
        impl<O: $bound> $name<Sqlite, O> {
            pub fn bind<T: Encode>(self, value: T) -> Self {
                $name(self.0.bind(value), PhantomData)
            }

            pub async fn fetch_all<'c>(self, on: impl Executor<'c>) -> Result<Vec<O>, Error> {
                self.0.fetch_all(on).await?.iter().map($read).collect()
            }

            pub async fn fetch_optional<'c>(self, on: impl Executor<'c>) -> Result<Option<O>, Error> {
                self.0.fetch_optional(on).await?.as_ref().map($read).transpose()
            }

            pub async fn fetch_one<'c>(self, on: impl Executor<'c>) -> Result<O, Error> {
                self.fetch_optional(on).await?.ok_or(Error::RowNotFound)
            }
        }
    };
}

typed!(QueryAs, FromRow, O::from_row);
typed!(QueryScalar, Decode, |row: &SqliteRow| row.try_get::<O, _>(0usize));
