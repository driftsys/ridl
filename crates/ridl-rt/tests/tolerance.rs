//! `Tolerance`: the allowance a consumer adds to the staleness bound, and the
//! `_with` functions that apply it.

#![forbid(unsafe_code)]

use ridl_rt::contract::{Timing, TimingMode, Tolerance, ToleranceError};
use ridl_rt::sample::{Duration, Envelope, Freshness, Timestamp};

const fn range(min: Option<i64>, max: Option<i64>) -> Timing {
    Timing {
        mode: TimingMode::Range,
        min: match min {
            Some(v) => Some(Duration(v)),
            None => None,
        },
        max: match max {
            Some(v) => Some(Duration(v)),
            None => None,
        },
    }
}

const fn strict(period: i64) -> Timing {
    Timing {
        mode: TimingMode::StrictPeriodic,
        min: Some(Duration(period)),
        max: Some(Duration(period)),
    }
}

const RANGE_SHORT: Timing = range(Some(10_000), Some(50_000));
const RANGE_LONG: Timing = range(Some(100_000), Some(1_000_000));
const STRICT_SHORT: Timing = strict(10_000);
const STRICT_LONG: Timing = strict(1_000_000);
const NO_MAX: Timing = range(Some(1_000_000), None);

fn stamped(us: i64) -> Envelope {
    Envelope {
        stamp: Timestamp(us),
        seq: 0,
    }
}

#[test]
fn default_bounds() {
    let d = Tolerance::DEFAULT;
    assert_eq!(RANGE_SHORT.staleness_bound_with(&d), Some(Duration(60_000)));
    assert_eq!(
        RANGE_LONG.staleness_bound_with(&d),
        Some(Duration(1_100_000))
    );
    assert_eq!(
        STRICT_SHORT.staleness_bound_with(&d),
        Some(Duration(30_000))
    );
    assert_eq!(
        STRICT_LONG.staleness_bound_with(&d),
        Some(Duration(2_100_000))
    );
    assert_eq!(NO_MAX.staleness_bound_with(&d), None);
}

#[test]
fn exact_equals_existing() {
    for timing in [RANGE_SHORT, RANGE_LONG, STRICT_SHORT, STRICT_LONG, NO_MAX] {
        assert_eq!(
            timing.staleness_bound_with(&Tolerance::EXACT),
            timing.staleness_bound()
        );
        let Some(bound) = timing.staleness_bound() else {
            let e = stamped(0);
            assert_eq!(
                Freshness::of_with(&e, Timestamp(5), Some(timing), &Tolerance::EXACT),
                Freshness::of(&e, Timestamp(5), Some(timing))
            );
            continue;
        };
        let e = stamped(1_000);
        for age in [bound.0 - 1, bound.0, bound.0 + 1] {
            let now = Timestamp(1_000 + age);
            assert_eq!(
                Freshness::of_with(&e, now, Some(timing), &Tolerance::EXACT),
                Freshness::of(&e, now, Some(timing))
            );
        }
    }
    assert_eq!(
        Freshness::of_with(&stamped(0), Timestamp(9), None, &Tolerance::DEFAULT),
        Freshness::Unbounded
    );
}

#[test]
fn factor_and_floor() {
    let t = Tolerance::EXACT
        .periodic_factor(1.5)
        .unwrap()
        .allowance_ratio(0.0)
        .unwrap()
        .allowance_floor(Duration(20_000))
        .unwrap();
    assert_eq!(
        strict(100_000).staleness_bound_with(&t),
        Some(Duration(170_000))
    );
    let t = Tolerance::EXACT.periodic_factor(2.5).unwrap();
    assert_eq!(
        strict(100_000).staleness_bound_with(&t),
        Some(Duration(250_000))
    );
}

