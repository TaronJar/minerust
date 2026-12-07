use bevy::prelude::*;

use crate::{player::PlayerPlugin, scene::ScenePlugin};

pub fn run() {
    App::new()
        .add_plugins((DefaultPlugins, MinERustPlugin))
        .run();
}

struct MinERustPlugin;

impl Plugin for MinERustPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ScenePlugin, PlayerPlugin));
    }
}
