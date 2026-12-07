use super::NoiseGenerator;

/// Baseline terrain elevation in blocks.
pub const BASE_TERRAIN_HEIGHT: i32 = 48;

/// Maximum terrain elevation offset from the baseline.
pub const TERRAIN_HEIGHT_AMPLITUDE: i32 = 24;

/// Converts deterministic noise samples into terrain surface elevations.
pub struct TerrainGenerator {
    noise: NoiseGenerator,
    forest_noise: NoiseGenerator,
}

impl TerrainGenerator {
    /// Creates a terrain generator for the supplied world seed.
    pub fn new(seed: i32) -> Self {
        Self {
            noise: NoiseGenerator::new(seed, 0.008),
            forest_noise: NoiseGenerator::new(seed.wrapping_add(7919), 0.018),
        }
    }

    /// Returns the forest density at the given world X/Z position.
    /// Positive values form broad woodland regions; negative values are open terrain.
    pub fn forest_density_at(&self, x: i64, z: i64) -> f32 {
        self.forest_noise.sample_2d(x, z)
    }

    /// Returns the surface Y coordinate at the given world X/Z position.
    pub fn height_at(&self, x: i64, z: i64) -> i32 {
        let offset = self.noise.sample_2d(x, z) * TERRAIN_HEIGHT_AMPLITUDE as f32;
        BASE_TERRAIN_HEIGHT + offset.round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_height_is_deterministic_for_a_seed() {
        let first = TerrainGenerator::new(1234);
        let second = TerrainGenerator::new(1234);

        for x in [-256, -32, 0, 48, 512] {
            for z in [-128, -1, 0, 64, 256] {
                assert_eq!(first.height_at(x, z), second.height_at(x, z));
            }
        }
    }

    #[test]
    fn terrain_height_stays_within_configured_limits() {
        let terrain = TerrainGenerator::new(1234);
        let minimum = BASE_TERRAIN_HEIGHT - TERRAIN_HEIGHT_AMPLITUDE;
        let maximum = BASE_TERRAIN_HEIGHT + TERRAIN_HEIGHT_AMPLITUDE;

        for x in -128..128 {
            for z in -128..128 {
                let height = terrain.height_at(x, z);
                assert!((minimum..=maximum).contains(&height));
            }
        }
    }

    #[test]
    fn different_seeds_can_produce_different_terrain() {
        let first = TerrainGenerator::new(1);
        let second = TerrainGenerator::new(2);

        let differs = (-16..16).any(|x| {
            (-16..16).any(|z| first.height_at(x, z) != second.height_at(x, z))
        });

        assert!(differs);
    }
}
