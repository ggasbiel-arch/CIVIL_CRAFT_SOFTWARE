use super::*;
use civil_core::{
    Wall,
    joinery::Fitting,
    walls::{LayerRole, Opening, ReferenceAxis, WallLayer},
};

impl StudioApp {
    pub(super) fn apply_wall(&mut self, wall: Wall) -> bool {
        let mut wall = wall;
        if wall.circle_center.is_some() {
            wall.end = wall.start;
        }
        if !wall.layers.is_empty() {
            wall.thickness_m = wall.layers.iter().map(|l| l.thickness_m).sum();
        }
        let id = wall.id.clone();
        match self.cad.history.edit_element(
            &mut self.project,
            Some(&id),
            Some(civil_core::Element::Wall(wall)),
        ) {
            Ok(()) => {
                self.status = "Parede atualizada.".into();
                true
            }
            Err(e) => {
                self.status = e;
                false
            }
        }
    }
    pub(super) fn wall_editor_window(&mut self, ctx: &egui::Context) {
        let Some(mut wall) = self.wall_editor.take() else {
            return;
        };
        let mut open = true;
        if wall.layers.is_empty() && wall.polygon.is_empty() {
            wall.layers = wall.effective_layers();
        }
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new("Editar parede")
            .id(egui::Id::unique(("editar-parede", &wall.id)))
            .open(&mut open)
            .default_width(394.)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(394.);
                let room = (ctx.content_rect().height() - 155.).max(170.);
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .show(ui, |ui| {
                        ui.strong("Medidas");
                        ui.horizontal_wrapped(|ui| {
                            if wall.top_level_id.is_none() {
                                ui.add(
                                    egui::DragValue::new(&mut wall.height_m)
                                        .prefix("Altura ")
                                        .speed(0.05)
                                        .range(0.001..=1e7)
                                        .suffix(" m"),
                                );
                            } else if let Ok(height) = self.project.wall_height(&wall) {
                                ui.label(format!("Altura {height:.2} m"));
                            }
                            if wall.polygon.is_empty() {
                                let mut thickness = wall.thickness_m;
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut thickness)
                                            .speed(0.005)
                                            .prefix(if wall.end_thickness.is_some() {
                                                "Espessura inicial "
                                            } else {
                                                "Espessura "
                                            })
                                            .range(0.0001..=1e7)
                                            .suffix(" m"),
                                    )
                                    .on_hover_text(
                                        "Ajusta as camadas e o perfil na mesma proporção.",
                                    )
                                    .changed()
                                {
                                    resize_thickness(&mut wall, thickness);
                                }
                            }
                        });
                        let top = self
                            .project
                            .levels
                            .iter()
                            .find(|level| Some(&level.id) == wall.top_level_id.as_ref())
                            .map_or("Altura fixa", |level| level.name.as_str());
                        if wall.top_level_id.is_some() || self.project.levels.len() > 1 {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Até");
                                egui::ComboBox::from_id_salt("topo")
                                    .selected_text(top)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                wall.top_level_id.is_none(),
                                                "Altura fixa",
                                            )
                                            .clicked()
                                        {
                                            if let Ok(height) = self.project.wall_height(&wall) {
                                                wall.height_m = height;
                                            }
                                            wall.top_level_id = None;
                                        }
                                        for level in &self.project.levels {
                                            if level.elevation_m
                                                > self.project.level_elevation(&wall.level_id)
                                            {
                                                ui.selectable_value(
                                                    &mut wall.top_level_id,
                                                    Some(level.id.clone()),
                                                    &level.name,
                                                );
                                            }
                                        }
                                    });
                            });
                        }
                        if wall.polygon.is_empty() {
                            if let Ok(height) = self.project.wall_height(&wall) {
                                elevation(ui, &wall, height);
                                egui::CollapsingHeader::new("Aberturas")
                                    .default_open(!wall.openings.is_empty())
                                    .show(ui, |ui| edit_openings(ui, &mut wall, height));
                                edit_caps(ui, &mut wall);
                            }
                            ui.collapsing("Materiais e camadas", |ui| {
                                ui.label("Camadas da esquerda para a direita, no sentido do eixo");
                                let mut remove = None;
                                let removable = wall.layers.len() > 1;
                                for (index, layer) in wall.layers.iter_mut().enumerate() {
                                    ui.push_id(index, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label("Material");
                                            ui.text_edit_singleline(&mut layer.material);
                                            if removable && ui.button("Remover").clicked() {
                                                remove = Some(index);
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::DragValue::new(&mut layer.thickness_m)
                                                    .range(0.0001..=1e7)
                                                    .prefix("Espessura ")
                                                    .suffix(" m")
                                                    .speed(0.005),
                                            );
                                            ui.add(
                                                egui::DragValue::new(&mut layer.priority)
                                                    .prefix("Prioridade "),
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            for (role, label) in [
                                                (LayerRole::Structure, "Estrutura"),
                                                (LayerRole::Finish, "Acabamento"),
                                                (LayerRole::Insulation, "Isolamento"),
                                            ] {
                                                ui.selectable_value(&mut layer.role, role, label);
                                            }
                                        });
                                    });
                                }
                                if let Some(index) = remove {
                                    wall.layers.remove(index);
                                }
                                if ui.button("Adicionar camada").clicked() {
                                    wall.layers.push(WallLayer::base(0.02));
                                }

                                wall.thickness_m = wall.layers.iter().map(|l| l.thickness_m).sum();
                            });
                            ui.collapsing("Forma da seção", |ui| {
                                use civil_core::wall_section::Section;
                                ui.horizontal_wrapped(|ui| {
                                    for (label, mode) in [
                                        ("Vertical", 0),
                                        ("Inclinada", 1),
                                        ("Troncos", 2),
                                        ("Perfil", 3),
                                    ] {
                                        let current = match wall.section {
                                            Section::Vertical => 0,
                                            Section::Tilt { .. } => 1,
                                            Section::Logs { .. } => 2,
                                            Section::Profile { .. } => 3,
                                        };
                                        if ui.selectable_label(current == mode, label).clicked()
                                            && current != mode
                                        {
                                            wall.section = match mode {
                                                0 => Section::Vertical,
                                                1 => Section::Tilt {
                                                    left_deg: 5.,
                                                    right_deg: 5.,
                                                },
                                                2 => Section::Logs { diameter: 0.20 },
                                                _ => Section::Profile {
                                                    vertices: vec![
                                                        [0., 0.],
                                                        [wall.thickness_m, 0.],
                                                        [wall.thickness_m, 1.],
                                                        [0., 1.],
                                                    ],
                                                },
                                            };
                                        }
                                    }
                                });
                                match &mut wall.section {
                                    Section::Tilt {
                                        left_deg,
                                        right_deg,
                                    } => {
                                        for (label, v) in [
                                            ("Ângulo externo ", left_deg),
                                            ("Ângulo interno ", right_deg),
                                        ] {
                                            ui.add(
                                                egui::DragValue::new(v)
                                                    .prefix(label)
                                                    .suffix("°")
                                                    .speed(0.2),
                                            );
                                        }
                                    }
                                    Section::Logs { diameter } => {
                                        ui.add(
                                            egui::DragValue::new(diameter)
                                                .prefix("Altura da fiada ")
                                                .suffix(" m")
                                                .speed(0.01),
                                        );
                                    }
                                    Section::Profile { vertices } => {
                                        ui.label(
                                "Perfil transversal · largura em metros e altura relativa de 0 a 1",
                            );
                                        let mut remove = None;
                                        for (i, p) in vertices.iter_mut().enumerate() {
                                            ui.push_id(i, |ui| {
                                                ui.horizontal(|ui| {
                                                    for x in p {
                                                        ui.add(egui::DragValue::new(x).speed(0.01));
                                                    }
                                                    if ui.small_button("Remover").clicked() {
                                                        remove = Some(i);
                                                    }
                                                });
                                            });
                                        }
                                        if let Some(i) = remove {
                                            vertices.remove(i);
                                        }
                                        if ui.button("Adicionar ponto ao perfil").clicked() {
                                            vertices.push([0., 0.5]);
                                        }
                                    }
                                    _ => {}
                                }
                            });
                        } else {
                            ui.label(format!("Contorno de {} vértices", wall.polygon.len()));
                        }
                        ui.collapsing("Posição e contorno", |ui| {
                            if !wall.polygon.is_empty() {
                                ui.label("Vértices do contorno (m)");
                                for p in &mut wall.polygon {
                                    ui.horizontal(|ui| {
                                        for v in p {
                                            ui.add(egui::DragValue::new(v).speed(0.05));
                                        }
                                    });
                                }
                                if ui.button("Usar a próxima aresta como referência").clicked() {
                                    wall.polygon.rotate_left(1);
                                }
                                wall.start = wall.polygon[0];
                                wall.end = wall.polygon[1];
                            } else {
                                if ui
                                    .button("Inverter sentido preservando a posição")
                                    .clicked()
                                {
                                    wall.reverse();
                                }
                                if let Some(c) = wall.circle_center.as_deref_mut() {
                                    ui.horizontal(|ui| {
                                        ui.label("Centro do círculo (m)");
                                        for v in c {
                                            ui.add(egui::DragValue::new(v).speed(0.05));
                                        }
                                    });
                                }
                                if let Some(p) = &mut wall.curve_via {
                                    ui.horizontal(|ui| {
                                        ui.label("Ponto do arco");
                                        for x in p {
                                            ui.add(egui::DragValue::new(x).speed(0.05));
                                        }
                                    });
                                }
                                let mut taper = wall.end_thickness.is_some();
                                if wall.circle_center.is_none()
                                    && ui.checkbox(&mut taper, "Espessura variável").changed()
                                {
                                    wall.end_thickness = taper.then_some(wall.thickness_m);
                                }
                                if let Some(x) = &mut wall.end_thickness {
                                    ui.add(
                                        egui::DragValue::new(x)
                                            .prefix("Espessura final ")
                                            .suffix(" m")
                                            .speed(0.01),
                                    );
                                }
                            }
                            if wall.polygon.is_empty() {
                                for (label, point) in
                                    [("Início", &mut wall.start), ("Fim", &mut wall.end)]
                                {
                                    if label == "Fim" && wall.circle_center.is_some() {
                                        continue;
                                    }
                                    ui.horizontal(|ui| {
                                        ui.label(label);
                                        for (coord, label) in point.iter_mut().zip(["X", "Y"]) {
                                            ui.add(
                                                egui::DragValue::new(coord)
                                                    .prefix(format!("{label} "))
                                                    .suffix(" m")
                                                    .speed(0.05),
                                            );
                                        }
                                    });
                                }
                            }
                            ui.horizontal(|ui| {
                                ui.label("Desnível da base (m)");
                                ui.add(egui::DragValue::new(&mut wall.base_offset_m).speed(0.05));
                            });
                            if wall.top_level_id.is_some() {
                                ui.horizontal(|ui| {
                                    ui.label("Desnível do topo (m)");
                                    ui.add(
                                        egui::DragValue::new(&mut wall.top_offset_m).speed(0.05),
                                    );
                                });
                            }
                        });
                        if wall.polygon.is_empty() {
                            ui.collapsing("Eixo de referência", |ui| {
                                let mut desired_axis = wall.axis;
                                ui.checkbox(
                                    &mut self.preserve_wall_body,
                                    "Manter o corpo no lugar ao mudar o eixo",
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Eixo");
                                    for (axis, label) in [
                                        (ReferenceAxis::CoreLeft, "Borda do núcleo"),
                                        (ReferenceAxis::CoreCenter, "Centro do núcleo"),
                                        (ReferenceAxis::CoreRight, "Fim do núcleo"),
                                        (ReferenceAxis::Center, "Centro"),
                                        (ReferenceAxis::LeftFace, "Face esquerda"),
                                        (ReferenceAxis::RightFace, "Face direita"),
                                    ] {
                                        ui.selectable_value(&mut desired_axis, axis, label);
                                    }
                                });
                                if desired_axis != wall.axis {
                                    if self.preserve_wall_body {
                                        if let Err(e) = wall.relocate_axis(desired_axis) {
                                            self.status = e;
                                        }
                                    } else {
                                        wall.axis = desired_axis;
                                    }
                                }
                                ui.add(
                                    egui::DragValue::new(&mut wall.offset_m)
                                        .prefix("Deslocamento ")
                                        .suffix(" m")
                                        .speed(0.01),
                                );
                            });
                        }
                        ui.collapsing("Aparência e classificação", |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Classificação");
                                ui.text_edit_singleline(&mut wall.classification);
                            });
                            ui.checkbox(
                                &mut wall.show_intersected_stories,
                                "Mostrar também nos pisos atravessados",
                            );
                            ui.add(
                                egui::DragValue::new(&mut wall.join_order)
                                    .prefix("Ordem de junção "),
                            );
                            ui.horizontal(|ui| {
                                let mut rgb = wall.surface_rgb.unwrap_or([150, 178, 190]);
                                ui.label("Cor da superfície");
                                if ui.color_edit_button_srgb(&mut rgb).changed() {
                                    wall.surface_rgb = Some(rgb);
                                }
                                if ui.button("Restaurar").clicked() {
                                    wall.surface_rgb = None;
                                }
                            });
                        });
                    });
                ui.separator();
                let validation = self.project.wall_height(&wall).and_then(|h| {
                    wall.validate_section(h)?;
                    wall.validate_openings(h)
                });
                if let Err(e) = &validation {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                ui.horizontal(|ui| {
                    apply = ui
                        .add_enabled(
                            validation.is_ok(),
                            egui::Button::new(
                                egui::RichText::new("Aplicar alterações").color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(18, 100, 88)),
                        )
                        .clicked();
                    cancel = ui.button("Cancelar").clicked();
                });
            });
        if apply && self.apply_wall(wall.clone()) {
            return;
        }
        if open && !cancel {
            self.wall_editor = Some(wall);
        }
    }
}

