//! The keyed per-cell random stream of food growth (T24.F02).
//!
//! Every random choice `grow` makes is a pure function of the run's food
//! stream key, the tick, the food type, a purpose tag and the cell or attempt
//! index, so a draw does not depend on which thread visits the cell or in
//! which order. The hoisted `(key, tick, type, purpose)` word costs two
//! finalizer rounds once per pass; each draw is one more round.

use crate::config::OrdinaryFoodTypeId;
use crate::contracts::splitmix64;

/// Separates the food stream from other uses of the run seed ("FOODSTRM").
const FOOD_STREAM_TAG: u64 = 0x464f_4f44_5354_524d;

/// The run's food stream key, derived from the run seed (never the world seed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FoodStreamKey(u64);

impl FoodStreamKey {
    /// `splitmix64(seed ^ FOOD_STREAM_TAG)`.
    #[must_use]
    pub fn from_run_seed(seed: u64) -> Self {
        Self(splitmix64(seed ^ FOOD_STREAM_TAG))
    }
}

/// What a draw chooses; part of the stream word so the purposes never share draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum DrawPurpose {
    /// The candidate-list entry a spreading cell sends its contribution to.
    SpreadTarget = 1,
    /// The fertile cell a recovery pick lands on (T33.F01).
    RecoveryCell = 2,
    /// How many recovery attempts land on fertile cells (T33.F01).
    RecoveryCount = 3,
}

/// The stream of one `(key, tick, type, purpose)`.
#[derive(Debug, Clone, Copy)]
pub(super) struct FoodStream(u64);

impl FoodStream {
    /// Each input enters through a bijection or into its own bits, so two
    /// streams differing in exactly one argument have different words.
    #[must_use]
    pub(super) fn new(
        key: FoodStreamKey,
        tick: u64,
        type_idx: OrdinaryFoodTypeId,
        purpose: DrawPurpose,
    ) -> Self {
        let type_and_purpose = (u64::from(type_idx.get()) << 8) | purpose as u64;
        Self(splitmix64(splitmix64(key.0 ^ tick) ^ type_and_purpose))
    }

    /// The draw for cell or attempt `index`.
    #[inline]
    #[must_use]
    pub(super) fn draw(self, index: u64) -> u64 {
        splitmix64(self.0 ^ index)
    }

    /// The draw for `index` mapped to `0..n`.
    #[inline]
    #[must_use]
    pub(super) fn below(self, index: u64, n: usize) -> usize {
        in_range(self.draw(index), n)
    }
}

/// The reference form of a draw: `FoodStream::new(..).draw(index)`.
#[cfg(test)]
#[must_use]
pub(super) fn food_draw(
    key: FoodStreamKey,
    tick: u64,
    type_idx: OrdinaryFoodTypeId,
    purpose: DrawPurpose,
    index: u64,
) -> u64 {
    FoodStream::new(key, tick, type_idx, purpose).draw(index)
}

/// Multiply-shift of a 64-bit draw to `0..n`: no rejection loop, bucket bias
/// below `n · 2^-64`.
#[inline]
#[must_use]
pub(super) fn in_range(draw: u64, n: usize) -> usize {
    ((u128::from(draw) * n as u128) >> 64) as usize
}

/// The number of successes in `trials` Bernoulli trials whose success
/// probability is `eligible / population` (T33.F01): how many of a pass's
/// uniform recovery attempts land on its fertile cells, without making them.
///
/// Waiting-time inversion on the rarer outcome `q = min(p, 1 - p)`: the
/// `j`-th draw gives a geometric gap `floor(ln U / ln(1 - q)) + 1 >= 1`
/// between rare outcomes, `U` in `(0, 1]` from `draw(j)`; the count is the
/// number of gaps whose running sum stays within `trials`, or `trials` minus
/// it when the rare outcome is a failure. Exact up to floating-point
/// rounding, in `0..=trials`, with `O(trials * q)` draws; `p = 0` and
/// `p = 1` return without a draw.
#[must_use]
pub(super) fn binomial_count(
    trials: usize,
    eligible: usize,
    population: usize,
    mut draw: impl FnMut(u64) -> u64,
) -> usize {
    if trials == 0 || eligible == 0 {
        return 0;
    }
    if eligible >= population {
        return trials;
    }
    let rare_is_success = 2 * eligible <= population;
    let rare = if rare_is_success {
        eligible
    } else {
        population - eligible
    };
    let log_keep = (-(rare as f64 / population as f64)).ln_1p();
    let (mut count, mut used) = (0usize, 0usize);
    loop {
        // `ln U <= 0` over `ln(1 - q) < 0`: a nonnegative finite gap less one.
        let gap_less_one = (unit_open_closed(draw(count as u64)).ln() / log_keep).floor();
        if gap_less_one >= (trials - used) as f64 {
            break;
        }
        // In range: below `trials - used`, checked above.
        used += gap_less_one as usize + 1;
        count += 1;
    }
    if rare_is_success {
        count
    } else {
        trials - count
    }
}

