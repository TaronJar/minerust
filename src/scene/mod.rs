use std::collections::HashSet;

use bevy::{
    mesh::VertexAttributeValues,
    prelude::*,
    tasks::{futures_lite::future, AsyncComputeTaskPool, Task},
};

use crate::{
    player::{PlayerCamera, PlayerPhysics, PlayerPosition},
    renderer::{build_chunk_mesh, build_distant_terrain_mesh},
    world::{
        chunk::{ChunkManager, ChunkPosition, CHUNK_SIZE},
        generation::{ChunkGenerator, TerrainGenerator, SEA_LEVEL},
        meshing::{ChunkMeshData, ChunkMesher, WaterMesher},
    },
};

const WORLD_SEED: i32 = 12345;
const HORIZONTAL_CHUNK_RADIUS: i32 = 1;
const VERTICAL_CHUNK_COUNT: i32 = 8;
const MAX_ACTIVE_CHUNK_GENERATION_TASKS: usize = 4;
const MAX_ACTIVE_CHUNK_MESH_TASKS: usize = 2;
const PLAYER_SPAWN_X: f32 = 8.0;
const PLAYER_SPAWN_Z: f32 = 8.0;
const DAY_LENGTH_SECONDS: f32 = 600.0;
const SUN_TARGET: Vec3 = Vec3::new(8.0, 40.0, 8.0);
const SUN_OFFSET: Vec3 = Vec3::new(52.0, 60.0, 32.0);

#[derive(Resource, Clone, Copy)]
struct ChunkStreamingSettings {
    world_seed: i32,
    horizontal_radius: i32,
    vertical_chunk_count: i32,
}

