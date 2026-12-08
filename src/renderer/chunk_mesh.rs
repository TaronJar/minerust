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

    for (face_index, block) in data.face_block_ids.iter().enumerate() {
        let start = face_index * 4;
        let normal = data.normals[start];
        let face_positions = &data.positions[start..start + 4];
        let max_y = face_positions
            .iter()
            .map(|position| position[1])
            .fold(f32::NEG_INFINITY, f32::max);

        for (corner_index, position) in face_positions.iter().enumerate() {
            let uv = if normal[1].abs() > 0.5 {
                [position[0], position[2]]
            } else if normal[0].abs() > 0.5 {
                [position[2], position[1]]
            } else {
                [position[0], position[1]]
            };
            uvs.push(uv);
            let ao = data.face_ao[face_index][corner_index];
            let sky_light = data.face_light[face_index][corner_index][1];
            colors.push(face_vertex_color(*block, normal, position[1], max_y, ao, sky_light));
        }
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

fn face_vertex_color(
    block: BlockId,
    normal: [f32; 3],
    vertex_y: f32,
    face_max_y: f32,
    ambient_occlusion: f32,
    sky_light: f32,
) -> [f32; 4] {
    let mut color = match block {
        BlockId::Grass if normal[1] > 0.5 => [0.34, 0.72, 0.24, 1.0],
        BlockId::Grass if normal[1] < -0.5 => [0.43, 0.29, 0.17, 1.0],
        BlockId::Grass => {
            if face_max_y - vertex_y < 0.001 {
                [0.34, 0.66, 0.22, 1.0]
            } else {
                [0.47, 0.31, 0.18, 1.0]
            }
        }
        BlockId::Dirt => [0.52, 0.34, 0.21, 1.0],
        BlockId::Stone => [0.66, 0.67, 0.68, 1.0],
        BlockId::Sand => [0.88, 0.79, 0.53, 1.0],
        BlockId::OakLog if normal[1].abs() > 0.5 => [0.72, 0.49, 0.25, 1.0],
        BlockId::OakLog => [0.48, 0.29, 0.14, 1.0],
        BlockId::OakLeaves => [0.30, 0.60, 0.19, 1.0],
        BlockId::Air | BlockId::Water => [1.0, 1.0, 1.0, 1.0],
    };

    // Horizon's Overworld directional shade, decoded from its gamma-space
    // reference values into linear light before multiplying the surface.
    let shade_gamma: f32 = if normal[1] > 0.5 {
        1.0
    } else if normal[1] < -0.5 {
        0.5
    } else if normal[0].abs() > 0.5 {
        0.6
    } else {
        0.8
    };
    let shade_linear = shade_gamma.powf(2.2);

    let ao_linear = ambient_occlusion.powf(2.2);
    let sky_factor = 0.12 + sky_light.clamp(0.0, 1.0) * 0.88;
    color[0] *= shade_linear * ao_linear * sky_factor;
    color[1] *= shade_linear * ao_linear * sky_factor;
    color[2] *= shade_linear * ao_linear * sky_factor;
    color
}

/// Builds a seamless pixel-grain texture that repeats once per block face.
pub fn create_terrain_texture() -> bevy::prelude::Image {
    use bevy::{
        asset::RenderAssetUsages,
        image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };

    const SIZE: usize = 16;
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);

    for y in 0..SIZE {
        for x in 0..SIZE {
            let hash = (x as u32)
                .wrapping_mul(0x45d9f3b)
                .wrapping_add((y as u32).wrapping_mul(0x119de1f3))
                .wrapping_add(((x * y + 17) as u32).wrapping_mul(0x3449));
            let noise = ((hash ^ (hash >> 13)).wrapping_mul(0x5bd1e995) >> 24) as i32;
            let cluster = if (x / 4 + y / 4) % 2 == 0 { 5 } else { -3 };
            let value = (226 + (noise % 25) - 12 + cluster).clamp(190, 255) as u8;
            pixels.extend_from_slice(&[value, value, value, 255]);
        }
    }

    let mut image = bevy::prelude::Image::new_fill(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::nearest()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directional_shade_matches_horizon_overworld_reference() {
        let top = face_vertex_color(BlockId::Stone, [0.0, 1.0, 0.0], 1.0, 1.0, 1.0, 1.0);
        let north_south = face_vertex_color(BlockId::Stone, [0.0, 0.0, 1.0], 1.0, 1.0, 1.0, 1.0);
        let east_west = face_vertex_color(BlockId::Stone, [1.0, 0.0, 0.0], 1.0, 1.0, 1.0, 1.0);
        let bottom = face_vertex_color(BlockId::Stone, [0.0, -1.0, 0.0], 1.0, 1.0, 1.0, 1.0);

        assert!((top[0] - 0.66).abs() < 0.001);
        assert!((north_south[0] - 0.66 * 0.8_f32.powf(2.2)).abs() < 0.001);
        assert!((east_west[0] - 0.66 * 0.6_f32.powf(2.2)).abs() < 0.001);
        assert!((bottom[0] - 0.66 * 0.5_f32.powf(2.2)).abs() < 0.001);
    }

    #[test]
    fn skylight_darkens_faces_without_changing_alpha() {
        let daylight = face_vertex_color(
            BlockId::Stone,
            [0.0, 1.0, 0.0],
            1.0,
            1.0,
            1.0,
            1.0,
        );
        let darkness = face_vertex_color(
            BlockId::Stone,
            [0.0, 1.0, 0.0],
            1.0,
            1.0,
            1.0,
            0.0,
        );

        assert!(darkness[0] < daylight[0]);
        assert_eq!(darkness[3], daylight[3]);
    }

    #[test]
    fn block_colors_are_opaque_and_distinguish_terrain_types() {
        let grass = face_vertex_color(BlockId::Grass, [0.0, 1.0, 0.0], 1.0, 1.0, 1.0, 1.0);
        let dirt = face_vertex_color(BlockId::Dirt, [0.0, 1.0, 0.0], 1.0, 1.0, 1.0, 1.0);
        let stone = face_vertex_color(BlockId::Stone, [0.0, 1.0, 0.0], 1.0, 1.0, 1.0, 1.0);

        assert_eq!(grass[3], 1.0);
        assert_eq!(dirt[3], 1.0);
        assert_eq!(stone[3], 1.0);
        assert_ne!(grass, dirt);
        assert_ne!(dirt, stone);
    }
}
