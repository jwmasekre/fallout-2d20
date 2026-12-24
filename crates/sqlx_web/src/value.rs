use std::sync::Arc;

use crate::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Value {
    fn kind(&self) -> &'static str {
        match self {
            Value::Null => "NULL",
            Value::Integer(_) => "INTEGER",
            Value::Real(_) => "REAL",
            Value::Text(_) => "TEXT",
            Value::Blob(_) => "BLOB",
        }
    }
}

/// What can be bound to a query.
pub trait Encode {
    fn encode(&self) -> Value;
}

impl<T: Encode + ?Sized> Encode for &T {
    fn encode(&self) -> Value {
        (**self).encode()
    }
}

impl<T: Encode> Encode for Option<T> {
    fn encode(&self) -> Value {
        self.as_ref().map_or(Value::Null, Encode::encode)
    }
}

impl Encode for str {
    fn encode(&self) -> Value {
        Value::Text(self.to_string())
    }
}

impl Encode for String {
    fn encode(&self) -> Value {
        Value::Text(self.clone())
    }
}

impl Encode for f64 {
    fn encode(&self) -> Value {
        Value::Real(*self)
    }
}

impl Encode for Vec<u8> {
    fn encode(&self) -> Value {
        Value::Blob(self.clone())
    }
}

/// What a column can be read as. As strict as sqlx: text isn't a number, and
/// only an `Option` can be NULL.
pub trait Decode: Sized {
    fn decode(value: &Value) -> Result<Self, String>;
}

fn mismatch<T>(wanted: &str, value: &Value) -> Result<T, String> {
    Err(match value {
        Value::Null => "unexpected null; try decoding as an `Option`".to_string(),
        v => format!("mismatched types; {wanted} is not compatible with SQL type `{}`", v.kind()),
    })
}

macro_rules! whole_numbers {
    ($($t:ty),*) => {$(
        impl Encode for $t {
            fn encode(&self) -> Value {
                Value::Integer(i64::from(*self))
            }
        }

        impl Decode for $t {
            fn decode(value: &Value) -> Result<Self, String> {
                match value {
                    Value::Integer(n) => <$t>::try_from(*n).map_err(|e| e.to_string()),
                    v => mismatch(stringify!($t), v),
                }
            }
        }
    )*};
}

whole_numbers!(i8, i16, i32, i64, u8, u16, u32);

impl Encode for bool {
    fn encode(&self) -> Value {
        Value::Integer(i64::from(*self))
    }
}

impl Decode for bool {
    fn decode(value: &Value) -> Result<Self, String> {
        match value {
            Value::Integer(n) => Ok(*n != 0),
            v => mismatch("bool", v),
        }
    }
}

impl Decode for f64 {
    fn decode(value: &Value) -> Result<Self, String> {
        match value {
            Value::Real(n) => Ok(*n),
            v => mismatch("f64", v),
        }
    }
}

impl Decode for String {
    fn decode(value: &Value) -> Result<Self, String> {
        match value {
            Value::Text(t) => Ok(t.clone()),
            v => mismatch("String", v),
        }
    }
}

impl Decode for Vec<u8> {
    fn decode(value: &Value) -> Result<Self, String> {
        match value {
            Value::Blob(b) => Ok(b.clone()),
            v => mismatch("Vec<u8>", v),
        }
    }
}

impl<T: Decode> Decode for Option<T> {
    fn decode(value: &Value) -> Result<Self, String> {
        match value {
            Value::Null => Ok(None),
            v => T::decode(v).map(Some),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SqliteRow {
    pub(crate) names: Arc<Vec<String>>,
    pub(crate) values: Vec<Value>,
}

/// A column by its name or number.
pub trait ColumnIndex {
    fn find(&self, row: &SqliteRow) -> Result<usize, Error>;
}

impl ColumnIndex for str {
    fn find(&self, row: &SqliteRow) -> Result<usize, Error> {
        // (of two with the same name sqlx takes the last)
        row.names.iter().rposition(|n| n == self).ok_or_else(|| Error::ColumnNotFound(self.to_string()))
    }
}

impl ColumnIndex for usize {
    fn find(&self, row: &SqliteRow) -> Result<usize, Error> {
        if *self < row.values.len() {
            Ok(*self)
        } else {
            Err(Error::ColumnNotFound(self.to_string()))
        }
    }
}

impl<T: ColumnIndex + ?Sized> ColumnIndex for &T {
    fn find(&self, row: &SqliteRow) -> Result<usize, Error> {
        (**self).find(row)
    }
}

pub trait Row {
    fn try_get<T: Decode, I: ColumnIndex>(&self, index: I) -> Result<T, Error>;

    /// Panics where `try_get` gives an error.
    fn get<T: Decode, I: ColumnIndex>(&self, index: I) -> T {
        self.try_get(index).unwrap()
    }
}

impl Row for SqliteRow {
    fn try_get<T: Decode, I: ColumnIndex>(&self, index: I) -> Result<T, Error> {
        let i = index.find(self)?;
        T::decode(&self.values[i]).map_err(|problem| Error::ColumnDecode { index: format!("{:?}", self.names[i]), problem })
    }
}
