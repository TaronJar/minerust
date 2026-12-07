# MinERust

An original Windows-focused voxel sandbox game built with Rust.

MinERust is its own game project. It does not use an existing voxel game or clone as its codebase. We use established libraries where they save time, while the world model, voxel systems, gameplay, and application identity are developed specifically for MinERust.

## Current technology

- Rust 2024 edition
- Bevy 0.20.1 for the application framework, ECS, windowing, input, and rendering
- Bevy's renderer (wgpu backend)

## Build and run

Install the latest stable Rust toolchain, then run:

```powershell
cargo run
```

The first build downloads and compiles Bevy and its dependencies, so it can take several minutes.

## Current milestone

**Milestone 0: project foundation**

- [x] Initialize the Rust project
- [x] Add Bevy
- [x] Add a minimal 3D scene with a ground plane, test cube, light, and camera
- [x] Verify the build and launch on Windows

## Planned development

1. Establish the application and module structure.
2. Implement block definitions and chunk storage.
3. Generate chunk meshes from voxel data.
4. Add player movement and block interaction.
5. Build procedural terrain generation.
6. Add lighting, fluids, persistence, inventory, and other gameplay systems.

## Source layout

- `src/main.rs` — application entry point
- `src/app/` — application setup and top-level plugins
- `src/scene/` — temporary startup scene used to verify rendering

As gameplay systems are added, they will live in focused modules rather than being accumulated in a single source file.

Each milestone will be kept small enough to build and test before moving on.
