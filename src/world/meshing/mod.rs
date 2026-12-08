use crate::world::{
    block::{get_definition, BlockId, BlockRenderType},
    chunk::{Chunk, ChunkManager, LocalBlockPosition, WorldBlockPosition, CHUNK_SIZE},
    lighting::LightMap,
};

/// CPU-side geometry generated from visible chunk surfaces.
/// Adjacent coplanar faces with the same block ID are merged into rectangles.
#[derive(Debug, Default, PartialEq)]
pub struct ChunkMeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub face_block_ids: Vec<BlockId>,
    /// Per-corner ambient occlusion in Horizon's gamma-space 0..1 convention.
    pub face_ao: Vec<[f32; 4]>,
    /// Per-corner block and sky light levels, normalized to 0..=1.
    pub face_light: Vec<[[f32; 2]; 4]>,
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
        let lighting = LightMap::build(chunks);
        Self::build_with_lighting(chunk, chunks, &lighting)
    }

    pub fn build_with_lighting(chunk: &Chunk, chunks: &ChunkManager, lighting: &LightMap) -> ChunkMeshData {
        Self::build_for_render_type(chunk, chunks, BlockRenderType::Opaque, lighting)
    }

    fn build_for_render_type(
        chunk: &Chunk,
        chunks: &ChunkManager,
        target_render_type: BlockRenderType,
        lighting: &LightMap,
    ) -> ChunkMeshData {
        let mut mesh = ChunkMeshData::default();
        let size = CHUNK_SIZE;
        let mut mask = vec![None; size * size];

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
                            let block = chunk.get_block_unchecked(local_position);

                            if get_definition(block).render_type != target_render_type {
                                continue;
                            }

                            if Self::neighbor_occludes(
                                chunk,
                                chunks,
                                local_position,
                                axis,
                                positive,
                                target_render_type == BlockRenderType::Transparent,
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
                        target_render_type == BlockRenderType::Transparent,
                        chunk.position(),
                        chunks,
                        lighting,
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
        subdivide_top_faces: bool,
        chunk_position: crate::world::chunk::ChunkPosition,
        chunks: &ChunkManager,
        lighting: &LightMap,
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

                if subdivide_top_faces && axis == 1 && positive {
                    mask[index] = None;
                    Self::append_rectangle(
                        mesh, block, axis, u_axis, v_axis, slice, u, v, 1, 1, positive,
                        chunk_position, chunks, !subdivide_top_faces, lighting,
                    );
                    u += 1;
                    continue;
                }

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
                    chunk_position, chunks, !subdivide_top_faces, lighting,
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
        chunk_position: crate::world::chunk::ChunkPosition,
        chunks: &ChunkManager,
        apply_ao: bool,
        lighting: &LightMap,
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

        let ao = if apply_ao {
            corners.map(|corner| {
                vertex_ambient_occlusion(
                    corner,
                    normal,
                    u_axis,
                    v_axis,
                    p00,
                    p11,
                    chunk_position,
                    chunks,
                )
            })
        } else {
            [1.0; 4]
        };
        mesh.face_ao.push(ao);
        mesh.face_light.push(corners.map(|corner| {
            vertex_light(corner, normal, u_axis, v_axis, p00, p11, chunk_position, lighting)
        }));
    }

    fn neighbor_occludes(
        chunk: &Chunk,
        chunks: &ChunkManager,
        local: LocalBlockPosition,
        axis: usize,
        positive: bool,
        transparent_mesh: bool,
    ) -> bool {
        let coordinate = match axis {
            0 => local.x,
            1 => local.y,
            _ => local.z,
        };
        let crosses_chunk_boundary = if positive {
            coordinate + 1 == CHUNK_SIZE
        } else {
            coordinate == 0
        };

        if !crosses_chunk_boundary {
            let mut neighbor = [local.x, local.y, local.z];
            neighbor[axis] = if positive {
                coordinate + 1
            } else {
                coordinate - 1
            };
            let neighbor_block = chunk.get_block_unchecked(LocalBlockPosition::new(
                neighbor[0],
                neighbor[1],
                neighbor[2],
            ));
            let neighbor_type = get_definition(neighbor_block).render_type;
            return if transparent_mesh {
                neighbor_type != BlockRenderType::None
            } else {
                neighbor_type == BlockRenderType::Opaque
            };
        }

        let mut neighbor_chunk = chunk.position();
        let mut neighbor_local = [local.x, local.y, local.z];
        neighbor_local[axis] = if positive { 0 } else { CHUNK_SIZE - 1 };

        let adjacent_coordinate = match (axis, positive) {
            (0, true) => neighbor_chunk.x.checked_add(1).map(|value| neighbor_chunk.x = value),
            (0, false) => neighbor_chunk.x.checked_sub(1).map(|value| neighbor_chunk.x = value),
            (1, true) => neighbor_chunk.y.checked_add(1).map(|value| neighbor_chunk.y = value),
            (1, false) => neighbor_chunk.y.checked_sub(1).map(|value| neighbor_chunk.y = value),
            (2, true) => neighbor_chunk.z.checked_add(1).map(|value| neighbor_chunk.z = value),
            (2, false) => neighbor_chunk.z.checked_sub(1).map(|value| neighbor_chunk.z = value),
            _ => None,
        };

        if adjacent_coordinate.is_none() {
            return false;
        }

        chunks
            .get_block_local(
                neighbor_chunk,
                LocalBlockPosition::new(
                    neighbor_local[0],
                    neighbor_local[1],
                    neighbor_local[2],
                ),
            )
            .is_some_and(|block| {
                let neighbor_type = get_definition(block).render_type;
                if transparent_mesh {
                    neighbor_type != BlockRenderType::None
                } else {
                    neighbor_type == BlockRenderType::Opaque
                }
            })
    }
}



