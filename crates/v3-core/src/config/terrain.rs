//! Terrain schema: startup barrier layers and the pattern parameters they
//! carry. The generation algorithms live in `crate::patterns`.

use serde::{Deserialize, Serialize};

/// Axis-aligned bounding rectangle in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PatternBounds {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

impl PatternBounds {
    /// These bounds intersected with a `width` × `height` world: each extent
    /// is cut to the world minus the origin, saturating at zero, and the
    /// origin is unchanged. Computed without adding `u16` endpoints, so it
    /// cannot overflow or wrap.
    #[must_use]
    pub fn clipped_to(self, width: u16, height: u16) -> Self {
        Self {
            width: self.width.min(width.saturating_sub(self.x)),
            height: self.height.min(height.saturating_sub(self.y)),
            ..self
        }
    }

    /// Whether cell `(x, y)` lies inside these bounds: from the origin up
    /// to, not including, the origin plus each extent. Computed in `i32`,
    /// so a cell left of or above the world, or a far edge past `u16`, is
    /// compared without wrapping.
    #[must_use]
    pub fn contains(self, x: i32, y: i32) -> bool {
        let (left, top) = (i32::from(self.x), i32::from(self.y));
        (left..left + i32::from(self.width)).contains(&x)
            && (top..top + i32::from(self.height)).contains(&y)
    }
}

/// Pattern configuration. The enum discriminant serves as the pattern type tag.
/// No separate PatternType enum — the variant IS the type, avoiding mismatched
/// type+params pairs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[non_exhaustive]
#[serde(tag = "pattern_type")]
pub enum PatternParams {
    FbmThreshold {
        octaves: u32,
        frequency: f32,
        lacunarity: f32,
        persistence: f32,
        threshold: f32,
    },
    Maze {
        corridor_width: u8,
        wall_thickness: u8,
        open_center_radius: u8,
    },
    Spiral {
        arm_count: u8,
        arm_thickness: u8,
        gap_width: u8,
        clockwise: bool,
        open_center_radius: u8,
    },
    Noise {
        density: f32,
        cluster_size: u8,
    },
    ParallelLines {
        spacing: u8,
        thickness: u8,
        jaggedness: f32,
        angle_degrees: f32,
    },
    Star {
        point_count: u8,
        ray_count: u8,
        ray_length: u8,
        ray_thickness: u8,
    },
}

impl PatternParams {
    /// Normalize thresholded fBm parameters at config and runtime boundaries.
    pub fn normalize(&mut self) {
        if let Self::FbmThreshold {
            octaves,
            frequency,
            lacunarity,
            persistence,
            threshold,
        } = self
        {
            *octaves = (*octaves).clamp(1, 32);
            for (value, min, max, default) in [
                (frequency, 0.000001, 1.0, 0.02),
                (lacunarity, 1.0, 4.0, 2.0),
                (persistence, 0.0, 1.0, 0.5),
                (threshold, -1.0, 1.0, 0.0),
            ] {
                *value = if value.is_finite() {
                    value.clamp(min, max)
                } else {
                    default
                };
            }
        }
    }
}

/// One additive startup barrier layer, using the existing pattern schema.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct TerrainLayer {
    pub params: PatternParams,
    pub bounds: Option<PatternBounds>,
    pub seed: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// The clip keeps the origin and exactly the part of the input that
        /// lies inside the world.
        #[test]
        fn clipped_to_lies_inside_world_and_input(
            x in any::<u16>(),
            y in any::<u16>(),
            width in any::<u16>(),
            height in any::<u16>(),
            world_width in any::<u16>(),
            world_height in any::<u16>(),
        ) {
            let input = PatternBounds { x, y, width, height };
            let clipped = input.clipped_to(world_width, world_height);
            prop_assert_eq!((clipped.x, clipped.y), (x, y));
            let fit_width = (u32::from(x) + u32::from(width)).min(u32::from(world_width)).saturating_sub(u32::from(x));
            let fit_height = (u32::from(y) + u32::from(height)).min(u32::from(world_height)).saturating_sub(u32::from(y));
            prop_assert_eq!((u32::from(clipped.width), u32::from(clipped.height)), (fit_width, fit_height));
        }

        /// A cell is inside exactly when its offset from the origin is
        /// below the extent on both axes, whatever the bounds and cell.
        #[test]
        fn contains_is_offset_below_extent(
            x in any::<u16>(),
            y in any::<u16>(),
            width in any::<u16>(),
            height in any::<u16>(),
            cell_x in -70_000i32..140_000,
            cell_y in -70_000i32..140_000,
        ) {
            let bounds = PatternBounds { x, y, width, height };
            let dx = i64::from(cell_x) - i64::from(x);
            let dy = i64::from(cell_y) - i64::from(y);
            let inside = (0..i64::from(width)).contains(&dx) && (0..i64::from(height)).contains(&dy);
            prop_assert_eq!(bounds.contains(cell_x, cell_y), inside);
        }
    }

    /// The origin row and column are inside; the cell one past each far
    /// edge and the cell one before the origin are outside.
    #[test]
    fn contains_includes_origin_and_excludes_far_edges() {
        let bounds = PatternBounds {
            x: 4,
            y: 10,
            width: 3,
            height: 2,
        };
        assert!(bounds.contains(4, 10));
        assert!(bounds.contains(6, 11));
        assert!(!bounds.contains(7, 10));
        assert!(!bounds.contains(4, 12));
        assert!(!bounds.contains(3, 10));
        assert!(!bounds.contains(4, 9));
        assert!(!bounds.contains(-1, -1));

        let empty = PatternBounds { width: 0, ..bounds };
        assert!(!empty.contains(4, 10));

        let far = PatternBounds {
            x: u16::MAX,
            y: u16::MAX,
            width: u16::MAX,
            height: 1,
        };
        assert!(far.contains(i32::from(u16::MAX) + 1, i32::from(u16::MAX)));
    }
}
