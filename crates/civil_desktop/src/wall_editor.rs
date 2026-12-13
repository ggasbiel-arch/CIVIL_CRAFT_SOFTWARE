use super::*;
use civil_core::{
    Wall,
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
                                ui.collapsing("Aberturas", |ui| {
                                    edit_openings(ui, &mut wall, height);
                                });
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
        painter.rect_filled(cut, 0., bg);
        painter.rect_stroke(cut, 0., Stroke::new(1., ink), egui::StrokeKind::Inside);
        if cut.width() > 15. && cut.height() > 16. {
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
fn edit_openings(ui: &mut egui::Ui, wall: &mut Wall, height: f64) {
    ui.horizontal_wrapped(|ui| {
        for (label, width, sill, h) in [
            ("Vão de porta", 0.9, 0., 2.1),
            ("Vão de janela", 1.2, 1., 1.1),
            ("Vão livre", 0.3, 0., 0.3),
        ] {
            let start = opening_slot(wall, width);
            let enabled = start.is_some() && sill + h <= height + 1e-9;
            let response = ui
                .add_enabled(enabled, egui::Button::new(label))
                .on_disabled_hover_text(format!(
                    "Reserve um trecho livre de {width:.2} m e altura de {:.2} m.",
                    sill + h
                ));
            if response.clicked()
                && let Some(start) = start
            {
                wall.openings.push(Opening {
                    start,
                    width,
                    sill,
                    height: h,
                });
            }
        }
    });
    let mut remove = None;
    for (i, o) in wall.openings.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.separator();
            ui.horizontal(|ui| {
                ui.strong(format!("Vão {}", i + 1));
                if ui.small_button("Excluir abertura").clicked() {
                    remove = Some(i);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (label, x, minimum) in [
                    ("Largura ", &mut o.width, 0.001),
                    ("Altura ", &mut o.height, 0.001),
                    ("Do início ", &mut o.start, 0.),
                    ("Peitoril ", &mut o.sill, 0.),
                ] {
                    ui.add(
                        egui::DragValue::new(x)
                            .prefix(label)
                            .range(minimum..=1e7)
                            .speed(0.01)
                            .suffix(" m"),
                    );
                }
            });
        });
    }
    if let Some(index) = remove {
        wall.openings.remove(index);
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