/// Samples the two side blocks and the diagonal block around a face corner.
/// The result follows Horizon's gamma-space AO convention; the renderer
/// decodes it to linear light before applying it.
fn vertex_ambient_occlusion(
    vertex: [f32; 3],
    normal: [f32; 3],
    u_axis: usize,
    v_axis: usize,
    min_corner: [f32; 3],
    max_corner: [f32; 3],
    chunk_position: crate::world::chunk::ChunkPosition,
    chunks: &ChunkManager,
) -> f32 {
    let world_origin = [
        chunk_position.x * CHUNK_SIZE as i32,
        chunk_position.y * CHUNK_SIZE as i32,
        chunk_position.z * CHUNK_SIZE as i32,
    ];
    let mut base = [0_i32; 3];
    for axis in 0..3 {
        base[axis] = world_origin[axis]
            + (vertex[axis] - normal[axis] * 0.01).floor() as i32;
    }

    let sign_u = if (vertex[u_axis] - min_corner[u_axis])
        < (max_corner[u_axis] - min_corner[u_axis]) * 0.5 { -1 } else { 1 };
    let sign_v = if (vertex[v_axis] - min_corner[v_axis])
        < (max_corner[v_axis] - min_corner[v_axis]) * 0.5 { -1 } else { 1 };

    // At a maximum corner, floor(vertex) points into the block beyond the
    // rectangle. Move back one cell to select the solid block under this face.
    if sign_u > 0 {
        base[u_axis] -= 1;
    }
    if sign_v > 0 {
        base[v_axis] -= 1;
    }

    let mut side_u = base;
    side_u[u_axis] += sign_u;
    let mut side_v = base;
    side_v[v_axis] += sign_v;
    let mut corner = side_u;
    corner[v_axis] += sign_v;

    let occupied = |p: [i32; 3]| {
        chunks.get_block(crate::world::chunk::WorldBlockPosition::new(p[0], p[1], p[2]))
            .is_some_and(|block| get_definition(block).render_type == BlockRenderType::Opaque)
    };

    let side_u = occupied(side_u);
    let side_v = occupied(side_v);
    let corner = occupied(corner);

    let ao = if side_u && side_v {
        0.55
    } else {
        1.0 - 0.15 * (side_u as u8 as f32 + side_v as u8 as f32 + corner as u8 as f32)
    };
    ao
}

/// Samples block and sky light around a face corner for smooth vertex lighting.
fn vertex_light(
    vertex: [f32; 3],
    normal: [f32; 3],
    u_axis: usize,
    v_axis: usize,
    min_corner: [f32; 3],
    max_corner: [f32; 3],
    chunk_position: crate::world::chunk::ChunkPosition,
    lighting: &LightMap,
) -> [f32; 2] {
    let world_origin = [
        chunk_position.x * CHUNK_SIZE as i32,
        chunk_position.y * CHUNK_SIZE as i32,
        chunk_position.z * CHUNK_SIZE as i32,
    ];
    let mut base = [0_i32; 3];
    for axis in 0..3 {
        base[axis] = world_origin[axis]
            + (vertex[axis] - normal[axis] * 0.01).floor() as i32;
        base[axis] += normal[axis] as i32;
    }

    let sign_u = if vertex[u_axis] < (min_corner[u_axis] + max_corner[u_axis]) * 0.5 { -1 } else { 1 };
    let sign_v = if vertex[v_axis] < (min_corner[v_axis] + max_corner[v_axis]) * 0.5 { -1 } else { 1 };
    let mut samples = [[0.0; 2]; 4];
    let offsets = [
        [0, 0],
        [sign_u, 0],
        [0, sign_v],
        [sign_u, sign_v],
    ];

    for (index, offset) in offsets.iter().enumerate() {
        let mut position = base;
        position[u_axis] += offset[0];
        position[v_axis] += offset[1];
        samples[index] = lighting.sample(WorldBlockPosition::new(position[0], position[1], position[2]));
    }

    [
        samples.iter().map(|sample| sample[0]).sum::<f32>() * 0.25,
        samples.iter().map(|sample| sample[1]).sum::<f32>() * 0.25,
    ]
}

