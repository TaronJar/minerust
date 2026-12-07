use bevy::prelude::*;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_scene.spawn());
    }
}

fn setup_scene() -> impl SceneList {
    bsn_list! {
        // Ground reference
        #Ground
        Mesh3d(asset_value(Plane3d::default().mesh().size(12.0, 12.0)))
        MeshMaterial3d::<StandardMaterial>(asset_value(Color::srgb(0.24, 0.27, 0.29)))

        --

        // Temporary test cube
        #TestCube
        Mesh3d(asset_value(Cuboid::new(1.0, 1.0, 1.0)))
        MeshMaterial3d::<StandardMaterial>(asset_value(Color::srgb(0.25, 0.72, 0.38)))
        Transform::from_xyz(0.0, 0.5, 0.0)

        --

        // Lighting
        PointLight {
            shadow_maps_enabled: true,
            ..PointLight::default()
        }
        Transform::from_xyz(4.0, 8.0, 4.0)

        --

        // Camera
        Camera3d
        Transform::from_xyz(5.0, 5.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y)
    }
}
