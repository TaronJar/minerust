use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, Mesh, PrimitiveTopology},
    prelude::*,
};

use crate::world::generation::{Biome, TerrainGenerator};

const LOD_RADIUS: i64 = 896;
const LOD_STEP: i64 = 16;
const INNER_RADIUS: i64 = 32;

/// Builds a low-detail terrain ring around the player from the same height map
/// used by nearby voxel chunks. Vertices are local to the supplied world center.
pub fn build_distant_terrain_mesh(
    terrain: &TerrainGenerator,
    center_x: i64,
    center_z: i64,
) -> Mesh {
    let side = (LOD_RADIUS * 2 / LOD_STEP + 1) as usize;
    let mut positions = Vec::with_capacity(side * side);
    let mut normals = Vec::with_capacity(side * side);
    let mut colors = Vec::with_capacity(side * side);
    let mut indices = Vec::with_capacity((side - 1) * (side - 1) * 6);

    for grid_z in 0..side {
        for grid_x in 0..side {
            let local_x = -LOD_RADIUS + grid_x as i64 * LOD_STEP;
            let local_z = -LOD_RADIUS + grid_z as i64 * LOD_STEP;
            let world_x = center_x + local_x;
            let world_z = center_z + local_z;
            let height = terrain.height_at(world_x, world_z) as f32;

            let left = terrain.height_at(world_x - LOD_STEP, world_z) as f32;
            let right = terrain.height_at(world_x + LOD_STEP, world_z) as f32;
            let back = terrain.height_at(world_x, world_z - LOD_STEP) as f32;
            let front = terrain.height_at(world_x, world_z + LOD_STEP) as f32;
            let normal = Vec3::new(left - right, LOD_STEP as f32 * 2.0, back - front)
                .normalize()
                .to_array();

            positions.push([local_x as f32, height, local_z as f32]);
            normals.push(normal);
            colors.push(terrain_color(
                terrain.biome_at(world_x, world_z),
                height,
            ));
        }
    }

    for grid_z in 0..(side - 1) {
        for grid_x in 0..(side - 1) {
            let local_x = -LOD_RADIUS + grid_x as i64 * LOD_STEP + LOD_STEP / 2;
            let local_z = -LOD_RADIUS + grid_z as i64 * LOD_STEP + LOD_STEP / 2;

            // Leave the immediate play area to the fully detailed voxel chunks.
            if local_x.abs() < INNER_RADIUS && local_z.abs() < INNER_RADIUS {
                continue;
            }

            let top_left = (grid_z * side + grid_x) as u32;
            let top_right = top_left + 1;
            let bottom_left = top_left + side as u32;
            let bottom_right = bottom_left + 1;

            // Counter-clockwise winding as viewed from above.
            indices.extend_from_slice(&[
                top_left,
                bottom_left,
                top_right,
                top_right,
                bottom_left,
                bottom_right,
            ]);
        }
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_indices(Indices::U32(indices))
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

fn terrain_color(biome: Biome, height: f32) -> [f32; 4] {
    match biome {
        Biome::Plains => [0.34, 0.57, 0.25, 1.0],
        Biome::Forest => [0.22, 0.43, 0.19, 1.0],
        Biome::Desert => [0.76, 0.66, 0.42, 1.0],
        Biome::Mountains if height > 104.0 => [0.82, 0.84, 0.86, 1.0],
        Biome::Mountains => [0.43, 0.45, 0.47, 1.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distant_terrain_mesh_contains_a_large_ring_and_valid_triangles() {
        let terrain = TerrainGenerator::new(12345);
        let mesh = build_distant_terrain_mesh(&terrain, 0, 0);

        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        let indices = mesh.indices().unwrap();

        assert_eq!(positions.len(), 113 * 113);
        assert!(!indices.is_empty());
        assert_eq!(indices.len() % 3, 0);
    }
}
