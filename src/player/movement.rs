use bevy::prelude::*;

use super::PlayerCamera;

const WALK_SPEED: f32 = 8.0;
const SPRINT_SPEED: f32 = 13.0;

/// Moves the player horizontally relative to the camera's yaw.
pub(super) fn move_player(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut player: Query<(&mut Transform, &PlayerCamera)>,
) {
    let Ok((mut transform, camera)) = player.single_mut() else {
        return;
    };

    let mut direction = Vec3::ZERO;
    let forward = Vec3::new(-camera.yaw.sin(), 0.0, -camera.yaw.cos());
    let right = Vec3::new(camera.yaw.cos(), 0.0, -camera.yaw.sin());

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

    if direction == Vec3::ZERO {
        return;
    }

    let speed = if keyboard.pressed(KeyCode::ShiftLeft) {
        SPRINT_SPEED
    } else {
        WALK_SPEED
    };

    transform.translation += direction.normalize() * speed * time.delta_secs();
}
