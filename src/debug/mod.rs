use bevy::prelude::*;

use crate::{
    player::{PlayerCamera, PlayerPhysics},
    world::chunk::{ChunkManager, WorldBlockPosition},
};

const DEBUG_TOGGLE_KEY: KeyCode = KeyCode::F3;
const FPS_SAMPLE_INTERVAL: f32 = 0.5;
const PLAYER_EYE_HEIGHT: f32 = 1.62;

#[derive(Component)]
struct DebugPanel;

#[derive(Component)]
struct DebugText;

#[derive(Resource, Default)]
struct DebugOverlayState {
    visible: bool,
}

#[derive(Resource, Default)]
struct DebugPerformance {
    elapsed: f32,
    frames: u32,
    fps: f32,
    frame_time_ms: f32,
}

pub struct DebugPlugin;

impl Plugin for DebugPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugOverlayState>()
            .init_resource::<DebugPerformance>()
            .add_systems(Startup, setup_debug_overlay)
            .add_systems(
                Update,
                (toggle_debug_overlay, update_performance, update_debug_overlay).chain(),
            );
    }
}

fn setup_debug_overlay(mut commands: Commands) {
    commands
        .spawn((
            DebugPanel,
            Node {
                position_type: PositionType::Absolute,
                left: px(12),
                top: px(12),
                width: px(430),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.02, 0.03, 0.90)),
        ))
        .with_children(|parent| {
            parent.spawn((
                DebugText,
                Text::new("MinERust Debug (F3)"),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgb(0.75, 1.0, 0.78)),
            ));
        });
}

fn toggle_debug_overlay(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<DebugOverlayState>,
    mut panel: Query<&mut Node, With<DebugPanel>>,
) {
    if !keyboard.just_pressed(DEBUG_TOGGLE_KEY) {
        return;
    }

    state.visible = !state.visible;
    if let Ok(mut node) = panel.single_mut() {
        node.display = if state.visible {
            Display::Flex
        } else {
            Display::None
        };
    }
}

fn update_performance(time: Res<Time>, mut performance: ResMut<DebugPerformance>) {
    let delta = time.delta_secs();
    if delta <= 0.0 {
        return;
    }

    performance.elapsed += delta;
    performance.frames += 1;

    if performance.elapsed >= FPS_SAMPLE_INTERVAL {
        performance.fps = performance.frames as f32 / performance.elapsed;
        performance.frame_time_ms = 1000.0 / performance.fps.max(0.001);
        performance.elapsed = 0.0;
        performance.frames = 0;
    }
}

fn update_debug_overlay(
    state: Res<DebugOverlayState>,
    performance: Res<DebugPerformance>,
    chunks: Option<Res<ChunkManager>>,
    player: Query<(&Transform, &PlayerCamera, &PlayerPhysics)>,
    mut text_query: Query<&mut Text, With<DebugText>>,
) {
    if !state.visible {
        return;
    }

    let Ok((transform, camera, physics)) = player.single() else {
        return;
    };
    let Some(chunks) = chunks else {
        return;
    };

    let position = transform.translation;
    let block_position = WorldBlockPosition::new(
        position.x.floor() as i32,
        (position.y - PLAYER_EYE_HEIGHT - 0.05).floor() as i32,
        position.z.floor() as i32,
    );
    let (chunk_position, _) = block_position.to_chunk_and_local();
    let block_below = chunks.get_block(block_position);

    let movement_state = if physics.grounded {
        "GROUND"
    } else if physics.velocity.y > 0.0 {
        "RISING"
    } else {
        "FALLING"
    };

    let fps_text = if performance.fps > 0.0 {
        format!(
            "{:.0} FPS | {:.2} ms/frame",
            performance.fps, performance.frame_time_ms
        )
    } else {
        "Sampling frame time...".to_string()
    };

    let report = format!(
        "MINERUST DEBUG  [F3: close]\n\
         PERFORMANCE\n\
         {fps_text}\n\
         \n\
         PLAYER\n\
         Position:  X {:.2}  Y {:.2}  Z {:.2}\n\
         Velocity:  X {:.2}  Y {:.2}  Z {:.2}\n\
         State:     {}\n\
         Grounded:  {}\n\
         Yaw: {:.1} deg  Pitch: {:.1} deg\n\
         \n\
         WORLD\n\
         Block:     X {}  Y {}  Z {}\n\
         Chunk:     X {}  Y {}  Z {}\n\
         Underfoot: {:?}\n\
         Loaded chunks: {}",
        position.x,
        position.y,
        position.z,
        physics.velocity.x,
        physics.velocity.y,
        physics.velocity.z,
        movement_state,
        physics.grounded,
        camera.yaw.to_degrees(),
        camera.pitch.to_degrees(),
        block_position.x,
        block_position.y,
        block_position.z,
        chunk_position.x,
        chunk_position.y,
        chunk_position.z,
        block_below,
        chunks.chunk_count(),
    );

    if let Ok(mut text) = text_query.single_mut() {
        text.0 = report;
    }
}
