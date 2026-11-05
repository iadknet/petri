//! Pattern generation algorithms for barrier painting.
//!
//! Generates barrier cell positions within a bounding rectangle using
//! procedural pattern algorithms (maze, spiral, noise, parallel lines, star).
//! Output is `Vec<PaintPoint>` suitable for feeding directly into
//! `Simulation::apply_paint()`.

mod lines;
mod maze;
mod noise;
mod spiral;
mod star;

use std::collections::HashSet;

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};

use crate::config::{PatternBounds, PatternParams};
use crate::kernel::paint::PaintPoint;

/// Generate barrier cell positions for a pattern within the given bounds.
///
/// The bounds are first clipped into `u16` cell space
/// ([`PatternBounds::clipped_to_cells`]), and every generator reads only the
/// clipped bounds. Returns one `PaintPoint` per cell, all inside the bounds,
/// strictly ascending in `(y, x)`.
pub fn generate_pattern(
    bounds: PatternBounds,
    params: &PatternParams,
    rng: &mut impl Rng,
) -> Vec<PaintPoint> {
    let bounds = bounds.clipped_to_cells();
    if bounds.width == 0 || bounds.height == 0 {
        return Vec::new();
    }

    match params {
        PatternParams::FbmThreshold { .. } => {
            let mut normalized = params.clone();
            normalized.normalize();
            let PatternParams::FbmThreshold {
                octaves,
                frequency,
                lacunarity,
                persistence,
                threshold,
            } = normalized
            else {
                unreachable!()
            };
            // The field is sampled at world coordinates, so a bounded layer is
            // the whole-world layer cut to its bounds and nested same-seed
            // layers grade one region instead of reading unrelated noise.
            let field = crate::kernel::fertility::FbmField::new(
                octaves,
                frequency,
                lacunarity,
                persistence,
                rng.gen(),
            );
            let mut points = Vec::new();
            for y in 0..bounds.height {
                for x in 0..bounds.width {
                    let world_x = u32::from(bounds.x) + u32::from(x);
                    let world_y = u32::from(bounds.y) + u32::from(y);
                    if field.sample(world_x, world_y) > threshold {
                        points.push(PaintPoint {
                            x: bounds.x + x,
                            y: bounds.y + y,
                        });
                    }
                }
            }
            points
        }
        PatternParams::Maze {
            corridor_width,
            wall_thickness,
            open_center_radius,
        } => maze::generate(
            bounds,
            *corridor_width,
            *wall_thickness,
            *open_center_radius,
            rng,
        ),
        PatternParams::Spiral {
            arm_count,
            arm_thickness,
            gap_width,
            clockwise,
            open_center_radius,
        } => spiral::generate(
            bounds,
            *arm_count,
            *arm_thickness,
            *gap_width,
            *clockwise,
            *open_center_radius,
            rng,
        ),
        PatternParams::Noise {
            density,
            cluster_size,
        } => noise::generate(bounds, *density, *cluster_size, rng),
        PatternParams::ParallelLines {
            spacing,
            thickness,
            jaggedness,
            angle_degrees,
        } => lines::generate(
            bounds,
            *spacing,
            *thickness,
            *jaggedness,
            *angle_degrees,
            rng,
        ),
        PatternParams::Star {
            point_count,
            ray_count,
            ray_length,
            ray_thickness,
        } => star::generate(
            bounds,
            *point_count,
            *ray_count,
            *ray_length,
            *ray_thickness,
            rng,
        ),
    }
}

/// Convenience wrapper that creates a `SmallRng` from a seed and calls
/// `generate_pattern`.
pub fn generate_pattern_seeded(
    bounds: PatternBounds,
    params: &PatternParams,
    seed: u64,
) -> Vec<PaintPoint> {
    let mut rng = SmallRng::seed_from_u64(seed);
    generate_pattern(bounds, params, &mut rng)
}

/// Adds the cell holding point `(x, y)` to `cells` when it lies inside
/// `bounds` and is a `u16` cell.
fn insert_cell_at(cells: &mut HashSet<(u16, u16)>, bounds: PatternBounds, x: f64, y: f64) {
    if let Some(cell) = bounds.cell(x.floor() as i32, y.floor() as i32) {
        cells.insert(cell);
    }
}

