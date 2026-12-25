/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Dihedral angles read back from `ReggeGeometry::calculate_ricci_curvature`.
//!
//! The fixture glues two copies of one simplex along their whole boundary. Every bone then carries
//! the same angle twice, so its deficit is `2π − 2θ` and `θ` can be compared with the angle
//! measured on coordinates. The edge lengths are the only input the geometry sees.

use deep_causality_algebra::{Real, RealField};
use deep_causality_linear::{CsrMatrix, DenseMatrix, determinant, inverse};
use deep_causality_num::{BFloat16, Float106, FromPrimitive, ToPrimitive, lift, lower};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ReggeGeometry, Simplex, SimplicialComplex, SimplicialComplexBuilder, Skeleton, TopologyError,
    TopologyErrorEnum,
};

/// The scalar types every law below holds for.
trait Scalar: RealField + FromPrimitive + ToPrimitive + core::fmt::Debug {}
impl<T: RealField + FromPrimitive + ToPrimitive + core::fmt::Debug> Scalar for T {}

type Point<R> = [R; 3];

/// Uniform numbers in `[0, 1)` from a fixed seed.
struct Uniform(u64);

impl Uniform {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn point<R: Scalar>(&mut self) -> Point<R> {
        [(); 3].map(|_| lift(2.0 * self.next() - 1.0))
    }
}

