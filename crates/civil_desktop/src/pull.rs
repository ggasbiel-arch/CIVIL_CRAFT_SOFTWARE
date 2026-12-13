use super::*;
use civil_core::geometry::{Extrusion, PrismFace, TOLERANCE_M};

#[derive(Default)]
pub(super) struct PullTool {
    pub draft: Option<Extrusion>,
    pub motion: Option<Motion>,
}

pub(super) struct Motion {
    pub source: Extrusion,
    pub sketch: Option<civil_core::sketch::Sketch>,
    pub face: PrismFace,
    level_z: f64,
    anchor: [f64; 3],
    normal: [f64; 3],
    pub typed: String,
    pub distance: f64,
}

impl Motion {
    pub fn start(
        source: &Extrusion,
        face: PrismFace,
        level_z: f64,
        anchor: [f64; 3],
    ) -> Result<Self, String> {
        Ok(Self {
            normal: face.outward(source)?,
            sketch: None,
            source: source.clone(),
            face,
            level_z,
            anchor,
            typed: String::new(),
            distance: 0.,
        })
    }

    pub fn start_face(
        s: &civil_core::sketch::Sketch,
        face: PrismFace,
        z: f64,
        anchor: [f64; 3],
    ) -> Result<Self, String> {
        let source = Extrusion {
            id: s.id.clone(),
            profile: s.points.clone(),
            level_id: s.level_id.clone(),
            translation_m: [0.; 3],
            height_m: s.depth.abs(),
            properties: Default::default(),
        };
        let mut m = Self::start(&source, PrismFace::Top, z, anchor)?;
        let axis = match s.plane {
            civil_core::sketch::Plane::XY => 2,
            civil_core::sketch::Plane::XZ => 1,
            civil_core::sketch::Plane::YZ => 0,
        };
        m.normal = [0.; 3];
        m.normal[axis] =
            if s.depth < 0. { -1. } else { 1. } * if face == PrismFace::Base { -1. } else { 1. };
        m.face = face;
        m.sketch = Some(s.clone());
        Ok(m)
    }
    pub fn moved_face(
        &self,
        s: &civil_core::sketch::Sketch,
    ) -> Result<civil_core::sketch::Sketch, String> {
        let mut next = s.clone();
        let d = self.measure()?;
        if d.abs() <= TOLERANCE_M {
            return Err("Mova a face ou informe uma distância.".into());
        }
        let delta = if s.depth < 0. { -d } else { d };
        next.depth += delta;
        if s.depth != 0. && next.depth * s.depth <= 0. {
            return Err("A face atingiu a base.".into());
        }
        if self.face == PrismFace::Base {
            next.offset -= delta;
        }
        next.validate()?;
        Ok(next)
    }
    pub fn read_pointer(&mut self, camera: &Camera, rect: Rect, pos: Pos2) {
        let (w, h) = (f64::from(rect.width()), f64::from(rect.height()));
        let Some(origin) = camera.project(self.anchor, w, h) else {
            return;
        };
        let (eye, forward, right, up) = camera.axes();
        let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
        let depth = dot(std::array::from_fn(|i| self.anchor[i] - eye[i]), forward);
        let ortho = camera.projection == ProjectionMode::Orthographic;
        let scale = if ortho {
            h / camera.ortho_height_m
        } else {
            h / (2. * (camera.fov_y_deg.to_radians() / 2.).tan() * depth)
        };
        let k = if ortho {
            0.
        } else {
            dot(self.normal, forward) / depth
        };
        // Screen displacement along the projected normal is tangent*d/(1+k*d).
        let tangent = [
            scale * dot(self.normal, right) - (origin[0] - w / 2.) * k,
            -scale * dot(self.normal, up) - (origin[1] - h / 2.) * k,
        ];
        let delta = [
            f64::from(pos.x - rect.left()) - origin[0],
            f64::from(pos.y - rect.top()) - origin[1],
        ];
        if tangent[0].hypot(tangent[1]) < 0.06 * scale {
            self.distance = -delta[1] / scale;
        } else {
            let t = (delta[0] * tangent[0] + delta[1] * tangent[1])
                / tangent[0].mul_add(tangent[0], tangent[1] * tangent[1]);
            if 1. - t * k > 1e-6 {
                self.distance = t / (1. - t * k);
            }
        }
    }
    pub fn measure(&self) -> Result<f64, String> {
        if self.typed.is_empty() {
            return Ok(self.distance);
        }
        self.typed
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| "Informe a distância em metros.".into())
    }
    pub fn candidate(&self) -> Result<Extrusion, String> {
        let d = self.measure()?;
        if d.abs() <= TOLERANCE_M {
            return Err("Mova a face ou digite uma distância.".into());
        }
        if self.source.height_m == 0. {
            let mut solid = self.source.clone();
            solid.height_m = d.abs();
            solid.translation_m[2] += d.min(0.);
            solid.validate(self.level_z)?;
            Ok(solid)
        } else {
            self.face.displaced(&self.source, d, self.level_z)
        }
    }
}

/// Rebuild the actual picked world point from its interpolated camera-space depth.
pub(super) fn unproject(camera: &Camera, rect: Rect, pos: Pos2, depth: f64) -> [f64; 3] {
    let (eye, fwd, right, up) = camera.axes();
    let scale = if camera.projection == ProjectionMode::Orthographic {
        camera.ortho_height_m
    } else {
        2. * depth * (camera.fov_y_deg.to_radians() / 2.).tan()
    } / f64::from(rect.height());
    let x = f64::from(pos.x - rect.center().x) * scale;
    let y = f64::from(rect.center().y - pos.y) * scale;
    std::array::from_fn(|i| eye[i] + fwd[i] * depth + right[i] * x + up[i] * y)
}

