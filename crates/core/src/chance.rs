//! How sure a prediction may be, given how much history it rests on.
//!
//! Chances are hundredths of a percent as whole numbers (10000 is 100%), so
//! the steps shown always add up exactly to the chance.

/// Moves a chance towards even as the history behind it gets thinner.
///
/// The number of separate periods is `years / ahead`, at least one, and the
/// distance from 50% is multiplied by `periods / (periods + 1)`. Returns the
/// final chance and the last step, which is what little data (and the 2% to
/// 98% limits) took off or added. A judgement, not a fitted model.
pub fn settle_on(start: i32, adjustments: &[i32], years: f64, ahead: f64) -> (i32, i32) {
    let raw = start.saturating_add(adjustments.iter().fold(0i32, |a, b| a.saturating_add(*b)));
    let periods = (years.max(0.0) / ahead.max(0.01)).max(1.0);
    let trust = periods / (periods + 1.0);
    let settled = 5000.0 + (f64::from(raw.clamp(0, 10_000)) - 5000.0) * trust;
    let chance = (settled.round() as i32).clamp(200, 9800);
    (chance, chance - raw)
}

/// The chance that several conditions all happen: what was given, kept
/// within what the single chances allow, or their product when nothing was
/// given (which treats them as unrelated). `None` without conditions.
pub fn together(single: &[i32], given: Option<i32>) -> Option<i32> {
    let least = *single.iter().min()?;
    let floor = (single.iter().sum::<i32>() - 10_000 * (single.len() as i32 - 1)).max(0);
    let product = single.iter().fold(1.0, |p, c| p * f64::from(*c) / 10_000.0) * 10_000.0;
    Some(given.unwrap_or(product.round() as i32).clamp(floor, least))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn little_data_moves_a_chance_towards_even_and_the_steps_add_up() {
        // Five years of record for a question about one year.
        assert_eq!(settle_on(7400, &[], 5.0, 1.0), (7000, -400));
        for (start, steps, years, ahead) in [(7400, vec![-800, 120], 54.0, 1.0), (9300, vec![], 54.0, 10.0), (5000, vec![1000], 0.0, 1.0), (100, vec![-900], 40.0, 1.0)] {
            let (chance, last) = settle_on(start, &steps, years, ahead);
            assert_eq!(start + steps.iter().sum::<i32>() + last, chance);
            assert!((200..=9800).contains(&chance), "kept within 2–98%");
        }
        // No record counts as one period, never as none.
        assert_eq!(settle_on(5000, &[1000], 0.0, 1.0).0, 5500);
        assert_eq!(settle_on(5000, &[1000], 0.5, 1.0).0, 5500);
    }

    #[test]
    fn conditions_together_are_never_likelier_than_the_least_likely() {
        assert_eq!(together(&[], None), None);
        assert_eq!(together(&[8000, 5000], None), Some(4000));
        assert_eq!(together(&[8000, 5000], Some(9000)), Some(5000));
        assert_eq!(together(&[8000, 5000], Some(0)), Some(3000));
    }
}
