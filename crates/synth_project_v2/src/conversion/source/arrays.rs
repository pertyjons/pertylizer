//! Shared bounded source-array admission before owner-specific interpretation.
use serde::{
    Deserializer,
    de::{self, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::fmt;

#[derive(Debug, thiserror::Error)]
pub(crate) enum SourceArrayError {
    #[error("source array exceeds its trusted row limit")]
    Limit,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

pub(crate) fn bounded_array(text: &str, limit: usize) -> Result<Vec<&RawValue>, SourceArrayError> {
    struct Rows {
        limit: usize,
        exceeded: bool,
    }
    impl<'de> Visitor<'de> for &mut Rows {
        type Value = Vec<&'de RawValue>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a bounded source array")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
            let mut rows = Vec::new();
            while let Some(row) = access.next_element::<&RawValue>()? {
                if rows.len() >= self.limit {
                    self.exceeded = true;
                    return Err(de::Error::custom("source row limit"));
                }
                rows.push(row);
            }
            Ok(rows)
        }
    }
    let mut reader = serde_json::Deserializer::from_str(text);
    let mut rows = Rows {
        limit,
        exceeded: false,
    };
    let result = reader.deserialize_seq(&mut rows);
    if rows.exceeded {
        return Err(SourceArrayError::Limit);
    }
    let result = result?;
    reader.end()?;
    Ok(result)
}
