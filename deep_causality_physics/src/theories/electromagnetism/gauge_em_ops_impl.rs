/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::GaugeEmOps;
use crate::error::PhysicsError;
use crate::kernels::em::fields::require_spatial_components;
use crate::kernels::finite::require_finite;
use crate::utils::row_major::row_major;
use deep_causality_algebra::RealField;
use deep_causality_metric::{LorentzianMetric, WestCoastMetric};
use deep_causality_multivector::CausalMultiVector;
use deep_causality_num::{FromPrimitive, lift};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    BaseTopology, GaugeField, GaugeFieldOps, Manifold, Simplex, SimplicialComplexBuilder,
    SimplicialManifold, U1,
};

/// Blanket implementation of GaugeEmOps for GaugeField<U1, S, S> where S: Field + Float + TensorData
impl<S> GaugeEmOps<S> for GaugeField<U1, S, S>
where
    S: RealField + FromPrimitive + FromPrimitive + Into<f64> + std::default::Default,
{
    fn from_fields(
        base: SimplicialManifold<S, S>,
        electric_field: CausalMultiVector<S>,
        magnetic_field: CausalMultiVector<S>,
    ) -> Result<Self, PhysicsError> {
        if electric_field.metric() != magnetic_field.metric() {
            return Err(PhysicsError::DimensionMismatch(format!(
                "E and B field metrics must match: {:?} vs {:?}",
                electric_field.metric(),
                magnetic_field.metric()
            )));
        }

        let metric = electric_field.metric();
        let dim = 4;
        if metric.dimension() != dim {
            return Err(PhysicsError::DimensionMismatch(format!(
                "E and B must be fields of a 4D spacetime, got {:?}",
                metric
            )));
        }
        let num_points = base.len();

        let connection = CausalTensor::zeros(&[num_points, dim, 1]);

        let e_vec = spatial_components(&electric_field)?;
        let b_vec = spatial_components(&magnetic_field)?;
        for field in [&e_vec, &b_vec] {
            require_finite(
                field,
                "Electric and magnetic field components must be finite",
            )?;
        }
        let field_strength =
            GaugeFieldOps::<S>::field_strength_from_eb_vectors(&e_vec, &b_vec, num_points);

        GaugeField::new(base, metric, connection, field_strength)
            .map_err(|e| PhysicsError::TopologyError(e.to_string()))
    }

    fn from_components(ex: S, ey: S, ez: S, bx: S, by: S, bz: S) -> Result<Self, PhysicsError> {
        let e_vec = [ex, ey, ez];
        let b_vec = [bx, by, bz];
        for field in [&e_vec, &b_vec] {
            require_finite(
                field,
                "Electric and magnetic field components must be finite",
            )?;
        }
        let metric = WestCoastMetric::minkowski_4d().into_metric();

        // Create minimal manifold (1 point)
        let mut builder = SimplicialComplexBuilder::new(0);
        let _ = builder.add_simplex(Simplex::new(vec![0]));
        let complex = builder.build().map_err(|e| {
            PhysicsError::DimensionMismatch(format!("Failed to build complex: {:?}", e))
        })?;

        let data = CausalTensor::new(vec![S::zero()], vec![1]).map_err(|e| {
            PhysicsError::DimensionMismatch(format!("Failed to create tensor: {:?}", e))
        })?;

        let base: SimplicialManifold<S, S> = Manifold::new(complex, data, 0).map_err(|e| {
            PhysicsError::DimensionMismatch(format!("Failed to create default manifold: {:?}", e))
        })?;

        let num_points = 1;
        let dim = 4;
        let connection = CausalTensor::zeros(&[num_points, dim, 1]);

        // Use the topology method from the GaugeField to construct field strength from E/B vectors
        let field_strength =
            GaugeFieldOps::<S>::field_strength_from_eb_vectors(&e_vec, &b_vec, num_points);

        GaugeField::new(base, metric, connection, field_strength)
            .map_err(|e| PhysicsError::TopologyError(e.to_string()))
    }

    fn plane_wave(amplitude: S, polarization: usize) -> Result<Self, PhysicsError> {
        let amp_f64: f64 = amplitude.into();
        if !amp_f64.is_finite() {
            return Err(PhysicsError::NumericalInstability(
                "Amplitude must be finite".into(),
            ));
        }

        let zero = S::zero();
        match polarization {
            0 => Self::from_components(amplitude, zero, zero, zero, amplitude, zero),
            1 => Self::from_components(zero, amplitude, zero, zero, zero, amplitude),
            _ => Err(PhysicsError::DimensionMismatch(
                "Polarization must be 0 or 1".into(),
            )),
        }
    }

    fn electric_field(&self) -> Result<CausalMultiVector<S>, PhysicsError> {
        let f_tensor = self.field_strength();
        let data = row_major(f_tensor);

        let e_vec: Vec<S> = if data.len() >= 16 {
            let ex = data[1];
            let ey = data[2];
            let ez = data[3];
            require_finite(&[ex, ey, ez], "Non-finite electric field")?;

            let mut v: Vec<S> = vec![S::zero(); 16];
            v[2] = ex;
            v[3] = ey;
            v[4] = ez;
            v
        } else {
            vec![S::zero(); 16]
        };

        CausalMultiVector::new(e_vec, self.metric())
            .map_err(|e| PhysicsError::DimensionMismatch(e.to_string()))
    }

    fn magnetic_field(&self) -> Result<CausalMultiVector<S>, PhysicsError> {
        let f_tensor = self.field_strength();
        let data = row_major(f_tensor);

        let b_vec: Vec<S> = if data.len() >= 16 {
            // F_ij = -epsilon_ijk B_k
            let bx = S::zero() - data[11];
            let by = data[7];
            let bz = S::zero() - data[6];
            require_finite(&[bx, by, bz], "Non-finite magnetic field")?;

            let mut v: Vec<S> = vec![S::zero(); 16];
            v[2] = bx;
            v[3] = by;
            v[4] = bz;
            v
        } else {
            vec![S::zero(); 16]
        };

        CausalMultiVector::new(b_vec, self.metric())
            .map_err(|e| PhysicsError::DimensionMismatch(e.to_string()))
    }

    fn energy_density(&self) -> Result<S, PhysicsError> {
        let e = self.electric_field()?;
        let b = self.magnetic_field()?;

        // u = (E² + B²) / 2
        let e_sq = squared_magnitude_3d(&e);
        let b_sq = squared_magnitude_3d(&b);

        let half: S = lift::<S>(0.5);
        finite(half * (e_sq + b_sq), "Non-finite energy density")
    }

    fn lagrangian_density(&self) -> Result<S, PhysicsError> {
        let e = self.electric_field()?;
        let b = self.magnetic_field()?;

        // L = (E² - B²) / 2
        let e_sq = squared_magnitude_3d(&e);
        let b_sq = squared_magnitude_3d(&b);

        let half: S = lift::<S>(0.5);
        finite(half * (e_sq - b_sq), "Non-finite Lagrangian density")
    }

    fn poynting_vector(&self) -> Result<CausalMultiVector<S>, PhysicsError> {
        let e = self.electric_field()?;
        let b = self.magnetic_field()?;

        // S = E × B (cross product)
        cross_product_3d(&e, &b)
    }

    fn lorentz_force(
        &self,
        current_density: &CausalMultiVector<S>,
    ) -> Result<CausalMultiVector<S>, PhysicsError> {
        let b = self.magnetic_field()?;
        if current_density.metric() != b.metric() {
            return Err(PhysicsError::DimensionMismatch(format!(
                "Current density metric {:?} != field metric {:?}",
                current_density.metric(),
                b.metric()
            )));
        }
        require_finite(
            &spatial_components(current_density)?,
            "Non-finite current density",
        )?;
        cross_product_3d(current_density, &b)
    }

    fn field_invariant(&self) -> Result<S, PhysicsError> {
        let e = self.electric_field()?;
        let b = self.magnetic_field()?;

        let e_sq = squared_magnitude_3d(&e);
        let b_sq = squared_magnitude_3d(&b);

        // F_uv F^uv = 2(B² - E²)
        let two: S = lift::<S>(2.0);
        finite(two * (b_sq - e_sq), "Non-finite field invariant")
    }

    fn dual_invariant(&self) -> Result<S, PhysicsError> {
        let e = self.electric_field()?;
        let b = self.magnetic_field()?;

        let e_dot_b = dot_product_3d(&e, &b);
        let four: S = lift::<S>(4.0);
        finite(-four * e_dot_b, "Non-finite dual invariant")
    }

    fn is_radiation_field(&self) -> Result<bool, PhysicsError> {
        let e = self.electric_field()?;
        let b = self.magnetic_field()?;

        let e_dot_b = dot_product_3d(&e, &b);
        let scale = magnitude_3d(&e) * magnitude_3d(&b);
        is_negligible(e_dot_b, scale)
    }

    fn is_null_field(&self) -> Result<bool, PhysicsError> {
        let e = self.electric_field()?;
        let b = self.magnetic_field()?;

        let e_sq = squared_magnitude_3d(&e);
        let b_sq = squared_magnitude_3d(&b);

        is_negligible(e_sq - b_sq, e_sq + b_sq)
    }

    fn momentum_density(&self) -> Result<CausalMultiVector<S>, PhysicsError> {
        self.poynting_vector()
    }

    fn intensity(&self) -> Result<S, PhysicsError> {
        let s = self.poynting_vector()?;
        finite(magnitude_3d(&s), "Non-finite intensity")
    }

    fn computed_field_strength(&self) -> Result<CausalTensor<S>, PhysicsError> {
        // Return the stored field strength tensor
        Ok(self.field_strength().clone())
    }
}

