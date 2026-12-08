use std::collections::HashMap;

use bevy::prelude::Resource;

use crate::world::block::BlockId;

use super::{
    Chunk, ChunkPosition, LocalBlockPosition, WorldBlockPosition,
};

/// Owns the loaded chunks and provides access using world block coordinates.
#[derive(Default, Resource)]
pub struct ChunkManager {
    chunks: HashMap<ChunkPosition, Chunk>,
}

impl ChunkManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty chunk unless one already exists at this position.
    /// Returns true only when a new chunk was created.
    pub fn create_chunk(&mut self, position: ChunkPosition) -> bool {
        if self.chunks.contains_key(&position) {
            return false;
        }

        self.chunks.insert(position, Chunk::new(position));
        true
    }

    /// Inserts a chunk, returning the previous chunk at the same position.
    pub fn insert_chunk(&mut self, chunk: Chunk) -> Option<Chunk> {
        self.chunks.insert(chunk.position(), chunk)
    }

    pub fn get_chunk(&self, position: ChunkPosition) -> Option<&Chunk> {
        self.chunks.get(&position)
    }

    pub fn get_chunk_mut(&mut self, position: ChunkPosition) -> Option<&mut Chunk> {
        self.chunks.get_mut(&position)
    }

    pub fn remove_chunk(&mut self, position: ChunkPosition) -> Option<Chunk> {
        self.chunks.remove(&position)
    }

    /// Creates a 3x3x3 chunk snapshot for background meshing and corner AO.
    /// Chunk block storage is shared until a write requires copy-on-write.
    pub fn clone_neighborhood(&self, position: ChunkPosition) -> Self {
        let mut snapshot = Self::new();

        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let Some(x) = position.x.checked_add(dx) else { continue };
                    let Some(y) = position.y.checked_add(dy) else { continue };
                    let Some(z) = position.z.checked_add(dz) else { continue };
                    let neighbor = ChunkPosition::new(x, y, z);

                    if let Some(chunk) = self.chunks.get(&neighbor) {
                        snapshot.chunks.insert(neighbor, chunk.clone());
                    }
                }
            }
        }

        snapshot
    }

    /// Iterates over the positions of all currently loaded chunks.
    pub fn chunk_positions(&self) -> impl Iterator<Item = ChunkPosition> + '_ {
        self.chunks.keys().copied()
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// Reads a block by world coordinates. Returns None if its chunk is not loaded.
    pub fn get_block(&self, position: WorldBlockPosition) -> Option<BlockId> {
        let (chunk_position, local_position) = position.to_chunk_and_local();
        self.chunks.get(&chunk_position)?.get_block(local_position)
    }

    /// Writes a block by world coordinates.
    /// Returns None if the target chunk is not loaded, otherwise the previous block.
    pub fn set_block(
        &mut self,
        position: WorldBlockPosition,
        block: BlockId,
    ) -> Option<BlockId> {
        let (chunk_position, local_position) = position.to_chunk_and_local();
        self.chunks
            .get_mut(&chunk_position)?
            .set_block(local_position, block)
            .ok()
    }

    /// Reads a block using already-separated chunk and local coordinates.
    pub fn get_block_local(
        &self,
        chunk: ChunkPosition,
        local: LocalBlockPosition,
    ) -> Option<BlockId> {
        self.chunks.get(&chunk)?.get_block(local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_retrieves_multiple_chunks() {
        let mut manager = ChunkManager::new();
        let first = ChunkPosition::new(0, 0, 0);
        let second = ChunkPosition::new(1, 0, 0);

        assert!(manager.create_chunk(first));
        assert!(manager.create_chunk(second));
        assert!(!manager.create_chunk(first));
        assert_eq!(manager.chunk_count(), 2);
        assert!(manager.get_chunk(first).is_some());
        assert!(manager.get_chunk(second).is_some());
    }

    #[test]
    fn cloned_neighborhood_contains_loaded_chunks_in_the_three_by_three_by_three_area() {
        let mut manager = ChunkManager::new();
        let center = ChunkPosition::new(0, 0, 0);
        manager.create_chunk(center);
        manager.create_chunk(ChunkPosition::new(1, 0, 0));
        manager.create_chunk(ChunkPosition::new(0, 0, -1));
        manager.create_chunk(ChunkPosition::new(1, 1, 1));
        manager.create_chunk(ChunkPosition::new(2, 0, 0));

        let snapshot = manager.clone_neighborhood(center);
        let positions: std::collections::HashSet<_> = snapshot.chunk_positions().collect();

        assert_eq!(positions.len(), 4);
        assert!(positions.contains(&center));
        assert!(positions.contains(&ChunkPosition::new(1, 0, 0)));
        assert!(positions.contains(&ChunkPosition::new(0, 0, -1)));
        assert!(positions.contains(&ChunkPosition::new(1, 1, 1)));
        assert!(!positions.contains(&ChunkPosition::new(2, 0, 0)));
    }

    #[test]
    fn iterates_over_loaded_chunk_positions() {
        let mut manager = ChunkManager::new();
        let first = ChunkPosition::new(-1, 0, 2);
        let second = ChunkPosition::new(3, 1, 0);
        manager.create_chunk(first);
        manager.create_chunk(second);

        let positions: std::collections::HashSet<_> = manager.chunk_positions().collect();

        assert_eq!(positions.len(), 2);
        assert!(positions.contains(&first));
        assert!(positions.contains(&second));
    }

    #[test]
    fn reads_and_writes_blocks_using_world_coordinates() {
        let mut manager = ChunkManager::new();
        manager.create_chunk(ChunkPosition::new(1, 0, 0));

        let world_position = WorldBlockPosition::new(18, 4, 7);
        assert_eq!(manager.get_block(world_position), Some(BlockId::Air));
        assert_eq!(
            manager.set_block(world_position, BlockId::Grass),
            Some(BlockId::Air)
        );
        assert_eq!(manager.get_block(world_position), Some(BlockId::Grass));
    }

    #[test]
    fn world_coordinates_work_across_negative_chunks() {
        let mut manager = ChunkManager::new();
        manager.create_chunk(ChunkPosition::new(-1, 0, 0));

        let world_position = WorldBlockPosition::new(-1, 2, 3);
        assert_eq!(
            manager.set_block(world_position, BlockId::Stone),
            Some(BlockId::Air)
        );
        assert_eq!(manager.get_block(world_position), Some(BlockId::Stone));
    }

    #[test]
    fn access_to_unloaded_chunk_returns_none() {
        let manager = ChunkManager::new();
        let position = WorldBlockPosition::new(0, 0, 0);

        assert_eq!(manager.get_block(position), None);
    }

    #[test]
    fn removes_chunks() {
        let mut manager = ChunkManager::new();
        let position = ChunkPosition::new(2, 0, -1);

        manager.create_chunk(position);
        assert!(manager.remove_chunk(position).is_some());
        assert!(manager.remove_chunk(position).is_none());
        assert_eq!(manager.chunk_count(), 0);
    }
}
