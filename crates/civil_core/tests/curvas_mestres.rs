use civil_core::{
    Element, Project, Wall,
    circle::{
        Circle,
        Constraint::{Line, Point},
        tangent_circles,
    },
    documentation::{Sheet, SheetPlacement, export_sheet_pdf},
    masters::{MasterItem, MasterLayout},
    walls::ReferenceAxis,
};
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} vs {b}");
}
#[test]
fn circle_construction_with_nodes_edges_and_sweep_direction() {
    let c = Circle::through([20., 30.], [22., 30.]).unwrap();
    let short = c.arc([22., 30.], [20., 33.], false).unwrap();
    near(short[2][1], 32.);
    assert!(short[1][1] > 30.);
    assert!(c.arc([22., 30.], [20., 33.], true).unwrap()[1][1] < 30.);
    let a = Point([1., 0.]);
    let b = Point([-1., 0.]);
    let c = Point([0., 1.]);
    let solutions = tangent_circles([a, b, c]);
    assert_eq!(solutions.len(), 1);
    near(solutions[0].radius, 1.);
    for refs in [
        [a, b, Line([-2., 1.], [2., 1.])],
        [a, Line([-2., 1.], [2., 1.]), Line([-1., -2.], [-1., 2.])],
        [
            Line([-2., 1.], [2., 1.]),
            Line([-1., -2.], [-1., 2.]),
            Line([1., -2.], [1., 2.]),
        ],
    ] {
        assert!(
            tangent_circles(refs)
                .iter()
                .any(|c| c.center[0].hypot(c.center[1]) < 1e-7 && (c.radius - 1.).abs() < 1e-7)
        );
    }
    assert!(
        tangent_circles([
            Line([0., 0.], [1., 0.]),
            Line([0., 1.], [1., 1.]),
            Line([0., 2.], [1., 2.])
        ])
        .is_empty()
    );
}
#[test]
fn closed_wall_preserves_volume_and_footprint_on_axis_change() {
    let mut w = Wall {
        id: "anel".into(),
        level_id: "P0".into(),
        start: [3., 0.],
        end: [3., 0.],
        circle_center: Some(Box::new([0., 0.])),
        height_m: 2.,
        thickness_m: 0.25,
        ..Default::default()
    };
    let volume = w.volume_m3(2.);
    near(volume, 2. * std::f64::consts::TAU * 3. * 0.25);
    let ring = w.strip(0., w.thickness_m, 0., w.length_m() / 3.);
    w.relocate_axis(ReferenceAxis::LeftFace).unwrap();
    let moved = w.strip(0., w.thickness_m, 0., w.length_m() / 3.);
    for (a, b) in ring.iter().zip(moved) {
        near(a[0], b[0]);
        near(a[1], b[1]);
    }
    near(w.volume_m3(2.), volume);
    w.reverse();
    near(w.volume_m3(2.), volume);
    let mut p = Project::default();
    p.elements.push(Element::Wall(w));
    p.validate().unwrap();
    let restored: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(p, restored);
}
#[test]
fn master_edit_propagates_and_refuses_a_size_that_clips_linked_views() {
    let mut p = Project::default();
    let mut m = MasterLayout::blank("m1".into());
    m.items.push(MasterItem::Text {
        at: [18., 18.],
        size_pt: 10.,
        text: "EMISSAO {prancha}".into(),
    });
    p.workspace.set_master(m.clone()).unwrap();
    let mut sheet = Sheet::a3_landscape("s1".into(), "A-04".into(), "Planta".into());
    m.fit_sheet(&mut sheet).unwrap();
    p.workspace.sheets.push(sheet);
    let pdf = String::from_utf8(export_sheet_pdf(&p, &p.workspace.sheets[0]).unwrap()).unwrap();
    assert!(pdf.contains("EMISSAO A-04"));
    p.workspace.sheets[0].placements.push(SheetPlacement {
        id: "janela".into(),
        saved_view_id: "vista".into(),
        x_mm: 300.,
        width_mm: 80.,
        y_mm: 20.,
        height_mm: 60.,
    });
    m.width_mm = 200.;
    let before = p.workspace.clone();
    assert!(p.workspace.set_master(m.clone()).is_err());
    assert_eq!(before, p.workspace);
    m.width_mm = 500.;
    p.workspace.set_master(m).unwrap();
    near(p.workspace.sheets[0].width_mm, 500.);
}
