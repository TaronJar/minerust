use std::collections::{HashMap, HashSet, VecDeque};

use crate::world::{
    block::{get_definition, BlockRenderType},
    chunk::{ChunkManager, ChunkPosition, WorldBlockPosition, CHUNK_SIZE},
};

/// Packed vanilla-style light levels: block light and sky light, each 0..=15.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LightLevels {
    pub block: u8,
    pub sky: u8,
}

/// Light values for the currently loaded chunk set.
#[derive(Clone, Debug, Default)]
pub struct LightMap {
    levels: HashMap<WorldBlockPosition, LightLevels>,
    loaded_chunks: HashSet<ChunkPosition>,
}

impl LightMap {
    /// Builds direct skylight and attenuated six-way propagation for loaded chunks.
    /// Opaque blocks stop light; water attenuates it by two levels per block.
    pub fn build(chunks: &ChunkManager) -> Self {
        let positions: Vec<_> = chunks.chunk_positions().collect();
        let mut columns = HashSet::new();
        let mut vertical_bounds = HashMap::<(i32, i32), (i32, i32)>::new();

        for position in &positions {
            columns.insert((position.x, position.z));
            vertical_bounds
                .entry((position.x, position.z))
                .and_modify(|bounds| {
                    bounds.0 = bounds.0.min(position.y);
                    bounds.1 = bounds.1.max(position.y);
                })
                .or_insert((position.y, position.y));
        }

        let mut result = Self {
            levels: HashMap::new(),
            loaded_chunks: positions.iter().copied().collect(),
        };
        let mut queue = VecDeque::new();

        // Seed unobstructed vertical columns from the highest loaded section down.
        for (chunk_x, chunk_z) in columns {
            let Some(&(min_chunk_y, max_chunk_y)) =
                vertical_bounds.get(&(chunk_x, chunk_z))
            else {
                continue;
            };

            let top = max_chunk_y * CHUNK_SIZE as i32 + CHUNK_SIZE as i32 - 1;
            let bottom = min_chunk_y * CHUNK_SIZE as i32;

            for local_z in 0..CHUNK_SIZE {
                for local_x in 0..CHUNK_SIZE {
                    let world_x = chunk_x * CHUNK_SIZE as i32 + local_x as i32;
                    let world_z = chunk_z * CHUNK_SIZE as i32 + local_z as i32;
                    let mut blocked = false;
                    let mut direct_level = 15_u8;

                    for world_y in (bottom..=top).rev() {
                        let position = WorldBlockPosition::new(world_x, world_y, world_z);
                        let Some(block) = chunks.get_block(position) else {
                            continue;
                        };

                        let render_type = get_definition(block).render_type;
                        if render_type == BlockRenderType::Opaque {
                            blocked = true;
                        } else if !blocked {
                            if render_type == BlockRenderType::Transparent {
                                direct_level = direct_level.saturating_sub(2);
                            }
                            if direct_level > 0 {
                                result.levels.insert(
                                    position,
                                    LightLevels { block: 0, sky: direct_level },
                                );
                                queue.push_back(position);
                            }
                        }
                    }
                }
            }
        }

        // Spread skylight sideways and down into caves, losing one level per
        // air block and two levels through water.
        const DIRECTIONS: [[i32; 3]; 6] = [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ];

        while let Some(position) = queue.pop_front() {
            let current = result
                .levels
                .get(&position)
                .map_or(0, |levels| levels.sky);
            if current <= 1 {
                continue;
            }

            for direction in DIRECTIONS {
                let Some(x) = position.x.checked_add(direction[0]) else { continue };
                let Some(y) = position.y.checked_add(direction[1]) else { continue };
                let Some(z) = position.z.checked_add(direction[2]) else { continue };
                let neighbor = WorldBlockPosition::new(x, y, z);
                let Some(block) = chunks.get_block(neighbor) else {
                    continue;
                };
                let render_type = get_definition(block).render_type;
                if render_type == BlockRenderType::Opaque {
                    continue;
                }

                let attenuation = if render_type == BlockRenderType::Transparent {
                    2
                } else {
                    1
                };
                let next = current.saturating_sub(attenuation);
                let entry = result.levels.entry(neighbor).or_default();
                if next > entry.sky {
                    entry.sky = next;
                    queue.push_back(neighbor);
                }
            }
        }

        result
    }

    /// Returns block and sky light as normalized linear factors in 0..=1.
    pub fn sample(&self, position: WorldBlockPosition) -> [f32; 2] {
        let (chunk_position, _) = position.to_chunk_and_local();
        if !self.loaded_chunks.contains(&chunk_position) {
            // Unloaded neighbors are treated as open sky, matching the mesher's
            // treatment of missing chunks as air instead of creating black seams.
            return [0.0, 1.0];
        }
        let levels = self.levels.get(&position).copied().unwrap_or_default();
        [levels.block as f32 / 15.0, levels.sky as f32 / 15.0]
    }

    pub fn level(&self, position: WorldBlockPosition) -> LightLevels {
        self.levels.get(&position).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{block::BlockId, chunk::{Chunk, LocalBlockPosition}};

    fn set_block(chunks: &mut ChunkManager, position: WorldBlockPosition, block: BlockId) {
        let (chunk_position, local) = position.to_chunk_and_local();
        if chunks.get_chunk(chunk_position).is_none() {
            chunks.insert_chunk(Chunk::new(chunk_position));
        }
        chunks.get_chunk_mut(chunk_position).unwrap().set_block(local, block).unwrap();
    }

    #[test]
    fn open_column_receives_full_skylight() {
        let mut chunks = ChunkManager::new();
        set_block(&mut chunks, WorldBlockPosition::new(1, 0, 1), BlockId::Air);
        set_block(&mut chunks, WorldBlockPosition::new(1, 1, 1), BlockId::Air);

        let light = LightMap::build(&chunks);
        assert_eq!(light.level(WorldBlockPosition::new(1, 0, 1)).sky, 15);
    }

    #[test]
    fn opaque_ceiling_blocks_direct_skylight_but_light_spreads_sideways() {
        let mut chunks = ChunkManager::new();
        for x in 1..CHUNK_SIZE {
            set_block(&mut chunks, WorldBlockPosition::new(x as i32, 2, 1), BlockId::Stone);
        }
        set_block(&mut chunks, WorldBlockPosition::new(0, 1, 1), BlockId::Air);
        set_block(&mut chunks, WorldBlockPosition::new(1, 1, 1), BlockId::Air);
        set_block(&mut chunks, WorldBlockPosition::new(2, 1, 1), BlockId::Air);

        let light = LightMap::build(&chunks);
        assert_eq!(light.level(WorldBlockPosition::new(1, 1, 1)).sky, 14);
        assert_eq!(light.level(WorldBlockPosition::new(2, 1, 1)).sky, 13);
    }

    #[test]
    fn water_reduces_propagated_skylight_by_two() {
        let mut chunks = ChunkManager::new();
        for x in 1..CHUNK_SIZE {
            set_block(&mut chunks, WorldBlockPosition::new(x as i32, 2, 1), BlockId::Stone);
        }
        set_block(&mut chunks, WorldBlockPosition::new(0, 1, 1), BlockId::Air);
        set_block(&mut chunks, WorldBlockPosition::new(1, 1, 1), BlockId::Water);
        set_block(&mut chunks, WorldBlockPosition::new(2, 1, 1), BlockId::Air);

        let light = LightMap::build(&chunks);
        assert_eq!(light.level(WorldBlockPosition::new(1, 1, 1)).sky, 13);
        assert_eq!(light.level(WorldBlockPosition::new(2, 1, 1)).sky, 12);
    }
}