#[derive(Resource)]
struct ChunkMaterials {
    opaque: Handle<StandardMaterial>,
    water: Handle<StandardMaterial>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChunkRenderLayer {
    Opaque,
    Water,
}

#[derive(Component)]
struct ChunkRenderTag {
    position: ChunkPosition,
    layer: ChunkRenderLayer,
}

#[derive(Component)]
struct WaterSurfaceAnimation {
    base_positions: Vec<[f32; 3]>,
    surface_y: f32,
    origin_x: f32,
    origin_z: f32,
}

#[derive(Component)]
struct SunLight;

#[derive(Resource)]
struct DayNightCycle {
    elapsed_seconds: f32,
    day_illuminance: f32,
}

#[derive(Resource)]
struct ChunkStreamingState {
    center_x: i32,
    center_z: i32,
    desired: HashSet<ChunkPosition>,
}

#[derive(Resource)]
struct DistantTerrainState {
    center_x: i32,
    center_z: i32,
}

#[derive(Resource, Default)]
struct PendingDistantTerrainTask {
    active: Option<(i32, i32, Task<Mesh>)>,
}

#[derive(Component)]
struct DistantTerrainTag;

#[derive(Resource, Default)]
struct PendingChunkTasks {
    active: Vec<(ChunkPosition, Task<crate::world::chunk::Chunk>)>,
    queued: Vec<ChunkPosition>,
}

#[derive(Resource, Default)]
struct PendingChunkMeshTasks {
    active: Vec<(ChunkPosition, [bool; 7], Task<(ChunkMeshData, ChunkMeshData)>)>,
    queued: Vec<(ChunkPosition, [bool; 7])>,
}

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingChunkTasks>()
            .init_resource::<PendingChunkMeshTasks>()
            .init_resource::<PendingDistantTerrainTask>()
            .add_systems(Startup, setup_scene)
            .add_systems(Update, (update_day_night_cycle, animate_water_surfaces))
            .add_systems(Update, (update_distant_terrain, collect_distant_terrain).chain())
            .add_systems(
                Update,
                (
                    update_chunk_streaming,
                    collect_generated_chunks,
                    collect_generated_meshes,
                )
                    .chain(),
            );
    }
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let settings = ChunkStreamingSettings {
        world_seed: WORLD_SEED,
        horizontal_radius: HORIZONTAL_CHUNK_RADIUS,
        vertical_chunk_count: VERTICAL_CHUNK_COUNT,
    };

    let generator = ChunkGenerator::new(settings.world_seed);
    let mut chunk_manager = ChunkManager::new();
    let initial_positions = desired_chunk_positions(
        0,
        0,
        settings.horizontal_radius,
        settings.vertical_chunk_count,
    );

    let initial_desired = initial_positions.iter().copied().collect();

    // Generate the initial area before meshing so shared boundary faces are culled.
    for position in &initial_positions {
        chunk_manager.insert_chunk(generator.generate_chunk(*position));
    }

    let opaque_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        ..StandardMaterial::default()
    });
    let water_material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.12, 0.42, 0.78, 0.58),
        perceptual_roughness: 0.18,
        alpha_mode: AlphaMode::Blend,
        ..StandardMaterial::default()
    });

    for position in initial_positions {
        let Some(chunk) = chunk_manager.get_chunk(position) else {
            continue;
        };
        let world_position = chunk_world_position(position);
        let opaque_mesh = ChunkMesher::build(chunk, &chunk_manager);
        if !opaque_mesh.is_empty() {
            commands.spawn((
                Mesh3d(meshes.add(build_chunk_mesh(opaque_mesh))),
                MeshMaterial3d(opaque_material.clone()),
                Transform::from_translation(world_position),
                ChunkRenderTag {
                    position,
                    layer: ChunkRenderLayer::Opaque,
                },
            ));
        }

        let water_mesh = WaterMesher::build(chunk, &chunk_manager);
        if !water_mesh.is_empty() {
            let (water_mesh, animation) = build_water_render_mesh(water_mesh, position);
            commands.spawn((
                Mesh3d(meshes.add(water_mesh)),
                MeshMaterial3d(water_material.clone()),
                Transform::from_translation(world_position),
                ChunkRenderTag {
                    position,
                    layer: ChunkRenderLayer::Water,
                },
                animation,
            ));
        }
    }

    commands.insert_resource(chunk_manager);
    commands.insert_resource(ChunkStreamingState {
        center_x: 0,
        center_z: 0,
        desired: initial_desired,
    });
    commands.insert_resource(settings);
    commands.insert_resource(ChunkMaterials {
        opaque: opaque_material.clone(),
        water: water_material.clone(),
    });

    // Minecraft-like daytime sky: a clean blue background instead of
    // physically simulated atmospheric scattering.
    commands.insert_resource(ClearColor(Color::srgb(0.53, 0.78, 0.96)));
    commands.insert_resource(GlobalAmbientLight::default());

    let sun = DirectionalLight::default();
    commands.insert_resource(DayNightCycle {
        // Start at midday so the scene opens with the lighting already tested.
        elapsed_seconds: DAY_LENGTH_SECONDS * 0.25,
        day_illuminance: sun.illuminance,
    });
    commands.spawn((
        SunLight,
        sun,
        Transform::from_translation(SUN_TARGET + SUN_OFFSET)
            .looking_at(SUN_TARGET, Vec3::Y),
    ));

    let terrain = TerrainGenerator::new(WORLD_SEED);
    let spawn_height = terrain.height_at(
        PLAYER_SPAWN_X as i64,
        PLAYER_SPAWN_Z as i64,
    ) as f32 + 2.65;

    commands.spawn((
        Camera3d::default(),
        PlayerCamera::default(),
        PlayerPhysics::default(),
        PlayerPosition::new(Vec3::new(PLAYER_SPAWN_X, spawn_height, PLAYER_SPAWN_Z)),
        Transform::from_xyz(PLAYER_SPAWN_X, spawn_height, PLAYER_SPAWN_Z),
    ));

    // A lightweight terrain ring extends the visible landscape far beyond voxel chunks.
    let distant_terrain = build_distant_terrain_mesh(
        &terrain,
        PLAYER_SPAWN_X as i64,
        PLAYER_SPAWN_Z as i64,
    );
    commands.spawn((
        Mesh3d(meshes.add(distant_terrain)),
        MeshMaterial3d(opaque_material),
        Transform::from_xyz(PLAYER_SPAWN_X, 0.0, PLAYER_SPAWN_Z),
        DistantTerrainTag,
    ));
    commands.insert_resource(DistantTerrainState {
        center_x: 0,
        center_z: 0,
    });
}

