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
        egui::Window::new(format!("Editar parede {}", wall.id))
            .open(&mut open)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Classificação");
                    ui.text_edit_singleline(&mut wall.classification);
                });
                ui.checkbox(
                    &mut wall.show_intersected_stories,
                    "Mostrar também nos pisos atravessados",
                );
                ui.add(egui::DragValue::new(&mut wall.join_order).prefix("Ordem de junção "));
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
                if wall.polygon.is_empty() {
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
                                    egui::DragValue::new(v).prefix(label).suffix("°").speed(0.2),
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
                }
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
                    for (label, point) in [("Início", &mut wall.start), ("Fim", &mut wall.end)] {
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
                egui::ComboBox::from_label("Topo")
                    .selected_text(wall.top_level_id.as_deref().unwrap_or("Altura fixa"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut wall.top_level_id, None, "Altura fixa");
                        for level in &self.project.levels {
                            if level.elevation_m > self.project.level_elevation(&wall.level_id) {
                                ui.selectable_value(
                                    &mut wall.top_level_id,
                                    Some(level.id.clone()),
                                    &level.name,
                                );
                            }
                        }
                    });
                if wall.top_level_id.is_none() {
                    ui.add(
                        egui::DragValue::new(&mut wall.height_m)
                            .prefix("Altura ")
                            .suffix(" m")
                            .speed(0.05),
                    );
                }
                ui.separator();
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
                                    .prefix("Espessura ")
                                    .suffix(" m")
                                    .speed(0.005),
                            );
                            ui.add(egui::DragValue::new(&mut layer.priority).prefix("Prioridade "));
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
                ui.horizontal(|ui| {
                    ui.label("Desnível da base (m)");
                    ui.add(egui::DragValue::new(&mut wall.base_offset_m).speed(0.05));
                });
                if wall.top_level_id.is_some() {
                    ui.horizontal(|ui| {
                        ui.label("Desnível do topo (m)");
                        ui.add(egui::DragValue::new(&mut wall.top_offset_m).speed(0.05));
                    });
                }
                ui.collapsing("Aberturas retangulares", |ui| {
                    let mut remove = None;
                    for (i, o) in wall.openings.iter_mut().enumerate() {
                        ui.push_id(i, |ui| {
                            for (label, x) in [
                                ("Distância do início", &mut o.start),
                                ("Largura", &mut o.width),
                                ("Peitoril", &mut o.sill),
                                ("Altura", &mut o.height),
                            ] {
                                ui.horizontal(|ui| {
                                    ui.label(label);
                                    ui.add(egui::DragValue::new(x).speed(0.01).suffix(" m"));
                                });
                            }
                            if ui.button("Excluir abertura").clicked() {
                                remove = Some(i);
                            }
                            ui.separator();
                        });
                    }
                    if let Some(i) = remove {
                        wall.openings.remove(i);
                    }
                    if ui.button("Inserir abertura").clicked() {
                        wall.openings.push(Opening {
                            start: 0.2,
                            width: 0.9,
                            sill: 0.,
                            height: 2.1,
                        });
                    }
                });
                apply = ui.button("Aplicar alterações").clicked();
            });
        if apply && self.apply_wall(wall.clone()) {
            return;
        }
        if open {
            self.wall_editor = Some(wall);
        }
    }
}
