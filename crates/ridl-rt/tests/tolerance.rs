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
fn the_error_displays() {
    use std::string::ToString;
    assert!(!ToleranceError::NotFinite.to_string().is_empty());
}
