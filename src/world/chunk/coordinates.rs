/// Position of a chunk in the world, measured in chunk coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChunkPosition {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl ChunkPosition {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
}

/// Position of a block in world-space block coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WorldBlockPosition {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl WorldBlockPosition {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Splits world coordinates into a chunk position and a local block position.
    /// Euclidean division keeps local coordinates in 0..CHUNK_SIZE for negatives too.
    pub fn to_chunk_and_local(self) -> (ChunkPosition, LocalBlockPosition) {
        let size = super::chunk::CHUNK_SIZE as i32;

        let chunk = ChunkPosition::new(
            self.x.div_euclid(size),
            self.y.div_euclid(size),
            self.z.div_euclid(size),
        );
        let local = LocalBlockPosition::new(
            self.x.rem_euclid(size) as usize,
            self.y.rem_euclid(size) as usize,
            self.z.rem_euclid(size) as usize,
        );

        (chunk, local)
    }
}

/// Position of a block relative to the origin of its chunk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LocalBlockPosition {
    pub x: usize,
    pub y: usize,
    pub z: usize,
}

impl LocalBlockPosition {
    pub const fn new(x: usize, y: usize, z: usize) -> Self {
        Self { x, y, z }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positive_world_coordinates_are_split_correctly() {
        let (chunk, local) = WorldBlockPosition::new(18, 4, 31).to_chunk_and_local();

        assert_eq!(chunk, ChunkPosition::new(1, 0, 1));
        assert_eq!(local, LocalBlockPosition::new(2, 4, 15));
    }

    #[test]
    fn negative_world_coordinates_use_euclidean_coordinates() {
        let (chunk, local) = WorldBlockPosition::new(-1, -16, -17).to_chunk_and_local();

        assert_eq!(chunk, ChunkPosition::new(-1, -1, -2));
        assert_eq!(local, LocalBlockPosition::new(15, 0, 15));
    }
}
