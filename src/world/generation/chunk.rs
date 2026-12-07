use crate::world::{
    block::BlockId,
    chunk::{Chunk, ChunkPosition, CHUNK_SIZE, CHUNK_VOLUME},
};

use super::TerrainGenerator;

/// Number of dirt blocks directly below the grass surface.
pub const DIRT_DEPTH: i64 = 3;

/// Height of the water surface in world block coordinates.
pub const SEA_LEVEL: i64 = 40;

/// Builds block data for a chunk using the world's terrain height map.
pub struct ChunkGenerator {
    terrain: TerrainGenerator,
}

impl ChunkGenerator {
    /// Creates a chunk generator for a deterministic world seed.
    pub fn new(seed: i32) -> Self {
        Self {
            terrain: TerrainGenerator::new(seed),
        }
    }

    /// Generates all 16³ blocks for the requested chunk position.
    ///
    /// World coordinates are calculated as i64 so chunk coordinates do not
    /// overflow when multiplied by the chunk size.
    pub fn generate_chunk(&self, position: ChunkPosition) -> Chunk {
        let chunk_size = CHUNK_SIZE as i64;
        let world_origin_x = i64::from(position.x) * chunk_size;
        let world_origin_y = i64::from(position.y) * chunk_size;
        let world_origin_z = i64::from(position.z) * chunk_size;
        let mut blocks = [BlockId::Air; CHUNK_VOLUME];

        for local_z in 0..CHUNK_SIZE {
            for local_x in 0..CHUNK_SIZE {
                let world_x = world_origin_x + local_x as i64;
                let world_z = world_origin_z + local_z as i64;
                let surface_y = i64::from(self.terrain.height_at(world_x, world_z));

                for local_y in 0..CHUNK_SIZE {
                    let world_y = world_origin_y + local_y as i64;
                    let block = if world_y > surface_y {
                        if world_y <= SEA_LEVEL {
                            BlockId::Water
                        } else {
                            BlockId::Air
                        }
                    } else if world_y == surface_y {
                        BlockId::Grass
                    } else if world_y >= surface_y - DIRT_DEPTH {
                        BlockId::Dirt
                    } else {
                        BlockId::Stone
                    };

                    let index = local_x
                        + local_z * CHUNK_SIZE
                        + local_y * CHUNK_SIZE * CHUNK_SIZE;
                    blocks[index] = block;
                }
            }
        }

        Chunk::from_blocks(position, blocks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::chunk::LocalBlockPosition;

    fn find_surface_in_chunk(
        generator: &ChunkGenerator,
        chunk_position: ChunkPosition,
    ) -> (Chunk, LocalBlockPosition, i64) {
        let chunk = generator.generate_chunk(chunk_position);
        let origin_x = i64::from(chunk_position.x) * CHUNK_SIZE as i64;
        let origin_y = i64::from(chunk_position.y) * CHUNK_SIZE as i64;
        let origin_z = i64::from(chunk_position.z) * CHUNK_SIZE as i64;

        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let surface = i64::from(generator.terrain.height_at(
                    origin_x + x as i64,
                    origin_z + z as i64,
                ));
                let local_y = surface - origin_y;

                if ((DIRT_DEPTH + 1)..(CHUNK_SIZE as i64 - 1)).contains(&local_y) {
                    return (
                        chunk,
                        LocalBlockPosition::new(x, local_y as usize, z),
                        surface,
                    );
                }
            }
        }

        panic!("test chunk should contain a surface with enough blocks below it");
    }

    #[test]
    fn generated_chunk_contains_grass_dirt_stone_and_air() {
        let generator = ChunkGenerator::new(1234);
        let (chunk, surface, _) =
            find_surface_in_chunk(&generator, ChunkPosition::new(0, 2, 0));

        assert_eq!(chunk.get_block(surface), Some(BlockId::Grass));
        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(surface.x, surface.y - 1, surface.z)),
            Some(BlockId::Dirt)
        );
        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(surface.x, surface.y - 3, surface.z)),
            Some(BlockId::Dirt)
        );
        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(surface.x, surface.y - 4, surface.z)),
            Some(BlockId::Stone)
        );
        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(surface.x, surface.y + 1, surface.z)),
            Some(BlockId::Air)
        );
    }

    #[test]
    fn low_terrain_is_filled_with_water_up_to_sea_level() {
        let generator = ChunkGenerator::new(12345);
        let mut water_found = false;

        for chunk_z in -2..=2 {
            for chunk_x in -2..=2 {
                let chunk_position = ChunkPosition::new(chunk_x, 2, chunk_z);
                let chunk = generator.generate_chunk(chunk_position);
                let origin_x = i64::from(chunk_x) * CHUNK_SIZE as i64;
                let origin_y = i64::from(chunk_position.y) * CHUNK_SIZE as i64;
                let origin_z = i64::from(chunk_z) * CHUNK_SIZE as i64;

                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        let surface = i64::from(generator.terrain.height_at(
                            origin_x + x as i64,
                            origin_z + z as i64,
                        ));
                        if surface >= SEA_LEVEL {
                            continue;
                        }

                        let water_y = SEA_LEVEL - origin_y;
                        if (0..CHUNK_SIZE as i64).contains(&water_y) {
                            assert_eq!(
                                chunk.get_block(LocalBlockPosition::new(x, water_y as usize, z)),
                                Some(BlockId::Water)
                            );
                            water_found = true;
                        }
                    }
                }
            }
        }

        assert!(water_found, "test area should contain low terrain below sea level");
    }

    #[test]
    fn generation_is_deterministic_for_the_same_seed() {
        let generator = ChunkGenerator::new(9876);
        let position = ChunkPosition::new(-2, 2, 3);
        let first = generator.generate_chunk(position);
        let second = generator.generate_chunk(position);

        for z in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let local = LocalBlockPosition::new(x, y, z);
                    assert_eq!(first.get_block(local), second.get_block(local));
                }
            }
        }
    }

    #[test]
    fn negative_chunk_positions_generate_valid_surface_blocks() {
        let generator = ChunkGenerator::new(42);
        let position = ChunkPosition::new(-1, 2, -1);
        let chunk = generator.generate_chunk(position);
        let origin_x = i64::from(position.x) * CHUNK_SIZE as i64;
        let origin_y = i64::from(position.y) * CHUNK_SIZE as i64;
        let origin_z = i64::from(position.z) * CHUNK_SIZE as i64;

        let mut surface_blocks_found = 0;

        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let surface = i64::from(generator.terrain.height_at(
                    origin_x + x as i64,
                    origin_z + z as i64,
                ));
                let local_y = surface - origin_y;

                if (0..CHUNK_SIZE as i64).contains(&local_y) {
                    surface_blocks_found += 1;
                    assert_eq!(
                        chunk.get_block(LocalBlockPosition::new(x, local_y as usize, z)),
                        Some(BlockId::Grass)
                    );
                }
            }
        }

        assert!(surface_blocks_found > 0, "negative chunk should contain terrain surface");
    }
}