fn resize_thickness(wall: &mut Wall, thickness: f64) {
    let scale = thickness / wall.thickness_m;
    for layer in &mut wall.layers {
        layer.thickness_m *= scale;
    }
    if let civil_core::wall_section::Section::Profile { vertices } = &mut wall.section {
        for point in vertices {
            point[0] *= scale;
        }
    }
    wall.thickness_m = thickness;
}

fn elevation(ui: &mut egui::Ui, wall: &Wall, height: f64) {
    let length = wall.length_m();
    if !length.is_finite() || length <= 0. || !height.is_finite() || height <= 0. {
        return;
    }
    let (panel, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 124.), Sense::hover());
    let painter = ui.painter_at(panel);
    let scale = ((panel.width() as f64 - 30.) / length).min(82. / height);
    let size = egui::vec2((length * scale) as f32, (height * scale) as f32);
    let body = Rect::from_center_size(panel.center() - egui::vec2(0., 10.), size);
    let ink = Color32::from_rgb(39, 78, 81);
    let bg = Color32::from_rgb(228, 237, 237);
    painter.rect_filled(panel, 6., bg);
    let [r, g, b] = wall.surface_rgb.unwrap_or([138, 184, 174]);
    painter.rect_filled(body, 0., Color32::from_rgb(r, g, b));
    painter.rect_stroke(body, 0., Stroke::new(1., ink), egui::StrokeKind::Inside);
    let map = |x: f64, z: f64| {
        Pos2::new(
            body.left() + (x.clamp(0., length) * scale) as f32,
            body.bottom() - (z.clamp(0., height) * scale) as f32,
        )
    };
    for (i, o) in wall.openings.iter().enumerate() {
        let cut = Rect::from_two_pos(
            map(o.start, o.sill),
            map(o.start + o.width, o.sill + o.height),
        );
        let fill = match o.sash.kind {
            Fitting::Door => Color32::from_rgb(220, 183, 137),
            Fitting::Window => Color32::from_rgb(180, 221, 235),
            Fitting::Void => bg,
        };
        painter.rect_filled(cut, 0., fill);
        let frame = if o.sash.kind == Fitting::Void {
            1.
        } else {
            (o.sash.frame_m * scale).clamp(1., 3.) as f32
        };
        painter.rect_stroke(cut, 0., Stroke::new(frame, ink), egui::StrokeKind::Inside);
        if o.sash.double {
            painter.line_segment(
                [cut.center_top(), cut.center_bottom()],
                Stroke::new(1., ink),
            );
        }
        if o.sash.kind == Fitting::Door && cut.width() > 12. {
            let handle = if o.sash.hinge_end {
                cut.left() + 4.
            } else {
                cut.right() - 4.
            };
            painter.circle_filled(Pos2::new(handle, cut.center().y), 1.5, ink);
        }
        if cut.width() > 15. && cut.height() > 16. {
            painter.circle_filled(cut.center(), 7., bg);
            painter.text(
                cut.center(),
                egui::Align2::CENTER_CENTER,
                (i + 1).to_string(),
                egui::FontId::proportional(12.),
                ink,
            );
        }
    }
    let label = if wall.circle().is_some() {
        "Comprimento ao longo da curva"
    } else {
        "Comprimento"
    };
    painter.text(
        panel.center_bottom() - egui::vec2(0., 6.),
        egui::Align2::CENTER_BOTTOM,
        format!("{label}  {length:.2} m"),
        egui::FontId::proportional(13.),
        ink,
    );
}

