//! The four resource kinds.

use serde::{Deserialize, Serialize};

/// The four resource kinds, in array and display order.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Resource {
    Food,
    Timber,
    Gold,
    Stone,
}

impl Resource {
    /// All resources in index order.
    pub const ALL: [Resource; 4] = [
        Resource::Food,
        Resource::Timber,
        Resource::Gold,
        Resource::Stone,
    ];

    /// Index into resource arrays (`Food` 0, `Timber` 1, `Gold` 2, `Stone` 3).
    pub const fn index(self) -> usize {
        match self {
            Resource::Food => 0,
            Resource::Timber => 1,
            Resource::Gold => 2,
            Resource::Stone => 3,
        }
    }

    /// Lower-case data-file key.
    pub const fn key(self) -> &'static str {
        match self {
            Resource::Food => "food",
            Resource::Timber => "timber",
            Resource::Gold => "gold",
            Resource::Stone => "stone",
        }
    }

    /// Parses a lower-case data-file key.
    pub fn from_key(k: &str) -> Option<Resource> {
        match k {
            "food" => Some(Resource::Food),
            "timber" => Some(Resource::Timber),
            "gold" => Some(Resource::Gold),
            "stone" => Some(Resource::Stone),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Resource;

    #[test]
    fn resource_index_key_and_all() {
        assert_eq!(Resource::ALL.len(), 4);
        assert_eq!(
            Resource::ALL,
            [
                Resource::Food,
                Resource::Timber,
                Resource::Gold,
                Resource::Stone
            ]
        );
        for (i, res) in Resource::ALL.iter().copied().enumerate() {
            assert_eq!(res.index(), i);
            assert_eq!(Resource::from_key(res.key()), Some(res));
        }
        assert_eq!(Resource::Food.key(), "food");
        assert_eq!(Resource::Timber.key(), "timber");
        assert_eq!(Resource::Gold.key(), "gold");
        assert_eq!(Resource::Stone.key(), "stone");
        assert_eq!(Resource::from_key("Food"), None);
        assert_eq!(Resource::from_key(""), None);
        assert_eq!(Resource::from_key("wood"), None);
    }

    #[test]
    fn resources_order_by_kind() {
        assert!(Resource::Food < Resource::Timber);
        assert!(Resource::Timber < Resource::Gold);
        assert!(Resource::Gold < Resource::Stone);
    }
}
