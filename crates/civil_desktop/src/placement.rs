use super::*;
use crate::toolbox::Action;
use civil_core::{
    building::BuildingTool as B,
    drafting::DraftTool as D,
    joinery::Fitting,
    kit::{Input, Part, Shape, Tool},
};

fn nearest_wall(app: &StudioApp, at: Point, tol: f64) -> Result<&Wall, String> {
    app.project
        .elements
        .iter()
        .filter_map(|e| match e {
            Element::Wall(w) if w.level_id == app.active_level => Some((w, w.fitting_distance(at))),
            _ => None,
        })
        .filter(|(_, d)| *d <= tol)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(w, _)| w)
        .ok_or_else(|| "Clique sobre uma parede reta ou curva neste pavimento.".into())
}
pub(super) fn changes(
    app: &StudioApp,
    action: Action,
    at: Point,
    tol: f64,
) -> Result<Vec<Element>, String> {
    let pr = &app.project;
    if matches!(action, Action::FloorVoid | Action::Skylight) {
        let tool = if action == Action::FloorVoid {
            B::Slab
        } else {
            B::Roof
        };
        let mut p = pr
            .elements
            .iter()
            .rev()
            .find_map(|e| match e {
                Element::Part(p)
                    if p.level_id == app.active_level
                        && p.tool == Tool::Building(tool)
                        && (0..2)
                            .all(|i| (p.points[0][i] - at[i]) * (p.points[1][i] - at[i]) <= 0.) =>
                {
                    Some(p.clone())
                }
                _ => None,
            })
            .ok_or_else(|| {
                format!(
                    "Clique dentro de uma {} do pavimento.",
                    tool.name().to_lowercase()
                )
            })?;
        let k = tool.opening_fields().ok_or("Elemento sem abertura.")?;
        if p.values[k] > 0. {
            return Err("Já existe uma abertura. Use Editar elemento para movê-la ou alterar suas dimensões.".into());
        }
        for i in 0..2 {
            let a = p.points[0][i];
            let b = p.points[1][i];
            let available = 2. * (a - at[i]).abs().min((b - at[i]).abs()) - 0.04;
            if available < 0.2 {
                return Err("Posicione a abertura mais longe da borda.".into());
            }
            p.values[k + i] = available.min(if i == 0 { 1. } else { 1.2 });
            p.values[k + 2 + i] = at[i] - (a + b) / 2.;
        }
        p.shape(pr.level_elevation(&p.level_id))?;
        return Ok(vec![Element::Part(p)]);
    }
    let mut w = nearest_wall(app, at, tol)?.clone();
    match action {
        Action::Fitting(f) => w.insert_fitting(f, at, pr.wall_height(&w)?)?,
        Action::Cap => w.cap_end(at)?,
        Action::Corner => {
            if w.circle().is_some() || w.end_thickness.is_some() {
                return Err("A janela de canto exige duas paredes retas.".into());
            }
            let end = if sketch::distance(w.start, at) < sketch::distance(w.end, at) {
                w.start
            } else {
                w.end
            };
            let v = [w.end[0] - w.start[0], w.end[1] - w.start[1]];
            let mut other = pr
                .elements
                .iter()
                .find_map(|e| {
                    let Element::Wall(b) = e else { return None };
                    let cross = v[0] * (b.end[1] - b.start[1]) - v[1] * (b.end[0] - b.start[0]);
                    (b.level_id == w.level_id
                        && b.id != w.id
                        && b.circle().is_none()
                        && b.end_thickness.is_none()
                        && b.polygon.is_empty()
                        && (b.base_offset_m - w.base_offset_m).abs() < 1e-6
                        && cross.abs() > 1e-5 * b.length_m() * w.length_m()
                        && (sketch::distance(b.start, end) < 1e-5
                            || sketch::distance(b.end, end) < 1e-5))
                        .then(|| b.clone())
                })
                .ok_or(
                    "Escolha uma junção de paredes retas com as pontas unidas e a mesma base.",
                )?;
            w.insert_fitting(Fitting::Window, end, pr.wall_height(&w)?)?;
            other.insert_fitting(Fitting::Window, end, pr.wall_height(&other)?)?;
            return Ok(vec![Element::Wall(w), Element::Wall(other)]);
        }
        _ => return Err("Escolha um elemento de apoio.".into()),
    }
    Ok(vec![Element::Wall(w)])
}
fn box_ids(app: &StudioApp, a: Point, b: Point) -> Vec<String> {
    let Some(v) = app
        .project
        .workspace
        .viewpoints
        .iter()
        .find(|v| v.id == app.active_viewpoint)
    else {
        return vec![];
    };
    let drawing = documentation::render_viewpoint(&app.project, v);
    let mut bounds = std::collections::BTreeMap::new();
    let mut include = |id: String, p: Point| {
        let (lo, hi) = bounds.entry(id).or_insert((p, p));
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    };
    for l in drawing.lines {
        include(l.element_id.clone(), l.start);
        include(l.element_id, l.end);
    }
    for (at, _, id) in drawing.labels {
        include(id, at);
    }
    select_projected(
        a,
        b,
        bounds
            .iter()
            .map(|(id, (lo, hi))| (id.as_str(), ScreenBounds::from_points(*lo, *hi))),
    )
}
impl Author {
    pub(crate) fn set_template(&mut self, p: Option<Part>) {
        self.prototype = p;
        self.plane = Plane::XY;
        self.offset = 0.;
        self.selection = None;
        self.group.clear();
        self.clear_points();
    }
    pub(super) fn place(&mut self, app: &mut StudioApp, a: Action, p: Point) -> Result<(), String> {
        if a.host() {
            let list = changes(app, a, p, 7. / self.camera.scale)?;
            let id = list[0].id().to_owned();
            app.cad.history.change_group(
                &mut app.project,
                list.into_iter()
                    .map(|e| (e.id().to_owned(), Some(e)))
                    .collect(),
            )?;
            self.selection = Some(id);
            app.status = format!("{} · Ajuste as medidas na edição do elemento.", a.name());
            return Ok(());
        }
        if a == Action::Marquee
            && let Some(&start) = self.points.first()
        {
            self.group = box_ids(app, start, p);
            self.clear_points();
            app.status = format!("Seleção de {} elementos.", self.group.len());
            return Ok(());
        }
        if self
            .points
            .last()
            .is_some_and(|q| sketch::distance(p, *q) < 1e-7)
        {
            return Err("Escolha um ponto diferente.".into());
        }
        let input = a.input();
        if input == Input::Polygon && self.points.len() >= 3 && self.points[0] == p {
            return self.finish(app);
        }
        let limit = match self.prototype.as_ref().map(|p| p.tool) {
            Some(Tool::Building(_)) if input == Input::Path => 64,
            Some(Tool::Building(_)) => 256,
            _ => 512,
        };
        if self.points.len() >= limit {
            return Err(format!("Limite de {limit} pontos. Conclua o traçado."));
        }
        self.points.push(p);
        if a == Action::Measure {
            app.status = measure(&self.points);
            return Ok(());
        }
        if !input.extendable()
            && self.points.len() == input.count()
            && let Err(e) = self.finish(app)
        {
            self.points.pop();
            return Err(e);
        }
        Ok(())
    }
    pub(super) fn finish(&mut self, app: &mut StudioApp) -> Result<(), String> {
        let mut p = self
            .prototype
            .clone()
            .ok_or("Escolha uma ferramenta de desenho.")?;
        p.points.clone_from(&self.points);
        p.level_id.clone_from(&self.level);
        let mut next = app.project.workspace.next_id;
        loop {
            p.id = format!("peca-{next}");
            next = next.checked_add(1).ok_or("IDs esgotados.")?;
            if !app.project.elements.iter().any(|e| e.id() == p.id) {
                break;
            }
        }
        let id = p.id.clone();
        let name = p.tool.name();
        app.cad
            .history
            .edit_element(&mut app.project, None, Some(Element::Part(p)))?;
        app.project.workspace.next_id = next;
        self.selection = Some(id);
        self.clear_points();
        app.status =
            format!("{name} · Use Editar elemento para personalizar ou Esc para selecionar.");
        Ok(())
    }
    pub(super) fn ghost(&self, app: &StudioApp, a: Action, at: Point) -> Result<Shape, String> {
        let z = app.project.level_elevation(&self.level);
        if a.host() {
            let mut result = Shape::default();
            for e in changes(app, a, at, 7. / self.camera.scale)? {
                let s = match e {
                    Element::Part(p) => p.shape(z)?,
                    Element::Wall(w) => {
                        let mut s = w.fitting_shape_at(z, app.project.wall_height(&w)?);
                        if let Some(o) = w.openings.last()
                            && a != Action::Cap
                        {
                            let corners = w.strip(0., w.thickness_m, o.start, o.start + o.width);
                            for i in 0..4 {
                                s.lines.push([corners[i], corners[(i + 1) % 4]])
                            }
                        }
                        s
                    }
                    _ => continue,
                };
                result.lines.extend(s.lines);
            }
            return Ok(result);
        }
        let mut p = self.prototype.clone().ok_or("Sem prévia.")?;
        p.points.clone_from(&self.points);
        if !(a.input() == Input::Polygon && p.points.first() == Some(&at)) {
            p.points.push(at);
        }
        p.shape(z)
    }
}
pub(super) fn measure(pts: &[Point]) -> String {
    let length = pts
        .windows(2)
        .map(|ab| sketch::distance(ab[0], ab[1]))
        .sum::<f64>();
    if pts.len() < 2 {
        return "Marque o segundo ponto para medir.".into();
    }
    let a = pts[pts.len() - 2];
    let b = pts[pts.len() - 1];
    let angle = (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees();
    let mut text = format!(
        "{:.2} m  ·  {angle:.1}°  ·  Total {length:.2} m",
        sketch::distance(a, b)
    );
    if pts.len() >= 3 {
        let twice = pts
            .iter()
            .zip(pts.iter().cycle().skip(1))
            .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
            .sum::<f64>();
        text.push_str(&format!("  ·  Área {:.2} m²", twice.abs() / 2.));
    }
    text
}
pub(super) fn is_view(p: &Part) -> bool {
    matches!(
        p.tool,
        Tool::Camera | Tool::Draft(D::Section | D::Facade | D::Interior | D::Detail | D::Worksheet)
    )
}
pub(super) fn open_marker(app: &mut StudioApp, p: &Part) -> Result<(), String> {
    let mut marker = p.viewpoint(app.project.level_elevation(&p.level_id))?;
    let ws = &mut app.project.workspace;
    let id = ws
        .viewpoints
        .iter()
        .find(|v| v.source.as_ref() == Some(&p.id))
        .map(|v| v.id.clone())
        .unwrap_or_else(|| {
            ws.new_viewpoint(marker.title.clone(), marker.kind, Some(p.level_id.clone()))
        });
    if let Some(v) = ws.viewpoints.iter_mut().find(|v| v.id == id) {
        marker.id.clone_from(&id);
        *v = marker;
    }
    app.plan_view = None;
    app.activate_viewpoint(&id);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cad::tests::{button, click, frame};
    use crate::toolbox::sample;

    fn place(app: &mut StudioApp, action: Action, pts: &[Point]) -> Result<(), String> {
        app.use_action(action)?;
        let mut a = app.author.take().unwrap();
        for &p in pts {
            a.add(app, p)?;
        }
        if action.input().extendable() && a.prototype.is_some() {
            a.finish(app)?;
        }
        app.author = Some(a);
        Ok(())
    }
    #[test]
    fn every_recipe_places_undoes_and_reloads() {
        let mut count = 0;
        for action in Action::all() {
            let Some(tool) = action.tool() else { continue };
            if tool == Tool::Figure {
                continue;
            }
            let mut app = StudioApp::default();
            app.new_project();
            let example = sample(tool);
            place(&mut app, action, &example.points)
                .unwrap_or_else(|e| panic!("{}: {e}", action.name()));
            let [Element::Part(p)] = app.project.elements.as_slice() else {
                panic!("{} não inserido", action.name())
            };
            assert_eq!(p.tool, tool);
            let plan = app
                .project
                .workspace
                .viewpoints
                .iter()
                .find(|v| v.id == app.active_viewpoint)
                .unwrap();
            let drawing = documentation::render_viewpoint(&app.project, plan);
            assert!(drawing.bounds().is_some(), "{}", action.name());
            if matches!(tool, Tool::Building(_)) {
                assert!(!documentation::model_wireframe(&app.project).is_empty());
            }
            let json = serde_json::to_string(&app.project).unwrap();
            let reopened: Project = serde_json::from_str(&json).unwrap();
            reopened.validate().unwrap();
            app.cad.history.undo(&mut app.project);
            assert!(app.project.elements.is_empty());
            app.cad.history.redo(&mut app.project);
            assert_eq!(app.project, reopened);
            count += 1;
        }
        assert_eq!(count, B::ALL.len() + D::ALL.len() + 1);
    }

    #[test]
    fn palette_stays_on_screen_across_many_frames() {
        for size in [
            egui::vec2(960., 600.),
            egui::vec2(1280., 760.),
            egui::vec2(1920., 1080.),
        ] {
            let ctx = egui::Context::default();
            studio::theme(&ctx);
            let mut app = StudioApp::default();
            app.new_project();
            app.toolbox.open = true;
            let rect = Rect::from_min_size(Pos2::ZERO, size);
            for iteration in 0..18 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(rect),
                        ..Default::default()
                    },
                    |ui| {
                        app.top_bar(ui);
                        app.navigator(ui);
                        app.toolbox_windows(&ctx);
                    },
                );
                output.textures_delta.clear();
                if iteration > 2 {
                    for label in [
                        "Fechar",
                        "Pilar",
                        "Caixa de ferramentas",
                        "Construção",
                        "Estrutura 2D",
                    ] {
                        let bounds = output
                            .shapes
                            .iter()
                            .find_map(|s| match &s.shape {
                                egui::Shape::Text(t) if t.galley.text() == label => {
                                    Some(Rect::from_min_size(t.pos, t.galley.size()))
                                }
                                _ => None,
                            })
                            .unwrap_or_else(|| {
                                panic!("Faltou {label} em {size:?} no quadro {iteration}")
                            });
                        assert!(
                            rect.contains_rect(bounds),
                            "{label} em {bounds:?} fora de {size:?}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn palette_clicks_insert_and_edit_a_column() {
        let ctx = egui::Context::default();
        studio::theme(&ctx);
        let mut app = StudioApp::default();
        app.new_project();
        button(&ctx, &mut app, "Ver todas   K");
        assert!(app.toolbox.open);
        button(&ctx, &mut app, "Pilar");
        assert!(!app.toolbox.open);
        frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, Pos2::new(748., 470.));
        assert_eq!(app.project.elements.len(), 1, "{}", app.status);
        button(&ctx, &mut app, "Editar elemento");
        app.toolbox.edit.as_mut().unwrap().values[2] = 4.2;
        button(&ctx, &mut app, "Aplicar alterações");
        assert!(app.toolbox.edit.is_none());
        assert!(
            documentation::model_wireframe(&app.project)
                .iter()
                .any(|e| e.start[2] == 4.2)
        );
        button(&ctx, &mut app, "Modelo 3D");
        let output = frame(&ctx, &mut app, vec![]);
        assert!(output.shapes.iter().any(
            |s| matches!(&s.shape,egui::Shape::Mesh(m) if m.vertices.len()==4 && m.indices.len()==6)
        ));
    }
    #[test]
    fn linked_corner_and_group_removal_are_atomic() {
        let mut app = StudioApp::default();
        app.new_project();
        app.begin_author(Mode::WallRect);
        let mut a = app.author.take().unwrap();
        a.add(&mut app, [0., 0.]).unwrap();
        a.add(&mut app, [6., 5.]).unwrap();
        let room = app.project.elements.clone();
        let corner = [0., 0.];
        place(&mut app, Action::Corner, &[corner]).unwrap();
        let after = app.project.elements.clone();
        assert_eq!(
            after
                .iter()
                .filter(|e| matches!(e,Element::Wall(w) if w.openings.len()==1))
                .count(),
            2
        );
        assert!(place(&mut app, Action::Corner, &[corner]).is_err());
        assert_eq!(after, app.project.elements);
        app.cad.history.undo(&mut app.project);
        assert_eq!(room, app.project.elements);
        app.cad.history.redo(&mut app.project);
        assert_eq!(after, app.project.elements);
        let ids = box_ids(&app, [-1., -1.], [7., 6.]);
        assert_eq!(ids.len(), 4);
        app.cad
            .history
            .change_group(
                &mut app.project,
                ids.into_iter().map(|id| (id, None)).collect(),
            )
            .unwrap();
        assert!(app.project.elements.is_empty());
        app.cad.history.undo(&mut app.project);
        assert_eq!(after, app.project.elements);
        for fit in [Fitting::Door, Fitting::Window, Fitting::Void] {
            place(&mut app, Action::Fitting(fit), &[[3., 0.]]).unwrap();
            app.cad.history.undo(&mut app.project);
        }
        place(&mut app, Action::Cap, &[[0., 0.]]).unwrap();
    }
    #[test]
    fn deck_openings_do_not_replace_an_existing_cut() {
        for (t, a) in [(B::Slab, Action::FloorVoid), (B::Roof, Action::Skylight)] {
            let mut app = StudioApp::default();
            app.new_project();
            place(
                &mut app,
                Action::Place(Tool::Building(t)),
                &[[4., 3.], [0., 0.]],
            )
            .unwrap();
            let before = app.project.elements.clone();
            place(&mut app, a, &[[1.5, 1.4]]).unwrap();
            assert!(place(&mut app, a, &[[2.5, 1.4]]).is_err());
            assert_ne!(before, app.project.elements);
            app.cad.history.undo(&mut app.project);
            assert_eq!(before, app.project.elements);
        }
    }
    #[test]
    fn moving_camera_or_cut_refreshes_the_view_and_undo_restores_it() {
        for t in [
            Tool::Camera,
            Tool::Draft(D::Section),
            Tool::Draft(D::Facade),
            Tool::Draft(D::Interior),
            Tool::Draft(D::Detail),
            Tool::Draft(D::Worksheet),
        ] {
            let mut app = StudioApp::default();
            app.new_project();
            place(&mut app, Action::Place(t), &[[0., 0.], [4., 3.]]).unwrap();
            let Element::Part(mut marker) = app.project.elements[0].clone() else {
                panic!()
            };
            open_marker(&mut app, &marker).unwrap();
            let initial = app.project.workspace.viewpoints.last().unwrap().clone();
            marker.points[0] = [-1., 1.];
            let id = marker.id.clone();
            app.cad
                .history
                .edit_element(&mut app.project, Some(&id), Some(Element::Part(marker)))
                .unwrap();
            assert_eq!(
                app.project.workspace.viewpoints.last().unwrap().marker,
                [-1., 1., 0.]
            );
            app.cad.history.undo(&mut app.project);
            assert_eq!(app.project.workspace.viewpoints.last().unwrap(), &initial);
        }
    }
    #[test]
    fn interior_view_filters_behind_and_beyond_the_target() {
        let mut app = StudioApp::default();
        app.new_project();
        for y in [-2., 2., 7.] {
            place(
                &mut app,
                Action::Place(Tool::Building(B::Column)),
                &[[y, y]],
            )
            .unwrap();
        }
        place(
            &mut app,
            Action::Place(Tool::Draft(D::Interior)),
            &[[0., 0.], [0., 4.]],
        )
        .unwrap();
        let Element::Part(marker) = app.project.elements[3].clone() else {
            panic!()
        };
        open_marker(&mut app, &marker).unwrap();
        let view = app.project.workspace.viewpoints.last().unwrap();
        let drawing = documentation::render_viewpoint(&app.project, view);
        assert!(!drawing.lines.is_empty());
        assert!(
            drawing
                .lines
                .iter()
                .all(|l| l.element_id == app.project.elements[1].id())
        );
    }
    #[test]
    fn measuring_never_adds_geometry() {
        let mut app = StudioApp::default();
        app.new_project();
        place(&mut app, Action::Measure, &[[0., 0.], [3., 0.], [3., 4.]]).unwrap();
        assert!(app.project.elements.is_empty());
        assert!(app.status.contains("7.00 m") && app.status.contains("6.00 m²"));
    }
}
