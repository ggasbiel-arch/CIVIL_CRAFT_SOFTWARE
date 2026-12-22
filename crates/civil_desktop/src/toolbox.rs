//! Searchable palette, shared by plan and 3D. Tiles are derived from the same
//! parametric shapes used by the model, including edits in the property dialog.
use super::*;
use author::Mode;
use civil_core::{
    Element,
    building::BuildingTool as B,
    drafting::DraftTool as D,
    joinery::Fitting,
    kit::{Input, Layout, Part, Point, Shape, Tool},
};
use egui::{Align2, FontId, RichText};
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Action {
    Layout,
    Basic(toolbar::Tool),
    Place(Tool),
    Fitting(Fitting),
    Corner,
    Cap,
    Skylight,
    FloorVoid,
    Measure,
    Marquee,
}
const GROUPS: [&str; 7] = [
    "Construção",
    "Aberturas",
    "Desenho",
    "Cotas e texto",
    "Vistas",
    "Instalações",
    "Estrutura 2D",
];
impl Action {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Layout => "Desenho na prancha",
            Self::Basic(t) => toolbar::TOOLS
                .iter()
                .find(|entry| entry.0 == t)
                .map_or("Desenho", |entry| entry.1),
            Self::Place(Tool::Draft(D::Section)) => "Corte",
            Self::Place(Tool::Draft(D::Facade)) => "Elevação",
            Self::Place(Tool::Draft(D::Detail)) => "Detalhe",
            Self::Place(Tool::Draft(D::Worksheet)) => "Folha de trabalho",
            Self::Place(t) => t.name(),
            Self::Fitting(f) => f.label(),
            Self::Corner => "Janela de canto",
            Self::Cap => "Fim de parede",
            Self::Skylight => "Claraboia",
            Self::FloorVoid => "Abertura na laje",
            Self::Measure => "Medir",
            Self::Marquee => "Área de seleção",
        }
    }
    pub(super) fn tool(self) -> Option<Tool> {
        match self {
            Self::Place(t) => Some(t),
            _ => None,
        }
    }
    pub(super) fn input(self) -> Input {
        match self {
            Self::Marquee => Input::Rect,
            Self::Measure => Input::Path,
            _ => self.tool().map_or(Input::Point, Tool::input),
        }
    }
    pub(super) fn host(self) -> bool {
        matches!(
            self,
            Self::Fitting(_) | Self::Corner | Self::Cap | Self::Skylight | Self::FloorVoid
        )
    }
    fn group(self) -> usize {
        match self {
            Self::Place(Tool::Building(
                B::Pipe
                | B::Duct
                | B::CableTray
                | B::Terminal
                | B::Equipment
                | B::Valve
                | B::Branch
                | B::Outlet
                | B::Elbow
                | B::Transition,
            )) => 5,
            Self::Place(Tool::Building(_)) | Self::Basic(toolbar::Tool::Wall) => 0,
            Self::Basic(_) => 2,
            Self::Place(Tool::Draft(
                D::PointLoad
                | D::LineLoad
                | D::AreaLoad
                | D::PointSupport
                | D::LineSupport
                | D::AreaSupport
                | D::StructuralLink,
            )) => 6,
            Self::Place(Tool::Draft(
                D::Linear
                | D::Radial
                | D::Level
                | D::Elevation
                | D::Angular
                | D::Text
                | D::Label
                | D::Revision
                | D::Scale
                | D::North,
            )) => 3,
            Self::Place(
                Tool::Draft(D::Section | D::Facade | D::Interior | D::Detail | D::Worksheet)
                | Tool::Camera,
            )
            | Self::Layout => 4,
            Self::Place(_) | Self::Marquee | Self::Measure => 2,
            _ => 1,
        }
    }
    pub(super) fn hint(self, n: usize) -> &'static str {
        match self {
            Self::Layout => "Organize os desenhos e suas pranchas.",
            Self::Basic(t) => toolbar::TOOLS
                .iter()
                .find(|entry| entry.0 == t)
                .map_or("Desenhar", |entry| entry.3),
            Self::Place(Tool::Building(B::Branch)) => {
                if n == 0 {
                    "Clique no centro do trecho principal."
                } else {
                    "Marque a ponta do ramal."
                }
            }
            Self::Place(Tool::Building(B::Elbow)) => [
                "Marque o início do tubo.",
                "Clique no encontro dos eixos.",
                "Marque o fim do tubo.",
            ][n.min(2)],
            Self::Fitting(_) => "Clique na parede para posicionar a abertura.",
            Self::Corner => "Clique na junção de duas paredes retas.",
            Self::Cap => "Clique perto da ponta da parede.",
            Self::Skylight => "Clique dentro de uma cobertura para marcar o centro da claraboia.",
            Self::FloorVoid => "Clique dentro da laje para posicionar o vão.",
            Self::Measure if n > 0 => "Continue medindo ou pressione Esc para limpar.",
            Self::Marquee if n == 0 => {
                "Marque um canto. Da esquerda para a direita, selecione o que couber."
            }
            Self::Marquee => {
                "Marque o canto oposto. Da direita para a esquerda, inclua o que cruzar."
            }
            Self::Place(Tool::Draft(D::Circle | D::Radial | D::Detail)) => {
                if n == 0 {
                    "Marque o centro."
                } else {
                    "Clique para definir o raio."
                }
            }
            Self::Place(Tool::Draft(D::Angular)) => [
                "Marque o vértice.",
                "Marque o primeiro lado.",
                "Marque o segundo lado.",
            ][n.min(2)],
            Self::Place(Tool::Draft(D::Label)) => {
                if n == 0 {
                    "Aponte para o elemento."
                } else {
                    "Clique onde quer o texto."
                }
            }
            Self::Place(Tool::Camera) => {
                if n == 0 {
                    "Marque a posição da câmera."
                } else {
                    "Clique no alvo da câmera."
                }
            }
            Self::Place(Tool::Draft(D::Interior)) => {
                if n == 0 {
                    "Marque onde está o observador."
                } else {
                    "Marque a direção e o limite de profundidade."
                }
            }
            Self::Place(Tool::Draft(D::Facade)) => {
                if n == 0 {
                    "Clique na posição do observador."
                } else {
                    "Clique na direção do olhar."
                }
            }
            _ => match (self.input(), n) {
                (Input::Point, _) => "Clique para posicionar.",
                (Input::Rect, 0) => "Marque o primeiro canto.",
                (Input::Rect, _) => "Marque o canto oposto.",
                (_, 0) => "Marque o primeiro ponto.",
                (Input::Polygon, 3..) => "Feche no primeiro ponto ou pressione Enter.",
                (Input::Path, 2..) => "Continue o traçado ou pressione Enter para concluir.",
                (Input::Segment, _) => "Clique no ponto final.",
                _ => "Marque o próximo ponto.",
            },
        }
    }
    pub(super) fn all() -> impl Iterator<Item = Self> {
        B::ALL
            .iter()
            .map(|&t| Self::Place(Tool::Building(t)))
            .chain([
                Self::Fitting(Fitting::Door),
                Self::Fitting(Fitting::Window),
                Self::Corner,
                Self::Fitting(Fitting::Void),
                Self::Skylight,
                Self::FloorVoid,
                Self::Cap,
                Self::Measure,
                Self::Marquee,
            ])
            .chain(toolbar::TOOLS.iter().map(|t| Self::Basic(t.0)))
            .chain(D::ALL.iter().map(|&t| Self::Place(Tool::Draft(t))))
            .chain([
                Self::Place(Tool::Camera),
                Self::Layout,
                Self::Place(Tool::Figure),
            ])
    }
}
pub(super) fn tone(t: Tool) -> [u8; 3] {
    match t {
        Tool::Building(B::Roof | B::Shell) => [210, 139, 101],
        Tool::Building(B::Stair | B::Railing | B::Object) => [215, 175, 131],
        Tool::Building(B::Terrain) => [133, 175, 128],
        Tool::Building(B::CurtainWall | B::Duct | B::Terminal) => [123, 196, 210],
        Tool::Building(B::Light | B::Valve) => [236, 191, 89],
        Tool::Building(B::Pipe | B::CableTray) => [125, 167, 211],
        Tool::Building(B::Zone) => [91, 204, 175],
        Tool::Draft(D::LineLoad | D::AreaLoad | D::PointLoad) => [247, 154, 124],
        Tool::Draft(_) | Tool::Camera | Tool::Figure => [168, 223, 211],
        _ => [173, 194, 199],
    }
}
#[derive(Default)]
pub(super) struct Toolbox {
    pub open: bool,
    pub edit: Option<Part>,
    query: String,
    group: usize,
    textures: std::collections::HashMap<String, egui::TextureHandle>,
}
fn normalized(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}
fn search(a: Action, q: &str) -> bool {
    let keywords = match a {
        Action::Place(Tool::Building(B::Morph)) => "morph volume",
        Action::Place(Tool::Building(B::Roof)) => "telhado duas aguas quatro aguas cumeeira",
        Action::Place(Tool::Building(B::Stair)) => "escada em l escada em u patamar",
        Action::Place(Tool::Building(B::Shell)) => "casca",
        Action::Place(Tool::Building(B::Column)) => "coluna",
        Action::Place(Tool::Building(B::Slab)) => "piso",
        Action::Place(Tool::Building(B::Zone)) => "ambiente area",
        Action::Place(Tool::Draft(D::Hatch)) => "hachura",
        Action::Fitting(Fitting::Void) => "abertura furo",
        Action::Place(Tool::Figure) => "imagem foto",
        Action::Place(Tool::Draft(D::Facade)) => "fachada",
        Action::Place(Tool::Camera) => "camara perspectiva",
        _ => "",
    };
    normalized(&format!("{} {} {}", a.name(), keywords, GROUPS[a.group()])).contains(q)
}
pub(super) fn sample(t: Tool) -> Part {
    let points = match t.input() {
        Input::Point => vec![[0., 0.]],
        Input::Rect => vec![[0., 0.], [4., 3.]],
        Input::Segment => vec![
            [0., 0.],
            [
                4.,
                if matches!(t, Tool::Building(_)) {
                    0.
                } else {
                    1.5
                },
            ],
        ],
        Input::Triple => vec![[0., 0.], [3., 0.], [1., 2.]],
        Input::Path => vec![[0., 0.], [2., 0.], [2., 2.], [4., 2.]],
        Input::Polygon => vec![[0., 0.], [3., 0.], [3., 2.], [1., 2.], [0., 1.]],
    };
    Part::new(t, points)
}
// A miter join can extend far outside a thin projected face. Fill the fan
// explicitly and use independent segments for the visible boundary.
pub(super) fn paint_face(
    p: &egui::Painter,
    vertices: &[Pos2],
    color: Color32,
    stroke: Stroke,
    seams: Option<[usize; 2]>,
) {
    if vertices.len() < 3 {
        return;
    }
    if color != Color32::TRANSPARENT {
        let mut m = egui::Mesh::default();
        for &v in vertices {
            m.colored_vertex(v, color);
        }
        for i in 2..vertices.len() as u32 {
            m.add_triangle(0, i - 1, i);
        }
        p.add(egui::Shape::mesh(m));
    }
    for (i, (a, b)) in vertices
        .iter()
        .zip(vertices.iter().cycle().skip(1))
        .enumerate()
    {
        if !seams.is_some_and(|s| s.contains(&i)) && a.distance_sq(*b) > 0.01 {
            p.line_segment([*a, *b], stroke);
        }
    }
}
fn draw_thumb(p: &egui::Painter, r: Rect, s: &Shape, base: [u8; 3]) {
    let p = &p.with_clip_rect(r.expand(1.));
    let iso = |[x, y, z]: [f64; 3]| {
        egui::vec2(
            (x - y * 0.7) as f32,
            ((x * 0.45 + y * 0.64) * 0.7 - z) as f32,
        )
    };
    let flat = |[x, y]: Point| egui::vec2(x as f32, -y as f32);
    let mut bounds = Rect::NOTHING;
    if s.faces.is_empty() {
        for a in s.lines.iter().flatten() {
            bounds.extend_with(flat(*a).to_pos2());
        }
    } else {
        for a in s.faces.iter().flatten() {
            bounds.extend_with(iso(*a).to_pos2());
        }
    }
    if !bounds.is_finite() {
        return;
    }
    let scale =
        (r.width() / bounds.width().max(0.001)).min(r.height() / bounds.height().max(0.001));
    let pt = |v: Vec2| r.center() + (v - bounds.center().to_vec2()) * scale;
    let stroke = Stroke::new(1.35, Color32::from_rgb(33, 83, 83));
    if s.faces.is_empty() {
        for [a, b] in &s.lines {
            p.line_segment([pt(flat(*a)), pt(flat(*b))], stroke);
        }
    } else {
        let mut faces: Vec<_> = s
            .faces
            .iter()
            .enumerate()
            .map(|(idx, f)| {
                let depth = f
                    .iter()
                    .map(|[x, y, z]| 0.7 * x + y + 0.66 * z)
                    .sum::<f64>()
                    / f.len() as f64;
                let pts = f.iter().map(|a| pt(iso(*a))).collect::<Vec<_>>();
                (depth, pts, s.seams.get(&idx).copied())
            })
            .collect();
        faces.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, v, seams) in faces {
            let d = v[1] - v[0];
            let e = v[2] - v[0];
            if (d.x * e.y - d.y * e.x).abs() < 0.01 {
                continue;
            }
            let shade = if d.y.abs() > d.x.abs() {
                0.78
            } else if d.x * d.y < 0. {
                0.89
            } else {
                1.
            };
            let color = base.map(|x| (x as f32 * shade) as u8);
            paint_face(
                p,
                &v,
                Color32::from_rgb(color[0], color[1], color[2]),
                Stroke::new(0.65, stroke.color),
                seams,
            );
        }
    }
}
fn icon(p: &egui::Painter, r: Rect, a: Action) {
    let ink = Color32::from_rgb(26, 85, 81);
    if let Some(t) = a.tool()
        && t != Tool::Figure
        && t != Tool::Draft(D::Text)
        && let Ok(s) = sample(t).shape(0.)
    {
        draw_thumb(p, r, &s, tone(t));
        return;
    }
    let at = |x: f32, y: f32| r.center() + egui::vec2(x, y);
    let pen = Stroke::new(1.6, ink);
    let line = |a, b| {
        p.line_segment([a, b], pen);
    };
    let frame = |x: f32, y: f32| {
        p.rect_stroke(
            Rect::from_center_size(r.center(), egui::vec2(x, y)),
            2.,
            pen,
            egui::StrokeKind::Middle,
        );
    };
    match a {
        Action::Basic(t) => {
            toolbar::paint_icon_on(p, r.center(), t, ink);
        }
        Action::Measure => {
            frame(38., 13.);
            for i in -3..=3 {
                line(
                    at(i as f32 * 5., -6.),
                    at(i as f32 * 5., if i % 2 == 0 { 1. } else { -2. }),
                );
            }
        }
        Action::Fitting(Fitting::Door) => {
            frame(20., 29.);
            line(at(-10., -14.), at(4., -10.));
            line(at(4., -10.), at(4., 13.));
            p.circle_filled(at(1., 2.), 1.5, ink);
        }
        Action::Fitting(Fitting::Window) => {
            frame(33., 23.);
            line(at(0., -11.), at(0., 11.));
            line(at(-16., -4.), at(16., -4.));
        }
        Action::Corner => {
            for i in [-9., 9.] {
                line(at(-16., i - 5.), at(0., i + 4.));
                line(at(0., i + 4.), at(16., i - 5.));
            }
            for x in [-16., 0., 16.] {
                let y = if x == 0. { 4. } else { -5. };
                line(at(x, y - 9.), at(x, y + 9.));
            }
        }
        Action::Cap => {
            frame(36., 13.);
            p.rect_filled(
                Rect::from_center_size(at(15., 0.), egui::vec2(6., 13.)),
                1.,
                ink,
            );
        }
        Action::Skylight | Action::FloorVoid => {
            frame(38., 25.);
            frame(21., 14.);
            if a == Action::Skylight {
                line(at(-9., 6.), at(9., -6.));
            }
        }
        Action::Marquee => {
            frame(34., 22.);
            for x in [-17., 17.] {
                for y in [-11., 11.] {
                    p.circle_filled(at(x, y), 2.6, ink);
                }
            }
        }
        Action::Place(Tool::Figure) | Action::Layout => {
            frame(38., 26.);
            line(at(-18., 9.), at(-5., -5.));
            line(at(-5., -5.), at(12., 12.));
            p.circle_filled(at(9., -6.), 3., ink);
        }
        Action::Fitting(Fitting::Void) => {
            frame(22., 28.);
            line(at(-11., -14.), at(11., 14.));
        }
        _ => {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Aa",
                FontId::proportional(23.),
                ink,
            );
        }
    }
}
fn tile(ui: &mut egui::Ui, a: Action) -> bool {
    let (r, response) = ui.allocate_exact_size(egui::vec2(150., 72.), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, a.name()));
    let p = ui.painter();
    let active = response.hovered() || response.has_focus();
    p.rect_filled(
        r,
        6.,
        if active {
            Color32::from_rgb(203, 234, 224)
        } else {
            Color32::from_rgb(235, 242, 242)
        },
    );
    if active {
        p.rect_stroke(
            r,
            6.,
            Stroke::new(1., Color32::from_rgb(54, 139, 122)),
            egui::StrokeKind::Inside,
        );
    }
    icon(
        p,
        Rect::from_center_size(r.center_top() + egui::vec2(0., 25.), egui::vec2(65., 32.)),
        a,
    );
    p.text(
        r.center_bottom() - egui::vec2(0., 9.),
        Align2::CENTER_BOTTOM,
        a.name(),
        FontId::proportional(13.5),
        Color32::from_rgb(26, 60, 66),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(a.hint(0))
        .clicked()
}
fn layout_labels(tool: Tool, layout: Layout) -> (&'static str, &'static str) {
    match layout {
        Layout::Standard if tool == Tool::Building(B::Roof) => ("1 água", "Uma água"),
        Layout::GableX => ("2 horiz.", "Duas águas · cumeeira horizontal"),
        Layout::GableY => ("2 vert.", "Duas águas · cumeeira vertical"),
        Layout::Hip => ("4 águas", "Quatro águas"),
        Layout::Standard => ("Reta", "Escada reta"),
        Layout::Left => ("L esq.", "L à esquerda"),
        Layout::Right => ("L dir.", "L à direita"),
        Layout::ReturnLeft => ("U esq.", "U à esquerda"),
        Layout::ReturnRight => ("U dir.", "U à direita"),
    }
}
fn layout_picker(ui: &mut egui::Ui, p: &mut Part) -> bool {
    let options = Layout::choices(p.tool);
    if options.len() == 1 {
        return false;
    }
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for &layout in options {
            let (label, title) = layout_labels(p.tool, layout);
            let (r, res) = ui.allocate_exact_size(egui::vec2(64., 62.), Sense::click());
            res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
            let active = p.layout == layout;
            let color = if active {
                Color32::from_rgb(14, 105, 92)
            } else {
                Color32::from_rgb(43, 73, 82)
            };
            let paint = ui.painter();
            let fill = if active {
                Color32::from_rgb(203, 236, 224)
            } else if res.hovered() || res.has_focus() {
                Color32::from_rgb(218, 233, 236)
            } else {
                Color32::from_rgb(237, 243, 245)
            };
            paint.rect_filled(r, 5., fill);
            if active || res.has_focus() {
                paint.rect_stroke(r, 5., Stroke::new(1.2, color), egui::StrokeKind::Inside);
            }
            let mut demo = sample(p.tool);
            demo.layout = layout;
            if p.tool == Tool::Building(B::Stair) {
                demo.points[1] = [0., 2.2];
                demo.values[2] = 8.;
            }
            if let Ok(mut shape) = demo.shape(0.) {
                // Use the model's actual plan, with ascent oriented upwards.
                shape.faces.clear();
                let area = Rect::from_center_size(
                    r.center_top() + egui::vec2(0., 22.),
                    egui::vec2(48., 32.),
                );
                draw_thumb(paint, area, &shape, tone(p.tool));
            }
            paint.text(
                r.center_bottom() - egui::vec2(0., 6.),
                Align2::CENTER_BOTTOM,
                label,
                FontId::proportional(12.),
                color,
            );
            if res
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(title)
                .clicked()
            {
                chosen = Some(layout);
            }
        }
    });
    if let Some(choice) = chosen {
        p.layout = choice
    }
    ui.label(layout_labels(p.tool, p.layout).1);
    if p.tool == Tool::Building(B::Stair) && p.layout != Layout::Standard {
        ui.small("Trace o primeiro lance. O patamar e a volta são automáticos.");
    }
    chosen.is_some()
}
pub(super) fn layout_button(ui: &mut egui::Ui, p: &mut Part) {
    if Layout::choices(p.tool).len() > 1 {
        ui.menu_button(
            format!("Forma · {}", layout_labels(p.tool, p.layout).0),
            |ui| {
                ui.set_min_width(if p.tool == Tool::Building(B::Stair) {
                    336.
                } else {
                    268.
                });
                if layout_picker(ui, p) {
                    ui.close();
                }
            },
        );
    }
}
pub(super) fn fields(ui: &mut egui::Ui, p: &mut Part) {
    if !p.points.is_empty() {
        layout_picker(ui, p);
    }
    if !p.tool.initial_text().is_empty() {
        ui.horizontal(|ui| {
            ui.label("Texto");
            ui.add(
                egui::TextEdit::singleline(&mut p.text)
                    .desired_width(180.)
                    .char_limit(240),
            );
        });
    }
    egui::Grid::new(ui.scope_id().with("dimensoes"))
        .num_columns(2)
        .spacing([12., 6.])
        .show(ui, |ui| {
            for ((label, _), value) in p.tool.fields().iter().zip(&mut p.values) {
                ui.label(
                    if p.layout != Layout::Standard && *label == "Inclinação em Y (%)" {
                        "Inclinação das águas (%)"
                    } else {
                        *label
                    },
                );
                let count = matches!(
                    *label,
                    "Colunas" | "Fileiras" | "Degraus" | "Eixos X" | "Eixos Y"
                );
                let mut v = egui::DragValue::new(value).speed(if count { 1. } else { 0.01 });
                if count {
                    v = v.max_decimals(0);
                }
                ui.add(v);
                ui.end_row();
            }
        });
    if p.tool != Tool::Figure {
        ui.horizontal(|ui| {
            ui.label("Cor");
            let mut color = p.color.unwrap_or_else(|| tone(p.tool));
            if ui.color_edit_button_srgb(&mut color).changed() {
                p.color = Some(color);
            }
            if p.color.is_some() && ui.small_button("Restaurar").clicked() {
                p.color = None;
            }
        });
    }
}
impl Toolbox {
    pub(super) fn paint_images(
        &mut self,
        project: &Project,
        drawing: &documentation::VectorDrawing,
        painter: &egui::Painter,
        screen: impl Fn(Point) -> Pos2,
    ) {
        for ([a, b], id) in &drawing.images {
            let Some(fig) = project.elements.iter().find_map(|e| match e {
                Element::Part(p) if &p.id == id => p.figure.as_ref(),
                _ => None,
            }) else {
                continue;
            };
            let rect = Rect::from_two_pos(screen(*a), screen(*b));
            if !painter.clip_rect().intersects(rect) {
                continue;
            }
            let texture = self.textures.entry(id.clone()).or_insert_with(|| {
                let (data, size) = fig.pixels();
                painter.ctx().load_texture(
                    id.clone(),
                    egui::ColorImage::from_rgba_unmultiplied(size, data),
                    Default::default(),
                )
            });
            painter.image(
                texture.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                Color32::WHITE,
            );
        }
    }
}
impl StudioApp {
    pub(super) fn toolbox_button(&mut self, ui: &mut egui::Ui) {
        let current = self.author.as_ref().and_then(|a| match a.mode() {
            Mode::Kit(action) => Some(action),
            _ => None,
        });
        let (r, res) = ui.allocate_exact_size(egui::vec2(146., 54.), Sense::click());
        let p = ui.painter();
        let ink = Color32::from_rgb(21, 93, 78);
        p.rect_filled(
            r,
            6.,
            if res.hovered() || current.is_some() {
                Color32::from_rgb(197, 233, 221)
            } else {
                Color32::from_rgb(224, 240, 234)
            },
        );
        for x in [0., 1.] {
            for y in [0., 1.] {
                p.rect_filled(
                    Rect::from_min_size(
                        r.min + egui::vec2(10. + x * 10., 18. + y * 10.),
                        egui::vec2(8., 8.),
                    ),
                    2.,
                    ink,
                );
            }
        }
        let title = current.map_or("Ferramentas", |a| GROUPS[a.group()]);
        p.text(
            r.min + egui::vec2(37., 18.),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(14.),
            ink,
        );
        p.text(
            r.min + egui::vec2(37., 36.),
            Align2::LEFT_CENTER,
            "Ver todas   K",
            FontId::proportional(12.),
            ink,
        );
        res.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Ver todas as ferramentas")
        });
        if res
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.toolbox.open = true;
        }
    }
    pub(super) fn use_action(&mut self, a: Action) -> Result<(), String> {
        if let Action::Basic(t) = a {
            self.choose_tool(t);
            return Ok(());
        }
        if a == Action::Layout {
            self.navigator_visible = true;
            self.tab = NavigatorTab::Layouts;
            self.organizer = true;
            self.status = "Arraste uma vista salva para a prancha de destino.".into();
            return Ok(());
        }
        let mut proto = a.tool().map(|t| Part::new(t, Vec::new()));
        if let Some(p) = &mut proto
            && p.tool == Tool::Figure
        {
            let Some(path) = files::choose_path(files::Dialog::OpenFigure, "")? else {
                return Ok(());
            };
            use std::io::Read;
            let mut bytes = Vec::new();
            fs::File::open(path)
                .and_then(|file| file.take(16 * 1024 * 1024 + 1).read_to_end(&mut bytes))
                .map_err(|e| e.to_string())?;
            p.figure = Some(civil_core::figure::Figure::from_bytes(&bytes)?);
        }
        self.welcome_dismissed = true;
        self.begin_author(Mode::Kit(a));
        if let Some(au) = &mut self.author {
            au.set_template(proto);
        }
        self.status = match a.group() {
            6 => "Símbolo para documentação. O programa não calcula a estrutura.",
            5 => "Trecho ou peça independente. Use Editar elemento para ajustar as medidas.",
            _ => a.hint(0),
        }
        .into();
        Ok(())
    }
    pub(super) fn toolbox_windows(&mut self, ctx: &egui::Context) {
        if self.toolbox.open {
            let mut pick = None;
            let result = egui::Modal::new(egui::Id::unique("cc_tools")).show(ctx, |ui| {
                ui.set_width(652.);
                ui.set_max_height((ctx.content_rect().height() - 32.).min(520.));
                ui.horizontal(|ui| {
                    ui.heading("Caixa de ferramentas");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Fechar").clicked() {
                            self.toolbox.open = false;
                        }
                        if !self.toolbox.query.is_empty() && ui.button("Limpar").clicked() {
                            self.toolbox.query.clear();
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.toolbox.query)
                                .hint_text("Buscar ferramenta…")
                                .desired_width(215.),
                        );
                    });
                });
                ui.separator();
                let q = normalized(self.toolbox.query.trim());
                ui.horizontal_top(|ui| {
                    ui.set_max_height(421.);
                    ui.vertical(|ui| {
                        ui.set_width(150.);
                        for (i, g) in GROUPS.iter().enumerate() {
                            let b = egui::Button::selectable(
                                q.is_empty() && self.toolbox.group == i,
                                *g,
                            );
                            if ui.add_sized([146., 34.], b).clicked() {
                                self.toolbox.query.clear();
                                self.toolbox.group = i;
                            }
                        }
                    });
                    ui.add_space(2.);
                    ui.vertical(|ui| {
                        ui.set_width(468.);
                        let items: Vec<_> = Action::all()
                            .filter(|a| {
                                if q.is_empty() {
                                    a.group() == self.toolbox.group
                                } else {
                                    search(*a, &q)
                                }
                            })
                            .collect();
                        if items.is_empty() {
                            ui.label("Nenhum resultado. Tente o nome de outra ferramenta.");
                        }
                        if q.is_empty() && self.toolbox.group == 6 {
                            ui.label(
                                "Símbolos de cargas, apoios e vínculos. Sem cálculo estrutural.",
                            );
                        }
                        if q.is_empty() && self.toolbox.group == 5 {
                            ui.label("Componentes independentes. Sem dimensionamento de redes.");
                        }
                        egui::ScrollArea::vertical()
                            .id_salt(("palette", self.toolbox.group, &q))
                            .max_height((ctx.content_rect().height() - 160.).clamp(245., 399.))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 6.;
                                for row in items.chunks(3) {
                                    ui.horizontal(|ui| {
                                        for a in row {
                                            if tile(ui, *a) {
                                                pick = Some(*a);
                                            }
                                        }
                                    });
                                }
                            });
                    });
                });
                ui.separator();
                ui.weak(
                    "Escolha a ferramenta e marque os pontos na planta. Esc cancela o traçado.",
                );
            });
            if result.should_close() {
                self.toolbox.open = false;
            }
            if let Some(a) = pick {
                self.toolbox.open = false;
                self.toolbox.query.clear();
                self.toolbox.group = a.group();
                if let Err(e) = self.use_action(a) {
                    self.status = e;
                }
            }
        }
        let Some(mut part) = self.toolbox.edit.take() else {
            return;
        };
        let mut done = false;
        let z = self.project.level_elevation(&part.level_id);
        let modal = egui::Modal::new(egui::Id::unique("part_editor")).show(ctx, |ui| {
            ui.set_width(368.);
            ui.set_max_height(ctx.content_rect().height() - 42.);
            ui.heading(format!("Editar · {}", part.tool.name()));
            let preview = part.shape(z);
            if let Ok(s) = &preview
                && (!s.faces.is_empty() || !s.lines.is_empty())
                && part.tool != Tool::Figure
            {
                let (r, _) = ui.allocate_exact_size(egui::vec2(368., 87.), Sense::hover());
                ui.painter()
                    .rect_filled(r, 5., Color32::from_rgb(228, 239, 238));
                draw_thumb(
                    ui.painter(),
                    r.shrink(8.),
                    s,
                    part.color.unwrap_or_else(|| tone(part.tool)),
                );
            }
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 330.).clamp(130., 446.))
                .show(ui, |ui| {
                    fields(ui, &mut part);
                    ui.collapsing("Posição e pontos (m)", |ui| {
                        egui::ComboBox::from_id_salt("level")
                            .selected_text(
                                self.project
                                    .levels
                                    .iter()
                                    .find(|l| l.id == part.level_id)
                                    .map(|l| l.name.as_str())
                                    .unwrap_or("Pavimento"),
                            )
                            .show_ui(ui, |ui| {
                                for level in &self.project.levels {
                                    ui.selectable_value(
                                        &mut part.level_id,
                                        level.id.clone(),
                                        &level.name,
                                    );
                                }
                            });
                        for (idx, point) in part.points.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("Ponto {}", idx + 1));
                                for (axis, value) in ["X ", "Y "].iter().zip(point) {
                                    ui.add(egui::DragValue::new(value).speed(0.01).prefix(*axis));
                                }
                            });
                        }
                    });
                });
            ui.separator();
            if let Err(msg) = &preview {
                ui.colored_label(ui.visuals().error_fg_color, msg);
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        preview.is_ok(),
                        egui::Button::new(
                            RichText::new("Aplicar alterações").color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(19, 105, 91)),
                    )
                    .clicked()
                {
                    match self.cad.history.edit_element(
                        &mut self.project,
                        Some(&part.id),
                        Some(Element::Part(part.clone())),
                    ) {
                        Ok(()) => {
                            self.status = "Elemento atualizado.".into();
                            done = true;
                        }
                        Err(e) => self.status = e,
                    }
                }
                if ui.button("Cancelar").clicked() {
                    done = true;
                }
            });
        });
        if !done && !modal.should_close() {
            self.toolbox.edit = Some(part);
        }
    }
}
