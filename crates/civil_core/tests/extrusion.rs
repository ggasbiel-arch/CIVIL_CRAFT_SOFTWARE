use civil_core::documentation::{
    Sheet, SheetPlacement, export_sheet_pdf, model_wireframe, render_viewpoint,
};
use civil_core::navigation::ViewpointKind;
use civil_core::{Element, Project, geometry::Extrusion, history::SolidHistory};
use std::collections::BTreeMap;

fn solid() -> Extrusion {
    Extrusion {
        id: "S1".into(),
        level_id: "P0".into(),
        profile: vec![[0., 0.], [4., 0.], [0., 3.]],
        height_m: 2.5,
        translation_m: [1.25, -2., 0.75],
        properties: BTreeMap::from([("material".into(), "concreto".into())]),
    }
}

#[test]
fn watertight_oriented_mesh_in_both_windings() {
    let mut s = solid();
    for _ in 0..2 {
        s.validate(12.).unwrap();
        let m = s.mesh(12.);
        assert_eq!(m.vertices.len(), 6);
        assert_eq!(m.faces.len(), 5);
        let mut incidence = BTreeMap::new();
        let mut six_volume = 0.;
        for face in &m.faces {
            for i in 0..face.len() {
                let (a, b) = (face[i], face[(i + 1) % face.len()]);
                *incidence.entry((a, b)).or_insert(0) += 1;
            }
            let a = m.vertices[face[0]];
            for i in 1..face.len() - 1 {
                let b = m.vertices[face[i]];
                let c = m.vertices[face[i + 1]];
                six_volume += a[0] * (b[1] * c[2] - b[2] * c[1])
                    + a[1] * (b[2] * c[0] - b[0] * c[2])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]);
            }
        }
        assert_eq!(incidence.len(), 18);
        for (&(a, b), &count) in &incidence {
            assert_eq!(count, 1);
            assert_eq!(incidence[&(b, a)], 1);
        }
        assert!((six_volume / 6. - 15.).abs() < 1e-10);
        assert_eq!(m.vertices[0][2], 12.75);
        s.profile.reverse();
    }
}

#[test]
fn invalid_operations_are_atomic() {
    let mut p = Project::default();
    let mut history = SolidHistory::default();
    history.edit(&mut p, None, Some(solid())).unwrap();
    let before = p.clone();
    let invalid = vec![
        vec![],
        vec![[0., 0.], [1., 0.], [2., 0.]],
        vec![[0., 0.], [1., 0.], [0., 0.]],
        vec![[0., 0.], [1., 1.], [1., 0.], [0., 1.]],
        vec![[0., 0.], [2., 0.], [1., 0.3], [2., 2.], [0., 2.]],
        vec![[0., 0.], [1e-9, 0.], [0., 1.]],
        vec![[f64::NAN, 0.], [2., 0.], [0., 2.]],
    ];
    for profile in invalid {
        let s = Extrusion { profile, ..solid() };
        assert!(history.edit(&mut p, Some("S1"), Some(s)).is_err());
    }
    for height_m in [0., -1., f64::INFINITY] {
        assert!(
            history
                .edit(
                    &mut p,
                    Some("S1"),
                    Some(Extrusion {
                        height_m,
                        ..solid()
                    })
                )
                .is_err()
        );
    }
    assert!(history.edit(&mut p, None, Some(solid())).is_err());
    assert_eq!(p, before);
    history.undo(&mut p);
    assert!(p.elements.is_empty());
    assert!(!history.can_undo());
}

#[test]
fn model_edits_update_linked_views_pdf_and_roundtrip() {
    let mut p = Project::default();
    let mut h = SolidHistory::default();
    h.edit(&mut p, None, Some(solid())).unwrap();
    let plan = p
        .workspace
        .viewpoints
        .iter()
        .find(|v| v.kind == ViewpointKind::FloorPlan)
        .unwrap()
        .clone();
    assert_eq!(
        render_viewpoint(&p, &plan).bounds(),
        Some(([1.25, -2.], [5.25, 1.]))
    );
    assert_eq!(model_wireframe(&p).len(), 9);
    let mut section = plan.clone();
    section.kind = ViewpointKind::Section;
    section.camera.yaw_deg = 0.;
    assert_eq!(render_viewpoint(&p, &section).bounds().unwrap().1[1], 3.25);
    let view = p
        .workspace
        .save_view(&plan.id, "Planta".into(), plan.camera.clone())
        .unwrap();
    let mut sheet = Sheet::a3_landscape("S".into(), "01".into(), "E4".into());
    sheet.placements.push(SheetPlacement {
        id: "q".into(),
        saved_view_id: view,
        x_mm: 25.,
        y_mm: 25.,
        width_mm: 250.,
        height_mm: 150.,
    });
    p.workspace.sheets.push(sheet.clone());
    let pdf = export_sheet_pdf(&p, &sheet).unwrap();
    let mut s = solid();
    for i in 1..=3 {
        s.height_m += 1.;
        s.translation_m[0] += 0.25;
        s.profile[1][0] += 0.2;
        h.edit(&mut p, Some("S1"), Some(s.clone())).unwrap();
        assert_eq!(
            render_viewpoint(&p, &section).bounds().unwrap().1[1],
            3.25 + i as f64
        );
    }
    assert_ne!(pdf, export_sheet_pdf(&p, &sheet).unwrap());
    let restored: Project = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    restored.validate().unwrap();
    assert_eq!(restored, p);
    h.edit(&mut p, Some("S1"), None).unwrap();
    h.undo(&mut p);
    assert_eq!(p.elements, vec![Element::Extrusion(s.clone())]);
    h.undo(&mut p);
    h.redo(&mut p);
    h.redo(&mut p);
    assert!(p.elements.is_empty());
    h.undo(&mut p);
    s.height_m = 1.;
    h.edit(&mut p, Some("S1"), Some(s)).unwrap();
    assert!(!h.can_redo());
}

#[test]
fn push_pull_preserves_adjacent_planes_and_metadata_in_both_windings() {
    use civil_core::geometry::PrismFace;
    let mut s = solid();
    for _ in 0..2 {
        let top = PrismFace::Top.displaced(&s, 1.25, 8.).unwrap();
        assert_eq!(top.height_m, 3.75);
        let bottom = PrismFace::Base.displaced(&s, -1., 8.).unwrap();
        assert_eq!(bottom.limits(8.), (9.75, 11.25));
        assert!(PrismFace::Top.displaced(&s, -2.5, 8.).is_err());
        let mesh = s.mesh(8.);
        for face in &mesh.faces[2..] {
            let (a, b) = (face[0], face[1]);
            let side = PrismFace::Side(a, b);
            let n = side.outward(&s).unwrap();
            let changed = side.displaced(&s, 0.8, 8.).unwrap();
            for i in [a, b] {
                let dot = (0..2)
                    .map(|j| (changed.profile[i][j] - s.profile[i][j]) * n[j])
                    .sum::<f64>();
                assert!((dot - 0.8).abs() < 1e-9);
            }
            let back = side.displaced(&changed, -0.8, 8.).unwrap();
            assert!(
                back.profile
                    .iter()
                    .flatten()
                    .zip(s.profile.iter().flatten())
                    .all(|(a, b)| (a - b).abs() < 1e-9)
            );
            assert_eq!(changed.properties, s.properties);
            assert!(side.displaced(&s, -100., 8.).is_err());
        }
        s.profile.reverse();
    }
}
