use civil_core::{
    Element, Level, Project, Wall, documentation,
    geometry::PrismFace,
    history::SolidHistory,
    navigation::ViewpointKind,
    sketch::{Kind, Plane, Sketch, arc, triangles},
    wall_section::Section,
    walls::{Opening, ReferenceAxis, WallLayer},
};
fn wall() -> Wall {
    Wall {
        id: "parede".into(),
        level_id: "P0".into(),
        start: [0., 0.],
        end: [4., 0.],
        height_m: 3.,
        thickness_m: 0.2,
        ..Default::default()
    }
}
fn sketch(id: &str, kind: Kind, pts: Vec<[f64; 2]>) -> Sketch {
    Sketch {
        id: id.into(),
        level_id: "P0".into(),
        plane: Plane::XY,
        offset: 0.,
        depth: 0.,
        kind,
        points: pts,
    }
}
#[test]
fn independent_arc_and_chord_make_face_and_reject_bow_tie() {
    let a = sketch("a", Kind::Arc, vec![[0., 0.], [1., 1.], [2., 0.]]);
    let b = sketch("b", Kind::Line, vec![[2., 0.], [0., 0.]]);
    let poly = b.close_with([&a].into_iter()).unwrap();
    assert!(poly.contains(&[1., 1.]));
    assert_eq!(triangles(&poly).unwrap().len(), poly.len() - 2);
    assert!(triangles(&[[0., 0.], [2., 2.], [2., 0.], [0., 2.]]).is_err());
    assert!(arc([0., 0.], [0., 0.], [1., 3.]).is_err());
}
#[test]
fn concave_face_sweeps_both_ways_in_every_plane() {
    let mut s = sketch(
        "f",
        Kind::Face,
        vec![[0., 0.], [2., 0.], [2., 1.], [1., 1.], [1., 2.], [0., 2.]],
    );
    for plane in [Plane::XY, Plane::XZ, Plane::YZ] {
        s.plane = plane;
        for d in [-1.2, 2.5] {
            s.depth = d;
            s.validate().unwrap();
            let polys = s.surfaces(30.);
            assert_eq!(polys.len(), 14);
            let cap = s.plane.point(s.points[0], d, 30.);
            assert!(
                polys
                    .iter()
                    .any(|(f, p)| f == &PrismFace::Top && p.contains(&cap))
            );
            assert_eq!(s.edges(30.).len(), 18);
        }
    }
}
#[test]
fn wall_opening_reaches_3d_section_and_hatch() {
    let mut w = wall();
    w.openings.push(Opening {
        sash: Default::default(),
        start: 1.,
        width: 1.,
        sill: 0.8,
        height: 1.2,
    });
    let mut p = Project::default();
    p.elements.push(Element::Wall(w.clone()));
    p.validate().unwrap();
    let parts = w.parts(3.);
    assert_eq!(parts.len(), 4);
    let mut view = p.workspace.viewpoints[0].clone();
    view.kind = ViewpointKind::Section;
    view.camera.yaw_deg = 90.;
    view.marker = [1.5, 0., 0.];
    let cut = documentation::render_viewpoint(&p, &view);
    let hatch = civil_core::technical::section_hatches(
        &cut,
        civil_core::technical::HatchPattern::Cross,
        0.03,
    );
    assert!(!hatch.is_empty());
    assert!(
        hatch
            .iter()
            .all(|l| l.start[1].max(l.end[1]) <= 0.800001 || l.start[1].min(l.end[1]) >= 1.999999)
    );
}
#[test]
fn curves_taper_profiles_and_reverse_direction() {
    let mut w = wall();
    w.curve_via = Some([2., 2.]);
    w.end_thickness = Some(0.35);
    w.axis = ReferenceAxis::LeftFace;
    let len = w.length_m();
    assert!((len - 2. * std::f64::consts::PI).abs() < 1e-8);
    assert!(w.parts(3.).len() > 20);
    let old = w.strip(0., w.thickness_m, 0., len);
    w.reverse();
    let new = w.strip(0., w.thickness_m, 0., len);
    for (a, b) in old.iter().zip([new[2], new[3], new[0], new[1]]) {
        assert!(civil_core::sketch::distance(*a, b) < 1e-8);
    }
    for section in [
        Section::Tilt {
            left_deg: 4.,
            right_deg: 4.,
        },
        Section::Logs { diameter: 0.2 },
        Section::Profile {
            vertices: vec![
                [0., 0.],
                [0.5, 0.],
                [0.5, 0.6],
                [0.2, 0.6],
                [0.2, 1.],
                [0., 1.],
            ],
        },
    ] {
        w.section = section;
        w.validate_section(3.).unwrap();
        let faces = w.surfaces(3., 11.);
        assert!(
            faces
                .iter()
                .flatten()
                .all(|p| p[2] >= 11. - 1e-8 && p[2] <= 14. + 1e-8)
        );
        assert!(faces.len() > 4);
    }
}
#[test]
fn global_and_building_levels_regenerate_only_attached_geometry() {
    let mut p = Project::default();
    p.buildings.insert("Bloco B".into(), 10.);
    p.levels.push(Level {
        id: "B1".into(),
        name: "Cobertura".into(),
        elevation_m: 14.,
    });
    p.level_buildings.insert("B1".into(), "Bloco B".into());
    let mut w = wall();
    w.top_level_id = Some("B1".into());
    w.top_offset_m = 0.1;
    w.base_offset_m = 0.2;
    p.elements.push(Element::Wall(w.clone()));
    p.move_building("Bloco B", 12.).unwrap();
    assert_eq!(p.level_elevation("P0"), 0.);
    assert_eq!(p.level_elevation("B1"), 16.);
    assert!((p.wall_height(&w).unwrap() - 15.9).abs() < 1e-8);
    let before = p.clone();
    assert!(p.move_building("Bloco B", -20.).is_err());
    assert_eq!(p, before);
    let restored: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(restored, p);
}
#[test]
fn linked_navigation_and_atomic_wall_batches() {
    let mut p = Project::default();
    p.workspace
        .link_folder(ViewpointKind::FloorPlan, "Documentação/Plantas")
        .unwrap();
    let n = p.workspace.saved_views.len();
    p.workspace.new_viewpoint(
        "Ampliação".into(),
        ViewpointKind::FloorPlan,
        Some("P0".into()),
    );
    assert_eq!(p.workspace.saved_views.len(), n + 1);
    let mut h = SolidHistory::default();
    let first = wall();
    let mut second = first.clone();
    second.id = "p2".into();
    second.start = [2., -1.];
    second.end = [2., 1.];
    second.layers.push(WallLayer::base(0.2));
    second.layers[0].priority = 10;
    h.insert_batch(
        &mut p,
        vec![Element::Wall(first.clone()), Element::Wall(second)],
    )
    .unwrap();
    assert!(p.wall_plan("P0").len() >= 3);
    h.undo(&mut p);
    assert!(p.elements.is_empty());
    h.redo(&mut p);
    assert_eq!(p.elements.len(), 2);
    let before = p.clone();
    assert!(h.insert_batch(&mut p, vec![Element::Wall(first)]).is_err());
    assert_eq!(p, before);
}

