use std::ffi::{c_char, c_int, CStr, CString};
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::query::SqliteQueryResult;
use crate::value::SqliteRow;
use crate::{ffi, Error, Sqlite, Value};

/// An open database. Null once it's closed.
struct Raw(*mut ffi::sqlite3);

// SAFETY: only ever used under the mutex in `Shared`, by one thread at a time,
// and a connection isn't tied to the thread that opened it.
unsafe impl Send for Raw {}

impl Drop for Raw {
    fn drop(&mut self) {
        // SAFETY: ours, and no statement outlives `run`
        unsafe { ffi::sqlite3_close(self.0) };
    }
}

/// Finalizes a statement however `run` is left.
struct Statement(*mut ffi::sqlite3_stmt);

impl Drop for Statement {
    fn drop(&mut self) {
        // SAFETY: ours; finalizing null does nothing
        unsafe { ffi::sqlite3_finalize(self.0) };
    }
}

#[derive(Clone)]
pub struct Shared(Arc<Mutex<Raw>>);

/// SQLite's own words for the last thing that went wrong.
fn problem(db: *mut ffi::sqlite3, code: c_int) -> Error {
    // SAFETY: errmsg gives a valid string for any handle, null included
    let message = unsafe { CStr::from_ptr(ffi::sqlite3_errmsg(db).cast::<c_char>()) }.to_string_lossy().into_owned();
    let code = if db.is_null() { code } else { unsafe { ffi::sqlite3_extended_errcode(db) } };
    Error::Database { code, message }
}

fn other(message: impl Into<String>) -> Error {
    Error::Database { code: ffi::SQLITE_MISUSE, message: message.into() }
}

impl Shared {
    fn open(name: &str, flags: c_int) -> Result<Shared, Error> {
        let name = CString::new(name).map_err(|_| other("a file name with a zero byte"))?;
        let mut raw = Raw(ptr::null_mut());
        // SAFETY: valid name and place for the handle, which `raw` closes
        let code = unsafe { ffi::sqlite3_open_v2(name.as_ptr().cast(), &mut raw.0, flags, ptr::null()) };
        if code != ffi::SQLITE_OK {
            return Err(problem(raw.0, code));
        }
        // SAFETY: an open handle
        unsafe { ffi::sqlite3_busy_timeout(raw.0, 5000) };
        Ok(Shared(Arc::new(Mutex::new(raw))))
    }

    fn lock(&self) -> Result<MutexGuard<'_, Raw>, Error> {
        let raw = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if raw.0.is_null() {
            return Err(Error::PoolClosed);
        }
        Ok(raw)
    }

    fn close(&self) {
        let mut raw = self.0.lock().unwrap_or_else(|e| e.into_inner());
        drop(std::mem::replace(&mut *raw, Raw(ptr::null_mut())));
    }

    /// Runs every statement in `sql`, keeping up to `keep` rows. A statement
    /// that changes things always runs to its end; one that only reads stops
    /// when there are enough.
    pub(crate) fn run(&self, sql: &str, binds: &[Value], keep: Option<usize>) -> Result<(Vec<SqliteRow>, SqliteQueryResult), Error> {
        let raw = self.lock()?;
        let db = raw.0;
        let mut rows = Vec::new();
        let mut rest = sql.as_bytes();
        while !rest.is_empty() {
            let mut statement = Statement(ptr::null_mut());
            let mut tail: *const c_char = ptr::null();
            let length = c_int::try_from(rest.len()).map_err(|_| other("a query that's too long"))?;
            // SAFETY: `rest` is `length` bytes long, and `tail` ends up in it
            let code = unsafe { ffi::sqlite3_prepare_v2(db, rest.as_ptr().cast(), length, &mut statement.0, (&mut tail as *mut *const c_char).cast()) };
            if code != ffi::SQLITE_OK {
                return Err(problem(db, code));
            }
            let used = tail as usize - rest.as_ptr() as usize;
            rest = &rest[used..];
            if statement.0.is_null() {
                // a comment or white space
                continue;
            }
            bind(db, &statement, binds)?;
            step(db, &statement, keep, &mut rows)?;
        }
        // SAFETY: an open handle
        let done = unsafe { SqliteQueryResult { changes: ffi::sqlite3_changes(db).max(0) as u64, last_id: ffi::sqlite3_last_insert_rowid(db) } };
        Ok((rows, done))
    }
}