/// Slowly moves the sun through a full day/night cycle.
fn update_day_night_cycle(
    time: Res<Time>,
    mut cycle: ResMut<DayNightCycle>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<SunLight>>,
    mut clear_color: ResMut<ClearColor>,
) {
    cycle.elapsed_seconds = (cycle.elapsed_seconds + time.delta_secs()) % DAY_LENGTH_SECONDS;

    let phase = cycle.elapsed_seconds / DAY_LENGTH_SECONDS * std::f32::consts::TAU;
    let daylight = phase.sin().max(0.0);
    let smooth_daylight = daylight * daylight * (3.0 - 2.0 * daylight);

    if let Ok((mut light, mut transform)) = sun.single_mut() {
        let distance = SUN_OFFSET.length();
        let max_elevation = SUN_OFFSET.y / distance;
        let elevation = max_elevation * phase.sin();
        let horizontal_distance = distance * (1.0 - elevation * elevation).sqrt();
        let horizontal = Vec3::new(SUN_OFFSET.x, 0.0, SUN_OFFSET.z).normalize();
        let sun_offset = horizontal * horizontal_distance + Vec3::Y * (elevation * distance);
        transform.translation = SUN_TARGET + sun_offset;
        transform.look_at(SUN_TARGET, Vec3::Y);
        // Keep a little directional light at night so terrain never collapses to black.
        light.illuminance = cycle.day_illuminance * (0.08 + 0.92 * smooth_daylight);
    }

    // Keep the engine's default ambient contribution; only tint the sky over time.
    let day_sky = Vec3::new(0.53, 0.78, 0.96);
    let night_sky = Vec3::new(0.025, 0.035, 0.09);
    let sky = night_sky.lerp(day_sky, smooth_daylight);
    clear_color.0 = Color::srgb(sky.x, sky.y, sky.z);
}


/// Rebuilds the distant terrain ring asynchronously when the player enters another chunk.
fn update_distant_terrain(
    player: Query<&Transform, With<PlayerCamera>>,
    mut state: ResMut<DistantTerrainState>,
    mut pending: ResMut<PendingDistantTerrainTask>,
) {
    let Ok(transform) = player.single() else {
        return;
    };

    let center_x = (transform.translation.x.floor() as i32).div_euclid(CHUNK_SIZE as i32);
    let center_z = (transform.translation.z.floor() as i32).div_euclid(CHUNK_SIZE as i32);

    if center_x == state.center_x && center_z == state.center_z {
        return;
    }

    state.center_x = center_x;
    state.center_z = center_z;

    let world_center_x = i64::from(center_x) * CHUNK_SIZE as i64 + CHUNK_SIZE as i64 / 2;
    let world_center_z = i64::from(center_z) * CHUNK_SIZE as i64 + CHUNK_SIZE as i64 / 2;
    let seed = WORLD_SEED;

    // Replacing the task drops any obsolete request if the player moved again.
    pending.active = Some((
        center_x,
        center_z,
        AsyncComputeTaskPool::get().spawn(async move {
            build_distant_terrain_mesh(
                &TerrainGenerator::new(seed),
                world_center_x,
                world_center_z,
            )
        }),
    ));
}

/// Installs only the newest completed distant terrain mesh.
fn collect_distant_terrain(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    state: Res<DistantTerrainState>,
    mut pending: ResMut<PendingDistantTerrainTask>,
    distant_entities: Query<Entity, With<DistantTerrainTag>>,
) {
    let completed = match pending.active.as_mut() {
        Some((center_x, center_z, task)) => {
            future::block_on(future::poll_once(task))
                .map(|mesh| (*center_x, *center_z, mesh))
        }
        None => None,
    };

    let Some((center_x, center_z, mesh)) = completed else {
        return;
    };
    pending.active = None;

    if center_x != state.center_x || center_z != state.center_z {
        return;
    }

    let Ok(entity) = distant_entities.single() else {
        return;
    };
    let world_x = center_x as f32 * CHUNK_SIZE as f32 + CHUNK_SIZE as f32 * 0.5;
    let world_z = center_z as f32 * CHUNK_SIZE as f32 + CHUNK_SIZE as f32 * 0.5;
    commands.entity(entity).insert((
        Mesh3d(meshes.add(mesh)),
        Transform::from_xyz(world_x, 0.0, world_z),
    ));
}