#[test]
fn net_volume_and_storey_display_follow_cut_height() {
    let mut p = Project::default();
    let mut w = wall();
    w.height_m = 6.;
    w.show_intersected_stories = true;
    w.openings.push(Opening {
        sash: Default::default(),
        start: 1.,
        width: 1.,
        sill: 0.8,
        height: 1.2,
    });
    assert!((w.volume_m3(6.) - (4. * 0.2 * 6. - 0.24)).abs() < 1e-9);
    p.levels.push(Level {
        id: "alto".into(),
        name: "Alto".into(),
        elevation_m: 3.,
    });
    p.elements.push(Element::Wall(w.clone()));
    assert_eq!(p.wall_plan("P0").len(), 2);
    assert_eq!(p.wall_plan("alto").len(), 1);
    w.openings.clear();
    w.end_thickness = Some(0.4);
    assert!((w.volume_m3(3.) - 3.6).abs() < 1e-9);
    w.end_thickness = None;
    w.section = Section::Tilt {
        left_deg: 0.,
        right_deg: (0.2_f64 / 3.).atan().to_degrees(),
    };
    assert!((w.volume_m3(3.) - 3.6).abs() < 1e-8);
}

#[test]
fn chord_splits_edges_and_undo_restores_the_original_face() {
    let s = sketch(
        "f",
        Kind::Face,
        vec![[0., 0.], [4., 0.], [4., 3.], [0., 3.]],
    );
    let [one, two] = s.split_chord([1., 0.], [1., 3.]).unwrap();
    assert_eq!((one.len(), two.len()), (4, 4));
    assert!(s.split_chord([0., 0.], [4., 0.]).is_none());
    let mut p = Project::default();
    let mut h = SolidHistory::default();
    let original = Element::Sketch(s.clone());
    h.insert_batch(&mut p, vec![original.clone()]).unwrap();
    let mut a = s.clone();
    a.points = one;
    let mut b = s;
    b.id = "segundo".into();
    b.points = two;
    h.replace_and_insert(&mut p, Some(Element::Sketch(a)), vec![Element::Sketch(b)])
        .unwrap();
    assert_eq!(p.elements.len(), 2);
    h.undo(&mut p);
    assert_eq!(p.elements, vec![original]);
}