/// The top 53 bits of a draw as a uniform in `(0, 1]`.
#[inline]
fn unit_open_closed(draw: u64) -> f64 {
    const SCALE: f64 = 1.0 / (1u64 << 53) as f64;
    ((draw >> 11) + 1) as f64 * SCALE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ty(raw: u16) -> OrdinaryFoodTypeId {
        OrdinaryFoodTypeId::new(raw)
    }

    #[test]
    fn same_arguments_give_the_same_draw() {
        let key = FoodStreamKey::from_run_seed(11);
        for index in [0, 1, 2_559_999] {
            assert_eq!(
                food_draw(key, 7, ty(1), DrawPurpose::SpreadTarget, index),
                food_draw(
                    FoodStreamKey::from_run_seed(11),
                    7,
                    ty(1),
                    DrawPurpose::SpreadTarget,
                    index
                )
            );
        }
    }

    #[test]
    fn draws_differing_in_any_one_argument_differ() {
        let key = FoodStreamKey::from_run_seed(11);
        let base = food_draw(key, 7, ty(1), DrawPurpose::SpreadTarget, 42);
        let variants = [
            food_draw(
                FoodStreamKey::from_run_seed(12),
                7,
                ty(1),
                DrawPurpose::SpreadTarget,
                42,
            ),
            food_draw(key, 8, ty(1), DrawPurpose::SpreadTarget, 42),
            food_draw(key, 7, ty(0), DrawPurpose::SpreadTarget, 42),
            food_draw(key, 7, ty(1), DrawPurpose::RecoveryCell, 42),
            food_draw(key, 7, ty(1), DrawPurpose::SpreadTarget, 43),
        ];
        for (argument, variant) in variants.into_iter().enumerate() {
            assert_ne!(variant, base, "argument {argument}");
        }
        // Small tick and type values do not alias each other.
        assert_ne!(
            food_draw(key, 1, ty(0), DrawPurpose::SpreadTarget, 0),
            food_draw(key, 0, ty(1), DrawPurpose::SpreadTarget, 0)
        );
    }

    #[test]
    fn the_run_key_depends_on_the_seed_and_the_tag() {
        assert_ne!(
            FoodStreamKey::from_run_seed(0),
            FoodStreamKey::from_run_seed(1)
        );
        assert_ne!(FoodStreamKey::from_run_seed(0).0, splitmix64(0));
    }

    #[test]
    fn in_range_maps_the_ends_of_the_draw_range_to_the_ends_of_the_target_range() {
        for n in [1, 2, 3, 4, 2_560_000] {
            assert_eq!(in_range(0, n), 0);
            assert_eq!(in_range(u64::MAX, n), n - 1);
        }
        assert_eq!(in_range(1 << 63, 4), 2);
    }

    fn no_draw(_: u64) -> u64 {
        panic!("the count must not draw")
    }

    #[test]
    fn binomial_count_takes_no_draw_at_p_zero_or_one() {
        assert_eq!(binomial_count(500, 0, 1_000, no_draw), 0);
        assert_eq!(binomial_count(500, 1_000, 1_000, no_draw), 500);
        assert_eq!(binomial_count(0, 3, 1_000, no_draw), 0);
    }

    /// `U = 1` (the all-ones draw) gives the smallest gap, 1: every trial is
    /// a rare outcome, so the count is `trials` when success is rare and 0
    /// when failure is.
    #[test]
    fn a_unit_draw_gives_a_gap_of_one() {
        assert_eq!(unit_open_closed(u64::MAX).to_bits(), 1.0f64.to_bits());
        assert_eq!(binomial_count(37, 1, 1_000, |_| u64::MAX), 37);
        assert_eq!(binomial_count(37, 999, 1_000, |_| u64::MAX), 0);
    }

    /// The exact `Binomial(n, p)` pmf by the ratio recursion.
    fn binomial_pmf(n: usize, p: f64) -> Vec<f64> {
        let mut pmf = vec![(1.0 - p).powi(i32::try_from(n).unwrap())];
        for k in 0..n {
            let next = pmf[k] * (n - k) as f64 / (k + 1) as f64 * p / (1.0 - p);
            pmf.push(next);
        }
        pmf
    }

    /// Pearson's statistic of `samples` fixed-seed counts against
    /// `Binomial(n, eligible / population)`, bins pooled from the left until
    /// each expects at least 5 (the remainder joins the last bin); returns
    /// the statistic and the degrees of freedom.
    fn chi_square(n: usize, eligible: usize, population: usize, samples: u64) -> (f64, usize) {
        let key = FoodStreamKey::from_run_seed(2026);
        let mut observed = vec![0u64; n + 1];
        for sample in 0..samples {
            let stream = FoodStream::new(key, sample, ty(3), DrawPurpose::RecoveryCount);
            observed[binomial_count(n, eligible, population, |j| stream.draw(j))] += 1;
        }
        let expected: Vec<f64> = binomial_pmf(n, eligible as f64 / population as f64)
            .into_iter()
            .map(|probability| probability * samples as f64)
            .collect();
        let mut bins: Vec<(f64, f64)> = Vec::new();
        let mut open = (0.0, 0.0);
        for k in 0..=n {
            open.0 += expected[k];
            open.1 += observed[k] as f64;
            if open.0 >= 5.0 && expected[k + 1..].iter().sum::<f64>() >= 5.0 {
                bins.push(open);
                open = (0.0, 0.0);
            }
        }
        bins.push(open);
        let statistic = bins
            .iter()
            .map(|(want, got)| (got - want).powi(2) / want)
            .sum();
        (statistic, bins.len() - 1)
    }

    /// A fixed-seed goodness-of-fit test on both branches: the counts follow
    /// the exact binomial pmf when success is the rarer outcome (`p < 0.5`)
    /// and when failure is (`p > 0.5`). The bound is about the chi-square
    /// 0.999 quantile, far above the statistic's mean (the degrees of
    /// freedom).
    #[test]
    fn binomial_count_fits_the_exact_pmf_on_both_branches() {
        for (n, eligible, population) in [(60, 3, 20), (60, 17, 20), (400, 1, 50), (25, 49, 50)] {
            let (statistic, df) = chi_square(n, eligible, population, 40_000);
            assert!(df >= 3, "n {n}, p {eligible}/{population}: {df} df");
            let bound = df as f64 + 3.1 * (2.0 * df as f64).sqrt() + 3.0;
            assert!(
                statistic < bound,
                "n {n}, p {eligible}/{population}: chi-square {statistic:.1} on {df} df, \
                 bound {bound:.1}"
            );
        }
    }

    proptest::proptest! {
        /// The count is in `0..=trials` whatever the trials, the eligible
        /// share and the stream.
        #[test]
        fn binomial_count_stays_within_the_trials(
            trials in 0usize..5_000,
            population in 1usize..10_000,
            eligible_share in 0.0f64..=1.0,
            seed in proptest::num::u64::ANY,
            tick in proptest::num::u64::ANY,
        ) {
            let eligible = ((population as f64 * eligible_share) as usize).min(population);
            let stream = FoodStream::new(
                FoodStreamKey::from_run_seed(seed),
                tick,
                ty(0),
                DrawPurpose::RecoveryCount,
            );
            let count = binomial_count(trials, eligible, population, |j| stream.draw(j));
            proptest::prop_assert!(count <= trials);
        }
    }
}
