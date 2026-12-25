/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Exact closed-form clipping primitives shared by the analytic intersection routines.
//!
//! Everything here returns **measures** — volumes and areas, never pointwise samples — the
//! cochain convention the `graded-metrics` capability established and that the cut-geometry
//! exactness tests inherit.
//!
//! Two families:
//!
//! - **Box ∩ half-space** (any dimension), in normalised form: the box is the unit cube with
//!   coordinates `uⱼ ∈ [0, 1]` and the solid is `Σ bⱼ uⱼ ≤ c` with every `bⱼ ≥ 0`. The planar
//!   cross-section follows from splitting it into cones over the cube's faces, which is the box
//!   spline recurrence (de Boor & Höllig, "B-splines from parallelepipeds", J. Anal. Math. 42,
//!   1982), and the volume from the divergence theorem. Every term is non-negative, so nothing
//!   cancels when some `bⱼ` is small.
//! - **Rectangle ∩ disk** (2D): the area as a sum over the rectangle's edges, each contributing
//!   the disk's share of the triangle spanned by the edge and the disk centre; the arc by
//!   splitting the circle at its crossings with the rectangle lines, one arc per connected part.

use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;

/// `max(a, b)` for a `RealField` (which carries `PartialOrd` but no inherent `max`).
pub(super) fn rmax<R: RealField>(a: R, b: R) -> R {
    if a > b { a } else { b }
}

/// `min(a, b)` for a `RealField`.
pub(super) fn rmin<R: RealField>(a: R, b: R) -> R {
    if a < b { a } else { b }
}

/// The axes contained in the bit set `axes`, in ascending order.
fn members<const D: usize>(axes: u32) -> impl Iterator<Item = usize> {
    (0..D).filter(move |j| axes & (1 << j) != 0)
}

/// `Σ bⱼ` over `axes`: the largest value `Σ bⱼ uⱼ` takes on the unit cube.
fn span<const D: usize, R: RealField>(b: &[R; D], axes: u32) -> R {
    members::<D>(axes).fold(R::zero(), |acc, j| acc + b[j])
}

/// The fraction of the unit cube over `axes` with `Σ bⱼ uⱼ ≤ c`. Every `bⱼ` in `axes` must be
/// positive. Over no axes the cube is a point, solid iff `c ≥ 0`.
///
/// The solid is a union of cones from the origin over its bounding facets: the cross-section
/// `Σ bⱼ uⱼ = c` and the solid part of each face `uⱼ = 1`. The faces `uⱼ = 0` contain the origin
/// and contribute nothing.
pub(super) fn cube_solid_fraction<const D: usize, R: RealField + FromPrimitive>(
    b: &[R; D],
    axes: u32,
    c: R,
) -> R {
    if axes == 0 {
        return if c >= R::zero() { R::one() } else { R::zero() };
    }
    if c <= R::zero() {
        return R::zero();
    }
    let span = span(b, axes);
    if c >= span {
        return R::one();
    }
    let m = axes.count_ones();
    if m == 1 {
        return c / span;
    }
    let (density, _) = cube_section(b, axes, c);
    let faces = members::<D>(axes).fold(R::zero(), |acc, j| {
        acc + cube_solid_fraction(b, axes & !(1 << j), c - b[j])
    });
    (c * density + faces) / R::from_u32(m).expect("an axis count is representable")
}

/// The cross-section `Σ bⱼ uⱼ = c` of the unit cube over `axes`: its density `d/dc` of
/// [`cube_solid_fraction`], and its first moment `density · centroid`. Every `bⱼ` in `axes` must
/// be positive, and `axes` must not be empty.
///
/// The point with every `uⱼ = t = c / Σ bⱼ` lies on the section, which is the union of the cones
/// from that point over its intersections with the cube's faces. A cone over a base of dimension
/// `m − 2` has its centroid `1 / m` of the way from its base's centroid to its apex.
pub(super) fn cube_section<const D: usize, R: RealField + FromPrimitive>(
    b: &[R; D],
    axes: u32,
    c: R,
) -> (R, [R; D]) {
    let mut moment = [R::zero(); D];
    let span = span(b, axes);
    if c < R::zero() || c >= span {
        return (R::zero(), moment);
    }
    let t = c / span;
    let m = axes.count_ones();
    if m == 1 {
        let density = R::one() / span;
        for j in members::<D>(axes) {
            moment[j] = density * t;
        }
        return (density, moment);
    }

    let base_dim = R::from_u32(m - 1).expect("an axis count is representable");
    let mut density = R::zero();
    for j in members::<D>(axes) {
        let rest = axes & !(1 << j);
        for (height, u_j, c_face) in [(t, R::zero(), c), (R::one() - t, R::one(), c - b[j])] {
            let (face_density, mut face_moment) = cube_section(b, rest, c_face);
            face_moment[j] = u_j * face_density;
            density += height * face_density / base_dim;
            for k in members::<D>(axes) {
                let apex = t * face_density / base_dim;
                moment[k] += height * (apex + face_moment[k]) / (base_dim + R::one());
            }
        }
    }
    (density, moment)
}