// Use the largest free interval so a second opening cannot overlap the first one.
fn opening_slot(wall: &Wall, width: f64) -> Option<f64> {
    let mut spans: Vec<_> = wall
        .openings
        .iter()
        .map(|o| (o.start, o.start + o.width))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = 0.;
    let mut widest = 0.;
    let mut position = None;
    for (right, end) in spans
        .into_iter()
        .chain([(wall.length_m(), wall.length_m())])
    {
        let gap = right - left;
        if gap >= width && gap > widest {
            widest = gap;
            position = Some(left + (gap - width) / 2.);
        }
        left = end;
    }
    position
}
fn edit_caps(ui: &mut egui::Ui, wall: &mut Wall) {
    let supported = matches!(wall.section, civil_core::wall_section::Section::Vertical)
        && wall.circle_center.is_none();
    if !supported && wall.caps_m == [0.; 2] {
        return;
    }
    egui::CollapsingHeader::new("Acabamento das pontas")
        .default_open(wall.caps_m != [0.; 2])
        .show(ui, |ui| {
            for (i, name) in ["Início", "Fim"].into_iter().enumerate() {
                ui.horizontal(|ui| {
                    let mut active = wall.caps_m[i] > 0.;
                    if ui.checkbox(&mut active, name).changed() {
                        wall.caps_m[i] = if active { 0.035 } else { 0. };
                    }
                    if active {
                        ui.add(
                            egui::DragValue::new(&mut wall.caps_m[i])
                                .prefix("Espessura ")
                                .speed(0.001)
                                .range(0.001..=1.)
                                .suffix(" m"),
                        );
                        ui.weak("Altura da parede");
                    }
                });
            }
        });
}