/// Loads the desired area around the player and unloads chunks outside it.
/// Only chunks whose own neighborhood changed have their meshes rebuilt.
fn update_chunk_streaming(
    mut commands: Commands,
    settings: Res<ChunkStreamingSettings>,
    mut streaming_state: ResMut<ChunkStreamingState>,
    mut chunks: ResMut<ChunkManager>,
    mut pending: ResMut<PendingChunkTasks>,
    mut pending_meshes: ResMut<PendingChunkMeshTasks>,
    player: Query<&Transform, With<PlayerCamera>>,
    rendered_chunks: Query<(Entity, &ChunkRenderTag)>,
) {
    let Ok(player_transform) = player.single() else {
        return;
    };

    let center_x = (player_transform.translation.x.floor() as i32)
        .div_euclid(CHUNK_SIZE as i32);
    let center_z = (player_transform.translation.z.floor() as i32)
        .div_euclid(CHUNK_SIZE as i32);

    if center_x == streaming_state.center_x && center_z == streaming_state.center_z {
        return;
    }

    let desired = desired_chunk_positions(
        center_x,
        center_z,
        settings.horizontal_radius,
        settings.vertical_chunk_count,
    );
    streaming_state.center_x = center_x;
    streaming_state.center_z = center_z;
    streaming_state.desired = desired.clone();

    let loaded: HashSet<_> = chunks.chunk_positions().collect();

    let to_unload: Vec<_> = loaded.difference(&desired).copied().collect();
    let to_load: Vec<_> = desired.difference(&loaded).copied().collect();

    if to_unload.is_empty() && to_load.is_empty() {
        return;
    }

    let mut affected = HashSet::new();

    // Unloaded chunks disappear immediately, but neighboring chunks keep their
    // current meshes until replacement meshes are ready.
    for position in to_unload {
        chunks.remove_chunk(position);
        for (entity, render_tag) in &rendered_chunks {
            if render_tag.position == position {
                commands.entity(entity).despawn();
            }
        }
        add_chunk_and_neighbors(&mut affected, position);
    }

    for position in to_load {
        if !pending.queued.contains(&position)
            && !pending.active.iter().any(|(active, _)| *active == position)
        {
            pending.queued.push(position);
        }
    }

    // Keep existing neighbor meshes visible while replacement meshes are built.
    // New geometry is swapped in only after its background task completes.

    // Rebuild only meshes whose neighbor availability may have changed, off-thread.
    for position in affected {
        spawn_chunk_mesh_task(position, &chunks, &mut pending_meshes);
    }
}

/// Collects finished CPU generation jobs and schedules background mesh builds.
fn collect_generated_chunks(
    settings: Res<ChunkStreamingSettings>,
    streaming_state: Res<ChunkStreamingState>,
    mut chunks: ResMut<ChunkManager>,
    mut pending: ResMut<PendingChunkTasks>,
    mut pending_meshes: ResMut<PendingChunkMeshTasks>,
) {
    let desired = &streaming_state.desired;

    let mut completed = Vec::new();
    pending.active.retain_mut(|(position, task)| {
        if let Some(chunk) = future::block_on(future::poll_once(task)) {
            completed.push((*position, chunk));
            false
        } else {
            true
        }
    });

    // Drop queued requests that are no longer inside the player's desired area.
    pending.queued.retain(|position| desired.contains(position));
    pending.queued.sort_by_key(|position| {
        horizontal_chunk_distance_squared(*position, streaming_state.center_x, streaming_state.center_z)
    });

    let mut affected = HashSet::new();
    for (position, chunk) in completed {
        // Discard results for chunks that left the desired area while generating.
        if !desired.contains(&position) {
            continue;
        }
        chunks.insert_chunk(chunk);
        add_chunk_and_neighbors(&mut affected, position);
    }

    // Do not remove existing render entities here. Their replacement meshes
    // will be installed atomically when the corresponding worker task finishes.
    for position in affected {
        spawn_chunk_mesh_task(position, &chunks, &mut pending_meshes);
    }

    // Keep only four generation jobs active; nearest queued chunks go first.
    while pending.active.len() < MAX_ACTIVE_CHUNK_GENERATION_TASKS {
        let Some(position) = pending.queued.first().copied() else {
            break;
        };
        pending.queued.remove(0);
        if !desired.contains(&position) || chunks.get_chunk(position).is_some() {
            continue;
        }
        let seed = settings.world_seed;
        let task = AsyncComputeTaskPool::get().spawn(async move {
            ChunkGenerator::new(seed).generate_chunk(position)
        });
        pending.active.push((position, task));
    }
}