/// A generator's cell set as the paint points it returns, one per cell,
/// strictly ascending in `(y, x)`, so a pattern apply removes the creatures
/// it covers in the same order every time.
fn into_paint_points(cells: HashSet<(u16, u16)>) -> Vec<PaintPoint> {
    let mut points: Vec<PaintPoint> = cells
        .into_iter()
        .map(|(x, y)| PaintPoint { x, y })
        .collect();
    points.sort_unstable_by_key(|p| (p.y, p.x));
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_maze() -> PatternParams {
        PatternParams::Maze {
            corridor_width: 2,
            wall_thickness: 1,
            open_center_radius: 0,
        }
    }

    fn default_spiral() -> PatternParams {
        PatternParams::Spiral {
            arm_count: 3,
            arm_thickness: 2,
            gap_width: 4,
            clockwise: true,
            open_center_radius: 0,
        }
    }

    fn default_noise() -> PatternParams {
        PatternParams::Noise {
            density: 0.15,
            cluster_size: 3,
        }
    }

    fn default_parallel_lines() -> PatternParams {
        PatternParams::ParallelLines {
            spacing: 8,
            thickness: 1,
            jaggedness: 0.5,
            angle_degrees: 0.0,
        }
    }

    fn default_star() -> PatternParams {
        PatternParams::Star {
            point_count: 1,
            ray_count: 8,
            ray_length: 20,
            ray_thickness: 1,
        }
    }

    fn default_fbm() -> PatternParams {
        PatternParams::FbmThreshold {
            octaves: 3,
            frequency: 0.1,
            lacunarity: 2.0,
            persistence: 0.5,
            threshold: 0.0,
        }
    }

    fn all_patterns() -> [PatternParams; 6] {
        [
            default_fbm(),
            default_maze(),
            default_spiral(),
            default_noise(),
            default_parallel_lines(),
            default_star(),
        ]
    }

    // --- Bounds validation ---

    #[test]
    fn zero_width_returns_empty() {
        let bounds = PatternBounds {
            x: 0,
            y: 0,
            width: 0,
            height: 10,
        };
        let result = generate_pattern_seeded(bounds, &default_maze(), 42);
        assert!(result.is_empty());
    }

    #[test]
    fn zero_height_returns_empty() {
        let bounds = PatternBounds {
            x: 0,
            y: 0,
            width: 10,
            height: 0,
        };
        let result = generate_pattern_seeded(bounds, &default_maze(), 42);
        assert!(result.is_empty());
    }

    #[test]
    fn zero_area_returns_empty() {
        let bounds = PatternBounds {
            x: 5,
            y: 5,
            width: 0,
            height: 0,
        };
        let result = generate_pattern_seeded(bounds, &default_noise(), 42);
        assert!(result.is_empty());
    }

    // --- Serde round-trip ---

    #[test]
    fn serde_roundtrip_maze() {
        let params = default_maze();
        let json = serde_json::to_string(&params).unwrap();
        assert!(json.contains("\"pattern_type\":\"Maze\""));
        let decoded: PatternParams = serde_json::from_str(&json).unwrap();
        match decoded {
            PatternParams::Maze {
                corridor_width,
                wall_thickness,
                open_center_radius,
            } => {
                assert_eq!(corridor_width, 2);
                assert_eq!(wall_thickness, 1);
                assert_eq!(open_center_radius, 0);
            }
            _ => panic!("expected Maze variant"),
        }
    }

    #[test]
    fn serde_roundtrip_spiral() {
        let params = default_spiral();
        let json = serde_json::to_string(&params).unwrap();
        let decoded: PatternParams = serde_json::from_str(&json).unwrap();
        match decoded {
            PatternParams::Spiral {
                arm_count,
                arm_thickness,
                gap_width,
                clockwise,
                open_center_radius,
            } => {
                assert_eq!(arm_count, 3);
                assert_eq!(arm_thickness, 2);
                assert_eq!(gap_width, 4);
                assert!(clockwise);
                assert_eq!(open_center_radius, 0);
            }
            _ => panic!("expected Spiral variant"),
        }
    }

    #[test]
    fn serde_roundtrip_noise() {
        let params = default_noise();
        let json = serde_json::to_string(&params).unwrap();
        let decoded: PatternParams = serde_json::from_str(&json).unwrap();
        match decoded {
            PatternParams::Noise {
                density,
                cluster_size,
            } => {
                assert!((density - 0.15).abs() < f32::EPSILON);
                assert_eq!(cluster_size, 3);
            }
            _ => panic!("expected Noise variant"),
        }
    }

    #[test]
    fn serde_roundtrip_parallel_lines() {
        let params = default_parallel_lines();
        let json = serde_json::to_string(&params).unwrap();
        let decoded: PatternParams = serde_json::from_str(&json).unwrap();
        match decoded {
            PatternParams::ParallelLines {
                spacing,
                thickness,
                jaggedness,
                angle_degrees,
            } => {
                assert_eq!(spacing, 8);
                assert_eq!(thickness, 1);
                assert!((jaggedness - 0.5).abs() < f32::EPSILON);
                assert!((angle_degrees).abs() < f32::EPSILON);
            }
            _ => panic!("expected ParallelLines variant"),
        }
    }

    #[test]
    fn serde_roundtrip_star() {
        let params = default_star();
        let json = serde_json::to_string(&params).unwrap();
        let decoded: PatternParams = serde_json::from_str(&json).unwrap();
        match decoded {
            PatternParams::Star {
                point_count,
                ray_count,
                ray_length,
                ray_thickness,
            } => {
                assert_eq!(point_count, 1);
                assert_eq!(ray_count, 8);
                assert_eq!(ray_length, 20);
                assert_eq!(ray_thickness, 1);
            }
            _ => panic!("expected Star variant"),
        }
    }

    #[test]
    fn serde_roundtrip_bounds() {
        let bounds = PatternBounds {
            x: 10,
            y: 20,
            width: 100,
            height: 50,
        };
        let json = serde_json::to_string(&bounds).unwrap();
        let decoded: PatternBounds = serde_json::from_str(&json).unwrap();
        assert_eq!(bounds, decoded);
    }

    // --- Generate function contract ---

    /// Same bounds, parameters and seed return the identical point list,
    /// order included, for every pattern type.
    #[test]
    fn same_seed_returns_identical_points() {
        let bounds = PatternBounds {
            x: 3,
            y: 5,
            width: 50,
            height: 40,
        };
        for params in all_patterns() {
            let first = generate_pattern_seeded(bounds, &params, 12345);
            assert!(!first.is_empty(), "{params:?} drew nothing");
            assert_eq!(
                first,
                generate_pattern_seeded(bounds, &params, 12345),
                "{params:?}"
            );
        }
    }

    #[test]
    fn generate_pattern_returns_paint_points() {
        let bounds = PatternBounds {
            x: 0,
            y: 0,
            width: 20,
            height: 20,
        };
        // This test verifies the function compiles and returns Vec<PaintPoint>.
        // Actual non-empty output tests will be added in Step 2 with algorithms.
        let result: Vec<PaintPoint> = generate_pattern_seeded(bounds, &default_maze(), 42);
        // All returned points must be within bounds (vacuously true for empty stub)
        for p in &result {
            assert!(p.x >= bounds.x && p.x < bounds.x + bounds.width);
            assert!(p.y >= bounds.y && p.y < bounds.y + bounds.height);
        }
    }

    /// Bounds whose far edge passes the last `u16` cell keep every emitted
    /// point inside the rectangle: a cell past `u16::MAX` is dropped, not
    /// wrapped to the world's near edge.
    #[test]
    fn bounds_past_the_last_cell_emit_no_wrapped_points() {
        let bounds = PatternBounds {
            x: u16::MAX,
            y: 0,
            width: 2,
            height: 2,
        };
        let params = PatternParams::ParallelLines {
            spacing: 2,
            thickness: 2,
            jaggedness: 0.0,
            angle_degrees: 0.0,
        };
        let points = generate_pattern_seeded(bounds, &params, 7);
        assert!(!points.is_empty());
        for p in &points {
            assert_eq!(
                (p.x, p.y < 2),
                (u16::MAX, true),
                "{p:?} is outside {bounds:?}"
            );
        }
    }

    proptest::proptest! {
        /// Every pattern type returns, for bounds that end at or past the
        /// last `u16` cell, points strictly ascending in `(y, x)` (so one per
        /// cell) that all lie inside the input bounds, measured without
        /// `u16` endpoints.
        #[test]
        fn traced_patterns_stay_inside_bounds(
            x in 65_472u16..=u16::MAX,
            y in 65_472u16..=u16::MAX,
            width in 1u16..=96,
            height in 1u16..=96,
            seed in proptest::prelude::any::<u64>(),
        ) {
            let bounds = PatternBounds { x, y, width, height };
            for params in all_patterns() {
                let points = generate_pattern_seeded(bounds, &params, seed);
                for p in &points {
                    let dx = u32::from(p.x).checked_sub(u32::from(x));
                    let dy = u32::from(p.y).checked_sub(u32::from(y));
                    proptest::prop_assert!(
                        dx.is_some_and(|d| d < u32::from(width))
                            && dy.is_some_and(|d| d < u32::from(height)),
                        "{:?} is outside {:?} for {:?}", p, bounds, params
                    );
                }
                for pair in points.windows(2) {
                    proptest::prop_assert!(
                        (pair[0].y, pair[0].x) < (pair[1].y, pair[1].x),
                        "{:?} then {:?} for {:?}", pair[0], pair[1], params
                    );
                }
            }
        }
    }
}