impl StudioApp {
    pub(super) fn activate_pull(&mut self) {
        match self
            .rectangle
            .as_ref()
            .map(|t| t.pull_draft(&self.project))
            .transpose()
        {
            Ok(draft) => self.start_pull(draft),
            Err(msg) => self.status = msg,
        }
    }
    pub(super) fn start_pull(&mut self, draft: Option<Extrusion>) {
        let view = self
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.kind == ViewpointKind::ThreeD)
            .map(|v| v.id.clone())
            .unwrap_or_else(|| {
                self.project.workspace.new_viewpoint(
                    "Modelo 3D".into(),
                    ViewpointKind::ThreeD,
                    None,
                )
            });
        if self.active_viewpoint != view || self.preview_sheet {
            self.activate_viewpoint(&view);
        }
        if let Some(s) = &draft {
            let mut lo = s.profile[0];
            let mut hi = lo;
            for p in &s.profile {
                for j in 0..2 {
                    lo[j] = lo[j].min(p[j]);
                    hi[j] = hi[j].max(p[j]);
                }
            }
            let cam = &mut self.project.workspace.camera;
            cam.target = [
                (lo[0] + hi[0]) / 2.,
                (lo[1] + hi[1]) / 2.,
                self.project
                    .levels
                    .iter()
                    .find(|l| l.id == s.level_id)
                    .map_or(0., |l| l.elevation_m),
            ];
            let size = (hi[0] - lo[0]).hypot(hi[1] - lo[1]).max(0.25);
            cam.ortho_height_m = size * 1.6;
            cam.distance_m = size / (cam.fov_y_deg.to_radians() / 2.).sin();
            if cam.projection == ProjectionMode::TwoPoint || cam.pitch_deg.abs() < 10. {
                cam.projection = ProjectionMode::Perspective;
                cam.pitch_deg = -30.;
            }
        }
        self.author = None;
        self.rectangle = None;
        self.cad.open = false;
        self.orbit_tool = false;
        self.drag_start = None;
        self.drag_end = None;
        self.cad.pull = Some(PullTool {
            draft,
            motion: None,
        });
        self.status = "Empurrar/Puxar · clique em uma face.".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cad::tests::{button, click, frame};
    use egui::{Event, Key, Modifiers};

    fn key(k: Key, pressed: bool) -> Event {
        Event::Key {
            key: k,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }
    #[test]
    fn draw_pull_cancel_commit_and_resize_through_viewport() {
        let ctx = egui::Context::default();
        let mut app = StudioApp::default();
        button(&ctx, &mut app, "Ferramentas");
        button(&ctx, &mut app, "Retângulo com medidas");
        click(&ctx, &mut app, Pos2::new(420., 485.));
        click(&ctx, &mut app, Pos2::new(620., 335.));
        frame(&ctx, &mut app, vec![key(Key::P, true)]);
        frame(&ctx, &mut app, vec![key(Key::P, false)]);
        assert!(app.cad.pull.as_ref().unwrap().draft.is_some());
        let center = |ctx: &egui::Context, app: &mut StudioApp| {
            let output = frame(ctx, app, vec![Event::PointerMoved(Pos2::ZERO)]);
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Path(p)
                        if p.closed && p.fill == Color32::from_rgb(150, 180, 185) =>
                    {
                        Some(
                            (p.points.iter().fold(Vec2::ZERO, |v, p| v + p.to_vec2())
                                / p.points.len() as f32)
                                .to_pos2(),
                        )
                    }
                    _ => None,
                })
                .unwrap()
        };
        let face = center(&ctx, &mut app);
        click(&ctx, &mut app, face);
        frame(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(face - egui::vec2(0., 45.))],
        );
        assert!(
            app.cad
                .pull
                .as_ref()
                .unwrap()
                .motion
                .as_ref()
                .unwrap()
                .distance
                > 0.
        );
        assert!(app.project.elements.is_empty());
        frame(&ctx, &mut app, vec![key(Key::Escape, true)]);
        frame(&ctx, &mut app, vec![key(Key::Escape, false)]);
        assert!(app.cad.pull.as_ref().unwrap().motion.is_none());
        click(&ctx, &mut app, face);
        frame(
            &ctx,
            &mut app,
            vec![Event::Text("2,80".into()), key(Key::Enter, true)],
        );
        frame(&ctx, &mut app, vec![key(Key::Enter, false)]);
        assert_eq!(app.cad.solid(&app.project).unwrap().height_m, 2.8);
        let top = center(&ctx, &mut app);
        click(&ctx, &mut app, top);
        frame(&ctx, &mut app, vec![Event::Text("-1,25".into())]);
        click(&ctx, &mut app, top);
        assert!((app.cad.solid(&app.project).unwrap().height_m - 1.55).abs() < 1e-9);
        button(&ctx, &mut app, "Desfazer");
        assert_eq!(app.cad.solid(&app.project).unwrap().height_m, 2.8);
        button(&ctx, &mut app, "Refazer");
        assert!((app.cad.solid(&app.project).unwrap().height_m - 1.55).abs() < 1e-9);
    }
}