// =============================================================================
// Helper functions for 3D vector operations
// =============================================================================

/// The x, y and z components of a field vector, which this module stores at data indices 2, 3 and 4.
///
/// # Errors
/// [`PhysicsError::DimensionMismatch`] if the multivector is too short to hold them.
fn spatial_components<S: RealField>(mv: &CausalMultiVector<S>) -> Result<[S; 3], PhysicsError> {
    require_spatial_components(mv, "Field vector")?;
    Ok([2, 3, 4].map(|i| mv.data()[i]))
}

/// Returns `value` if it is finite.
fn finite<S: RealField>(value: S, message: &str) -> Result<S, PhysicsError> {
    require_finite(&[value], message)?;
    Ok(value)
}

/// Whether `value` vanishes relative to `scale`: `|value| ≤ τ·scale` with `τ = 1e-10`, or 16 units
/// of rounding where the scalar type is coarser than that.
fn is_negligible<S: RealField + FromPrimitive>(value: S, scale: S) -> Result<bool, PhysicsError> {
    if !(value.is_finite() && scale.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Lorentz invariant is not finite".into(),
        ));
    }
    let rounding = lift::<S>(16.0) * S::epsilon();
    let floor = lift::<S>(1e-10);
    let tolerance = if rounding > floor { rounding } else { floor };
    Ok(value.abs() <= tolerance * scale)
}