fn bind(db: *mut ffi::sqlite3, statement: &Statement, binds: &[Value]) -> Result<(), Error> {
    // SAFETY (all of it): a live statement; SQLite copies text and blobs
    // before the call returns (SQLITE_TRANSIENT)
    let wanted = unsafe { ffi::sqlite3_bind_parameter_count(statement.0) };
    for (i, value) in (1..=wanted).zip(binds) {
        let size = |n: usize| c_int::try_from(n).map_err(|_| other("a value that's too long"));
        let code = unsafe {
            match value {
                Value::Null => ffi::sqlite3_bind_null(statement.0, i),
                Value::Integer(n) => ffi::sqlite3_bind_int64(statement.0, i, *n),
                Value::Real(n) => ffi::sqlite3_bind_double(statement.0, i, *n),
                Value::Text(t) => ffi::sqlite3_bind_text(statement.0, i, t.as_ptr().cast(), size(t.len())?, ffi::SQLITE_TRANSIENT()),
                Value::Blob(b) => ffi::sqlite3_bind_blob(statement.0, i, b.as_ptr().cast(), size(b.len())?, ffi::SQLITE_TRANSIENT()),
            }
        };
        if code != ffi::SQLITE_OK {
            return Err(problem(db, code));
        }
    }
    Ok(())
}

fn step(db: *mut ffi::sqlite3, statement: &Statement, keep: Option<usize>, rows: &mut Vec<SqliteRow>) -> Result<(), Error> {
    // SAFETY (all of it): a live statement; what a column points to is copied
    // before the next step
    unsafe {
        let reads = ffi::sqlite3_stmt_readonly(statement.0) != 0;
        let count = ffi::sqlite3_column_count(statement.0);
        let names: Arc<Vec<String>> = Arc::new(
            (0..count)
                .map(|i| {
                    let name = ffi::sqlite3_column_name(statement.0, i);
                    if name.is_null() { String::new() } else { CStr::from_ptr(name.cast()).to_string_lossy().into_owned() }
                })
                .collect(),
        );
        loop {
            match ffi::sqlite3_step(statement.0) {
                ffi::SQLITE_DONE => return Ok(()),
                ffi::SQLITE_ROW => {
                    if keep.is_none_or(|k| rows.len() < k) {
                        rows.push(SqliteRow { names: names.clone(), values: (0..count).map(|i| column(statement, i)).collect() });
                    }
                    if reads && keep.is_some_and(|k| k > 0 && rows.len() >= k) {
                        return Ok(());
                    }
                }
                code => return Err(problem(db, code)),
            }
        }
    }
}

/// SAFETY: `statement` is on a row that has a column `i`.
unsafe fn column(statement: &Statement, i: c_int) -> Value {
    let bytes = |start: *const u8| {
        let n = ffi::sqlite3_column_bytes(statement.0, i).max(0) as usize;
        if start.is_null() { Vec::new() } else { std::slice::from_raw_parts(start, n).to_vec() }
    };
    match ffi::sqlite3_column_type(statement.0, i) {
        ffi::SQLITE_INTEGER => Value::Integer(ffi::sqlite3_column_int64(statement.0, i)),
        ffi::SQLITE_FLOAT => Value::Real(ffi::sqlite3_column_double(statement.0, i)),
        ffi::SQLITE_TEXT => Value::Text(String::from_utf8_lossy(&bytes(ffi::sqlite3_column_text(statement.0, i).cast())).into_owned()),
        ffi::SQLITE_BLOB => Value::Blob(bytes(ffi::sqlite3_column_blob(statement.0, i).cast())),
        _ => Value::Null,
    }
}

// ----------------------------------------------------------------- options

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqliteJournalMode {
    Delete,
    Wal,
}

#[derive(Debug, Clone)]
pub struct SqliteConnectOptions {
    file: PathBuf,
    foreign_keys: bool,
    read_only: bool,
    create: bool,
    journal: Option<SqliteJournalMode>,
}

impl Default for SqliteConnectOptions {
    fn default() -> Self {
        SqliteConnectOptions { file: ":memory:".into(), foreign_keys: true, read_only: false, create: false, journal: None }
    }
}

impl SqliteConnectOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn filename(mut self, file: impl AsRef<Path>) -> Self {
        self.file = file.as_ref().to_path_buf();
        self
    }

    pub fn foreign_keys(mut self, on: bool) -> Self {
        self.foreign_keys = on;
        self
    }

    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    pub fn create_if_missing(mut self, on: bool) -> Self {
        self.create = on;
        self
    }

    pub fn journal_mode(mut self, mode: SqliteJournalMode) -> Self {
        self.journal = Some(mode);
        self
    }

    fn open(&self) -> Result<Shared, Error> {
        let access = match (self.read_only, self.create) {
            (true, _) => ffi::SQLITE_OPEN_READONLY,
            (_, true) => ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE,
            _ => ffi::SQLITE_OPEN_READWRITE,
        };
        let shared = Shared::open(&self.file.to_string_lossy(), access)?;
        shared.run(if self.foreign_keys { "PRAGMA foreign_keys = ON" } else { "PRAGMA foreign_keys = OFF" }, &[], Some(0))?;
        match self.journal {
            Some(SqliteJournalMode::Wal) => shared.run("PRAGMA journal_mode = WAL", &[], Some(0))?,
            Some(SqliteJournalMode::Delete) => shared.run("PRAGMA journal_mode = DELETE", &[], Some(0))?,
            None => Default::default(),
        };
        Ok(shared)
    }
}

