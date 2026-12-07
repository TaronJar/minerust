use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, Mesh, PrimitiveTopology},
};

use crate::world::{
    block::BlockId,
    meshing::ChunkMeshData,
};

/// Converts one chunk's CPU-side geometry into a chunk-local Bevy mesh.
/// The chunk's world position is applied by its entity Transform.
pub fn build_chunk_mesh(data: ChunkMeshData) -> Mesh {
    let mut uvs = Vec::with_capacity(data.positions.len());
    let mut colors = Vec::with_capacity(data.positions.len());

    for index in 0..data.positions.len() {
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

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_indices(Indices::U32(data.indices))
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

fn block_color(block: BlockId) -> [f32; 4] {
    match block {
        BlockId::Grass => [0.30, 0.68, 0.22, 1.0],
        BlockId::Dirt => [0.48, 0.30, 0.16, 1.0],
        BlockId::Stone => [0.52, 0.54, 0.56, 1.0],
        BlockId::Sand => [0.82, 0.75, 0.48, 1.0],
        BlockId::OakLog => [0.38, 0.22, 0.10, 1.0],
        BlockId::OakLeaves => [0.16, 0.48, 0.12, 1.0],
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
