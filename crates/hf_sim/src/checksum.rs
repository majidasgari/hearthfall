//! Deterministic world checksums.

use crate::world::World;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Checksums the whole world: FNV-1a 64 over `postcard` bytes of the serialized world.
pub fn checksum(world: &World) -> u64 {
    let Ok(bytes) = postcard::to_allocvec(world) else {
        // Serializing `World` cannot fail for the built-in serde types; stay deterministic anyway.
        return 0;
    };
    fnv1a_64(&bytes)
}

/// FNV-1a 64 over arbitrary bytes.
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    #[test]
    fn fnv1a_known_vectors() {
        assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(b"hello"), 0xa430_d846_80aa_bd0b);
        assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn world_checksum_is_stable_and_changes_with_the_world() {
        let mut world = World::new(1);
        let before = world.checksum();
        let mut events = Vec::new();

        world.step(&[], &mut events);

        assert_ne!(before, world.checksum());
        assert_eq!(world.checksum(), world.checksum());
        assert_eq!(World::new(1).checksum(), World::new(1).checksum());
        assert_ne!(World::new(1).checksum(), World::new(2).checksum());
    }
}
