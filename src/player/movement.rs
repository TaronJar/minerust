use bevy::prelude::*;

use super::PlayerCamera;
use crate::world::{
    block::{get_definition, BlockId},
    chunk::{ChunkManager, WorldBlockPosition},
};

const WALK_SPEED: f32 = 5.0;
const SPRINT_SPEED: f32 = 8.0;
const JUMP_SPEED: f32 = 8.5;
const GRAVITY: f32 = 24.0;
const TERMINAL_VELOCITY: f32 = 45.0;
const PLAYER_RADIUS: f32 = 0.30;
const PLAYER_HEIGHT: f32 = 1.80;
const EYE_HEIGHT: f32 = 1.62;
const MAX_COLLISION_STEP: f32 = 0.25;
const JUMP_BUFFER_DURATION: f32 = 0.15;

/// Keeps a short jump request alive until the next physics tick can use it.
#[derive(Resource, Default)]
pub(super) struct JumpInputBuffer {
    remaining_secs: f32,
}

pub(super) fn capture_jump_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut jump_buffer: ResMut<JumpInputBuffer>,
) {
    if keyboard.just_pressed(KeyCode::Space) {
        jump_buffer.remaining_secs = JUMP_BUFFER_DURATION;
    }
}

/// Physical position is separate from the rendered Transform.
#[derive(Component, Debug)]
pub struct PlayerPosition {
    previous: Vec3,
    current: Vec3,
}

impl PlayerPosition {
    pub fn new(position: Vec3) -> Self {
        Self { previous: position, current: position }
    }
}

/// Runtime physical state for the first-person player.
#[derive(Component, Debug, Default)]
pub struct PlayerPhysics {
    pub velocity: Vec3,
    pub grounded: bool,
}

/// Runs movement and block collision at a fixed timestep.
pub(super) fn simulate_player(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Fixed>>,
    chunks: Res<ChunkManager>,
    mut jump_buffer: ResMut<JumpInputBuffer>,
    mut player: Query<(&PlayerCamera, &mut PlayerPhysics, &mut PlayerPosition)>,
) {
    let Ok((camera, mut physics, mut position)) = player.single_mut() else {
        return;
    };

    position.previous = position.current;
    let delta_secs = time.delta_secs();

    let forward = Vec3::new(-camera.yaw.sin(), 0.0, -camera.yaw.cos());
    let right = Vec3::new(camera.yaw.cos(), 0.0, -camera.yaw.sin());
    let mut direction = Vec3::ZERO;

    if keyboard.pressed(KeyCode::KeyW) {
        direction += forward;
    }
    if keyboard.pressed(KeyCode::KeyS) {
        direction -= forward;
    }
    if keyboard.pressed(KeyCode::KeyD) {
        direction += right;
    }
    if keyboard.pressed(KeyCode::KeyA) {
        direction -= right;
    }

    let speed = if keyboard.pressed(KeyCode::ShiftLeft) {
        SPRINT_SPEED
    } else {
        WALK_SPEED
    };
    let horizontal_velocity = if direction == Vec3::ZERO {
        Vec3::ZERO
    } else {
        direction.normalize() * speed
    };

    physics.velocity.x = horizontal_velocity.x;
    physics.velocity.z = horizontal_velocity.z;

    if physics.grounded && jump_buffer.remaining_secs > 0.0 {
        physics.velocity.y = JUMP_SPEED;
        physics.grounded = false;
        jump_buffer.remaining_secs = 0.0;
    } else {
        jump_buffer.remaining_secs =
            (jump_buffer.remaining_secs - delta_secs).max(0.0);
    }

    physics.velocity.y = (physics.velocity.y - GRAVITY * delta_secs)
        .max(-TERMINAL_VELOCITY);

    move_axis(
        &chunks,
        &mut position.current,
        0,
        physics.velocity.x * delta_secs,
        &mut physics,
    );
    move_axis(
        &chunks,
        &mut position.current,
        2,
        physics.velocity.z * delta_secs,
        &mut physics,
    );

    physics.grounded = false;
    move_axis(
        &chunks,
        &mut position.current,
        1,
        physics.velocity.y * delta_secs,
        &mut physics,
    );
}