fn dot<R: Scalar>(a: Point<R>, b: Point<R>) -> R {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub<R: Scalar>(a: Point<R>, b: Point<R>) -> Point<R> {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross<R: Scalar>(a: Point<R>, b: Point<R>) -> Point<R> {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm<R: Scalar>(a: Point<R>) -> R {
    dot(a, a).sqrt()
}

/// Edges of a tetrahedron in 1-skeleton order.
const EDGES: [(usize, usize); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];

fn lengths_of<R: Scalar>(p: &[Point<R>; 4]) -> [R; 6] {
    EDGES.map(|(i, j)| norm(sub(p[i], p[j])))
}

/// Angle between the half-planes that leave the line `pq` towards `r` and `s`: the angle between
/// the face normals `pq × pr` and `pq × ps`.
fn angle_on_coordinates<R: Scalar>(p: Point<R>, q: Point<R>, r: Point<R>, s: Point<R>) -> R {
    let axis = sub(q, p);
    let (m, n) = (cross(axis, sub(r, p)), cross(axis, sub(s, p)));
    norm(cross(m, n)).atan2(dot(m, n))
}

/// Dihedral angle at every edge, in the order of [`EDGES`].
fn angles_on_coordinates<R: Scalar>(p: &[Point<R>; 4]) -> [R; 6] {
    EDGES.map(|(i, j)| {
        let mut others = (0..4).filter(|v| *v != i && *v != j);
        let r = others.next().expect("two vertices are off the edge");
        let s = others.next().expect("two vertices are off the edge");
        angle_on_coordinates(p[i], p[j], p[r], p[s])
    })
}

fn boundary(rows: &[Simplex], cols: &[Simplex]) -> CsrMatrix<i8> {
    let mut triplets = Vec::new();
    for (c, cell) in cols.iter().enumerate() {
        for skip in 0..cell.vertices().len() {
            let mut face = cell.vertices().clone();
            face.remove(skip);
            let r = rows
                .iter()
                .position(|s| *s.vertices() == face)
                .expect("the skeletons are closed under taking faces");
            triplets.push((r, c, if skip % 2 == 0 { 1i8 } else { -1 }));
        }
    }
    CsrMatrix::from_triplets(rows.len(), cols.len(), &triplets).expect("indices are in range")
}

/// Two copies of the `dim`-simplex glued along their boundary.
fn doubled_simplex<R: Scalar>(dim: usize) -> SimplicialComplex<R> {
    let grade = |k: usize| -> Vec<Simplex> {
        let mut cells: Vec<Vec<usize>> = (0u32..1 << (dim + 1))
            .filter(|bits| bits.count_ones() as usize == k + 1)
            .map(|bits| (0..=dim).filter(|v| bits & (1 << v) != 0).collect())
            .collect();
        cells.sort();
        cells.into_iter().map(Simplex::new).collect()
    };
    let mut skeletons: Vec<Vec<Simplex>> = (0..dim).map(grade).collect();
    skeletons.push(vec![Simplex::new((0..=dim).collect()); 2]);
    let boundaries = skeletons
        .windows(2)
        .map(|pair| boundary(&pair[0], &pair[1]))
        .collect();
    let skeletons = skeletons
        .into_iter()
        .enumerate()
        .map(|(k, cells)| Skeleton::new(k, cells))
        .collect();
    SimplicialComplex::new(skeletons, boundaries, vec![], vec![])
}

/// The angle at every bone of the `dim`-simplex with these edge lengths.
fn angles<R: Scalar>(dim: usize, lengths: &[R]) -> Result<Vec<R>, TopologyError> {
    let tensor = CausalTensor::new(lengths.to_vec(), vec![lengths.len()])?;
    let deficits =
        ReggeGeometry::new(tensor).calculate_ricci_curvature(&doubled_simplex::<R>(dim))?;
    let two = lift::<R>(2.0);
    Ok(deficits
        .as_slice()
        .iter()
        .map(|&deficit| R::pi() - deficit / two)
        .collect())
}

fn manifold_error<T: core::fmt::Debug>(result: Result<T, TopologyError>) -> String {
    match result.expect_err("the lengths must be refused").0 {
        TopologyErrorEnum::ManifoldError(msg) => msg,
        other => panic!("expected ManifoldError, got {other:?}"),
    }
}

fn assert_angles<R: Scalar>(got: &[R], want: &[R], tolerance: R, context: &str) {
    assert_eq!(got.len(), want.len(), "{context}");
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        assert!(
            (g - w).abs() <= tolerance,
            "{context}, bone {i}: got {g:?}, coordinates give {w:?}"
        );
    }
}

// -- Tetrahedra ----------------------------------------------------------------------------------

/// Regular tetrahedron: `cos θ = 1/3` at every edge.
#[test]
fn regular_tetrahedron_has_the_angle_arccos_one_third() {
    fn check<R: Scalar>() {
        let want = (R::one() / lift(3.0)).acos();
        let got = angles::<R>(3, &[lift(2.5); 6]).expect("a regular tetrahedron exists");
        assert_angles(&got, &[want; 6], R::epsilon() * lift(8.0), "regular");
    }
    check::<BFloat16>();
    check::<f32>();
    check::<f64>();
    check::<Float106>();
}

/// The corner of a cube has right angles at its three legs and `cos θ = 1/√3` at the hypotenuses.
#[test]
fn cube_corner_has_right_angles_at_the_legs() {
    let hypotenuse = 2.0_f64.sqrt();
    let got = angles(3, &[1.0, 1.0, 1.0, hypotenuse, hypotenuse, hypotenuse])
        .expect("a cube corner exists");
    let right = std::f64::consts::FRAC_PI_2;
    let slanted = (1.0 / 3.0_f64.sqrt()).acos();
    let want = [right, right, right, slanted, slanted, slanted];
    assert_angles(&got, &want, 1e-14, "cube corner");
}

/// Two unit equilateral faces opened to `θ` have their free vertices `√3·sin(θ/2)` apart. The
/// sweep covers acute, right and obtuse angles.
#[test]
fn hinged_faces_return_the_opening_angle_over_the_whole_range() {
    fn check<R: Scalar>(tolerance: f64) {
        for step in 1..36 {
            let theta = R::pi() * lift(step as f64 / 36.0);
            let gap = lift::<R>(3.0).sqrt() * (theta / lift(2.0)).sin();
            let one = R::one();
            let got = angles(3, &[one, one, one, one, one, gap]).expect("the faces are hinged");
            assert!(
                (got[0] - theta).abs() <= R::epsilon() * lift(tolerance),
                "step {step}: got {:?}, opened to {theta:?}",
                got[0]
            );
        }
    }
    // Near θ = π the gap changes with cos(θ/2), which loses a factor of up to 1/cos(87.5°) = 23.
    check::<BFloat16>(32.0);
    check::<f32>(32.0);
    check::<f64>(32.0);
    check::<Float106>(64.0);
}

/// Random tetrahedra, about half of whose angles are obtuse somewhere, against the angle between
/// face normals. Tetrahedra close to flat are left out: there the angle itself is ill conditioned.
#[test]
fn random_tetrahedra_match_the_angles_between_face_normals() {
    fn check<R: Scalar>() {
        let mut uniform = Uniform(7);
        let (mut tested, mut obtuse) = (0, 0);
        while tested < 200 {
            let p = [(); 4].map(|_| uniform.point::<R>());
            let lengths = lengths_of(&p);
            let longest = lengths
                .iter()
                .fold(R::zero(), |m, &l| if l > m { l } else { m });
            let six_volumes = dot(sub(p[1], p[0]), cross(sub(p[2], p[0]), sub(p[3], p[0]))).abs();
            if six_volumes < lift::<R>(0.1) * longest * longest * longest {
                continue;
            }
            tested += 1;
            let want = angles_on_coordinates(&p);
            obtuse += want.iter().filter(|&&a| a > R::pi() / lift(2.0)).count();
            let got = angles(3, &lengths).expect("the points span a tetrahedron");
            assert_angles(&got, &want, R::epsilon() * lift(64.0), "random");
        }
        assert!(obtuse > 100, "only {obtuse} obtuse angles were tested");
    }
    check::<f32>();
    check::<f64>();
    check::<Float106>();
}

/// A thin wedge: the free vertices are a millionth apart, so the angle is their distance over the
/// height of the faces. The relative error stays small although the volume nearly vanishes.
#[test]
fn small_dihedral_angles_keep_their_relative_accuracy() {
    let height = 0.75_f64.sqrt();
    for gap in [1e-3, 1e-6, 1e-9, 1e-12] {
        let got = angles(3, &[1.0, 1.0, 1.0, 1.0, 1.0, gap]).expect("a thin wedge exists")[0];
        let want = 2.0 * (gap / 2.0 / height).asin();
        // The angle is read back from a deficit near 2π, which rounds at 4ε.
        let tolerance = 1e-14 * want + 8.0 * f64::EPSILON;
        assert!(
            (got - want).abs() <= tolerance,
            "gap {gap}: {got} vs {want}"
        );
    }
}

/// Angles do not depend on the unit of length. Powers of two leave the mantissas alone, so the
/// results agree bit for bit.
#[test]
fn dihedral_angles_do_not_depend_on_the_unit_of_length() {
    fn check<R: Scalar + PartialEq>(exponents: &[i32]) {
        let mut uniform = Uniform(11);
        let p = [(); 4].map(|_| uniform.point::<R>());
        let lengths = lengths_of(&p);
        let want = angles(3, &lengths).expect("the points span a tetrahedron");
        for &exponent in exponents {
            let unit = lift::<R>(2.0).powf(lift(exponent as f64));
            let scaled = lengths.map(|l| l * unit);
            let got = angles(3, &scaled).unwrap_or_else(|e| panic!("unit 2^{exponent}: {e}"));
            assert_eq!(got, want, "unit 2^{exponent}");
        }
    }
    check::<f32>(&[-100, -40, -1, 1, 40, 100]);
    check::<f64>(&[-900, -300, -40, -1, 1, 40, 300, 900]);
}

// -- Which lengths are accepted ------------------------------------------------------------------

/// `288·V²` as a function of the edge lengths, from the Gram determinant at vertex 0.
fn volume_term(l: &[Float106; 6]) -> Float106 {
    let [a, b, c, f, g, h] = l.map(|x| x * x);
    let half = lift::<Float106>(0.5);
    let (p, q, r) = ((a + b - f) * half, (a + c - g) * half, (b + c - h) * half);
    let gram = a * (b * c - r * r) - p * (p * c - r * q) + q * (p * r - b * q);
    gram * 8.0
}

/// How far `volume_term` moves, to first order, when every length changes by `ε/2` of itself for
/// the working type `R`.
fn rounding_of_volume_term<R: Scalar>(l: &[Float106; 6]) -> Float106 {
    let step = lift::<Float106>(1e-10);
    (0..6)
        .map(|i| {
            let (mut up, mut down) = (*l, *l);
            up[i] += l[i] * step;
            down[i] -= l[i] * step;
            Real::abs(volume_term(&up) - volume_term(&down)) / (step * 2.0)
        })
        .fold(lift(0.0), |sum: Float106, x| sum + x)
        * (lower(R::epsilon()) / 2.0)
}

/// The nearest value of the working type.
fn narrow<R: Scalar>(x: Float106) -> R {
    lift::<R>(x.hi()) + lift(x.lo())
}

fn widen<R: Scalar>(x: R) -> Float106 {
    // Two f64 words hold every value of the four scalar types.
    let high: f64 = lower(x);
    let low: f64 = lower(x - lift(high));
    lift::<Float106>(high) + low
}

/// Lengths of four coplanar points are accepted whichever way their rounding falls, and so are
/// all lengths that belong to a tetrahedron exactly. Lengths whose squared volume lies below zero
/// by more than four times what their rounding explains are refused.
#[test]
fn lengths_are_refused_only_beyond_their_rounding() {
    fn check<R: Scalar>(seed: u64) {
        let mut uniform = Uniform(seed);
        let (mut flat, mut real, mut refused) = (0, 0, 0);
        for round in 0..6000 {
            let is_flat = round % 2 == 0;
            let lengths: [R; 6] = if is_flat {
                let p = [(); 4].map(|_| {
                    let [x, y, _] = uniform.point::<Float106>();
                    [x, y, lift(0.0)]
                });
                lengths_of(&p).map(narrow)
            } else {
                [(); 6].map(|_| lift(0.5 + uniform.next()))
            };
            let result = angles(3, &lengths);
            if let Err(e) = &result
                && !e.to_string().contains("Vol^2 < 0")
            {
                // A face is collinear or breaks the triangle inequality.
                continue;
            }
            let wide = lengths.map(widen);
            let volume = volume_term(&wide);
            let rounding = rounding_of_volume_term::<R>(&wide);
            if is_flat {
                flat += 1;
                assert!(result.is_ok(), "flat lengths {lengths:?}: {result:?}");
            } else if volume >= 0.0 {
                real += 1;
                assert!(result.is_ok(), "possible lengths {lengths:?}: {result:?}");
            } else if volume < rounding * -4.0 {
                refused += 1;
                assert!(
                    result.is_err(),
                    "impossible lengths {lengths:?} give {result:?}"
                );
            }
        }
        assert!(
            flat > 1500 && real > 1000 && refused > 200,
            "too few cases: {flat} flat, {real} real, {refused} impossible"
        );
    }
    check::<BFloat16>(1);
    check::<f32>(2);
    check::<f64>(3);
    check::<Float106>(4);
}

/// Three tetrahedra around the bone 01, with the free vertices 2, 3 and 4. Only the bone is
/// interior, so nothing but the angles at it is evaluated. Returns the angle of the tetrahedron
/// 0123, whose edges are ordered as in [`EDGES`]; vertex 4 sits at `fourth`, and `p` are the
/// positions its distances are taken from.
fn angle_at_the_bone<R: Scalar>(
    p: &[Point<Float106>; 4],
    fourth: Point<Float106>,
    lengths: [R; 6],
) -> Result<R, TopologyError> {
    let mut builder = SimplicialComplexBuilder::new(3);
    for cell in [[0, 1, 2, 3], [0, 1, 2, 4], [0, 1, 3, 4]] {
        builder.add_simplex(Simplex::new(cell.to_vec()))?;
    }
    let complex = builder.build::<R>()?;
    let to_fourth = p.map(|q| norm(sub(q, fourth)));
    let [a, b, c, f, g, h] = lengths;
    let [d0, d1, d2, d3] = to_fourth.map(narrow::<R>);
    let tensor = CausalTensor::new(vec![a, b, c, d0, f, g, d1, h, d2, d3], vec![10])?;
    let deficit = ReggeGeometry::new(tensor)
        .calculate_ricci_curvature(&complex)?
        .as_slice()[0];
    let others = [2, 3].map(|v| angle_on_coordinates(p[0], p[1], p[v], fourth));
    Ok(R::pi() + R::pi() - deficit - narrow(others[0] + others[1]))
}

/// Four coplanar points: the bone from the origin along the first axis and one vertex over it at
/// each side, or both at one side when `closed`. The bone and both heights range over a decade and
/// a half.
fn flat_hinge(uniform: &mut Uniform, closed: bool) -> [Point<Float106>; 4] {
    let mut decade = || 10.0_f64.powf(-1.5 * uniform.next());
    let (bone, above, below) = (decade(), decade(), decade());
    let mut foot = || bone * (2.0 * uniform.next() - 0.5);
    let (left, right) = (foot(), foot());
    let below = if closed { below } else { -below };
    [[0.0, 0.0], [bone, 0.0], [left, above], [right, below]]
        .map(|[x, y]| [lift(x), lift(y), lift(0.0)])
}

/// The gap of a flat hinge is moved out of reach until the squared volume lies below zero by a
/// chosen multiple of what the rounding of the lengths explains. Up to that rounding the hinge is
/// accepted, and beyond twenty times it is refused.
#[test]
fn an_interior_bone_accepts_a_flat_hinge_and_refuses_one_out_of_reach() {
    fn check<R: Scalar>() {
        let fourth = [lift(0.02), lift(0.01), lift(0.9)];
        for closed in [false, true] {
            let mut uniform = Uniform(5);
            let (mut accepted, mut refused) = (0, 0);
            for _ in 0..4000 {
                let p = flat_hinge(&mut uniform, closed);
                let mut lengths: [R; 6] = lengths_of(&p).map(narrow);
                let wide = lengths.map(widen);
                let step = wide[5] * 1e-10;
                let (mut up, mut down) = (wide, wide);
                up[5] += step;
                down[5] -= step;
                let slope = (volume_term(&up) - volume_term(&down)) / (step * 2.0);
                let target = rounding_of_volume_term::<R>(&wide) * (-40.0 * uniform.next());
                lengths[5] = narrow(wide[5] + (target - volume_term(&wide)) / slope);

                let wide = lengths.map(widen);
                let ratio: f64 = lower(-volume_term(&wide) / rounding_of_volume_term::<R>(&wide));
                let result = angle_at_the_bone(&p, fourth, lengths);
                if let Err(e) = &result
                    && !e.to_string().contains("Vol^2 < 0")
                {
                    continue;
                }
                if ratio <= 1.0 {
                    accepted += 1;
                    assert!(result.is_ok(), "{ratio} times the rounding: {lengths:?}");
                } else if ratio >= 20.0 {
                    refused += 1;
                    assert!(result.is_err(), "{ratio} times the rounding: {lengths:?}");
                }
            }
            assert!(accepted > 30 && refused > 1000, "{accepted}, {refused}");
        }
    }
    check::<f32>();
    check::<f64>();
}

/// Coplanar points whose distances from a common centre span several orders of magnitude, so that
/// long and short edges meet in one tetrahedron.
#[test]
fn flat_lengths_of_mixed_scales_are_accepted() {
    fn check<R: Scalar>() {
        let mut uniform = Uniform(41);
        let mut tested = 0;
        for _ in 0..6000 {
            let p = [(); 4].map(|_| {
                let scale = 10.0_f64.powf(-3.5 * uniform.next());
                let [x, y, _] = uniform.point::<f64>();
                [lift::<Float106>(x * scale), lift(y * scale), lift(0.0)]
            });
            match angles::<R>(3, &lengths_of(&p).map(narrow)) {
                Ok(_) => tested += 1,
                Err(e) => assert!(
                    !e.to_string().contains("Vol^2 < 0"),
                    "coplanar points {p:?} are refused"
                ),
            }
        }
        assert!(
            tested > 1000,
            "only {tested} flat tetrahedra had sound faces"
        );
    }
    check::<BFloat16>();
    check::<f32>();
    check::<f64>();
    check::<Float106>();
}

/// The two ways lengths fail with sound faces: the free vertices are nearer than the closed hinge
/// allows, or farther than the open one.
#[test]
fn a_gap_outside_the_reach_of_the_hinge_is_refused() {
    // The bone joins (0, 0) and (3, 0). The free vertex of one face lies 4 above (3, 0), that of
    // the other 3 above (0, 0) when the hinge is closed and 3 below it when it is open.
    let gap = |opposite: f64| angles(3, &[3.0, 5.0, 3.0, 4.0, 18.0_f64.sqrt(), opposite]);
    let (nearest, farthest) = (10.0_f64.sqrt(), 58.0_f64.sqrt());
    assert!(gap(nearest + 1e-3).is_ok());
    assert!(gap(farthest - 1e-3).is_ok());
    assert!(manifold_error(gap(nearest - 1e-3)).contains("Vol^2 < 0"));
    assert!(manifold_error(gap(farthest + 1e-3)).contains("Vol^2 < 0"));

    let closed = gap(nearest).expect("a flat tetrahedron is accepted")[0];
    let open = gap(farthest).expect("a flat tetrahedron is accepted")[0];
    assert!(closed.abs() < 1e-7, "closed hinge: {closed}");
    assert!(
        (open - std::f64::consts::PI).abs() < 1e-7,
        "open hinge: {open}"
    );
}

/// A collinear face has no plane, so the angle at it is undefined. It is reported at every scale
/// and also when rounding leaves it a hair above or below collinear.
#[test]
fn a_collinear_face_is_reported_at_every_scale() {
    for scale in [1e-12, 1.0, 1e12] {
        for (a, b, c) in [(1.0, 2.0, 3.0), (0.1, 0.2, 0.3), (0.7, 0.1, 0.8)] {
            // Vertex 2 lies on the line of the bone 01 at each of the three places it can have.
            for (bone, from_0, from_1) in [(a, c, b), (c, a, b), (a, b, c)] {
                let lengths =
                    [bone, from_0, from_0, from_1, from_1, from_0].map(|l: f64| l * scale);
                let msg = manifold_error(angles(3, &lengths));
                assert_eq!(
                    msg, "Degenerate face in tetrahedron",
                    "sides {bone}, {from_0}, {from_1} at scale {scale}"
                );
            }
        }
    }
}

/// Sides are collinear to within rounding up to half an ε of their sum. One unit in the last place
/// past collinear is still a degenerate face, and a side three times that rounding is a sound one.
#[test]
fn a_face_is_degenerate_exactly_within_the_rounding_of_its_sides() {
    let two_and_an_ulp = 2.0 + 2.0 * f64::EPSILON;
    let lengths = [two_and_an_ulp, 1.0, 2.0, 1.0, 2.0, 2.0];
    assert_eq!(
        manifold_error(angles(3, &lengths)),
        "Degenerate face in tetrahedron"
    );

    // Vertex 2 sits next to vertex 1 of an equilateral face; only the bone 01 is interior.
    let near = 1.5 * f64::EPSILON;
    let half = lift::<Float106>(0.5);
    let zero = lift::<Float106>(0.0);
    let p = [
        [zero, zero, zero],
        [half + half, zero, zero],
        [half + half, lift(near), zero],
        [half, lift::<Float106>(0.75).sqrt(), zero],
    ];
    let fourth = [lift(0.4), lift(0.1), lift(0.9)];
    let result = angle_at_the_bone(&p, fourth, [1.0, 1.0, 1.0, near, 1.0, 1.0]);
    assert!(result.is_ok(), "{result:?}");
}

/// A small but well-shaped tetrahedron is not degenerate.
#[test]
fn a_tiny_tetrahedron_is_not_degenerate() {
    let got = angles(3, &[1e-9_f64; 6]).expect("a regular tetrahedron exists at every scale");
    let want = (1.0_f64 / 3.0).acos();
    assert_angles(&got, &[want; 6], 1e-14, "edge 1e-9");
}

/// A face that breaks the triangle inequality is named as such, whichever side is too long.
#[test]
fn a_face_that_breaks_the_triangle_inequality_is_reported() {
    for sides in [[10.0, 1.0, 1.0], [1.0, 10.0, 1.0], [1.0, 1.0, 10.0]] {
        let [bone, from_0, from_1] = sides;
        for second in [false, true] {
            let mut lengths = [bone, bone, bone, bone, bone, bone];
            // The other face is equilateral over the bone.
            let slot = usize::from(second);
            lengths[1 + slot] = from_0;
            lengths[3 + slot] = from_1;
            let msg = manifold_error(angles(3, &lengths));
            assert_eq!(msg, "Triangle inequality failed for face", "{lengths:?}");
        }
    }
}

// -- Four dimensions and more --------------------------------------------------------------------

/// The regular `n`-simplex has `cos θ = 1/n` at every bone, at every scale.
#[test]
fn regular_simplices_have_the_angle_arccos_one_over_n() {
    fn check<R: Scalar>(units: &[R]) {
        for dim in 4..=6 {
            let want = (R::one() / lift(dim as f64)).acos();
            let bones = (dim + 1) * dim / 2;
            for &unit in units {
                let got = angles(dim, &vec![unit; bones]).expect("a regular simplex exists");
                let context = format!("dimension {dim}, unit {unit:?}");
                assert_angles(
                    &got,
                    &vec![want; bones],
                    R::epsilon() * lift(16.0),
                    &context,
                );
            }
        }
    }
    check::<BFloat16>(&[lift(1.0), lift(1e20)]);
    check::<f32>(&[1e-44, 1e-20, 2.5, 1e38]);
    check::<f64>(&[5e-324, 1e-200, 2.5, 1e200, 1e308]);
    check::<Float106>(&[lift(1e-100), lift(2.5), lift(1e100)]);
}

/// Lengths between points in four dimensions, in 1-skeleton order.
fn lengths_in_four<R: Scalar>(p: &[[R; 4]; 5]) -> Vec<R> {
    let mut lengths = Vec::new();
    for i in 0..5 {
        for j in i + 1..5 {
            let square = (0..4)
                .map(|a| p[i][a] - p[j][a])
                .fold(R::zero(), |sum, d| sum + d * d);
            lengths.push(square.sqrt());
        }
    }
    lengths
}

/// Dihedral angles from the facet normals. The barycentric gradients `∇λ_i`, which are the columns
/// of the inverse of the edge matrix, point into the simplex orthogonal to the facet opposite `i`,
/// so `cos θ = −∇λ_i · ∇λ_j / (|∇λ_i| |∇λ_j|)` at the bone opposite `i` and `j`.
fn angles_from_normals(p: &[[Float106; 4]; 5]) -> Vec<Float106> {
    let edges = (1..5)
        .flat_map(|i| (0..4).map(move |a| (i, a)))
        .map(|(i, a)| p[i][a] - p[0][a])
        .collect();
    let matrix = DenseMatrix::from_vec(edges, 4, 4).expect("four edges in four dimensions");
    let inverse = inverse(&matrix).expect("the simplex has a volume");
    let mut gradients = vec![[lift::<Float106>(0.0); 4]; 5];
    for a in 0..4 {
        for i in 1..5 {
            let slope = inverse.as_slice()[a * 4 + i - 1];
            gradients[i][a] = slope;
            gradients[0][a] -= slope;
        }
    }
    let product = |i: usize, j: usize| {
        (0..4).fold(lift::<Float106>(0.0), |sum, a| {
            sum + gradients[i][a] * gradients[j][a]
        })
    };
    let mut angles = Vec::new();
    for bone in 0..10 {
        // The bones in lexicographic order are opposite the edges in reverse order.
        let (i, j) = FOUR_SIMPLEX_EDGES[9 - bone];
        let cosine = -product(i, j) / Real::sqrt(product(i, i) * product(j, j));
        angles.push(Real::acos(cosine));
    }
    angles
}

const FOUR_SIMPLEX_EDGES: [(usize, usize); 10] = [
    (0, 1),
    (0, 2),
    (0, 3),
    (0, 4),
    (1, 2),
    (1, 3),
    (1, 4),
    (2, 3),
    (2, 4),
    (3, 4),
];

/// Random 4-simplices against the angles between their facet normals. Simplices close to flat are
/// left out: there the angle itself is ill conditioned.
#[test]
fn random_four_simplices_match_the_angles_between_facet_normals() {
    fn check<R: Scalar>() {
        let mut uniform = Uniform(19);
        let (mut tested, mut obtuse) = (0, 0);
        while tested < 200 {
            let p = [(); 5].map(|_| [(); 4].map(|_| lift::<Float106>(2.0 * uniform.next() - 1.0)));
            let edges = (1..5)
                .flat_map(|i| (0..4).map(move |a| (i, a)))
                .map(|(i, a)| lower(p[i][a] - p[0][a]))
                .collect();
            let matrix = DenseMatrix::from_vec(edges, 4, 4).expect("a square matrix");
            if determinant(&matrix).expect("a square matrix").abs() < 0.5 {
                continue;
            }
            tested += 1;
            let want: Vec<R> = angles_from_normals(&p).into_iter().map(narrow).collect();
            obtuse += want.iter().filter(|&&a| a > R::pi() / lift(2.0)).count();
            let lengths: Vec<R> = lengths_in_four(&p).into_iter().map(narrow).collect();
            let got = angles(4, &lengths).expect("the points span a simplex");
            assert_angles(&got, &want, R::epsilon() * lift(256.0), "random 4-simplex");
        }
        assert!(obtuse > 100, "only {obtuse} obtuse angles were tested");
    }
    check::<f32>();
    check::<f64>();
    check::<Float106>();
}

/// Two regular tetrahedra on one triangle, opened by a small angle: the free vertices are
/// `2·h·sin(θ/2)` apart, with `h = √(2/3)` the height of a regular tetrahedron.
#[test]
fn small_angles_in_four_dimensions_keep_their_accuracy() {
    for gap in [1e-3, 1e-6, 1e-9, 1e-12] {
        let mut lengths = [1.0; 10];
        lengths[9] = gap;
        // The triangle 0 1 2 comes first.
        let got = angles(4, &lengths).expect("a thin wedge exists")[0];
        let want = 2.0 * (gap / 2.0 / (2.0_f64 / 3.0).sqrt()).asin();
        // The angle is read back from a deficit near 2π, which rounds at 4ε.
        let tolerance = 1e-14 * want + 8.0 * f64::EPSILON;
        assert!(
            (got - want).abs() <= tolerance,
            "gap {gap}: {got} vs {want}"
        );
    }
}

/// Five points of a 3-space are accepted as a flat 4-simplex, with every angle at `0` or `π`.
#[test]
fn a_flat_four_simplex_is_accepted() {
    fn check<R: Scalar>(tolerance: f64) {
        let mut uniform = Uniform(29);
        for _ in 0..500 {
            let p = [(); 5].map(|_| {
                let [x, y, z] = uniform.point::<Float106>();
                [x, y, z, lift(0.0)]
            });
            let lengths: Vec<R> = lengths_in_four(&p).into_iter().map(narrow).collect();
            match angles(4, &lengths) {
                Ok(got) => {
                    // Only the well-shaped samples pin the angle; the error is √ε over the shape.
                    let solid = got
                        .iter()
                        .filter(|&&a| a > lift(tolerance) && R::pi() - a > lift(tolerance))
                        .count();
                    assert_eq!(solid, 0, "{p:?}: {got:?}");
                }
                Err(e) => assert!(
                    e.to_string().contains("Degenerate bone or facet"),
                    "flat points {p:?}: {e}"
                ),
            }
        }
    }
    check::<f32>(0.3);
    check::<f64>(1e-4);
}

/// The fifth vertex over a regular tetrahedron must be farther from its corners than the centre,
/// which is at `√(3/8)`.
#[test]
fn lengths_of_no_four_simplex_are_refused() {
    let centre = (3.0_f64 / 8.0).sqrt();
    let over = |radius: f64| {
        let mut lengths = [1.0; 10];
        for edge in [3, 6, 8, 9] {
            lengths[edge] = radius;
        }
        angles(4, &lengths)
    };
    assert!(over(centre + 1e-6).is_ok());
    assert!(over(centre).is_ok());
    for radius in [centre - 1e-6, 0.55] {
        assert!(manifold_error(over(radius)).contains("no Euclidean simplex"));
    }
    // A face that cannot close, a negative length and one that is not a number.
    for bad in [2.5, -1.0, f64::NAN, f64::INFINITY] {
        let mut lengths = [1.0; 10];
        lengths[0] = bad;
        assert!(manifold_error(angles(4, &lengths)).contains("no Euclidean simplex"));
    }
}

/// A bone with three collinear or two equal vertices, and a facet whose four vertices lie in a plane,
/// have no direction to measure an angle from.
#[test]
fn a_degenerate_bone_or_facet_is_reported() {
    let of = |p: [[f64; 4]; 5]| manifold_error(angles(4, &lengths_in_four(&p)));
    let collinear = [
        [0.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    assert_eq!(of(collinear), "Degenerate bone or facet in simplex");
    // Two corners at the same point: their distance of zero is a length like any other.
    let mut coincident = collinear;
    (coincident[2], coincident[3], coincident[4]) = (collinear[3], collinear[4], collinear[4]);
    assert_eq!(of(coincident), "Degenerate bone or facet in simplex");
    for apex in [3, 4] {
        // Vertices 0, 1, 2 and one of 3 and 4 lie in a plane.
        let mut planar = [
            [0.0, 0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0, 0.0],
        ];
        planar[apex] = [0.3, 0.2, 1.0, 0.0];
        assert_eq!(of(planar), "Degenerate bone or facet in simplex");
    }
}

/// The angles exist exactly when the signature is Euclidean, up to a flat direction.
#[test]
fn angles_and_signature_agree_on_which_lengths_are_euclidean() {
    let mut builder = SimplicialComplexBuilder::new(4);
    builder
        .add_simplex(Simplex::new((0..5).collect()))
        .expect("a 4-simplex");
    let complex = builder.build::<f64>().expect("a single simplex");
    let mut uniform = Uniform(37);
    let (mut euclidean, mut indefinite) = (0, 0);
    for _ in 0..3000 {
        let lengths = [(); 10].map(|_| 1.0 + 0.8 * uniform.next());
        let tensor = CausalTensor::new(lengths.to_vec(), vec![10]).expect("ten lengths");
        let (p, q, _) = ReggeGeometry::new(tensor)
            .metric_at(&complex, 4, 0)
            .signature();
        let result = angles(4, &lengths);
        if p == 4 {
            euclidean += 1;
            assert!(result.is_ok(), "{lengths:?}: {result:?}");
        } else if q > 0 {
            indefinite += 1;
            assert!(result.is_err(), "{lengths:?}: {result:?}");
        }
    }
    assert!(
        euclidean > 500 && indefinite > 100,
        "{euclidean}, {indefinite}"
    );
}

// -- Triangles -----------------------------------------------------------------------------------

/// Interior angles of random triangles against the angle between the two sides.
#[test]
fn triangle_angles_match_coordinates() {
    fn check<R: Scalar>() {
        let mut uniform = Uniform(23);
        for _ in 0..200 {
            let p = [(); 3].map(|_| {
                let [x, y, _] = uniform.point::<R>();
                [x, y, R::zero()]
            });
            let side = |i: usize, j: usize| norm(sub(p[i], p[j]));
            let area = norm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
            let longest = side(0, 1) + side(0, 2) + side(1, 2);
            if area < lift::<R>(0.01) * longest * longest {
                continue;
            }
            let want = [(0, 1, 2), (1, 0, 2), (2, 0, 1)].map(|(at, q, r)| {
                let (a, b) = (sub(p[q], p[at]), sub(p[r], p[at]));
                norm(cross(a, b)).atan2(dot(a, b))
            });
            let got = angles(2, &[side(0, 1), side(0, 2), side(1, 2)]).expect("a real triangle");
            assert_angles(&got, &want, R::epsilon() * lift(64.0), "triangle");
        }
    }
    check::<f32>();
    check::<f64>();
    check::<Float106>();
}

/// A needle with two unit sides and base `b` has the apex angle `2·asin(b/2)`.
#[test]
fn needle_triangles_keep_the_small_angle() {
    for base in [1e-3, 1e-6, 1e-9, 1e-12] {
        let got = angles(2, &[1.0, 1.0, base]).expect("a needle is a triangle")[0];
        let want = 2.0 * (base / 2.0_f64).asin();
        let tolerance = 1e-14 * want + 8.0 * f64::EPSILON;
        assert!(
            (got - want).abs() <= tolerance,
            "base {base}: {got} vs {want}"
        );
    }
}

/// A base below the smallest number next to two sides of length one still closes the triangle: its
/// apex angle vanishes and the two others are right.
#[test]
fn a_base_shorter_than_the_sides_by_more_than_the_range_closes_the_triangle() {
    fn check<R: Scalar>(side: R, base: R) {
        let (zero, right) = (R::zero(), R::pi() / lift::<R>(2.0));
        for (lengths, want) in [
            ([side, side, base], [zero, right, right]),
            ([side, base, side], [right, zero, right]),
            ([base, side, side], [right, right, zero]),
        ] {
            let got = angles(2, &lengths).expect("the sides close");
            assert_angles(&got, &want, lift::<R>(8.0) * R::epsilon(), "needle");
        }
    }
    check::<f64>(1e308, 1e-20);
    check::<f64>(f64::MAX, 5e-324);
    check::<f32>(1e38, 1e-20);
    check::<BFloat16>(lift(1e38), lift(1e-20));
    let msg = manifold_error(angles(2, &[1e308, 1e308, 0.0]));
    assert!(msg.starts_with("Triangle inequality violated"), "{msg}");
}

/// An edge length that is not finite is refused in every dimension.
#[test]
fn lengths_that_are_not_finite_are_refused() {
    for (dim, edges) in [(2, 3), (3, 6), (4, 10)] {
        for bad in [f64::NAN, f64::INFINITY] {
            for edge in 0..edges {
                let mut lengths = vec![1.0; edges];
                lengths[edge] = bad;
                let msg = manifold_error(angles(dim, &lengths));
                assert!(msg.contains("is not finite"), "{dim}D, edge {edge}: {msg}");
            }
        }
    }
}

/// Collinear sides and sides that cannot close are refused, whichever of the three is the long one.
#[test]
fn collinear_and_open_triangles_are_refused() {
    for long in [2.0, 2.5] {
        for lengths in [[long, 1.0, 1.0], [1.0, long, 1.0], [1.0, 1.0, long]] {
            let msg = manifold_error(angles(2, &lengths));
            assert!(msg.starts_with("Triangle inequality violated"), "{msg}");
        }
    }
}

/// The angle at a vertex shared by three triangles, whose outer edges are boundary. Every other
/// vertex is boundary too, so a bad triangle can only be noticed at the shared vertex.
#[test]
fn a_bad_triangle_is_refused_at_its_only_interior_vertex() {
    let mut builder = SimplicialComplexBuilder::new(2);
    for cell in [[0, 1, 2], [0, 1, 3], [0, 2, 3]] {
        builder
            .add_simplex(Simplex::new(cell.to_vec()))
            .expect("a triangle has the dimension of the builder");
    }
    let complex = builder.build::<f64>().expect("a fan is a complex");
    // Edges in order 01, 02, 03, 12, 13, 23. The triangle 012 has one long side in turn.
    for lengths in [
        [1.0, 2.5, 2.5, 1.0, 2.0, 1.0],
        [2.5, 1.0, 2.5, 1.0, 1.0, 2.0],
        [1.0, 1.0, 1.0, 2.5, 1.0, 1.0],
    ] {
        let tensor = CausalTensor::new(lengths.to_vec(), vec![6]).expect("six lengths");
        let msg = manifold_error(ReggeGeometry::new(tensor).calculate_ricci_curvature(&complex));
        assert!(msg.contains("[0, 1, 2]"), "{lengths:?}: {msg}");
    }
}

/// Sides of very different length. The law of cosines on the same lengths loses the square of
/// their ratio, which `Float106` has to spare.
#[test]
fn triangles_with_one_short_side_match_the_law_of_cosines() {
    let mut uniform = Uniform(31);
    for round in 0..300 {
        let short = 10.0_f64.powf(-1.0 - 5.0 * uniform.next());
        let long = 1.0 + uniform.next();
        let third = long + short * (1.8 * uniform.next() - 0.9);
        let mut lengths = [short, long, third];
        lengths.rotate_left(round % 3);
        let got = angles(2, &lengths).expect("a real triangle");
        let [a, b, c] = lengths.map(lift::<Float106>);
        // Sides 01, 02, 12: the angle at each vertex lies between the two sides that meet there.
        for (angle, [p, q, r]) in got.iter().zip([[a, b, c], [a, c, b], [b, c, a]]) {
            let cosine = (p * p + q * q - r * r) / (p * q * 2.0);
            let want: f64 = lower(Real::acos(cosine));
            assert!(
                (angle - want).abs() <= 8.0 * f64::EPSILON,
                "{lengths:?}: {angle} vs {want}"
            );
        }
    }
}
