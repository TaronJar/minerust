use crate::world::{
    block::BlockId,
    chunk::{Chunk, ChunkPosition, CHUNK_SIZE, CHUNK_VOLUME},
};

use super::{Biome, TerrainGenerator};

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
                let biome = self.terrain.biome_at(world_x, world_z);

                for local_y in 0..CHUNK_SIZE {
                    let world_y = world_origin_y + local_y as i64;
                    let block = if world_y > surface_y {
                        if world_y <= SEA_LEVEL {
                            BlockId::Water
                        } else {
                            BlockId::Air
                        }
                    } else if world_y == surface_y {
                        match biome {
                            Biome::Desert => BlockId::Sand,
                            Biome::Mountains => BlockId::Stone,
                            Biome::Plains | Biome::Forest => BlockId::Grass,
                        }
                    } else if world_y >= surface_y - DIRT_DEPTH {
                        match biome {
                            Biome::Desert => BlockId::Sand,
                            Biome::Mountains => BlockId::Stone,
                            Biome::Plains | Biome::Forest => BlockId::Dirt,
                        }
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

        self.generate_trees(world_origin_x, world_origin_y, world_origin_z, &mut blocks);

        Chunk::from_blocks(position, blocks)
    }

    /// Adds deterministic oak trees, including parts that cross chunk boundaries.
    fn generate_trees(
        &self,
        origin_x: i64,
        origin_y: i64,
        origin_z: i64,
        blocks: &mut [BlockId; CHUNK_VOLUME],
    ) {
        const TREE_SPACING: i64 = 9;
        const TREE_MARGIN: i64 = 2;

        let min_cell_x = (origin_x - TREE_MARGIN).div_euclid(TREE_SPACING);
        let max_cell_x = (origin_x + CHUNK_SIZE as i64 - 1 + TREE_MARGIN)
            .div_euclid(TREE_SPACING);
        let min_cell_z = (origin_z - TREE_MARGIN).div_euclid(TREE_SPACING);
        let max_cell_z = (origin_z + CHUNK_SIZE as i64 - 1 + TREE_MARGIN)
            .div_euclid(TREE_SPACING);

        for cell_z in min_cell_z..=max_cell_z {
            for cell_x in min_cell_x..=max_cell_x {
                let hash = tree_hash(cell_x, cell_z);
                if hash % 100 >= 72 {
                    continue;
                }

                let tree_x = cell_x * TREE_SPACING + ((hash >> 8) % TREE_SPACING as u64) as i64;
                let tree_z = cell_z * TREE_SPACING + ((hash >> 16) % TREE_SPACING as u64) as i64;
                if self.terrain.biome_at(tree_x, tree_z) != Biome::Forest
                    || self.terrain.forest_density_at(tree_x, tree_z) < 0.0
                {
                    continue;
                }

                let ground_y = i64::from(self.terrain.height_at(tree_x, tree_z));
                if ground_y <= SEA_LEVEL + 1 {
                    continue;
                }

                let tree_height = 4 + ((hash >> 24) % 3) as i64;
                let trunk_top = ground_y + tree_height;
                for y in (ground_y + 1)..=trunk_top {
                    set_tree_block(
                        blocks, origin_x, origin_y, origin_z,
                        tree_x, y, tree_z, BlockId::OakLog,
                    );
                }

                for (layer, radius) in [(tree_height - 2, 2i64), (tree_height - 1, 2), (tree_height, 1)] {
                    let center_y = ground_y + layer;
                    for dz in -radius..=radius {
                        for dx in -radius..=radius {
                            if radius == 2 && dx.abs() == 2 && dz.abs() == 2 {
                                continue;
                            }
                            let leaf_x = tree_x + dx;
                            let leaf_z = tree_z + dz;
                            let leaf_y = center_y;
                            if leaf_x == tree_x && leaf_z == tree_z && leaf_y <= trunk_top {
                                continue;
                            }
                            set_tree_block(
                                blocks, origin_x, origin_y, origin_z,
                                leaf_x, leaf_y, leaf_z, BlockId::OakLeaves,
                            );
                        }
                    }
                }

                set_tree_block(
                    blocks, origin_x, origin_y, origin_z,
                    tree_x, trunk_top + 1, tree_z, BlockId::OakLeaves,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::chunk::LocalBlockPosition;

    fn find_surface_in_chunk(
        generator: &ChunkGenerator,
        center: ChunkPosition,
    ) -> (Chunk, LocalBlockPosition, i64, i64, i64) {
        for chunk_z in (center.z - 8)..=(center.z + 8) {
            for chunk_x in (center.x - 8)..=(center.x + 8) {
                let origin_x = i64::from(chunk_x) * CHUNK_SIZE as i64;
                let origin_z = i64::from(chunk_z) * CHUNK_SIZE as i64;

                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        let world_x = origin_x + x as i64;
                        let world_z = origin_z + z as i64;
                        let surface = i64::from(generator.terrain.height_at(world_x, world_z));
                        let local_y = surface.rem_euclid(CHUNK_SIZE as i64);

                        if ((DIRT_DEPTH + 1)..(CHUNK_SIZE as i64 - 1)).contains(&local_y) {
                            let chunk_position = ChunkPosition::new(
                                chunk_x,
                                surface.div_euclid(CHUNK_SIZE as i64) as i32,
                                chunk_z,
                            );
                            let chunk = generator.generate_chunk(chunk_position);
                            return (
                                chunk,
                                LocalBlockPosition::new(x, local_y as usize, z),
                                surface,
                                world_x,
                                world_z,
                            );
                        }
                    }
                }
            }
        }

        panic!("test area should contain a surface with enough blocks below it");
    }

    #[test]
    fn generated_chunk_contains_grass_dirt_stone_and_air() {
        let generator = ChunkGenerator::new(1234);
        let (chunk, surface, _, world_x, world_z) =
            find_surface_in_chunk(&generator, ChunkPosition::new(0, 2, 0));

        let surface_block = match generator.terrain.biome_at(world_x, world_z) {
            Biome::Desert => BlockId::Sand,
            Biome::Mountains => BlockId::Stone,
            Biome::Plains | Biome::Forest => BlockId::Grass,
        };
        let subsurface_block = match surface_block {
            BlockId::Sand => BlockId::Sand,
            BlockId::Stone => BlockId::Stone,
            _ => BlockId::Dirt,
        };
        assert_eq!(chunk.get_block(surface), Some(surface_block));
        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(surface.x, surface.y - 1, surface.z)),
            Some(subsurface_block)
        );
        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(surface.x, surface.y - 3, surface.z)),
            Some(subsurface_block)
        );
        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(surface.x, surface.y - 4, surface.z)),
            Some(BlockId::Stone)
        );
        assert!(matches!(
            chunk.get_block(LocalBlockPosition::new(surface.x, surface.y + 1, surface.z)),
            Some(BlockId::Air | BlockId::OakLog | BlockId::OakLeaves)
        ));
    }

    #[test]
    fn low_terrain_is_filled_with_water_up_to_sea_level() {
        let generator = ChunkGenerator::new(12345);
        let mut low_column = None;

        'search: for world_z in -512..=512 {
            for world_x in -512..=512 {
                if i64::from(generator.terrain.height_at(world_x, world_z)) < SEA_LEVEL {
                    low_column = Some((world_x, world_z));
                    break 'search;
                }
            }
        }

        let (world_x, world_z) =
            low_column.expect("terrain search area should contain land below sea level");
        let chunk_position = ChunkPosition::new(
            world_x.div_euclid(CHUNK_SIZE as i64) as i32,
            2,
            world_z.div_euclid(CHUNK_SIZE as i64) as i32,
        );
        let chunk = generator.generate_chunk(chunk_position);
        let local_x = world_x.rem_euclid(CHUNK_SIZE as i64) as usize;
        let local_z = world_z.rem_euclid(CHUNK_SIZE as i64) as usize;
        let local_y = (SEA_LEVEL - i64::from(chunk_position.y) * CHUNK_SIZE as i64) as usize;

        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(local_x, local_y, local_z)),
            Some(BlockId::Water)
        );
    }


    #[test]
    fn generated_world_contains_oak_logs_and_leaves() {
        let generator = ChunkGenerator::new(12345);
        let mut logs = 0;
        let mut leaves = 0;

        for chunk_z in -8..=8 {
            for chunk_x in -8..=8 {
                for chunk_y in 2..=9 {
                    let chunk = generator.generate_chunk(ChunkPosition::new(chunk_x, chunk_y, chunk_z));
                    for y in 0..CHUNK_SIZE {
                        for z in 0..CHUNK_SIZE {
                            for x in 0..CHUNK_SIZE {
                                match chunk.get_block(LocalBlockPosition::new(x, y, z)) {
                                    Some(BlockId::OakLog) => logs += 1,
                                    Some(BlockId::OakLeaves) => leaves += 1,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }

        assert!(logs > 0, "generated area should contain oak trunks");
        assert!(leaves > logs, "oak crowns should contain more blocks than trunks");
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
        let chunk_x = -1;
        let chunk_z = -1;
        let origin_x = i64::from(chunk_x) * CHUNK_SIZE as i64;
        let origin_z = i64::from(chunk_z) * CHUNK_SIZE as i64;
        let mut surface_blocks_found = 0;

        for chunk_y in 0..=9 {
            let position = ChunkPosition::new(chunk_x, chunk_y, chunk_z);
            let chunk = generator.generate_chunk(position);
            let origin_y = i64::from(chunk_y) * CHUNK_SIZE as i64;

            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let world_x = origin_x + x as i64;
                    let world_z = origin_z + z as i64;
                    let surface = i64::from(generator.terrain.height_at(world_x, world_z));
                    let local_y = surface - origin_y;

                    if (0..CHUNK_SIZE as i64).contains(&local_y) {
                        surface_blocks_found += 1;
                        assert_eq!(
                            chunk.get_block(LocalBlockPosition::new(x, local_y as usize, z)),
                            Some(match generator.terrain.biome_at(world_x, world_z) {
                                Biome::Desert => BlockId::Sand,
                                Biome::Mountains => BlockId::Stone,
                                Biome::Plains | Biome::Forest => BlockId::Grass,
                            })
                        );
                    }
                }
            }
        }

        assert!(surface_blocks_found > 0, "negative chunk should contain terrain surface");
    }
}

/// Stable coordinate hash used to place trees independently of chunk load order.
fn tree_hash(x: i64, z: i64) -> u64 {
    let mut value = (x as u64).wrapping_mul(0x9E3779B185EBCA87)
        ^ (z as u64).wrapping_mul(0xC2B2AE3D27D4EB4F);
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58476D1CE4E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D049BB133111EB);
    value ^ (value >> 31)
}

fn set_tree_block(
    blocks: &mut [BlockId; CHUNK_VOLUME],
    origin_x: i64,
    origin_y: i64,
    origin_z: i64,
    world_x: i64,
    world_y: i64,
    world_z: i64,
    block: BlockId,
) {
    let local_x = world_x - origin_x;
    let local_y = world_y - origin_y;
    let local_z = world_z - origin_z;
    if !(0..CHUNK_SIZE as i64).contains(&local_x)
        || !(0..CHUNK_SIZE as i64).contains(&local_y)
        || !(0..CHUNK_SIZE as i64).contains(&local_z)
    {
        return;
    }

    let index = local_x as usize
        + local_z as usize * CHUNK_SIZE
        + local_y as usize * CHUNK_SIZE * CHUNK_SIZE;
    if block == BlockId::OakLog || blocks[index] == BlockId::Air {
        blocks[index] = block;
    }
}