// A normalized wall segment keeps the plan symbol legible at any project zoom.
fn swing_preview(ui: &mut egui::Ui, opening: &Opening) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(88., 82.), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 5., Color32::from_rgb(228, 237, 237));
    let mut o = opening.clone();
    o.start = 0.;
    let wall = Wall {
        thickness_m: 0.15,
        height_m: o.sill + o.height,
        end: [o.width, 0.],
        openings: vec![o],
        ..Default::default()
    };
    if wall.validate_openings(wall.height_m).is_err() {
        return;
    }
    let scale = 65. / (opening.width + wall.thickness_m);
    let map = |[x, y]: [f64; 2]| {
        let pos = if opening.sash.back {
            rect.top() + 11.
        } else {
            rect.bottom() - 11.
        };
        Pos2::new(
            rect.center().x + ((x - opening.width / 2.) * scale) as f32,
            pos - (y * scale) as f32,
        )
    };
    for [a, b] in wall.fitting_shape(0.).lines {
        painter.line_segment(
            [map(a), map(b)],
            Stroke::new(1.35, Color32::from_rgb(22, 101, 91)),
        );
    }
}

fn edit_sash(ui: &mut egui::Ui, o: &mut Opening) {
    ui.horizontal(|ui| {
        swing_preview(ui, o);
        let sash = &mut o.sash;
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut sash.double, false, "Uma folha");
                ui.selectable_value(&mut sash.double, true, "Duas folhas");
            });
            ui.horizontal(|ui| {
                if ui.button("Inverter lado").clicked() {
                    sash.back = !sash.back;
                }
                if !sash.double && ui.button("Trocar dobradiça").clicked() {
                    sash.hinge_end = !sash.hinge_end;
                }
            });
            ui.horizontal(|ui| {
                for (label, angle) in [
                    ("Planta ", &mut sash.plan_deg),
                    ("3D ", &mut sash.swing_deg),
                ] {
                    ui.add(
                        egui::DragValue::new(angle)
                            .prefix(label)
                            .speed(1.)
                            .range(0. ..=90.)
                            .suffix("°"),
                    )
                    .on_hover_text("Ângulo de abertura. Use 0° para fechar.");
                }
            });
        });
    });
}