fn move_axis(
    chunks: &ChunkManager,
    position: &mut Vec3,
    axis: usize,
    distance: f32,
    physics: &mut PlayerPhysics,
) {
    if distance == 0.0 {
        return;
    }

    let steps = (distance.abs() / MAX_COLLISION_STEP).ceil().max(1.0) as u32;
    let step = distance / steps as f32;

    for _ in 0..steps {
        let mut candidate = *position;
        match axis {
            0 => candidate.x += step,
            1 => candidate.y += step,
            _ => candidate.z += step,
        }

        if collides_with_world(chunks, candidate) {
            match axis {
                0 => physics.velocity.x = 0.0,
                1 => {
                    physics.velocity.y = 0.0;
                    if step < 0.0 {
                        physics.grounded = true;
                    }
                }
                _ => physics.velocity.z = 0.0,
            }
            break;
        }

        *position = candidate;
    }
}

pub(super) fn interpolate_player(
    time: Res<Time<Fixed>>,
    mut player: Query<(&mut Transform, &PlayerPosition)>,
) {
    let Ok((mut transform, position)) = player.single_mut() else {
        return;
    };

    transform.translation = position.previous.lerp(
        position.current,
        time.overstep_fraction().clamp(0.0, 1.0),
    );
}

fn collides_with_world(chunks: &ChunkManager, eye_position: Vec3) -> bool {
    let feet = eye_position.y - EYE_HEIGHT;
    let min_x = (eye_position.x - PLAYER_RADIUS).floor() as i32;
    let max_x = (eye_position.x + PLAYER_RADIUS).ceil() as i32 - 1;
    let min_y = feet.floor() as i32;
    let max_y = (feet + PLAYER_HEIGHT).ceil() as i32 - 1;
    let min_z = (eye_position.z - PLAYER_RADIUS).floor() as i32;
    let max_z = (eye_position.z + PLAYER_RADIUS).ceil() as i32 - 1;

    for y in min_y..=max_y {
        for z in min_z..=max_z {
            for x in min_x..=max_x {
                let position = WorldBlockPosition::new(x, y, z);
                if let Some(block) = chunks.get_block(position) {
                    if block != BlockId::Air && get_definition(block).is_solid {
                        return true;
                    }
                }
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::chunk::{Chunk, ChunkPosition};

    fn world_with_floor() -> ChunkManager {
        let mut chunks = ChunkManager::new();
        let mut chunk = Chunk::new(ChunkPosition::new(0, 0, 0));
        for z in 0..16 {
            for x in 0..16 {
                chunk
                    .set_block(
                        crate::world::chunk::LocalBlockPosition::new(x, 0, z),
                        BlockId::Stone,
                    )
                    .unwrap();
            }
        }
        chunks.insert_chunk(chunk);
        chunks
    }

    #[test]
    fn render_position_interpolates_between_physics_ticks() {
        let previous = Vec3::new(0.0, 2.0, 4.0);
        let current = Vec3::new(10.0, 4.0, 8.0);
        assert_eq!(previous.lerp(current, 0.5), Vec3::new(5.0, 3.0, 6.0));
    }

    #[test]
    fn player_aabb_detects_solid_floor() {
        let chunks = world_with_floor();
        assert!(collides_with_world(&chunks, Vec3::new(4.0, 1.5, 4.0)));
    }

    #[test]
    fn player_aabb_does_not_collide_when_above_floor() {
        let chunks = world_with_floor();
        assert!(!collides_with_world(&chunks, Vec3::new(4.0, 3.0, 4.0)));
    }

    #[test]
    fn water_does_not_block_player() {
        let mut chunks = ChunkManager::new();
        let mut chunk = Chunk::new(ChunkPosition::new(0, 0, 0));
        chunk
            .set_block(
                crate::world::chunk::LocalBlockPosition::new(4, 1, 4),
                BlockId::Water,
            )
            .unwrap();
        chunks.insert_chunk(chunk);

        assert!(!collides_with_world(&chunks, Vec3::new(4.0, 2.5, 4.0)));
    }
}
