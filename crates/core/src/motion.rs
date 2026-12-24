//! The curves things move along.

use std::f64::consts::TAU;

pub(crate) fn mix(from: f64, to: f64, k: f64) -> f64 {
    from + (to - from) * k
}

/// How far `age` has come into a span of `ms`.
pub(crate) fn part(age: f64, ms: f64) -> f64 {
    (age / ms).clamp(0., 1.)
}

/// The curve CSS calls cubic-bezier.
pub(crate) fn bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    // The search below only comes close to the ends, and something at rest has to stand still.
    if x == 0. || x == 1. {
        return x;
    }
    let at = |a: f64, b: f64, t: f64| 3. * a * t * (1. - t) * (1. - t) + 3. * b * t * t * (1. - t) + t * t * t;
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..24 {
        let t = (lo + hi) / 2.;
        if at(x1, x2, t) < x { lo = t } else { hi = t }
    }
    at(y1, y2, (lo + hi) / 2.)
}

pub(crate) fn ease(x: f64) -> f64 {
    bezier(0.25, 0.1, 0.25, 1., x)
}

pub(crate) fn ease_in(x: f64) -> f64 {
    bezier(0.42, 0., 1., 1., x)
}

pub(crate) fn ease_out(x: f64) -> f64 {
    bezier(0., 0., 0.58, 1., x)
}

pub(crate) fn ease_in_out(x: f64) -> f64 {
    bezier(0.42, 0., 0.58, 1., x)
}

/// There and back in a straight line, `ms` each way, from 0 to 1.
pub(crate) fn to_and_fro(now: f64, ms: f64) -> f64 {
    let k = (now / ms).rem_euclid(2.);
    if k > 1. { 2. - k } else { k }
}

/// Follows stops of (part, value), each stretch eased on its own.
pub(crate) fn along(stops: &[(f64, f64)], k: f64, curve: fn(f64) -> f64) -> f64 {
    let next = stops.iter().position(|(at, _)| *at > k).unwrap_or(stops.len());
    if next == 0 || next == stops.len() {
        return stops[next.saturating_sub(1)].1;
    }
    let ((from, a), (to, b)) = (stops[next - 1], stops[next]);
    mix(a, b, curve((k - from) / (to - from)))
}

pub(crate) fn beat(now: f64, ms: f64) -> bool {
    (now / ms) as u64 % 2 == 1
}

/// One wave per stride.
pub(crate) fn wave(turns: f64) -> f64 {
    (turns * TAU).sin()
}