/// Half the chord a disk of radius `r` cuts from a line at distance `d` from its centre.
pub(super) fn half_chord<R: RealField>(d: R, r: R) -> R {
    rmax((r - d) * (r + d), R::zero()).sqrt()
}

/// Signed area of the disk's share of the triangle spanned by the disk centre and the segment
/// from `(d, a)` to `(d, b)`, in centre-relative coordinates. Positive for `d > 0` and `a < b`.
fn disk_edge_area<R: RealField>(d: R, a: R, b: R, r: R) -> R {
    let half = R::one() / (R::one() + R::one());
    // The angle the segment from `(d, p)` to `(d, q)` subtends at the centre.
    let angle = |p: R, q: R| (d * (q - p)).atan2(d * d + p * q);
    let h = half_chord(d, r);
    let clip = |v: R| rmax(-h, rmin(v, h));
    let (ca, cb) = (clip(a), clip(b));
    half * (r * r * (angle(a, ca) + angle(cb, b)) + d * (cb - ca))
}

/// Exact area of the axis-aligned rectangle `[lo0, hi0] × [lo1, hi1]` intersected with the
/// disk of radius `r` centred at `center`. The **solid** area (inside the disk).
///
/// A rectangle wholly inside or wholly outside the disk is recognised by its farthest and
/// nearest points, so its area carries no rounding at any ratio of radius to cell size.
pub(super) fn rect_disk_solid_area<R: RealField>(
    lo: [R; 2],
    hi: [R; 2],
    center: [R; 2],
    r: R,
) -> R {
    if r <= R::zero() {
        return R::zero();
    }
    let (x0, x1) = (lo[0] - center[0], hi[0] - center[0]);
    let (y0, y1) = (lo[1] - center[1], hi[1] - center[1]);

    let near = |a: R, b: R| rmax(rmax(a, -b), R::zero());
    let far = |a: R, b: R| rmax(-a, b);
    let (nx, ny) = (near(x0, x1), near(y0, y1));
    if nx * nx + ny * ny >= r * r {
        return R::zero();
    }
    let (fx, fy) = (far(x0, x1), far(y0, y1));
    if fx * fx + fy * fy <= r * r {
        return (hi[0] - lo[0]) * (hi[1] - lo[1]);
    }

    disk_edge_area(x1, y0, y1, r) - disk_edge_area(x0, y0, y1, r) + disk_edge_area(y1, x0, x1, r)
        - disk_edge_area(y0, x0, x1, r)
}

/// One connected piece of a circle: its arc length and the unit direction of its mean outward
/// normal, which points from the centre to the piece's midpoint.
pub(super) type Arc<R> = (R, [R; 2]);

