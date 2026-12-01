//! Vertical extrusions of strictly convex, implicitly closed XY rings. SI metres.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const TOLERANCE_M: f64 = 1e-7;
const LIMIT_M: f64 = 1e7;
pub type Point2 = [f64; 2];
pub type Point3 = [f64; 3];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Extrusion {
    pub id: String,
    pub level_id: String,
    pub profile: Vec<Point2>,
    pub height_m: f64,
    pub translation_m: Point3,
    #[serde(default)]
    pub properties: BTreeMap<String, serde_json::Value>,
}

/// Vertex indices 0..n are the bottom ring, n..2n the top; face loops point outward.
pub struct SolidMesh {
    pub vertices: Vec<Point3>,
    pub faces: Vec<Vec<usize>>,
}

fn in_range(value: f64) -> bool {
    value.abs() <= LIMIT_M
}

fn side(a: Point2, b: Point2, p: Point2) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

impl Extrusion {
    pub fn outline(&self) -> Vec<Point2> {
        self.profile
            .iter()
            .map(|p| [p[0] + self.translation_m[0], p[1] + self.translation_m[1]])
            .collect()
    }
    pub fn limits(&self, level_z: f64) -> (f64, f64) {
        let bottom = level_z + self.translation_m[2];
        (bottom, bottom + self.height_m)
    }
    pub fn validate(&self, level_z: f64) -> Result<(), String> {
        let n = self.profile.len();
        if self.id.trim().is_empty() || !(3..=128).contains(&n) {
            return Err("Informe um ID e um perfil com 3 a 128 vértices.".into());
        }
        let (bottom, top) = self.limits(level_z);
        if !in_range(self.height_m)
            || self.height_m <= TOLERANCE_M
            || !self.translation_m.into_iter().all(in_range)
            || !in_range(bottom)
            || !in_range(top)
            || !self.profile.iter().flatten().copied().all(in_range)
            || !self.outline().iter().flatten().copied().all(in_range)
        {
            return Err("Altura ou coordenadas fora dos limites do kernel.".into());
        }
        let winding = side(self.profile[0], self.profile[1], self.profile[2]).signum();
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = (self.profile[i], self.profile[j]);
            let length = (b[0] - a[0]).hypot(b[1] - a[1]);
            // Every nonincident vertex must be strictly inside this edge's half-plane.
            if length <= TOLERANCE_M
                || self.profile.iter().enumerate().any(|(k, &p)| {
                    k != i && k != j && winding * side(a, b, p) <= TOLERANCE_M * length
                })
            {
                return Err("Use um contorno convexo em ordem, sem cruzamentos, repetições ou pontos colineares.".into());
            }
        }
        Ok(())
    }
    /// Called for validated project elements. Geometry is always derived from parameters.
    pub fn mesh(&self, level_z: f64) -> SolidMesh {
        let outline = self.outline();
        let n = outline.len();
        let (lo, hi) = self.limits(level_z);
        let vertices = [lo, hi]
            .into_iter()
            .flat_map(|z| outline.iter().map(move |&[x, y]| [x, y, z]))
            .collect();
        let mut ring: Vec<usize> = (0..n).collect();
        if n >= 3 && side(self.profile[0], self.profile[1], self.profile[2]) < 0.0 {
            ring.reverse();
        }
        let mut faces = vec![
            ring.iter().rev().copied().collect(),
            ring.iter().map(|i| i + n).collect(),
        ];
        for i in 0..n {
            let a = ring[i];
            let b = ring[(i + 1) % n];
            faces.push(vec![a, b, b + n, a + n]);
        }
        SolidMesh { vertices, faces }
    }
}