/// Queues a mesh rebuild for the current neighborhood snapshot.
fn spawn_chunk_mesh_task(
    position: ChunkPosition,
    chunks: &ChunkManager,
    pending: &mut PendingChunkMeshTasks,
) {
    if chunks.get_chunk(position).is_none() {
        return;
    }

    let signature = neighborhood_signature(chunks, position);
    queue_mesh_request(&mut pending.queued, position, signature);

    // An identical active task already produces the requested neighborhood.
    if pending.active.iter().any(|(active_position, active_signature, _)| {
        *active_position == position && *active_signature == signature
    }) {
        pending.queued.retain(|(queued_position, queued_signature)| {
            *queued_position != position || *queued_signature != signature
        });
    }
}

/// Adds or replaces a queued request, keeping at most one queued signature per chunk.
fn queue_mesh_request(
    queued: &mut Vec<(ChunkPosition, [bool; 7])>,
    position: ChunkPosition,
    signature: [bool; 7],
) {
    if let Some((_, queued_signature)) = queued
        .iter_mut()
        .find(|(queued_position, _)| *queued_position == position)
    {
        *queued_signature = signature;
    } else {
        queued.push((position, signature));
    }
}

/// A result is valid only while the same seven-chunk neighborhood is still loaded.
fn neighborhood_signature(chunks: &ChunkManager, position: ChunkPosition) -> [bool; 7] {
    [
        chunks.get_chunk(position).is_some(),
        chunks
            .get_chunk(ChunkPosition::new(position.x - 1, position.y, position.z))
            .is_some(),
        chunks
            .get_chunk(ChunkPosition::new(position.x + 1, position.y, position.z))
            .is_some(),
        chunks
            .get_chunk(ChunkPosition::new(position.x, position.y - 1, position.z))
            .is_some(),
        chunks
            .get_chunk(ChunkPosition::new(position.x, position.y + 1, position.z))
            .is_some(),
        chunks
            .get_chunk(ChunkPosition::new(position.x, position.y, position.z - 1))
            .is_some(),
        chunks
            .get_chunk(ChunkPosition::new(position.x, position.y, position.z + 1))
            .is_some(),
    ]
}

/// Installs completed meshes, discards stale requests, and fills the bounded worker queue.
fn collect_generated_meshes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Res<ChunkMaterials>,
    chunks: Res<ChunkManager>,
    streaming_state: Res<ChunkStreamingState>,
    mut pending: ResMut<PendingChunkMeshTasks>,
    rendered_chunks: Query<(Entity, &ChunkRenderTag)>,
) {
    let desired = &streaming_state.desired;

    let mut completed = Vec::new();
    pending.active.retain_mut(|(position, signature, task)| {
        if let Some(mesh_data) = future::block_on(future::poll_once(task)) {
            completed.push((*position, *signature, mesh_data));
            false
        } else {
            true
        }
    });

    for (position, signature, (opaque_mesh, water_mesh)) in completed {
        if !desired.contains(&position)
            || neighborhood_signature(&chunks, position) != signature
            || chunks.get_chunk(position).is_none()
        {
            continue;
        }

        install_chunk_layer(
            &mut commands,
            &mut meshes,
            &rendered_chunks,
            position,
            ChunkRenderLayer::Opaque,
            &materials.opaque,
            opaque_mesh,
        );
        install_chunk_layer(
            &mut commands,
            &mut meshes,
            &rendered_chunks,
            position,
            ChunkRenderLayer::Water,
            &materials.water,
            water_mesh,
        );
    }

    // Queued requests are cheap metadata only. Drop entries whose center chunk
    // disappeared or whose neighborhood changed before a worker was available.
    pending.queued.retain(|(position, signature)| {
        desired.contains(position)
            && chunks.get_chunk(*position).is_some()
            && neighborhood_signature(&chunks, *position) == *signature
    });
    pending.queued.sort_by_key(|(position, _)| {
        horizontal_chunk_distance_squared(
            *position,
            streaming_state.center_x,
            streaming_state.center_z,
        )
    });

    // Snapshot only when a worker slot is available, avoiding copies for requests
    // that may become stale while waiting in the queue.
    while pending.active.len() < MAX_ACTIVE_CHUNK_MESH_TASKS {
        let Some((position, signature)) = pending.queued.first().copied() else {
            break;
        };
        pending.queued.remove(0);

        if !desired.contains(&position)
            || chunks.get_chunk(position).is_none()
            || neighborhood_signature(&chunks, position) != signature
        {
            continue;
        }

        if pending.active.iter().any(|(active_position, active_signature, _)| {
            *active_position == position && *active_signature == signature
        }) {
            continue;
        }

        let snapshot = chunks.clone_neighborhood(position);
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let Some(chunk) = snapshot.get_chunk(position) else {
                return (ChunkMeshData::default(), ChunkMeshData::default());
            };
            (
                ChunkMesher::build(chunk, &snapshot),
                WaterMesher::build(chunk, &snapshot),
            )
        });
        pending.active.push((position, signature, task));
    }
}


