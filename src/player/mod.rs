mod controller;
mod movement;

use bevy::prelude::*;

pub use controller::PlayerCamera;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                controller::capture_mouse,
                controller::look_around,
                movement::move_player,
            ),
        );
    }
}
