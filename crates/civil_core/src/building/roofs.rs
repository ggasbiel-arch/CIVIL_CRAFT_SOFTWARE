//! Planos igualmente inclinados a partir dos beirais, com espessura vertical.
//! Cada água ocupa a região em que seu beiral é o mais próximo.
use super::*;

const EPS: f64 = 1e-8;
pub(super) struct Planes {
    bounds: [Point; 4],
    edges: &'static [usize],
    base: f64,
    pitch: f64,
}
impl Planes {
    pub(super) fn new(bounds: [Point; 4], layout: Layout, base: f64, pitch: f64) -> Self {
        let edges: &[usize] = match layout {
            Layout::GableX => &[0, 2],
            Layout::GableY => &[1, 3],
            Layout::Hip => &[0, 1, 2, 3],
            _ => unreachable!("forma já validada"),
        };
        Self {
            bounds,
            edges,
            base,
            pitch,
        }
    }
    fn distances(&self, [x, y]: Point) -> [f64; 4] {
        [
            y - self.bounds[0][1],
            self.bounds[2][0] - x,
            self.bounds[2][1] - y,
            x - self.bounds[0][0],
        ]
    }
    pub(super) fn height(&self, p: Point) -> f64 {
        let d = self.distances(p);
        self.base
            + self.pitch
                * self
                    .edges
                    .iter()
                    .map(|&i| d[i])
                    .fold(f64::INFINITY, f64::min)
    }
    // A distância à divisa diminui no máximo 2t ao ampliar a moldura
    // em t nos dois eixos. Limite o ressalto à água do recorte.
    pub(super) fn clearance(&self, opening: [Point; 4]) -> Result<f64, String> {
        let mut gap = f64::NEG_INFINITY;
        for &i in self.edges {
            let mut room = f64::INFINITY;
            for p in opening {
                let d = self.distances(p);
                for &j in self.edges {
                    if i != j {
                        room = room.min(d[j] - d[i]);
                    }
                }
            }
            gap = gap.max(room);
        }
        let minimum = if self.edges.len() == 2 { 2. * MIN } else { MIN };
        if gap + 1e-10 < minimum {
            return Err(
                "Mova a claraboia para dentro de uma única água, longe da cumeeira e dos espigões."
                    .into(),
            );
        }
        Ok(gap * 0.5)
    }
    fn panel(&self, ring: [Point; 4], i: usize) -> Vec<Point> {
        let mut poly = ring.to_vec();
        for &j in self.edges {
            if j == i {
                continue;
            }
            let mut clipped = Vec::new();
            let gap = |p| {
                let d = self.distances(p);
                d[j] - d[i]
            };
            for (a, b) in pairs(&poly) {
                let (u, v) = (gap(a), gap(b));
                if u >= -EPS {
                    clipped.push(a)
                }
                if (u > EPS && v < -EPS) || (u < -EPS && v > EPS) {
                    let t = u / (u - v);
                    clipped.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
                }
            }
            if clipped.len() < 3 {
                return Vec::new();
            }
            poly = clipped;
        }
        poly
    }
    fn crease(&self, i: usize, a: Point, b: Point) -> Option<usize> {
        let (d, e) = (self.distances(a), self.distances(b));
        self.edges
            .iter()
            .copied()
            .find(|&j| j != i && (d[i] - d[j]).abs() <= EPS && (e[i] - e[j]).abs() <= EPS)
    }
    fn skin(&self, s: &mut Shape, poly: &[Point], i: usize, thickness: f64) {
        let n = poly.len();
        if n < 3 {
            return;
        }
        // Cada trapézio tem no máximo duas diagonais auxiliares. Mantenha
        // as arestas do contorno, do vão e dos encontros entre as águas.
        let mut joins = [usize::MAX; 2];
        let mut next = 0;
        for (k, (a, b)) in pairs(poly).enumerate() {
            if (a[0] - b[0]).abs() > EPS
                && (a[1] - b[1]).abs() > EPS
                && self.crease(i, a, b).is_none()
                && next < 2
            {
                joins[next] = k;
                next += 1;
            }
        }
        if next != 0 {
            if next == 1 {
                joins[1] = joins[0]
            }
            s.seams.insert(s.faces.len(), joins);
            s.seams
                .insert(s.faces.len() + 1, joins.map(|k| (2 * n - 2 - k) % n));
        }
        s.faces
            .push(poly.iter().map(|&p| at(p, self.height(p))).collect());
        s.faces.push(
            poly.iter()
                .rev()
                .map(|&p| at(p, self.height(p) - thickness))
                .collect(),
        );
    }
    pub(super) fn build(&self, s: &mut Shape, opening: Option<[Point; 4]>, thickness: f64) {
        for &i in self.edges {
            let panel = self.panel(self.bounds, i);
            for (a, b) in pairs(&panel) {
                if let Some(j) = self.crease(i, a, b) {
                    if i < j {
                        s.lines.push([a, b]);
                    }
                } else {
                    let (h, k) = (self.height(a), self.height(b));
                    s.faces.push(vec![
                        at(a, h - thickness),
                        at(b, k - thickness),
                        at(b, k),
                        at(a, h),
                    ]);
                }
            }
            if let Some(hole) = opening {
                // Os trapézios têm os mesmos vértices nas duas águas de
                // cada encontro. Assim o recorte não abre fendas na malha.
                for k in 0..4 {
                    let j = (k + 1) % 4;
                    let region = [self.bounds[k], self.bounds[j], hole[j], hole[k]];
                    self.skin(s, &self.panel(region, i), i, thickness);
                }
            } else {
                self.skin(s, &panel, i, thickness);
            }
        }
    }
}
