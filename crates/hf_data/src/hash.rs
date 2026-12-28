//! Stable content hash of the loaded definitions.

use crate::GameData;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a 64 over the postcard serialization of `data`.
pub fn data_hash(data: &GameData) -> u64 {
    let Ok(bytes) = postcard::to_allocvec(data) else {
        return FNV_OFFSET_BASIS;
    };
    bytes.iter().fold(FNV_OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

#[cfg(test)]
mod tests {
    use super::data_hash;
    use crate::load_from_str;

    const UNITS: &str = "[[unit]]\nid = \"x\"\nname = \"X\"\nera = 1\ncost = { food = 1 }\nhp = 10\nattack = 0\narmor_melee = 0\narmor_pierce = 0\nrange = 0\nreload_ms = 0\nspeed = 100\nline = \"x\"\nsight = 1\n";
    const NODES: &str = "[[node]]\nid = \"tree\"\nname = \"Tree\"\nyields = \"timber\"\namount = 100\nrate = 380\nblocks = true\nspeed = 0\n";

    #[test]
    fn hash_is_stable_and_sensitive_to_data() {
        let first = load_from_str(UNITS, "", NODES).unwrap();
        let second = load_from_str(UNITS, "", NODES).unwrap();
        assert_eq!(data_hash(&first), data_hash(&second));

        let changed = load_from_str(&UNITS.replace("hp = 10", "hp = 11"), "", NODES).unwrap();
        assert_ne!(data_hash(&first), data_hash(&changed));

        let nodes = NODES.replace("amount = 100", "amount = 101");
        let changed = load_from_str(UNITS, "", &nodes).unwrap();
        assert_ne!(data_hash(&first), data_hash(&changed));
    }
}