fn install_chunk_layer(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    rendered_chunks: &Query<(Entity, &ChunkRenderTag)>,
    position: ChunkPosition,
    layer: ChunkRenderLayer,
    material: &Handle<StandardMaterial>,
    mesh_data: ChunkMeshData,
) {
    let existing_entity = rendered_chunks.iter().find_map(|(entity, tag)| {
        (tag.position == position && tag.layer == layer).then_some(entity)
    });

    if mesh_data.is_empty() {
        if let Some(entity) = existing_entity {
            commands.entity(entity).despawn();
        }
        return;
    }

    if layer == ChunkRenderLayer::Water {
        let (mesh, animation) = build_water_render_mesh(mesh_data, position);
        let mesh_handle = meshes.add(mesh);
        if let Some(entity) = existing_entity {
            commands.entity(entity).insert((Mesh3d(mesh_handle), animation));
        } else {
            commands.spawn((
                Mesh3d(mesh_handle),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(chunk_world_position(position)),
                ChunkRenderTag { position, layer },
                animation,
            ));
        }
    } else {
        let mesh_handle = meshes.add(build_chunk_mesh(mesh_data));
        if let Some(entity) = existing_entity {
            commands.entity(entity).insert(Mesh3d(mesh_handle));
        } else {
            commands.spawn((
                Mesh3d(mesh_handle),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(chunk_world_position(position)),
                ChunkRenderTag { position, layer },
            ));
        }
    }
}

fn build_water_render_mesh(
    data: ChunkMeshData,
    position: ChunkPosition,
) -> (Mesh, WaterSurfaceAnimation) {
    let base_positions = data.positions.clone();
    let surface_y = (SEA_LEVEL + 1 - i64::from(position.y) * CHUNK_SIZE as i64) as f32;
    let origin_x = position.x as f32 * CHUNK_SIZE as f32;
    let origin_z = position.z as f32 * CHUNK_SIZE as f32;

    (
        build_chunk_mesh(data),
        WaterSurfaceAnimation {
            base_positions,
            surface_y,
            origin_x,
            origin_z,
        },
    )
}

fn animate_water_surfaces(
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    water_surfaces: Query<(&Mesh3d, &WaterSurfaceAnimation)>,
) {
    let elapsed = time.elapsed_secs();

    for (mesh_3d, animation) in &water_surfaces {
        let Some(mut mesh) = meshes.get_mut(&mesh_3d.0) else {
            continue;
        };
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        else {
            continue;
        };

        for (position, base) in positions.iter_mut().zip(&animation.base_positions) {
            *position = *base;
            if (base[1] - animation.surface_y).abs() > 0.001 {
                continue;
            }

            let world_x = base[0] + animation.origin_x;
            let world_z = base[2] + animation.origin_z;
            let wave = (world_x * 0.24 + elapsed * 1.15).sin() * 0.035
                + (world_z * 0.19 - elapsed * 0.85).sin() * 0.025
                + ((world_x + world_z) * 0.12 + elapsed * 0.62).sin() * 0.015;
            position[1] += wave;
        }
    }
}

fn horizontal_chunk_distance_squared(position: ChunkPosition, center_x: i32, center_z: i32) -> i64 {
    let dx = i64::from(position.x) - i64::from(center_x);
    let dz = i64::from(position.z) - i64::from(center_z);
    dx * dx + dz * dz
}

fn desired_chunk_positions(
    center_x: i32,
    center_z: i32,
    horizontal_radius: i32,
    vertical_chunk_count: i32,
) -> HashSet<ChunkPosition> {
    let mut positions = HashSet::new();

    for chunk_y in 0..vertical_chunk_count {
        for chunk_z in (center_z - horizontal_radius)..=(center_z + horizontal_radius) {
            for chunk_x in (center_x - horizontal_radius)..=(center_x + horizontal_radius) {
                positions.insert(ChunkPosition::new(chunk_x, chunk_y, chunk_z));
            }
        }
    }

    positions
}

