use std::fmt;

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    RowNotFound,
    ColumnNotFound(String),
    ColumnDecode { index: String, problem: String },
    Database { code: i32, message: String },
    PoolClosed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::RowNotFound => f.write_str("no rows returned by a query that expected to return at least one row"),
            Error::ColumnNotFound(name) => write!(f, "no column found for name: {name}"),
            Error::ColumnDecode { index, problem } => write!(f, "error occurred while decoding column {index}: {problem}"),
            Error::Database { code, message } => write!(f, "error returned from database: (code: {code}) {message}"),
            Error::PoolClosed => f.write_str("attempted to acquire a connection on a closed pool"),
        }
    }
}

impl std::error::Error for Error {}
