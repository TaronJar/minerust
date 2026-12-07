use std::{fmt, sync::Arc};

use crate::world::block::BlockId;

use super::coordinates::{ChunkPosition, LocalBlockPosition};

/// Chunk edge length, measured in blocks.
pub const CHUNK_SIZE: usize = 16;

/// Total number of blocks in one chunk.
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;

/// Stores block IDs for one 16 × 16 × 16 section of the world.
#[derive(Clone)]
pub struct Chunk {
    position: ChunkPosition,
    blocks: Arc<[BlockId; CHUNK_VOLUME]>,
}

impl Chunk {
    /// Creates an empty chunk. Every block initially contains air.
    pub fn new(position: ChunkPosition) -> Self {
        Self {
            position,
            blocks: Arc::new([BlockId::Air; CHUNK_VOLUME]),
        }
    }

    pub const fn position(&self) -> ChunkPosition {
        self.position
    }

    /// Creates a chunk from a complete block array without per-block bounds checks.
    pub(crate) fn from_blocks(
        position: ChunkPosition,
        blocks: [BlockId; CHUNK_VOLUME],
    ) -> Self {
        Self {
            position,
            blocks: Arc::new(blocks),
        }
    }

    /// Returns a block if the local position is inside this chunk.
    pub fn get_block(&self, position: LocalBlockPosition) -> Option<BlockId> {
        let index = Self::index(position)?;
        Some(self.blocks[index])
    }

    /// Reads a block at a position already validated by the caller.
    /// Intended for tight internal loops where coordinates are guaranteed in bounds.
    pub(crate) fn get_block_unchecked(&self, position: LocalBlockPosition) -> BlockId {
        debug_assert!(position.x < CHUNK_SIZE);
        debug_assert!(position.y < CHUNK_SIZE);
        debug_assert!(position.z < CHUNK_SIZE);

        self.blocks[position.x + position.z * CHUNK_SIZE + position.y * CHUNK_SIZE * CHUNK_SIZE]
    }

    /// Replaces a block and returns the previous block ID.
    pub fn set_block(
        &mut self,
        position: LocalBlockPosition,
        block: BlockId,
    ) -> Result<BlockId, ChunkBoundsError> {
        let index = Self::index(position).ok_or(ChunkBoundsError { position })?;
        let previous = std::mem::replace(&mut Arc::make_mut(&mut self.blocks)[index], block);
        Ok(previous)
    }

    fn index(position: LocalBlockPosition) -> Option<usize> {
        if position.x >= CHUNK_SIZE
            || position.y >= CHUNK_SIZE
            || position.z >= CHUNK_SIZE
        {
            return None;
        }

        Some(
            position.x
                + position.z * CHUNK_SIZE
                + position.y * CHUNK_SIZE * CHUNK_SIZE,
        )
    }
}

/// Returned when a local block position is outside the chunk boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkBoundsError {
    pub position: LocalBlockPosition,
}

impl fmt::Display for ChunkBoundsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "block position ({}, {}, {}) is outside chunk bounds (0..{})",
            self.position.x, self.position.y, self.position.z, CHUNK_SIZE
        )
    }
}

impl std::error::Error for ChunkBoundsError {}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn cloned_chunks_share_block_storage_until_a_write_occurs() {
        let position = ChunkPosition::new(0, 0, 0);
        let local = LocalBlockPosition::new(1, 2, 3);
        let mut original = Chunk::new(position);
        original.set_block(local, BlockId::Stone).unwrap();

        let mut snapshot = original.clone();
        assert!(Arc::ptr_eq(&original.blocks, &snapshot.blocks));

        original.set_block(local, BlockId::Dirt).unwrap();

        assert!(!Arc::ptr_eq(&original.blocks, &snapshot.blocks));
        assert_eq!(original.get_block(local), Some(BlockId::Dirt));
        assert_eq!(snapshot.get_block(local), Some(BlockId::Stone));
    }

    #[test]
    fn bulk_construction_preserves_block_layout() {
        let position = ChunkPosition::new(-2, 1, 3);
        let mut blocks = [BlockId::Air; CHUNK_VOLUME];
        let mut expected = Chunk::new(position);

        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let local = LocalBlockPosition::new(x, y, z);
                    let block = match (x + y + z) % 4 {
                        0 => BlockId::Grass,
                        1 => BlockId::Dirt,
                        2 => BlockId::Stone,
                        _ => BlockId::Sand,
                    };
                    let index = x + z * CHUNK_SIZE + y * CHUNK_SIZE * CHUNK_SIZE;
                    blocks[index] = block;
                    expected.set_block(local, block).unwrap();
                }
            }
        }

        let actual = Chunk::from_blocks(position, blocks);
        assert_eq!(actual.position(), expected.position());

        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let local = LocalBlockPosition::new(x, y, z);
                    assert_eq!(actual.get_block(local), expected.get_block(local));
                }
            }
        }
    }

    #[test]
    fn new_chunk_contains_only_air() {
        let chunk = Chunk::new(ChunkPosition::new(2, 0, -1));

        assert_eq!(chunk.position(), ChunkPosition::new(2, 0, -1));
        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(0, 0, 0)),
            Some(BlockId::Air)
        );
        assert_eq!(
            chunk.get_block(LocalBlockPosition::new(15, 15, 15)),
            Some(BlockId::Air)
        );
    }

    #[test]
    fn set_block_returns_previous_value_and_stores_new_value() {
        let mut chunk = Chunk::new(ChunkPosition::default());
        let position = LocalBlockPosition::new(3, 5, 7);

        let previous = chunk.set_block(position, BlockId::Stone).unwrap();

        assert_eq!(previous, BlockId::Air);
        assert_eq!(chunk.get_block(position), Some(BlockId::Stone));
    }

    #[test]
    fn block_positions_outside_chunk_are_rejected() {
        let mut chunk = Chunk::new(ChunkPosition::default());
        let outside = LocalBlockPosition::new(CHUNK_SIZE, 0, 0);

        assert_eq!(chunk.get_block(outside), None);
        assert_eq!(
            chunk.set_block(outside, BlockId::Dirt),
            Err(ChunkBoundsError { position: outside })
        );
    }
}
