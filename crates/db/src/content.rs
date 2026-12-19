//! Generic table access for the content editor: look at any table, add,
//! change and delete rows, and load rows from a CSV file.
//!
//! Table and column names always come from the database's own catalogue
//! (never from typed text), and values are always bound, so nothing typed in
//! the editor reaches the SQL as code.

use sqlx::query::Query;
use sqlx::sqlite::SqliteArguments;
use sqlx::{Row, Sqlite};

use crate::{Db, DbError};

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob,
}

impl Cell {
    /// What the grid and the edit form show.
    pub fn display(&self) -> String {
        match self {
            Cell::Null => String::new(),
            Cell::Int(i) => i.to_string(),
            Cell::Real(r) => r.to_string(),
            Cell::Text(t) => t.clone(),
            Cell::Blob => "<blob>".to_string(),
        }
    }

    fn from_typed(kind: &str, text: Option<String>) -> Cell {
        match (kind, text) {
            ("null", _) | (_, None) => Cell::Null,
            ("integer", Some(t)) => t.parse().map(Cell::Int).unwrap_or(Cell::Text(t)),
            ("real", Some(t)) => t.parse().map(Cell::Real).unwrap_or(Cell::Text(t)),
            ("blob", _) => Cell::Blob,
            (_, Some(t)) => Cell::Text(t),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignKey {
    pub table: String,
    pub column: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Integer,
    Real,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnInfo {
    pub name: String,
    pub sql_type: String,
    pub not_null: bool,
    pub primary_key: bool,
    pub has_default: bool,
    pub foreign_key: Option<ForeignKey>,
}

impl ColumnInfo {
    /// By SQLite's affinity rules, from the declared type.
    pub fn kind(&self) -> ColumnKind {
        let t = self.sql_type.to_uppercase();
        if t.contains("INT") {
            ColumnKind::Integer
        } else if t.contains("REAL") || t.contains("FLOA") || t.contains("DOUB") {
            ColumnKind::Real
        } else {
            ColumnKind::Text
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableData {
    pub columns: Vec<ColumnInfo>,
    /// (rowid, cells in column order)
    pub rows: Vec<(i64, Vec<Cell>)>,
    /// Rows matching the search, ignoring paging.
    pub total: i64,
}

/// Turns what was typed into a value for a column. `Ok(None)` means "leave
/// it unset": the column default (or NULL, or the next id) applies on insert.
pub fn input_to_cell(column: &ColumnInfo, text: &str, updating: bool) -> Result<Option<Cell>, String> {
    let kind = column.kind();
    if text.trim().is_empty() {
        if !updating {
            return Ok(None);
        }
        return match (column.not_null, kind) {
            (false, _) => Ok(Some(Cell::Null)),
            (true, ColumnKind::Text) => Ok(Some(Cell::Text(String::new()))),
            (true, _) => Err(format!("{} needs a value", column.name)),
        };
    }
    match kind {
        ColumnKind::Integer => text
            .trim()
            .parse::<i64>()
            .map(|i| Some(Cell::Int(i)))
            .map_err(|_| format!("{} must be a whole number", column.name)),
        ColumnKind::Real => text
            .trim()
            .parse::<f64>()
            .map(|r| Some(Cell::Real(r)))
            .map_err(|_| format!("{} must be a number", column.name)),
        ColumnKind::Text => Ok(Some(Cell::Text(text.to_string()))),
    }
}

/// Reads CSV text (quoted fields, doubled quotes, commas and line breaks
/// inside quotes) into rows of fields. A leading byte-order mark is dropped
/// and blank lines are skipped.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let mut any = false;
    while let Some(c) = chars.next() {
        any = true;
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                if !(row.len() == 1 && row[0].is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            _ => field.push(c),
        }
    }
    if any && (!field.is_empty() || !row.is_empty()) {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn bind_cell<'q>(q: Query<'q, Sqlite, SqliteArguments<'q>>, cell: &Cell) -> Query<'q, Sqlite, SqliteArguments<'q>> {
    match cell {
        Cell::Int(i) => q.bind(*i),
        Cell::Real(r) => q.bind(*r),
        Cell::Text(t) => q.bind(t.clone()),
        Cell::Null | Cell::Blob => q.bind(None::<i64>),
    }
}

impl Db {
    /// The tables worth editing (not SQLite's own or the migration log).
    pub async fn content_tables(&self) -> Result<Vec<String>, DbError> {
        let rows = sqlx::query(
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '\\_sqlx%' ESCAPE '\\' ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut names = Vec::new();
        for r in &rows {
            names.push(r.try_get::<String, _>("name")?);
        }
        Ok(names)
    }

    async fn checked_table(&self, table: &str) -> Result<String, DbError> {
        if self.content_tables().await?.iter().any(|t| t == table) {
            Ok(quote(table))
        } else {
            Err(DbError::NotFound(format!("table {table}")))
        }
    }

    pub async fn content_columns(&self, table: &str) -> Result<Vec<ColumnInfo>, DbError> {
        let quoted = self.checked_table(table).await?;
        let info = sqlx::query(&format!("PRAGMA table_info({quoted})")).fetch_all(&self.pool).await?;
        let keys = sqlx::query(&format!("PRAGMA foreign_key_list({quoted})")).fetch_all(&self.pool).await?;
        let mut foreign: Vec<(String, ForeignKey)> = Vec::new();
        for k in &keys {
            let from: String = k.try_get("from")?;
            let target: String = k.try_get("table")?;
            let to: Option<String> = k.try_get("to")?;
            foreign.push((from, ForeignKey { table: target, column: to.unwrap_or_else(|| "id".to_string()) }));
        }
        let mut columns = Vec::new();
        for r in &info {
            let name: String = r.try_get("name")?;
            let foreign_key = foreign.iter().find(|(f, _)| *f == name).map(|(_, k)| k.clone());
            columns.push(ColumnInfo {
                sql_type: r.try_get::<Option<String>, _>("type")?.unwrap_or_default(),
                not_null: r.try_get::<i64, _>("notnull")? != 0,
                primary_key: r.try_get::<i64, _>("pk")? != 0,
                has_default: r.try_get::<Option<String>, _>("dflt_value")?.is_some(),
                foreign_key,
                name,
            });
        }
        Ok(columns)
    }

    /// One page of rows. `search` matches any column as text.
    pub async fn content_rows(&self, table: &str, search: &str, offset: i64, limit: i64) -> Result<TableData, DbError> {
        let quoted = self.checked_table(table).await?;
        let columns = self.content_columns(table).await?;
        let search = search.trim();
        let filter = if search.is_empty() {
            String::new()
        } else {
            let parts: Vec<String> = columns
                .iter()
                .map(|c| format!("CAST({} AS TEXT) LIKE ?1", quote(&c.name)))
                .collect();
            format!(" WHERE {}", parts.join(" OR "))
        };
        let pattern = format!("%{search}%");

        let count_sql = format!("SELECT COUNT(*) AS n FROM {quoted}{filter}");
        let mut count = sqlx::query(&count_sql);
        if !search.is_empty() {
            count = count.bind(pattern.clone());
        }
        let total: i64 = count.fetch_one(&self.pool).await?.try_get("n")?;

        let mut select = String::from("rowid AS rid");
        for (i, c) in columns.iter().enumerate() {
            let q = quote(&c.name);
            select.push_str(&format!(", typeof({q}) AS t{i}, CAST({q} AS TEXT) AS v{i}"));
        }
        let sql = format!(
            "SELECT {select} FROM {quoted}{filter} ORDER BY rowid LIMIT {} OFFSET {}",
            limit.max(1),
            offset.max(0)
        );
        let mut query = sqlx::query(&sql);
        if !search.is_empty() {
            query = query.bind(pattern);
        }
        let fetched = query.fetch_all(&self.pool).await?;
        let mut rows = Vec::new();
        for r in &fetched {
            let rid: i64 = r.try_get("rid")?;
            let mut cells = Vec::new();
            for i in 0..columns.len() {
                let kind: String = r.try_get(format!("t{i}").as_str())?;
                let text: Option<String> = r.try_get(format!("v{i}").as_str())?;
                cells.push(Cell::from_typed(&kind, text));
            }
            rows.push((rid, cells));
        }
        Ok(TableData { columns, rows, total })
    }

    /// Choices for a foreign key column: (value, label), labelled with the
    /// target table's name or title column when it has one.
    pub async fn content_options(&self, key: &ForeignKey) -> Result<Vec<(String, String)>, DbError> {
        let quoted = self.checked_table(&key.table).await?;
        let columns = self.content_columns(&key.table).await?;
        if !columns.iter().any(|c| c.name == key.column) {
            return Err(DbError::NotFound(format!("column {}.{}", key.table, key.column)));
        }
        let label = ["name", "title", "label"]
            .iter()
            .find_map(|w| columns.iter().find(|c| c.name == *w))
            .or_else(|| {
                columns
                    .iter()
                    .find(|c| c.kind() == ColumnKind::Text && !c.primary_key && c.name != key.column)
            })
            .map(|c| c.name.clone());
        let key_q = quote(&key.column);
        let label_q = label.map(|l| quote(&l)).unwrap_or_else(|| key_q.clone());
        let sql = format!(
            "SELECT CAST({key_q} AS TEXT) AS k, CAST({label_q} AS TEXT) AS l FROM {quoted} ORDER BY l LIMIT 5000"
        );
        let rows = sqlx::query(&sql).fetch_all(&self.pool).await?;
        let mut out = Vec::new();
        for r in &rows {
            let k: Option<String> = r.try_get("k")?;
            let l: Option<String> = r.try_get("l")?;
            if let Some(k) = k {
                out.push((k.clone(), l.unwrap_or(k)));
            }
        }
        Ok(out)
    }

    /// Adds a row with the given values; returns its rowid.
    pub async fn content_insert(&self, table: &str, values: &[(String, Cell)]) -> Result<i64, DbError> {
        let quoted = self.checked_table(table).await?;
        let columns = self.content_columns(table).await?;
        let mut tx = self.pool.begin().await?;
        let id = insert_in(&mut tx, &quoted, &columns, values).await?;
        tx.commit().await?;
        Ok(id)
    }

    pub async fn content_update(&self, table: &str, rowid: i64, values: &[(String, Cell)]) -> Result<(), DbError> {
        let quoted = self.checked_table(table).await?;
        let columns = self.content_columns(table).await?;
        if values.is_empty() {
            return Ok(());
        }
        let mut sets = Vec::new();
        for (name, _) in values {
            if !columns.iter().any(|c| c.name == *name) {
                return Err(DbError::NotFound(format!("column {name}")));
            }
            sets.push(format!("{} = ?", quote(name)));
        }
        let sql = format!("UPDATE {quoted} SET {} WHERE rowid = ?", sets.join(", "));
        let mut q = sqlx::query(&sql);
        for (_, cell) in values {
            q = bind_cell(q, cell);
        }
        q.bind(rowid).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn content_delete(&self, table: &str, rowid: i64) -> Result<(), DbError> {
        let quoted = self.checked_table(table).await?;
        sqlx::query(&format!("DELETE FROM {quoted} WHERE rowid = ?"))
            .bind(rowid)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Loads CSV rows into a table in one step: all of them or none. The
    /// first line names the columns (any subset, any order). Returns the
    /// number of rows added.
    pub async fn content_import_csv(&self, table: &str, text: &str) -> Result<usize, DbError> {
        let quoted = self.checked_table(table).await?;
        let columns = self.content_columns(table).await?;
        let mut rows = parse_csv(text).into_iter();
        let header = rows.next().ok_or_else(|| DbError::Invalid("the file is empty".to_string()))?;
        let mut mapped: Vec<&ColumnInfo> = Vec::new();
        for name in &header {
            let found = columns.iter().find(|c| c.name.eq_ignore_ascii_case(name.trim()));
            match found {
                Some(c) => mapped.push(c),
                None => {
                    return Err(DbError::Invalid(format!(
                        "column '{}' is not in {table} (columns: {})",
                        name.trim(),
                        columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")
                    )))
                }
            }
        }
        let mut tx = self.pool.begin().await?;
        let mut count = 0;
        for (n, fields) in rows.enumerate() {
            let line = n + 2;
            let mut values = Vec::new();
            for (column, field) in mapped.iter().zip(fields.iter()) {
                match input_to_cell(column, field, false) {
                    Ok(Some(cell)) => values.push((column.name.clone(), cell)),
                    Ok(None) => {}
                    Err(message) => return Err(DbError::Invalid(format!("line {line}: {message}"))),
                }
            }
            insert_in(&mut tx, &quoted, &columns, &values)
                .await
                .map_err(|e| DbError::Invalid(format!("line {line}: {e}")))?;
            count += 1;
        }
        tx.commit().await?;
        Ok(count)
    }

    /// Folds the write-ahead log into the main file, so a copy of the file
    /// taken now is complete.
    pub async fn checkpoint(&self) -> Result<(), DbError> {
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").fetch_all(&self.pool).await?;
        Ok(())
    }
}

async fn insert_in(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    quoted: &str,
    columns: &[ColumnInfo],
    values: &[(String, Cell)],
) -> Result<i64, DbError> {
    let mut names = Vec::new();
    for (name, _) in values {
        if !columns.iter().any(|c| c.name == *name) {
            return Err(DbError::NotFound(format!("column {name}")));
        }
        names.push(quote(name));
    }
    let sql = if values.is_empty() {
        format!("INSERT INTO {quoted} DEFAULT VALUES")
    } else {
        let marks = vec!["?"; values.len()].join(", ");
        format!("INSERT INTO {quoted} ({}) VALUES ({marks})", names.join(", "))
    };
    let mut q = sqlx::query(&sql);
    for (_, cell) in values {
        q = bind_cell(q, cell);
    }
    let result = q.execute(&mut **tx).await?;
    Ok(result.last_insert_rowid())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(name: &str, sql_type: &str, not_null: bool) -> ColumnInfo {
        ColumnInfo {
            name: name.to_string(),
            sql_type: sql_type.to_string(),
            not_null,
            primary_key: false,
            has_default: false,
            foreign_key: None,
        }
    }

    #[test]
    fn declared_types_pick_the_kind() {
        assert_eq!(column("a", "INTEGER", false).kind(), ColumnKind::Integer);
        assert_eq!(column("a", "BIGINT", false).kind(), ColumnKind::Integer);
        assert_eq!(column("a", "REAL", false).kind(), ColumnKind::Real);
        assert_eq!(column("a", "TEXT", false).kind(), ColumnKind::Text);
        assert_eq!(column("a", "", false).kind(), ColumnKind::Text);
    }

    #[test]
    fn typed_input_becomes_values() {
        let int = column("n", "INTEGER", true);
        assert_eq!(input_to_cell(&int, " 12 ", false), Ok(Some(Cell::Int(12))));
        assert!(input_to_cell(&int, "twelve", false).is_err());
        assert_eq!(input_to_cell(&int, "", false), Ok(None)); // insert: leave unset
        assert!(input_to_cell(&int, "", true).is_err()); // update: it is required
        let text = column("t", "TEXT", false);
        assert_eq!(input_to_cell(&text, "hi there", false), Ok(Some(Cell::Text("hi there".into()))));
        assert_eq!(input_to_cell(&text, "", true), Ok(Some(Cell::Null)));
        let required = column("t", "TEXT", true);
        assert_eq!(input_to_cell(&required, "", true), Ok(Some(Cell::Text(String::new()))));
        let real = column("r", "REAL", false);
        assert_eq!(input_to_cell(&real, "2.5", false), Ok(Some(Cell::Real(2.5))));
    }

    #[test]
    fn csv_handles_quotes_commas_and_line_breaks() {
        let rows = parse_csv("\u{feff}id,name,description\r\n1,\"Hello, world\",\"line one\nline two\"\r\n\r\n2,\"say \"\"hi\"\"\",\n3,last,x");
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0], vec!["id", "name", "description"]);
        assert_eq!(rows[1], vec!["1", "Hello, world", "line one\nline two"]);
        assert_eq!(rows[2], vec!["2", "say \"hi\"", ""]);
        assert_eq!(rows[3], vec!["3", "last", "x"]);
        assert!(parse_csv("").is_empty());
    }

    #[test]
    fn identifiers_are_quoted() {
        assert_eq!(quote("perks"), "\"perks\"");
        assert_eq!(quote("we\"ird"), "\"we\"\"ird\"");
    }

    #[test]
    fn cells_show_what_they_hold() {
        assert_eq!(Cell::Null.display(), "");
        assert_eq!(Cell::Int(4).display(), "4");
        assert_eq!(Cell::Text("x".into()).display(), "x");
        assert_eq!(Cell::from_typed("integer", Some("7".into())), Cell::Int(7));
        assert_eq!(Cell::from_typed("null", None), Cell::Null);
    }
}
