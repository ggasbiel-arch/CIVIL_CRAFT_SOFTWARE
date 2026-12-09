use crate::{Project, documentation::Sheet, navigation::Workspace};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MasterItem {
    Text {
        at: [f64; 2],
        size_pt: f64,
        text: String,
    },
    Line {
        start: [f64; 2],
        end: [f64; 2],
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasterLayout {
    pub id: String,
    pub name: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub items: Vec<MasterItem>,
}
impl MasterLayout {
    pub fn blank(id: String) -> Self {
        Self {
            id,
            name: "Prancha-mestre".into(),
            width_mm: 420.,
            height_mm: 297.,
            items: vec![],
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        let inside = |[x, y]: [f64; 2]| {
            (0. ..=self.width_mm).contains(&x) && (0. ..=self.height_mm).contains(&y)
        };
        if self.id.trim().is_empty()
            || self.name.trim().is_empty()
            || !(100. ..=2000.).contains(&self.width_mm)
            || !(100. ..=2000.).contains(&self.height_mm)
        {
            return Err("Informe nome e formato de papel entre 100 e 2000 mm.".into());
        }
        for item in &self.items {
            let valid = match item {
                MasterItem::Text { at, size_pt, text } => {
                    inside(*at) && (4. ..=144.).contains(size_pt) && !text.trim().is_empty()
                }
                MasterItem::Line { start, end } => inside(*start) && inside(*end) && start != end,
            };
            if !valid {
                return Err("Revise as coordenadas e o conteúdo do item mestre.".into());
            }
        }
        Ok(())
    }
    pub fn fit_sheet(&self, sheet: &mut Sheet) -> Result<(), String> {
        if sheet.placements.iter().any(|p| {
            p.x_mm + p.width_mm > self.width_mm + 1e-6
                || p.y_mm + p.height_mm > self.height_mm + 1e-6
        }) {
            return Err(format!(
                "Um quadro da prancha {} ultrapassaria o papel.",
                sheet.number
            ));
        }
        sheet.width_mm = self.width_mm;
        sheet.height_mm = self.height_mm;
        sheet.master_id = Some(self.id.clone());
        Ok(())
    }
}
impl Workspace {
    pub fn set_master(&mut self, m: MasterLayout) -> Result<(), String> {
        m.validate()?;
        for s in &self.sheets {
            if s.master_id.as_deref() == Some(&m.id) {
                m.fit_sheet(&mut s.clone())?;
            }
        }
        for s in &mut self.sheets {
            if s.master_id.as_deref() == Some(&m.id) {
                m.fit_sheet(s)?;
            }
        }
        if let Some(i) = self.masters.iter().position(|v| v.id == m.id) {
            self.masters[i] = m;
        } else {
            self.masters.push(m);
        }
        Ok(())
    }
    pub fn master_for(&self, s: &Sheet) -> Option<&MasterLayout> {
        self.masters
            .iter()
            .find(|m| Some(&m.id) == s.master_id.as_ref())
    }
}
pub fn field_text(template: &str, project: &Project, sheet: &Sheet) -> String {
    let values = [
        ("{projeto}", project.name.as_str()),
        ("{prancha}", sheet.number.as_str()),
        ("{título}", sheet.title.as_str()),
        ("{revisão}", project.information.revision.as_str()),
    ];
    let mut result = String::new();
    let mut tail = template;
    while let Some(i) = tail.find('{') {
        result.push_str(&tail[..i]);
        tail = &tail[i..];
        if let Some((token, value)) = values.iter().find(|(token, _)| tail.starts_with(token)) {
            result.push_str(value);
            tail = &tail[token.len()..];
        } else {
            result.push('{');
            tail = &tail[1..];
        }
    }
    result.push_str(tail);
    result
}
