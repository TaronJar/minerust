use crate::world::{
    block::{get_definition, BlockId, BlockRenderType},
    chunk::{Chunk, ChunkManager, ChunkPosition, LocalBlockPosition, CHUNK_SIZE},
};

/// CPU-side geometry generated from the visible faces of one chunk.
///
/// Positions are chunk-local. Each face contributes four vertices and six indices.
/// Block IDs are stored once per face so a renderer can later select its material.
#[derive(Debug, Default, PartialEq)]
pub struct ChunkMeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub face_block_ids: Vec<BlockId>,
}

impl ChunkMeshData {
    pub fn face_count(&self) -> usize {
        self.face_block_ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.face_block_ids.is_empty()
    }
}

#[derive(Clone, Copy)]
struct Face {
    neighbor: [i32; 3],
    normal: [f32; 3],
    corners: [[f32; 3]; 4],
}

const FACES: [Face; 6] = [
    Face {
        neighbor: [1, 0, 0],
        normal: [1.0, 0.0, 0.0],
        corners: [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
    },
    Face {
        neighbor: [-1, 0, 0],
        normal: [-1.0, 0.0, 0.0],
        corners: [[0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0]],
    },
    Face {
        neighbor: [0, 1, 0],
        normal: [0.0, 1.0, 0.0],
        corners: [[0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
    },
    Face {
        neighbor: [0, -1, 0],
        normal: [0.0, -1.0, 0.0],
        corners: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
    },
    Face {
        neighbor: [0, 0, 1],
        normal: [0.0, 0.0, 1.0],
        corners: [[1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0], [0.0, 0.0, 1.0]],
    },
    Face {
        neighbor: [0, 0, -1],
        normal: [0.0, 0.0, -1.0],
        corners: [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
    },
];

/// Generates visible opaque faces for a chunk.
///
/// Missing neighboring chunks are treated as empty space. When a neighboring chunk
/// is loaded later, the affected chunks should be remeshed to remove shared faces.
pub struct ChunkMesher;

impl ChunkMesher {
    pub fn build(chunk: &Chunk, chunks: &ChunkManager) -> ChunkMeshData {
        let mut mesh = ChunkMeshData::default();
        let chunk_position = chunk.position();

        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let local = LocalBlockPosition::new(x, y, z);
                    let Some(block) = chunk.get_block(local) else {
                        continue;
                    };

                    if get_definition(block).render_type != BlockRenderType::Opaque {
                        continue;
                    }

                    for face in FACES {
                        if Self::neighbor_occludes(
                            chunk,
                            chunks,
                            chunk_position,
                            local,
                            face.neighbor,
                        ) {
                            continue;
                        }

                        Self::append_face(&mut mesh, block, local, face);
                    }
                }
            }
        }

        mesh
    }

    fn neighbor_occludes(
        chunk: &Chunk,
        chunks: &ChunkManager,
        chunk_position: ChunkPosition,
        local: LocalBlockPosition,
        offset: [i32; 3],
    ) -> bool {
        let neighbor = [
            local.x as i32 + offset[0],
            local.y as i32 + offset[1],
            local.z as i32 + offset[2],
        ];

        let size = CHUNK_SIZE as i32;
        let mut neighbor_chunk = chunk_position;
        let mut neighbor_local = neighbor;

        for axis in 0..3 {
            if neighbor[axis] < 0 {
                let Some(value) = [neighbor_chunk.x, neighbor_chunk.y, neighbor_chunk.z][axis].checked_sub(1) else {
                    return false;
                };
                match axis {
                    0 => neighbor_chunk.x = value,
                    1 => neighbor_chunk.y = value,
                    _ => neighbor_chunk.z = value,
                }
                neighbor_local[axis] += size;
            } else if neighbor[axis] >= size {
                let Some(value) = [neighbor_chunk.x, neighbor_chunk.y, neighbor_chunk.z][axis].checked_add(1) else {
                    return false;
                };
                match axis {
                    0 => neighbor_chunk.x = value,
                    1 => neighbor_chunk.y = value,
                    _ => neighbor_chunk.z = value,
                }
                neighbor_local[axis] -= size;
            }
        }

        let neighbor_block = if neighbor_chunk == chunk_position {
            chunk.get_block(LocalBlockPosition::new(
                neighbor_local[0] as usize,
                neighbor_local[1] as usize,
                neighbor_local[2] as usize,
            ))
        } else {
            chunks.get_block_local(
                neighbor_chunk,
                LocalBlockPosition::new(
                    neighbor_local[0] as usize,
                    neighbor_local[1] as usize,
                    neighbor_local[2] as usize,
                ),
            )
        };

        neighbor_block.is_some_and(|block| {
            get_definition(block).render_type == BlockRenderType::Opaque
        })
    }

    fn append_face(
        mesh: &mut ChunkMeshData,
        block: BlockId,
        local: LocalBlockPosition,
        face: Face,
    ) {
        let base = mesh.positions.len() as u32;
        let origin = [local.x as f32, local.y as f32, local.z as f32];

        for corner in face.corners {
            mesh.positions.push([
                origin[0] + corner[0],
                origin[1] + corner[1],
                origin[2] + corner[2],
            ]);
            mesh.normals.push(face.normal);
        }

        mesh.indices.extend_from_slice(&[
            base,
            base + 1,
            base + 2,
            base,
            base + 2,
            base + 3,
        ]);
        mesh.face_block_ids.push(block);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add_block(
        manager: &mut ChunkManager,
        chunk_position: ChunkPosition,
        local: LocalBlockPosition,
        block: BlockId,
    ) {
        if manager.get_chunk(chunk_position).is_none() {
            manager.create_chunk(chunk_position);
        }
        manager
            .get_chunk_mut(chunk_position)
            .unwrap()
            .set_block(local, block)
            .unwrap();
    }

    #[test]
    fn isolated_opaque_block_produces_six_faces() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Stone);
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = ChunkMesher::build(chunk, &chunks);

        assert_eq!(mesh.face_count(), 6);
        assert_eq!(mesh.positions.len(), 24);
        assert_eq!(mesh.normals.len(), 24);
        assert_eq!(mesh.indices.len(), 36);
        assert!(mesh.face_block_ids.iter().all(|id| *id == BlockId::Stone));
    }

    #[test]
    fn two_adjacent_opaque_blocks_hide_their_shared_faces() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Stone);
        add_block(&mut chunks, position, LocalBlockPosition::new(2, 1, 1), BlockId::Dirt);
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = ChunkMesher::build(chunk, &chunks);

        assert_eq!(mesh.face_count(), 10);
    }

    #[test]
    fn solid_two_by_two_by_two_cube_has_only_outer_faces() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();

        for y in 1..3 {
            for z in 1..3 {
                for x in 1..3 {
                    add_block(
                        &mut chunks,
                        position,
                        LocalBlockPosition::new(x, y, z),
                        BlockId::Stone,
                    );
                }
            }
        }

        let chunk = chunks.get_chunk(position).unwrap();
        let mesh = ChunkMesher::build(chunk, &chunks);

        assert_eq!(mesh.face_count(), 24);
    }

    #[test]
    fn air_and_transparent_blocks_do_not_produce_opaque_mesh_faces() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Water);
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = ChunkMesher::build(chunk, &chunks);

        assert!(mesh.is_empty());
    }

    #[test]
    fn opaque_faces_are_hidden_across_loaded_chunk_boundaries() {
        let left_position = ChunkPosition::new(0, 0, 0);
        let right_position = ChunkPosition::new(1, 0, 0);
        let mut chunks = ChunkManager::new();
        add_block(
            &mut chunks,
            left_position,
            LocalBlockPosition::new(CHUNK_SIZE - 1, 1, 1),
            BlockId::Stone,
        );
        add_block(
            &mut chunks,
            right_position,
            LocalBlockPosition::new(0, 1, 1),
            BlockId::Dirt,
        );

        let left = chunks.get_chunk(left_position).unwrap();
        let mesh = ChunkMesher::build(left, &chunks);

        assert_eq!(mesh.face_count(), 5);
    }

    #[test]
    fn missing_neighbor_chunk_is_treated_as_air() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(
            &mut chunks,
            position,
            LocalBlockPosition::new(CHUNK_SIZE - 1, 1, 1),
            BlockId::Stone,
        );
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = ChunkMesher::build(chunk, &chunks);

        assert_eq!(mesh.face_count(), 6);
    }
}
