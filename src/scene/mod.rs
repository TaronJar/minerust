use bevy::prelude::*;

use crate::{
    player::{PlayerCamera, PlayerPhysics},
    renderer::build_chunk_mesh,
    world::{
        chunk::{ChunkManager, ChunkPosition, CHUNK_SIZE},
        generation::{ChunkGenerator, TerrainGenerator},
        meshing::ChunkMesher,
    },
};

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_scene);
    }
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    const WORLD_SEED: i32 = 12345;
    const HORIZONTAL_CHUNK_RADIUS: i32 = 1;
    const VERTICAL_CHUNK_COUNT: i32 = 5;
    const PLAYER_SPAWN_X: f32 = 8.0;
    const PLAYER_SPAWN_Z: f32 = 8.0;

    let generator = ChunkGenerator::new(WORLD_SEED);
    let mut chunk_manager = ChunkManager::new();
    let mut chunk_positions = Vec::new();

    // Generate a small 3x3 column of chunks, five chunks high.
    // Insert every chunk before meshing so shared boundary faces are culled.
    for chunk_y in 0..VERTICAL_CHUNK_COUNT {
        for chunk_z in -HORIZONTAL_CHUNK_RADIUS..=HORIZONTAL_CHUNK_RADIUS {
            for chunk_x in -HORIZONTAL_CHUNK_RADIUS..=HORIZONTAL_CHUNK_RADIUS {
                let position = ChunkPosition::new(chunk_x, chunk_y, chunk_z);
                let chunk = generator.generate_chunk(position);
                chunk_manager.insert_chunk(chunk);
                chunk_positions.push(position);
            }
        }
    }

    let chunk_meshes: Vec<_> = chunk_positions
        .iter()
        .filter_map(|position| {
            let chunk = chunk_manager.get_chunk(*position)?;
            let mesh_data = ChunkMesher::build(chunk, &chunk_manager);
            (!mesh_data.is_empty()).then_some((*position, mesh_data))
        })
        .collect();

    // Keep generated blocks available to player collision queries.
    commands.insert_resource(chunk_manager);

    let material_handle = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        ..StandardMaterial::default()
    });

    // Each chunk gets its own mesh entity and local-space geometry.
    // This is the foundation for per-chunk updates, culling, and streaming.
    for (position, mesh_data) in chunk_meshes {
        let mesh_handle = meshes.add(build_chunk_mesh(&mesh_data));
        let world_position = Vec3::new(
            position.x as f32 * CHUNK_SIZE as f32,
            position.y as f32 * CHUNK_SIZE as f32,
            position.z as f32 * CHUNK_SIZE as f32,
        );

        commands.spawn((
            Mesh3d(mesh_handle),
            MeshMaterial3d(material_handle.clone()),
            Transform::from_translation(world_position),
        ));
    }

    // Broad sunlight gives every terrain face consistent directional lighting.
    commands.spawn((
        DirectionalLight {
            illuminance: 5_000.0,
            shadow_maps_enabled: false,
            ..DirectionalLight::default()
        },
        Transform::from_xyz(60.0, 100.0, 40.0)
            .looking_at(Vec3::new(8.0, 40.0, 8.0), Vec3::Y),
    ));

    // Spawn the player just above the generated terrain surface.
    let terrain = TerrainGenerator::new(WORLD_SEED);
    let spawn_height = terrain.height_at(
        PLAYER_SPAWN_X as i64,
        PLAYER_SPAWN_Z as i64,
    ) as f32 + 2.65;

    commands.spawn((
        Camera3d::default(),
        PlayerCamera::default(),
        PlayerPhysics::default(),
        AmbientLight {
            color: Color::WHITE,
            brightness: 8.0,
            ..AmbientLight::default()
        },
        Transform::from_xyz(PLAYER_SPAWN_X, spawn_height, PLAYER_SPAWN_Z),
    ));
}
