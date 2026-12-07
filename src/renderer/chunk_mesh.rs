use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, Mesh, PrimitiveTopology},
};

use crate::world::{
    block::BlockId,
    chunk::{ChunkPosition, CHUNK_SIZE},
    meshing::ChunkMeshData,
};

/// Combines chunk-local CPU meshes into one Bevy render mesh.
///
/// Vertex colors distinguish block types until the texture atlas/material system
/// is introduced. Chunk positions are applied here, keeping meshing data local.
pub fn build_world_mesh(chunks: &[(ChunkPosition, ChunkMeshData)]) -> Mesh {
    let total_vertices: usize = chunks.iter().map(|(_, data)| data.positions.len()).sum();
    let total_indices: usize = chunks.iter().map(|(_, data)| data.indices.len()).sum();

    let mut positions = Vec::with_capacity(total_vertices);
    let mut normals = Vec::with_capacity(total_vertices);
    let mut uvs = Vec::with_capacity(total_vertices);
    let mut colors = Vec::with_capacity(total_vertices);
    let mut indices = Vec::with_capacity(total_indices);

    for (chunk_position, data) in chunks {
        let vertex_offset = positions.len() as u32;
        let world_offset = [
            chunk_position.x as f32 * CHUNK_SIZE as f32,
            chunk_position.y as f32 * CHUNK_SIZE as f32,
            chunk_position.z as f32 * CHUNK_SIZE as f32,
        ];

        for (index, position) in data.positions.iter().enumerate() {
            positions.push([
                position[0] + world_offset[0],
                position[1] + world_offset[1],
                position[2] + world_offset[2],
            ]);
            normals.push(data.normals[index]);

            let uv = match index % 4 {
                0 => [0.0, 0.0],
                1 => [0.0, 1.0],
                2 => [1.0, 1.0],
                _ => [1.0, 0.0],
            };
            uvs.push(uv);
        }

        for block in &data.face_block_ids {
            let color = block_color(*block);
            colors.extend_from_slice(&[color; 4]);
        }

        indices.extend(data.indices.iter().map(|index| index + vertex_offset));
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_indices(Indices::U32(indices))
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

fn block_color(block: BlockId) -> [f32; 4] {
    match block {
        BlockId::Grass => [0.30, 0.68, 0.22, 1.0],
        BlockId::Dirt => [0.48, 0.30, 0.16, 1.0],
        BlockId::Stone => [0.52, 0.54, 0.56, 1.0],
        BlockId::Sand => [0.82, 0.75, 0.48, 1.0],
        BlockId::Air | BlockId::Water => [1.0, 1.0, 1.0, 1.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_colors_are_opaque_and_distinguish_terrain_types() {
        let grass = block_color(BlockId::Grass);
        let dirt = block_color(BlockId::Dirt);
        let stone = block_color(BlockId::Stone);

        assert_eq!(grass[3], 1.0);
        assert_eq!(dirt[3], 1.0);
        assert_eq!(stone[3], 1.0);
        assert_ne!(grass, dirt);
        assert_ne!(dirt, stone);
    }
}
