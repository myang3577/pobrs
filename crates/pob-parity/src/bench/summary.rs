//! Summary statistics and number formatting of the benchmark.

use std::time::Instant;

use super::load::elapsed_ms;

/// Mean wall time of a workload with a fixed number of candidates per pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Workload {
    pub(super) count: usize,
    pub(super) mean_ms: f64,
}

/// Times each pass in full. The first failed pass invalidates the measurement.
pub(super) fn measure_passes(
    count: usize,
    iterations: usize,
    mut run: impl FnMut() -> Result<(), String>,
) -> Result<Workload, String> {
    let mut total = 0.0;
    for _ in 0..iterations {
        let start = Instant::now();
        run()?;
        total += elapsed_ms(start);
    }
    Ok(Workload {
        count,
        mean_ms: total / count_to_f64(iterations.max(1)),
    })
}

/// Latency summary of a set of samples, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Summary {
    /// Number of samples.
    pub(super) count: usize,
    /// Smallest sample.
    pub(super) min: f64,
    /// Median, by the nearest-rank method.
    pub(super) p50: f64,
    /// Arithmetic mean.
    pub(super) mean: f64,
    /// 95th percentile, by the nearest-rank method.
    pub(super) p95: f64,
    /// Largest sample.
    pub(super) max: f64,
}

/// Converts a count to `f64`. A count above `u32::MAX` is far beyond what a benchmark holds.
pub(super) fn count_to_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// The nearest-rank percentile of samples that are sorted in ascending order. It returns `None`
/// for an empty slice.
pub(super) fn percentile(sorted: &[f64], percent: u8) -> Option<f64> {
    let last = sorted.len().checked_sub(1)?;
    let rank = (usize::from(percent) * sorted.len()).div_ceil(100);
    sorted.get(rank.saturating_sub(1).min(last)).copied()
}

impl Summary {
    /// Summarizes the samples. It returns `None` when there are none.
    pub(super) fn from_samples(samples: &[f64]) -> Option<Self> {
        let mut sorted = samples.to_vec();
        sorted.sort_by(f64::total_cmp);
        Some(Self {
            count: sorted.len(),
            min: *sorted.first()?,
            p50: percentile(&sorted, 50)?,
            mean: sorted.iter().sum::<f64>() / count_to_f64(sorted.len()),
            p95: percentile(&sorted, 95)?,
            max: *sorted.last()?,
        })
    }
}

/// Formats milliseconds with two decimals.
pub(super) fn format_ms(value: f64) -> String {
    format!("{value:.2}")
}

/// Items per second for `count` items that took `total_ms` milliseconds. A zero duration gives 0.
pub(super) fn per_second(count: usize, total_ms: f64) -> f64 {
    if total_ms > 0.0 {
        count_to_f64(count) * 1000.0 / total_ms
    } else {
        0.0
    }
}

/// Milliseconds per item for `count` items that took `total_ms` milliseconds. No items give 0.
pub(super) fn ms_per_item(count: usize, total_ms: f64) -> f64 {
    if count == 0 {
        0.0
    } else {
        total_ms / count_to_f64(count)
    }
}

/// One Markdown table row of a summary: `| label | n | min | p50 | mean | p95 | max |`, with
/// `decimals` decimals.
pub(super) fn summary_row(label: &str, summary: &Summary, decimals: usize) -> String {
    let ms = |value: f64| format!("{value:.decimals$}");
    format!(
        "| {label} | {} | {} | {} | {} | {} | {} |",
        summary.count,
        ms(summary.min),
        ms(summary.p50),
        ms(summary.mean),
        ms(summary.p95),
        ms(summary.max),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_uses_the_nearest_rank() {
        let sorted = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        assert_eq!(percentile(&sorted, 50), Some(5.0));
        assert_eq!(percentile(&sorted, 95), Some(10.0));
        assert_eq!(percentile(&sorted, 10), Some(1.0));
        assert_eq!(percentile(&sorted, 0), Some(1.0));
        assert_eq!(percentile(&sorted, 100), Some(10.0));
        assert_eq!(percentile(&[7.0], 95), Some(7.0));
        assert_eq!(percentile(&[], 50), None);
    }

    #[test]
    fn summary_sorts_the_samples_and_reports_each_figure() {
        let summary = Summary::from_samples(&[4.0, 1.0, 3.0, 2.0]);
        assert_eq!(
            summary,
            Some(Summary {
                count: 4,
                min: 1.0,
                p50: 2.0,
                mean: 2.5,
                p95: 4.0,
                max: 4.0,
            })
        );
        assert_eq!(Summary::from_samples(&[]), None);
    }

    #[test]
    fn rates_handle_empty_and_instant_runs() {
        assert!((per_second(71, 500.0) - 142.0).abs() < 1e-9);
        assert!(per_second(5, 0.0).abs() < f64::EPSILON);
        assert!((ms_per_item(50, 125.0) - 2.5).abs() < 1e-9);
        assert!(ms_per_item(0, 125.0).abs() < f64::EPSILON);
    }

    #[test]
    fn workload_measures_each_pass_and_preserves_candidate_count() -> Result<(), String> {
        let mut passes = 0;
        let workload = measure_passes(256, 3, || {
            passes += 1;
            Ok(())
        })?;
        assert_eq!(passes, 3);
        assert_eq!(workload.count, 256);
        assert!(workload.mean_ms.is_finite());
        assert_eq!(
            measure_passes(256, 3, || Err("candidate failed".to_owned())),
            Err("candidate failed".to_owned())
        );
        Ok(())
    }

    #[test]
    fn formats_milliseconds_and_table_rows() {
        assert_eq!(format_ms(1.0), "1.00");
        assert_eq!(format_ms(0.126), "0.13");
        let summary = Summary {
            count: 3,
            min: 0.5,
            p50: 1.0,
            mean: 1.25,
            p95: 2.0,
            max: 2.5,
        };
        assert_eq!(
            summary_row("PoE 1", &summary, 2),
            "| PoE 1 | 3 | 0.50 | 1.00 | 1.25 | 2.00 | 2.50 |"
        );
        assert_eq!(
            summary_row("PoE 1", &summary, 3),
            "| PoE 1 | 3 | 0.500 | 1.000 | 1.250 | 2.000 | 2.500 |"
        );
    }
}
