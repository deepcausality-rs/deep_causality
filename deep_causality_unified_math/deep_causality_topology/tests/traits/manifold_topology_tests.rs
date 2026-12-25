/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `ManifoldTopology::is_manifold`, the conjunction of the three criteria.

use deep_causality_topology::{
    BaseTopology, ManifoldTopology, Simplex, SimplicialTopology, TopologyError,
};

/// A structure whose three criteria are chosen by the test.
struct Criteria {
    oriented: bool,
    link_condition: bool,
    boundary: bool,
}

impl BaseTopology for Criteria {
    fn dimension(&self) -> usize {
        0
    }

    fn len(&self) -> usize {
        0
    }

    fn num_elements_at_grade(&self, _grade: usize) -> Option<usize> {
        None
    }
}

impl SimplicialTopology for Criteria {
    fn max_simplex_dimension(&self) -> usize {
        0
    }

    fn num_simplices_at_grade(&self, _grade: usize) -> Result<usize, TopologyError> {
        Ok(0)
    }

    fn get_simplex(&self, _grade: usize, _index: usize) -> Result<&Simplex, TopologyError> {
        Err(TopologyError::SimplexNotFound())
    }

    fn contains_simplex(&self, _simplex: &Simplex) -> bool {
        false
    }
}

impl ManifoldTopology for Criteria {
    fn is_oriented(&self) -> bool {
        self.oriented
    }

    fn satisfies_link_condition(&self) -> bool {
        self.link_condition
    }

    fn has_boundary(&self) -> bool {
        self.boundary
    }
}

#[test]
fn only_an_oriented_closed_structure_with_good_links_is_a_manifold() {
    for oriented in [false, true] {
        for link_condition in [false, true] {
            for boundary in [false, true] {
                let accepted = Criteria {
                    oriented,
                    link_condition,
                    boundary,
                }
                .is_manifold();
                let expected = matches!((oriented, link_condition, boundary), (true, true, false));
                assert_eq!(
                    accepted, expected,
                    "oriented {oriented}, links {link_condition}, boundary {boundary}"
                );
            }
        }
    }
}
