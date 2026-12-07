use bevy::{
    input::mouse::MouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};

/// First-person camera orientation, stored independently from the transform.
#[derive(Component, Debug)]
pub struct PlayerCamera {
    pub yaw: f32,
    pub pitch: f32,
}

impl Default for PlayerCamera {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
        }
    }
}

const MOUSE_SENSITIVITY: f32 = 0.0025;
const MAX_PITCH: f32 = 1.5533; // Just under 90 degrees.

/// Left click captures the cursor. Escape releases it.
pub(super) fn capture_mouse(
    mut cursor: Single<&mut CursorOptions>,
    mouse: Res<ButtonInput<MouseButton>>,
    keyboard: Res<ButtonInput<KeyCode>>,
) {
    if mouse.just_pressed(MouseButton::Left) {
        cursor.visible = false;
        cursor.grab_mode = CursorGrabMode::Locked;
    }

    if keyboard.just_pressed(KeyCode::Escape) {
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    }
}

/// Applies mouse motion to the first-person camera while the cursor is captured.
pub(super) fn look_around(
    cursor: Single<&CursorOptions>,
    mut mouse_motion: MessageReader<MouseMotion>,
    mut camera: Query<(&mut Transform, &mut PlayerCamera)>,
) {
    if cursor.grab_mode != CursorGrabMode::Locked {
        for _ in mouse_motion.read() {}
        return;
    }

    let Ok((mut transform, mut camera)) = camera.single_mut() else {
        return;
    };

    let mut delta = Vec2::ZERO;
    for motion in mouse_motion.read() {
        delta += motion.delta;
    }

    if delta == Vec2::ZERO {
        return;
    }

    camera.yaw -= delta.x * MOUSE_SENSITIVITY;
    camera.pitch = (camera.pitch - delta.y * MOUSE_SENSITIVITY)
        .clamp(-MAX_PITCH, MAX_PITCH);

    transform.rotation = Quat::from_rotation_y(camera.yaw)
        * Quat::from_rotation_x(camera.pitch);
}