#[test]
fn freshness_at_the_bound() {
    let d = Tolerance::DEFAULT;
    let e = stamped(5_000_000);
    assert_eq!(
        Freshness::of_with(&e, Timestamp(5_000_000 + 1_100_000), Some(RANGE_LONG), &d),
        Freshness::Fresh
    );
    assert_eq!(
        Freshness::of_with(&e, Timestamp(5_000_000 + 1_100_001), Some(RANGE_LONG), &d),
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn setters_refuse_invalid_values() {
    let e = Tolerance::EXACT;
    assert_eq!(e.allowance_ratio(-0.1), Err(ToleranceError::NegativeRatio));
    assert_eq!(
        e.allowance_floor(Duration(-1)),
        Err(ToleranceError::NegativeFloor)
    );
    assert_eq!(
        e.periodic_factor(0.9994),
        Err(ToleranceError::FactorBelowOne)
    );
    assert_eq!(e.periodic_factor(0.9996), e.periodic_factor(1.0));
    assert!(e.periodic_factor(0.9996).is_ok());
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(e.allowance_ratio(bad), Err(ToleranceError::NotFinite));
        assert_eq!(e.periodic_factor(bad), Err(ToleranceError::NotFinite));
    }
}

#[test]
fn bound_saturates() {
    let max = Duration(i64::MAX);
    let r = Timing {
        mode: TimingMode::Range,
        min: None,
        max: Some(max),
    };
    let s = Timing {
        mode: TimingMode::StrictPeriodic,
        min: Some(max),
        max: Some(max),
    };
    for t in [r, s] {
        assert_eq!(
            t.staleness_bound_with(&Tolerance::DEFAULT),
            Some(Duration(i64::MAX))
        );
    }
}

#[test]
fn bound_is_const() {
    const B: Option<Duration> = RANGE_SHORT.staleness_bound_with(&Tolerance::DEFAULT);
    assert_eq!(B, Some(Duration(60_000)));
}

#[test]
fn freshness_of_with_is_const() {
    const ENVELOPE: Envelope = Envelope {
        stamp: Timestamp(0),
        seq: 0,
    };
    const FRESH: Freshness = Freshness::of_with(
        &ENVELOPE,
        Timestamp(60_000),
        Some(RANGE_SHORT),
        &Tolerance::DEFAULT,
    );
    const STALE: Freshness = Freshness::of_with(
        &ENVELOPE,
        Timestamp(60_001),
        Some(RANGE_SHORT),
        &Tolerance::DEFAULT,
    );
    assert_eq!(FRESH, Freshness::Fresh);
    assert_eq!(STALE, Freshness::Stale { by: Duration(1) });
}

#[test]
fn the_ratio_is_rounded_to_the_nearest_thousandth() {
    // Max 1e9 us: one thousandth of the ratio is 1,000,000 us of allowance.
    let max = range(None, Some(1_000_000_000));
    let bound = |ratio: f32| {
        let t = Tolerance::EXACT.allowance_ratio(ratio).unwrap();
        max.staleness_bound_with(&t)
    };
    assert_eq!(bound(0.0006), Some(Duration(1_001_000_000)));
    assert_eq!(bound(0.0004), Some(Duration(1_000_000_000)));
}

#[test]
fn a_floor_of_exactly_zero_is_accepted() {
    assert!(Tolerance::DEFAULT.allowance_floor(Duration(0)).is_ok());
    let t = Tolerance::DEFAULT.allowance_floor(Duration(0)).unwrap();
    assert_eq!(
        range(None, Some(50_000)).staleness_bound_with(&t),
        Some(Duration(55_000))
    );
}

#[test]
fn a_ratio_or_a_factor_above_the_limit_is_stored_as_the_limit() {
    // 4,294,967.295 is `u32::MAX` thousandths.
    let huge_ratio = Tolerance::EXACT.allowance_ratio(1.0e10).unwrap();
    assert_eq!(
        range(None, Some(1_000)).staleness_bound_with(&huge_ratio),
        Some(Duration(4_294_967_295 + 1_000))
    );
    let huge_factor = Tolerance::EXACT.periodic_factor(1.0e10).unwrap();
    assert_eq!(
        strict(1_000).staleness_bound_with(&huge_factor),
        Some(Duration(4_294_967_295))
    );
}

#[test]
fn a_sum_below_the_smallest_i64_saturates_at_it() {
    assert_eq!(
        strict(i64::MIN).staleness_bound_with(&Tolerance::EXACT),
        Some(Duration(i64::MIN))
    );
}

#[test]
fn each_error_has_its_own_message() {
    use std::string::{String, ToString};
    use std::vec::Vec;
    let all = [
        ToleranceError::NegativeRatio,
        ToleranceError::NegativeFloor,
        ToleranceError::FactorBelowOne,
        ToleranceError::NotFinite,
    ];
    let messages: Vec<String> = all.iter().map(ToString::to_string).collect();
    for (i, m) in messages.iter().enumerate() {
        assert!(!m.is_empty());
        for other in &messages[i + 1..] {
            assert_ne!(m, other);
        }
    }
}

#[cfg(feature = "std")]
#[test]
fn the_error_is_a_std_error() {
    fn takes<E: std::error::Error>(_: E) {}
    takes(ToleranceError::NotFinite);
}
