use fastnoise_lite::{FastNoiseLite, NoiseType};

/// Configures deterministic 2D OpenSimplex2 noise sampling.
pub struct NoiseGenerator {
    noise: FastNoiseLite,
}

impl NoiseGenerator {
    /// Creates a noise generator with a fixed seed and coordinate frequency.
    pub fn new(seed: i32, frequency: f32) -> Self {
        let mut noise = FastNoiseLite::with_seed(seed);
        noise.set_noise_type(Some(NoiseType::OpenSimplex2));
        noise.set_frequency(Some(frequency));

        Self { noise }
    }

    /// Samples noise at world X/Z coordinates. The result is in the -1.0..=1.0 range.
    pub fn sample_2d(&self, x: i64, z: i64) -> f32 {
        self.noise.get_noise_2d(x as f64, z as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_and_coordinates_produce_same_value() {
        let first = NoiseGenerator::new(42, 0.01);
        let second = NoiseGenerator::new(42, 0.01);

        assert_eq!(first.sample_2d(120, -75), second.sample_2d(120, -75));
    }

    #[test]
    fn noise_values_stay_in_documented_range() {
        let noise = NoiseGenerator::new(42, 0.01);

        for x in -32..32 {
            for z in -32..32 {
                let value = noise.sample_2d(x, z);
                assert!((-1.0..=1.0).contains(&value));
            }
        }
    }

    #[test]
    fn large_world_coordinates_can_be_sampled() {
        let noise = NoiseGenerator::new(42, 0.01);
        let value = noise.sample_2d(i64::from(i32::MAX) * 16, i64::from(i32::MIN) * 16);

        assert!((-1.0..=1.0).contains(&value));
    }
}