/// Computes the squared magnitude of a 3D vector (indices 2, 3, 4)
fn squared_magnitude_3d<S>(mv: &CausalMultiVector<S>) -> S
where
    S: RealField + Clone + FromPrimitive + Default,
{
    let data = mv.data();
    let x = data.get(2).cloned().unwrap_or_else(S::zero);
    let y = data.get(3).cloned().unwrap_or_else(S::zero);
    let z = data.get(4).cloned().unwrap_or_else(S::zero);

    x * x + y * y + z * z
}

/// Computes the magnitude of a 3D vector
fn magnitude_3d<S>(mv: &CausalMultiVector<S>) -> S
where
    S: RealField + Clone + FromPrimitive + Default,
{
    squared_magnitude_3d(mv).sqrt()
}

/// Computes the dot product of two 3D vectors
/// **Kept** (unified-math-next task 6.10). This looks like a duplicate of
/// `deep_causality_linear`'s inner product, and it is not: the operands are
/// `CausalMultiVector`s, so this is geometric algebra rather than matrix algebra. Its home, if it
/// ever moves, is `deep_causality_multivector` — which sits *above* `linear`, so moving it down
/// would invert the dependency.
fn dot_product_3d<S>(a: &CausalMultiVector<S>, b: &CausalMultiVector<S>) -> S
where
    S: RealField + Clone + FromPrimitive + Default,
{
    let a_data = a.data();
    let b_data = b.data();

    let ax = a_data.get(2).cloned().unwrap_or_else(S::zero);
    let ay = a_data.get(3).cloned().unwrap_or_else(S::zero);
    let az = a_data.get(4).cloned().unwrap_or_else(S::zero);

    let bx = b_data.get(2).cloned().unwrap_or_else(S::zero);
    let by = b_data.get(3).cloned().unwrap_or_else(S::zero);
    let bz = b_data.get(4).cloned().unwrap_or_else(S::zero);

    ax * bx + ay * by + az * bz
}

/// Computes the cross product of two 3D vectors
/// **Kept**, for the reason given on [`dot_product_3d`]: the operands are multivectors, and the
/// cross product is the Hodge dual of their wedge rather than a matrix operation.
fn cross_product_3d<S>(
    a: &CausalMultiVector<S>,
    b: &CausalMultiVector<S>,
) -> Result<CausalMultiVector<S>, PhysicsError>
where
    S: RealField + Clone + FromPrimitive + Default,
{
    let a_data = a.data();
    let b_data = b.data();

    let ax = a_data.get(2).cloned().unwrap_or_else(S::zero);
    let ay = a_data.get(3).cloned().unwrap_or_else(S::zero);
    let az = a_data.get(4).cloned().unwrap_or_else(S::zero);

    let bx = b_data.get(2).cloned().unwrap_or_else(S::zero);
    let by = b_data.get(3).cloned().unwrap_or_else(S::zero);
    let bz = b_data.get(4).cloned().unwrap_or_else(S::zero);

    // c = a × b
    let cx = ay * bz - az * by;
    let cy = az * bx - ax * bz;
    let cz = ax * by - ay * bx;

    require_finite(&[cx, cy, cz], "Non-finite cross product of field vectors")?;

    let mut result: Vec<S> = vec![S::zero(); 16];
    result[2] = cx;
    result[3] = cy;
    result[4] = cz;

    CausalMultiVector::new(result, a.metric())
        .map_err(|e| PhysicsError::DimensionMismatch(e.to_string()))
}
