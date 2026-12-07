mod controller;
mod movement;

use bevy::prelude::*;

pub use controller::PlayerCamera;
pub use movement::{PlayerPhysics, PlayerPosition};

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                controller::capture_mouse,
                controller::look_around,
                movement::capture_jump_input,
                movement::interpolate_player,
            )
                .chain(),
        );
        app.init_resource::<movement::JumpInputBuffer>();
        app.insert_resource(Time::<Fixed>::from_hz(60.0));
        app.add_systems(FixedUpdate, movement::simulate_player);
    }
}