fn edit_openings(ui: &mut egui::Ui, wall: &mut Wall, height: f64) {
    let supports_frame = matches!(wall.section, civil_core::wall_section::Section::Vertical);
    ui.horizontal_wrapped(|ui| {
        ui.label("Adicionar");
        for kind in [Fitting::Door, Fitting::Window, Fitting::Void] {
            let mut opening = kind.opening(0.);
            if kind == Fitting::Void {
                // A small cut also works on short wall runs.
                opening.width = 0.3;
                opening.height = 0.3;
            }
            let start = opening_slot(wall, opening.width);
            let allowed = supports_frame || kind == Fitting::Void;
            let available = start.is_some() && opening.sill + opening.height <= height + 1e-9;
            let message = if allowed {
                format!(
                    "Reserve um trecho de {:.2} m e altura de {:.2} m. Também é possível ajustar um vão livre e convertê-lo em esquadria.",
                    opening.width,
                    opening.sill + opening.height
                )
            } else {
                "Use uma parede de seção vertical para inserir esquadrias.".to_owned()
            };
            if ui
                .add_enabled(allowed && available, egui::Button::new(kind.label()))
                .on_disabled_hover_text(message)
                .clicked()
                && let Some(start) = start
            {
                opening.start = start;
                wall.openings.push(opening);
            }
        }
    });
    let mut remove = None;
    for (i, o) in wall.openings.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong((i + 1).to_string());
                let mut kind = o.sash.kind;
                for choice in [Fitting::Door, Fitting::Window, Fitting::Void] {
                    ui.add_enabled_ui(supports_frame || choice == Fitting::Void, |ui| {
                        ui.selectable_value(&mut kind, choice, choice.label());
                    });
                }
                if kind != o.sash.kind {
                    o.sash = kind.sash();
                }
                if ui
                    .small_button("Excluir")
                    .on_hover_text("Fechar a abertura na parede")
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            ui.horizontal_wrapped(|ui| {
                let bottom = if o.sash.kind == Fitting::Window {
                    "Peitoril "
                } else {
                    "Base "
                };
                for (label, x, minimum) in [
                    ("Largura ", &mut o.width, 0.001),
                    ("Altura ", &mut o.height, 0.001),
                    ("Do início ", &mut o.start, 0.),
                    (bottom, &mut o.sill, 0.),
                ] {
                    ui.add(
                        egui::DragValue::new(x)
                            .prefix(label)
                            .range(minimum..=1e7)
                            .speed(0.01)
                            .suffix(" m"),
                    );
                }
                if o.sash.kind != Fitting::Void {
                    ui.add(
                        egui::DragValue::new(&mut o.sash.frame_m)
                            .prefix("Marco ")
                            .range(0.005..=0.5)
                            .speed(0.005)
                            .suffix(" m"),
                    );
                }
            });
            if o.sash.kind != Fitting::Void {
                edit_sash(ui, o);
            }
        });
    }
    if let Some(i) = remove {
        wall.openings.remove(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_and_layer_sizes_follow_edits() {
        let mut wall = Wall {
            end: [4., 0.],
            height_m: 2.8,
            thickness_m: 0.2,
            layers: vec![WallLayer::base(0.05), WallLayer::base(0.15)],
            ..Default::default()
        };
        resize_thickness(&mut wall, 0.4);
        assert_eq!(wall.layers[0].thickness_m, 0.1);
        assert_eq!(wall.layers[1].thickness_m, 0.3);
        for width in [0.9, 1.2] {
            let start = opening_slot(&wall, width).unwrap();
            wall.openings.push(Opening {
                sash: Default::default(),
                start,
                width,
                sill: 0.,
                height: 2.1,
            });
        }
        assert!(wall.validate_openings(wall.height_m).is_ok());
        assert!(opening_slot(&wall, 2.).is_none());
    }
}