/// Greedy mesher for transparent water geometry.
pub struct WaterMesher;

impl WaterMesher {
    pub fn build(chunk: &Chunk, chunks: &ChunkManager) -> ChunkMeshData {
        let lighting = LightMap::build(chunks);
        Self::build_with_lighting(chunk, chunks, &lighting)
    }

    pub fn build_with_lighting(chunk: &Chunk, chunks: &ChunkManager, lighting: &LightMap) -> ChunkMeshData {
        ChunkMesher::build_for_render_type(chunk, chunks, BlockRenderType::Transparent, lighting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::chunk::ChunkPosition;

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
    fn isolated_water_block_produces_six_faces() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Water);
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = WaterMesher::build(chunk, &chunks);

        assert_eq!(mesh.face_count(), 6);
        assert!(mesh.face_block_ids.iter().all(|id| *id == BlockId::Water));
    }

    #[test]
    fn adjacent_water_blocks_hide_their_shared_face() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Water);
        add_block(&mut chunks, position, LocalBlockPosition::new(2, 1, 1), BlockId::Water);
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = WaterMesher::build(chunk, &chunks);

        // The top surface is split into one quad per block for smooth vertex animation.
        assert_eq!(mesh.face_count(), 7);
        let top_vertex_count = mesh
            .normals
            .iter()
            .filter(|normal| normal[1] > 0.9)
            .count();
        assert_eq!(top_vertex_count, 8);
    }

    #[test]
    fn adjacent_water_chunks_hide_their_shared_boundary_face() {
        let left_position = ChunkPosition::new(0, 0, 0);
        let right_position = ChunkPosition::new(1, 0, 0);
        let mut chunks = ChunkManager::new();
        add_block(
            &mut chunks,
            left_position,
            LocalBlockPosition::new(CHUNK_SIZE - 1, 1, 1),
            BlockId::Water,
        );
        add_block(
            &mut chunks,
            right_position,
            LocalBlockPosition::new(0, 1, 1),
            BlockId::Water,
        );

        let left = chunks.get_chunk(left_position).unwrap();
        let mesh = WaterMesher::build(left, &chunks);

        assert_eq!(mesh.face_count(), 5);
    }

    #[test]
    fn water_faces_against_opaque_blocks_are_hidden() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Water);
        add_block(&mut chunks, position, LocalBlockPosition::new(2, 1, 1), BlockId::Stone);
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = WaterMesher::build(chunk, &chunks);

        assert_eq!(mesh.face_count(), 5);
    }

    #[test]
    fn isolated_opaque_block_has_no_ambient_occlusion() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Stone);
        let chunk = chunks.get_chunk(position).unwrap();

        let mesh = ChunkMesher::build(chunk, &chunks);

        assert_eq!(mesh.face_ao.len(), mesh.face_count());
        assert!(mesh.face_ao.iter().all(|corners| *corners == [1.0; 4]));
        assert_eq!(mesh.face_light.len(), mesh.face_count());
        let top_face = mesh
            .normals
            .chunks_exact(4)
            .position(|normals| normals[0][1] > 0.9)
            .unwrap();
        assert!(mesh.face_light[top_face]
            .iter()
            .all(|light| light[1] > 0.99));
    }

    #[test]
    fn two_side_blocks_produce_horizon_corner_ao_level() {
        let position = ChunkPosition::default();
        let mut chunks = ChunkManager::new();
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 1), BlockId::Stone);
        add_block(&mut chunks, position, LocalBlockPosition::new(0, 1, 1), BlockId::Stone);
        add_block(&mut chunks, position, LocalBlockPosition::new(1, 1, 0), BlockId::Stone);

        let ao = vertex_ambient_occlusion(
            [1.0, 2.0, 1.0],
            [0.0, 1.0, 0.0],
            0,
            2,
            [1.0, 2.0, 1.0],
            [2.0, 2.0, 2.0],
            position,
            &chunks,
        );

        assert!((ao - 0.55).abs() < f32::EPSILON);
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
