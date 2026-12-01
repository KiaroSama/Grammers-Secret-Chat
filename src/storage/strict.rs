//! Reject ambiguous persisted identities before any snapshot can be rewritten.

use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    fmt,
    marker::PhantomData,
};

use serde::{Deserialize, Deserializer, de};

pub(crate) fn deserialize_unique_map<'de, D, K, V>(
    deserializer: D,
) -> Result<BTreeMap<K, V>, D::Error>
where
    D: Deserializer<'de>,
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
{
    deserialize_unique_map_with(
        deserializer,
        "a map with unique persisted identities",
        "duplicate persisted map identity",
        DuplicateCheck::BeforeValue,
    )
}

#[derive(Clone, Copy)]
pub(crate) enum DuplicateCheck {
    BeforeValue,
    AfterValue,
}

pub(crate) fn deserialize_unique_map_with<'de, D, K, V>(
    deserializer: D,
    expected: &'static str,
    duplicate: &'static str,
    check: DuplicateCheck,
) -> Result<BTreeMap<K, V>, D::Error>
where
    D: Deserializer<'de>,
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
{
    struct UniqueMap<K, V> {
        expected: &'static str,
        duplicate: &'static str,
        check: DuplicateCheck,
        types: PhantomData<(K, V)>,
    }

    impl<'de, K, V> de::Visitor<'de> for UniqueMap<K, V>
    where
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
    {
        type Value = BTreeMap<K, V>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str(self.expected)
        }

        fn visit_map<A: de::MapAccess<'de>>(self, mut input: A) -> Result<Self::Value, A::Error> {
            let mut entries = BTreeMap::new();
            while let Some(key) = input.next_key()? {
                match entries.entry(key) {
                    Entry::Vacant(entry) => {
                        entry.insert(input.next_value()?);
                    }
                    Entry::Occupied(_) => {
                        if matches!(self.check, DuplicateCheck::AfterValue) {
                            let _: V = input.next_value()?;
                        }
                        return Err(de::Error::custom(self.duplicate));
                    }
                }
            }
            Ok(entries)
        }
    }

    deserializer.deserialize_map(UniqueMap {
        expected,
        duplicate,
        check,
        types: PhantomData,
    })
}

pub(crate) fn deserialize_unique_set<'de, D, T>(deserializer: D) -> Result<BTreeSet<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Ord,
{
    struct UniqueSet<T>(PhantomData<T>);

    impl<'de, T: Deserialize<'de> + Ord> de::Visitor<'de> for UniqueSet<T> {
        type Value = BTreeSet<T>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a set of unique persisted identities")
        }

        fn visit_seq<A: de::SeqAccess<'de>>(self, mut input: A) -> Result<Self::Value, A::Error> {
            let mut entries = BTreeSet::new();
            while let Some(value) = input.next_element()? {
                if !entries.insert(value) {
                    return Err(de::Error::custom("duplicate persisted set identity"));
                }
            }
            Ok(entries)
        }
    }

    deserializer.deserialize_seq(UniqueSet(PhantomData))
}

pub(crate) fn unique_map_from_slice<'de, K, V>(
    bytes: &'de [u8],
) -> serde_json::Result<BTreeMap<K, V>>
where
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
{
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let entries = deserialize_unique_map(&mut decoder)?;
    decoder.end()?;
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_map_preserves_duplicate_value_error_order() {
        let raw = br#"{"1":2,"1":"not an integer"}"#;
        let decode = |check| {
            let mut json = serde_json::Deserializer::from_slice(raw);
            deserialize_unique_map_with::<_, i64, i64>(
                &mut json,
                "unique integer keys",
                "duplicate identity",
                check,
            )
        };
        assert!(
            decode(DuplicateCheck::BeforeValue)
                .is_err_and(|e| e.to_string().starts_with("duplicate identity"))
        );
        assert!(
            decode(DuplicateCheck::AfterValue)
                .is_err_and(|e| e.to_string().starts_with("invalid type"))
        );
    }
}