fn add_chunk_and_neighbors(
    affected: &mut HashSet<ChunkPosition>,
    position: ChunkPosition,
) {
    affected.insert(position);
    affected.insert(ChunkPosition::new(position.x - 1, position.y, position.z));
    affected.insert(ChunkPosition::new(position.x + 1, position.y, position.z));
    affected.insert(ChunkPosition::new(position.x, position.y - 1, position.z));
    affected.insert(ChunkPosition::new(position.x, position.y + 1, position.z));
    affected.insert(ChunkPosition::new(position.x, position.y, position.z - 1));
    affected.insert(ChunkPosition::new(position.x, position.y, position.z + 1));
}

fn chunk_world_position(position: ChunkPosition) -> Vec3 {
    Vec3::new(
        position.x as f32 * CHUNK_SIZE as f32,
        position.y as f32 * CHUNK_SIZE as f32,
        position.z as f32 * CHUNK_SIZE as f32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_queue_prioritizes_nearest_horizontal_chunks() {
        let mut positions = vec![
            ChunkPosition::new(2, 0, 0),
            ChunkPosition::new(0, 4, 0),
            ChunkPosition::new(-1, 0, 0),
            ChunkPosition::new(0, 0, 1),
        ];

        positions.sort_by_key(|position| horizontal_chunk_distance_squared(*position, 0, 0));

        assert_eq!(positions[0], ChunkPosition::new(0, 4, 0));
        assert_eq!(positions[1], ChunkPosition::new(-1, 0, 0));
        assert_eq!(positions[2], ChunkPosition::new(0, 0, 1));
    }

    #[test]
    fn mesh_queue_replaces_an_outdated_request_for_the_same_chunk() {
        let position = ChunkPosition::new(1, 2, 3);
        let first = [true, false, false, false, false, false, false];
        let second = [true, true, false, false, false, false, false];
        let mut queued = Vec::new();

        queue_mesh_request(&mut queued, position, first);
        queue_mesh_request(&mut queued, position, second);

        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0], (position, second));
    }

    #[test]
    fn mesh_queue_keeps_requests_for_different_chunks() {
        let first_position = ChunkPosition::new(0, 0, 0);
        let second_position = ChunkPosition::new(1, 0, 0);
        let signature = [true, false, false, false, false, false, false];
        let mut queued = Vec::new();

        queue_mesh_request(&mut queued, first_position, signature);
        queue_mesh_request(&mut queued, second_position, signature);

        assert_eq!(queued.len(), 2);
    }

    #[test]
    fn desired_area_contains_three_by_three_columns_and_five_vertical_chunks() {
        let positions = desired_chunk_positions(0, 0, 1, 5);

        assert_eq!(positions.len(), 45);
        assert!(positions.contains(&ChunkPosition::new(-1, 0, -1)));
        assert!(positions.contains(&ChunkPosition::new(1, 4, 1)));
        assert!(!positions.contains(&ChunkPosition::new(2, 0, 0)));
    }

    #[test]
    fn desired_area_moves_with_player_chunk_coordinates() {
        let positions = desired_chunk_positions(3, -2, 1, 5);

        assert_eq!(positions.len(), 45);
        assert!(positions.contains(&ChunkPosition::new(2, 0, -3)));
        assert!(positions.contains(&ChunkPosition::new(4, 4, -1)));
        assert!(!positions.contains(&ChunkPosition::new(1, 0, -2)));
    }

    #[test]
    fn moving_one_chunk_loads_and_unloads_one_column() {
        let current = desired_chunk_positions(0, 0, 1, 5);
        let next = desired_chunk_positions(1, 0, 1, 5);

        assert_eq!(current.difference(&next).count(), 15);
        assert_eq!(next.difference(&current).count(), 15);
    }

    #[test]
    fn changed_chunk_marks_itself_and_six_neighbors_for_remeshing() {
        let mut affected = HashSet::new();
        let position = ChunkPosition::new(2, 3, -1);

        add_chunk_and_neighbors(&mut affected, position);

        assert_eq!(affected.len(), 7);
        assert!(affected.contains(&position));
        assert!(affected.contains(&ChunkPosition::new(1, 3, -1)));
        assert!(affected.contains(&ChunkPosition::new(3, 3, -1)));
        assert!(affected.contains(&ChunkPosition::new(2, 2, -1)));
        assert!(affected.contains(&ChunkPosition::new(2, 4, -1)));
        assert!(affected.contains(&ChunkPosition::new(2, 3, -2)));
        assert!(affected.contains(&ChunkPosition::new(2, 3, 0)));
    }
}
