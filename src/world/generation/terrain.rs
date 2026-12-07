use super::NoiseGenerator;

/// Baseline terrain elevation in blocks.
pub const BASE_TERRAIN_HEIGHT: i32 = 48;

/// Maximum intended elevation offset from the baseline.
pub const TERRAIN_HEIGHT_AMPLITUDE: i32 = 16;

/// Broad surface biomes used by terrain and vegetation generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Plains,
    Forest,
    Desert,
}

/// Converts deterministic noise samples into terrain surface elevations.
pub struct TerrainGenerator {
    terrain_noise: NoiseGenerator,
    detail_noise: NoiseGenerator,
    forest_noise: NoiseGenerator,
    temperature_noise: NoiseGenerator,
}

impl TerrainGenerator {
    /// Creates a terrain generator for the supplied world seed.
    pub fn new(seed: i32) -> Self {
        Self {
            terrain_noise: NoiseGenerator::new(seed, 0.0025),
            detail_noise: NoiseGenerator::new(seed.wrapping_add(31337), 0.008),
            forest_noise: NoiseGenerator::new(seed.wrapping_add(7919), 0.006),
            temperature_noise: NoiseGenerator::new(seed.wrapping_add(15401), 0.0035),
        }
    }

    /// Returns the forest density at the given world X/Z position.
    /// Positive values form broad woodland regions; negative values are open terrain.
    pub fn forest_density_at(&self, x: i64, z: i64) -> f32 {
        self.forest_noise.sample_2d(x, z)
    }

    /// Classifies a world position using broad temperature and moisture regions.
    pub fn biome_at(&self, x: i64, z: i64) -> Biome {
        let temperature = self.temperature_noise.sample_2d(x, z);
        let moisture = self.forest_noise.sample_2d(x, z);

        if temperature > 0.22 {
            Biome::Desert
        } else if moisture > -0.12 {
            Biome::Forest
        } else {
            Biome::Plains
        }
    }

    /// Returns the surface Y coordinate at the given world X/Z position.
    ///
    /// Plains and deserts stay mostly level. Forests get broader, softer hills.
    /// A low-amplitude detail layer prevents perfectly artificial flat surfaces.
    pub fn height_at(&self, x: i64, z: i64) -> i32 {
        let broad_amplitude = match self.biome_at(x, z) {
            Biome::Plains => 5.0,
            Biome::Forest => 13.0,
            Biome::Desert => 4.0,
        };
        let broad = self.terrain_noise.sample_2d(x, z) * broad_amplitude;
        let detail = self.detail_noise.sample_2d(x, z) * 1.5;

        BASE_TERRAIN_HEIGHT + (broad + detail).round() as i32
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
    fn biome_generation_is_deterministic_and_contains_multiple_regions() {
        let first = TerrainGenerator::new(1234);
        let second = TerrainGenerator::new(1234);
        let mut found = [false; 3];

        for x in (-2048..=2048).step_by(16) {
            for z in (-2048..=2048).step_by(16) {
                let biome = first.biome_at(x, z);
                assert_eq!(biome, second.biome_at(x, z));
                found[match biome {
                    Biome::Plains => 0,
                    Biome::Forest => 1,
                    Biome::Desert => 2,
                }] = true;
            }
        }

        assert!(found.into_iter().filter(|found| *found).count() >= 2);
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
