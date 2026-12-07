use crate::world::{
    block::{get_definition, BlockId, BlockRenderType},
    chunk::{Chunk, ChunkManager, ChunkPosition, LocalBlockPosition, CHUNK_SIZE},
};

/// CPU-side geometry generated from visible chunk surfaces.
/// Adjacent coplanar faces with the same block ID are merged into rectangles.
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

const AXES: [usize; 3] = [0, 1, 2];

/// Greedy mesher for opaque block geometry.
pub struct ChunkMesher;

impl ChunkMesher {
    pub fn build(chunk: &Chunk, chunks: &ChunkManager) -> ChunkMeshData {
        let mut mesh = ChunkMeshData::default();
        let chunk_position = chunk.position();
        let size = CHUNK_SIZE;

        // Reuse one mask for every slice and face direction instead of
        // allocating a fresh buffer up to 192 times per chunk.
        let mut mask = vec![None; size * size];

        // Each axis has two face directions. Equal adjacent entries are merged
        // into one rectangle.
        for axis in AXES {
            let u_axis = (axis + 1) % 3;
            let v_axis = (axis + 2) % 3;

            for slice in 0..size {
                for positive in [false, true] {
                    mask.fill(None);

                    for v in 0..size {
                        for u in 0..size {
                            let mut local = [0usize; 3];
                            local[axis] = slice;
                            local[u_axis] = u;
                            local[v_axis] = v;

                            let local_position =
                                LocalBlockPosition::new(local[0], local[1], local[2]);
                            let Some(block) = chunk.get_block(local_position) else {
                                continue;
                            };

                            if get_definition(block).render_type != BlockRenderType::Opaque {
                                continue;
                            }

                            let mut offset = [0i32; 3];
                            offset[axis] = if positive { 1 } else { -1 };

                            if Self::neighbor_occludes(
                                chunk,
                                chunks,
                                chunk_position,
                                local_position,
                                offset,
                            ) {
                                continue;
                            }

                            mask[v * size + u] = Some(block);
                        }
                    }

                    Self::merge_mask(
                        &mut mesh,
                        &mut mask,
                        axis,
                        u_axis,
                        v_axis,
                        slice,
                        positive,
                    );
                }
            }
        }

        mesh
    }

    fn merge_mask(
        mesh: &mut ChunkMeshData,
        mask: &mut [Option<BlockId>],
        axis: usize,
        u_axis: usize,
        v_axis: usize,
        slice: usize,
        positive: bool,
    ) {
        let size = CHUNK_SIZE;

        for v in 0..size {
            let mut u = 0;
            while u < size {
                let index = v * size + u;
                let Some(block) = mask[index] else {
                    u += 1;
                    continue;
                };

                let mut width = 1;
                while u + width < size && mask[v * size + u + width] == Some(block) {
                    width += 1;
                }

                let mut height = 1;
                'height: while v + height < size {
                    for offset_u in 0..width {
                        if mask[(v + height) * size + u + offset_u] != Some(block) {
                            break 'height;
                        }
                    }
                    height += 1;
                }

                for offset_v in 0..height {
                    for offset_u in 0..width {
                        mask[(v + offset_v) * size + u + offset_u] = None;
                    }
                }

                Self::append_rectangle(
                    mesh, block, axis, u_axis, v_axis, slice, u, v, width, height, positive,
                );
                u += width;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn append_rectangle(
        mesh: &mut ChunkMeshData,
        block: BlockId,
        axis: usize,
        u_axis: usize,
        v_axis: usize,
        slice: usize,
        u: usize,
        v: usize,
        width: usize,
        height: usize,
        positive: bool,
    ) {
        let mut p00 = [0.0f32; 3];
        p00[axis] = (slice + usize::from(positive)) as f32;
        p00[u_axis] = u as f32;
        p00[v_axis] = v as f32;

        let mut p10 = p00;
        p10[u_axis] += width as f32;

        let mut p11 = p10;
        p11[v_axis] += height as f32;

        let mut p01 = p00;
        p01[v_axis] += height as f32;

        let corners = if positive {
            [p00, p10, p11, p01]
        } else {
            [p00, p01, p11, p10]
        };

        let mut normal = [0.0; 3];
        normal[axis] = if positive { 1.0 } else { -1.0 };

        let base = mesh.positions.len() as u32;
        mesh.positions.extend_from_slice(&corners);
        mesh.normals.extend_from_slice(&[normal; 4]);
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
    fn adjacent_blocks_merge_into_six_rectangular_faces() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Stone);
        add_block(&mut chunks, position, LocalBlockPosition::new(2, 1, 1), BlockId::Stone);
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = ChunkMesher::build(chunk, &chunks);

        assert_eq!(mesh.face_count(), 6);
        assert_eq!(mesh.positions.len(), 24);
        assert_eq!(mesh.indices.len(), 36);
    }

    #[test]
    fn solid_two_by_two_by_two_cube_merges_to_six_faces() {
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

        assert_eq!(mesh.face_count(), 6);
    }

    #[test]
    fn different_block_types_are_not_merged_together() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Stone);
        add_block(&mut chunks, position, LocalBlockPosition::new(2, 1, 1), BlockId::Dirt);
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = ChunkMesher::build(chunk, &chunks);

        assert_eq!(mesh.face_count(), 10);
        assert!(mesh.face_block_ids.contains(&BlockId::Stone));
        assert!(mesh.face_block_ids.contains(&BlockId::Dirt));
    }

    #[test]
    fn transparent_blocks_do_not_produce_opaque_mesh_faces() {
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
