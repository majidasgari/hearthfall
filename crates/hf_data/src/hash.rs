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
    const BUILDINGS: &str = "[[building]]\nid = \"b\"\nname = \"B\"\nera = 1\nbuild_s = 1\nhp = 10\nw = 1\nh = 1\nsight = 1\n";
    const NODES: &str = "[[node]]\nid = \"tree\"\nname = \"Tree\"\nyields = \"timber\"\namount = 100\nrate = 380\nblocks = true\nspeed = 0\n";
    const TECHS: &str = "[[tech]]\nid = \"t\"\nname = \"T\"\nera = 1\nbuilding = \"b\"\ncost = { food = 1 }\nresearch_s = 1\n";
    const FACTIONS: &str = "";

    const FACTION_UNITS: &str = "[[unit]]\nid = \"u\"\nname = \"U\"\nera = 3\nfrom = \"keep\"\ncost = { food = 1 }\ntrain_s = 1\nhp = 10\nattack = 1\narmor_melee = 0\narmor_pierce = 0\nrange = 0\nreload_ms = 1000\nspeed = 100\nline = \"u\"\nupgrades_to = \"u4\"\nsight = 1\n\n[[unit]]\nid = \"u4\"\nname = \"U4\"\nera = 4\ncost = { food = 1 }\nhp = 10\nattack = 1\narmor_melee = 0\narmor_pierce = 0\nrange = 0\nreload_ms = 1000\nspeed = 100\nline = \"u\"\nsight = 1\n";
    const FACTION_BUILDINGS: &str = "[[building]]\nid = \"keep\"\nname = \"Keep\"\nera = 3\nbuild_s = 1\nhp = 10\nw = 1\nh = 1\nsight = 1\ntrains = [\"u\"]\n";
    const FACTION_TECHS: &str = "[[tech]]\nid = \"t3\"\nname = \"T3\"\nera = 3\nbuilding = \"keep\"\ncost = { food = 1 }\nresearch_s = 1\n\n[[tech]]\nid = \"t4\"\nname = \"T4\"\nera = 4\nbuilding = \"keep\"\ncost = { food = 1 }\nresearch_s = 1\n";
    const FACTION: &str = "[[faction]]\nid = \"f\"\nname = \"F\"\nunit = \"u\"\nunit_upgrade = \"u4\"\ntech_3 = \"t3\"\ntech_4 = \"t4\"\neffects = [{ stat = \"cost_permille\", op = \"mul_permille\", value = 0, tags = [], res = \"food\" }]\n";

    #[test]
    fn hash_is_stable_and_sensitive_to_data() {
        let first = load_from_str(UNITS, BUILDINGS, NODES, TECHS, FACTIONS).unwrap();
        let second = load_from_str(UNITS, BUILDINGS, NODES, TECHS, FACTIONS).unwrap();
        assert_eq!(data_hash(&first), data_hash(&second));

        let changed = load_from_str(
            &UNITS.replace("hp = 10", "hp = 11"),
            BUILDINGS,
            NODES,
            TECHS,
            FACTIONS,
        )
        .unwrap();
        assert_ne!(data_hash(&first), data_hash(&changed));

        let nodes = NODES.replace("amount = 100", "amount = 101");
        let changed = load_from_str(UNITS, BUILDINGS, &nodes, TECHS, FACTIONS).unwrap();
        assert_ne!(data_hash(&first), data_hash(&changed));

        let techs = TECHS.replace("research_s = 1", "research_s = 2");
        let changed = load_from_str(UNITS, BUILDINGS, NODES, &techs, FACTIONS).unwrap();
        assert_ne!(data_hash(&first), data_hash(&changed));
    }

    #[test]
    fn faction_changes_affect_hash() {
        let first =
            load_from_str(FACTION_UNITS, FACTION_BUILDINGS, "", FACTION_TECHS, FACTION).unwrap();
        let renamed = FACTION.replace("name = \"F\"", "name = \"G\"");
        let changed = load_from_str(
            FACTION_UNITS,
            FACTION_BUILDINGS,
            "",
            FACTION_TECHS,
            &renamed,
        )
        .unwrap();
        assert_ne!(data_hash(&first), data_hash(&changed));
        let other_res = FACTION.replace("res = \"food\"", "res = \"stone\"");
        let changed = load_from_str(
            FACTION_UNITS,
            FACTION_BUILDINGS,
            "",
            FACTION_TECHS,
            &other_res,
        )
        .unwrap();
        assert_ne!(data_hash(&first), data_hash(&changed));
    }
}