/// The parts of the circle of radius `r` centred at `center` that lie inside the axis-aligned
/// rectangle `[lo0, hi0] × [lo1, hi1]`, one [`Arc`] per connected part.
///
/// A part that turns through more than a half circle has normals opposed to its own mean, so it
/// is divided into equal arcs of at most a quarter turn. The full circle gives four, whose
/// normals are the axis directions.
pub(super) fn circle_in_rect_arcs<R: RealField + FromPrimitive>(
    lo: [R; 2],
    hi: [R; 2],
    center: [R; 2],
    r: R,
) -> Vec<Arc<R>> {
    if r <= R::zero() {
        return Vec::new();
    }
    // The in-rectangle indicator is piecewise constant in θ, and it can only change where the
    // circle crosses one of the four rectangle lines. Collecting those crossing angles and
    // testing one interior point per resulting interval is exact, with no resolution to tune.
    //
    // A uniform angular sweep cannot do this: a cell subtending less than one step contains no
    // sample and measures an arc length of exactly zero, so a genuinely cut cell records no
    // cut-face fragment and the aperture-resolved no-slip stage drops that wetted surface.
    let two_pi = R::pi() * (R::one() + R::one());
    let mut breaks: Vec<R> = Vec::with_capacity(10);
    breaks.push(R::zero());
    breaks.push(two_pi);

    // A vertical line x = X is met where cos θ = (X − cx)/r, giving ±acos of that ratio.
    for &x in &[lo[0], hi[0]] {
        let t = (x - center[0]) / r;
        if t >= -R::one() && t <= R::one() {
            let a = t.acos();
            breaks.push(a);
            breaks.push(two_pi - a);
        }
    }
    // A horizontal line y = Y is met where sin θ = (Y − cy)/r, giving asin and π − asin.
    for &y in &[lo[1], hi[1]] {
        let t = (y - center[1]) / r;
        if t >= -R::one() && t <= R::one() {
            let a = t.asin();
            let wrapped = if a < R::zero() { a + two_pi } else { a };
            breaks.push(wrapped);
            breaks.push(R::pi() - a);
        }
    }

    breaks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));

    let half = R::one() / (R::one() + R::one());
    // Across a gap of angle `g` the circle leaves the rectangle by about `r·g²/8`. A gap whose
    // excursion is within `2ε` of the coordinates that place the circle against a side belongs to
    // a circle that touches the side, and does not end the arc.
    let reach = rmax(center[0].abs(), center[1].abs()) + r;
    let sixteen = R::from_u32(16).expect("16 is representable");
    let touching = (R::epsilon() * sixteen * (reach / r)).sqrt();
    let mut parts: Vec<Vec<(R, R)>> = Vec::new();
    for w in breaks.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mid = (a + b) * half;
        let px = center[0] + r * mid.cos();
        let py = center[1] + r * mid.sin();
        if px >= lo[0] && px <= hi[0] && py >= lo[1] && py <= hi[1] {
            match parts.last_mut() {
                Some(part) if part.last().is_some_and(|&(_, end)| a - end <= touching) => {
                    part.push((a, b))
                }
                _ => parts.push(vec![(a, b)]),
            }
        }
    }

    // The part that reaches `2π` continues in the part that starts at zero.
    let closes = match (parts.first(), parts.last()) {
        (Some(first), Some(last)) => first[0].0 + two_pi - last[last.len() - 1].1 <= touching,
        _ => false,
    };
    if closes && parts.len() == 1 {
        let quarter = r * R::pi() * half;
        let (one, zero) = (R::one(), R::zero());
        return [[one, zero], [zero, one], [-one, zero], [zero, -one]]
            .map(|normal| (quarter, normal))
            .to_vec();
    }
    let mut starts: Vec<R> = parts.iter().map(|part| part[0].0).collect();
    if closes && let Some(tail) = parts.pop() {
        starts[0] = tail[0].0 - two_pi;
        parts[0].extend(tail);
    }

    parts
        .iter()
        .zip(starts)
        .flat_map(|(part, start)| arcs_of_part(part, start, r))
        .collect()
}

/// The arcs of one connected part of a circle, given as the angular intervals that make it up and
/// the angle it starts from.
fn arcs_of_part<R: RealField + FromPrimitive>(part: &[(R, R)], start: R, r: R) -> Vec<Arc<R>> {
    let half = R::one() / (R::one() + R::one());
    let mut angle = R::zero();
    // `½ ∫ (cos θ, sin θ) dθ` over the part. Only its direction is used.
    let mut normal = [R::zero(); 2];
    for &(a, b) in part {
        let mid = (a + b) * half;
        let chord = ((b - a) * half).sin();
        angle += b - a;
        normal[0] += chord * mid.cos();
        normal[1] += chord * mid.sin();
    }

    if angle > R::pi() {
        let count = if angle > R::pi() + R::pi() * half {
            4
        } else {
            3
        };
        let step = angle / R::from_u32(count).expect("an arc count is representable");
        return (0..count)
            .map(|k| {
                let k = R::from_u32(k).expect("an arc count is representable");
                let mid = start + step * (k + half);
                (r * step, [mid.cos(), mid.sin()])
            })
            .collect();
    }
    // The squares of the components of a very short chord underflow.
    let largest = rmax(normal[0].abs(), normal[1].abs());
    if largest > R::zero() && largest < R::epsilon() {
        normal = normal.map(|n| n / largest);
    }
    let len = (normal[0] * normal[0] + normal[1] * normal[1]).sqrt();
    if len <= R::zero() {
        return Vec::new();
    }
    vec![(r * angle, [normal[0] / len, normal[1] / len])]
}