#[derive(Debug, Clone, Default)]
pub struct SqlitePoolOptions;

impl SqlitePoolOptions {
    pub fn new() -> Self {
        SqlitePoolOptions
    }

    /// There's always one.
    pub fn max_connections(self, _: u32) -> Self {
        self
    }

    pub async fn connect_with(self, options: SqliteConnectOptions) -> Result<SqlitePool, Error> {
        options.open().map(SqlitePool)
    }
}

// ------------------------------------------------------------- connections

/// Where a query can run.
pub trait Executor<'c> {
    fn shared(&self) -> &Shared;
}

#[derive(Clone)]
pub struct SqlitePool(Shared);

impl Executor<'_> for &SqlitePool {
    fn shared(&self) -> &Shared {
        &self.0
    }
}

impl SqlitePool {
    pub async fn begin(&self) -> Result<Transaction<'static, Sqlite>, Error> {
        self.0.run("BEGIN", &[], Some(0))?;
        Ok(Transaction { on: SqliteConnection(self.0.clone()), open: true, life: PhantomData })
    }

    pub async fn close(&self) {
        self.0.close();
    }

    /// A database from the bytes of its file, kept in memory.
    pub fn from_bytes(bytes: &[u8]) -> Result<SqlitePool, Error> {
        if bytes.len() < 100 || !bytes.starts_with(b"SQLite format 3\0") {
            return Err(other("that isn't a database"));
        }
        let shared = Shared::open(":memory:", ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE)?;
        {
            let raw = shared.lock()?;
            let size = bytes.len() as u64;
            // SAFETY: the copy is SQLite's own memory, `size` bytes of it, which
            // it frees (FREEONCLOSE), also when this fails
            let code = unsafe {
                let copy = ffi::sqlite3_malloc64(size).cast::<u8>();
                if copy.is_null() {
                    return Err(other("not enough memory for the database"));
                }
                ptr::copy_nonoverlapping(bytes.as_ptr(), copy, bytes.len());
                // a file in WAL mode can't be opened from memory: these two
                // bytes of its header say so
                *copy.add(18) = 1;
                *copy.add(19) = 1;
                let flags = ffi::SQLITE_DESERIALIZE_FREEONCLOSE | ffi::SQLITE_DESERIALIZE_RESIZEABLE;
                ffi::sqlite3_deserialize(raw.0, c"main".as_ptr().cast(), copy, size as i64, size as i64, flags as _)
            };
            if code != ffi::SQLITE_OK {
                return Err(problem(raw.0, code));
            }
        }
        shared.run("PRAGMA foreign_keys = ON", &[], Some(0))?;
        Ok(SqlitePool(shared))
    }

    /// Goes up with every row changed since it was opened.
    pub fn total_changes(&self) -> i64 {
        // SAFETY: an open handle
        self.0.lock().map_or(0, |raw| i64::from(unsafe { ffi::sqlite3_total_changes(raw.0) }))
    }
}

pub struct SqliteConnection(Shared);

impl Executor<'_> for &mut SqliteConnection {
    fn shared(&self) -> &Shared {
        &self.0
    }
}

#[allow(async_fn_in_trait)]
pub trait Connection: Sized {
    type Options;
    async fn connect_with(options: &Self::Options) -> Result<Self, Error>;
    async fn close(self) -> Result<(), Error>;
}

impl Connection for SqliteConnection {
    type Options = SqliteConnectOptions;

    async fn connect_with(options: &SqliteConnectOptions) -> Result<Self, Error> {
        options.open().map(SqliteConnection)
    }

    async fn close(self) -> Result<(), Error> {
        self.0.close();
        Ok(())
    }
}

/// Undone when it's dropped without `commit`.
pub struct Transaction<'c, DB> {
    on: SqliteConnection,
    open: bool,
    life: PhantomData<(&'c (), DB)>,
}

impl<DB> Transaction<'_, DB> {
    pub async fn commit(mut self) -> Result<(), Error> {
        // (when this fails, dropping it undoes everything)
        self.on.0.run("COMMIT", &[], Some(0))?;
        self.open = false;
        Ok(())
    }

    pub async fn rollback(mut self) -> Result<(), Error> {
        self.open = false;
        self.on.0.run("ROLLBACK", &[], Some(0)).map(|_| ())
    }
}

impl<DB> Drop for Transaction<'_, DB> {
    fn drop(&mut self) {
        if self.open {
            let _ = self.on.0.run("ROLLBACK", &[], Some(0));
        }
    }
}

impl<DB> Deref for Transaction<'_, DB> {
    type Target = SqliteConnection;

    fn deref(&self) -> &SqliteConnection {
        &self.on
    }
}

impl<DB> DerefMut for Transaction<'_, DB> {
    fn deref_mut(&mut self) -> &mut SqliteConnection {
        &mut self.on
    }
}
