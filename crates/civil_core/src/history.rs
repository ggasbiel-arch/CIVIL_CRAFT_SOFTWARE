use crate::{Element, Project, geometry::Extrusion};

/// Each entry owns only the edited solid. Navigator, metadata and camera edits stay independent.
struct Edit {
    index: usize,
    before: Option<Extrusion>,
    after: Option<Extrusion>,
}

#[derive(Default)]
pub struct SolidHistory {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
}

impl Edit {
    fn apply(&self, project: &mut Project, forward: bool) {
        let (old, new) = if forward {
            (&self.before, &self.after)
        } else {
            (&self.after, &self.before)
        };
        match (old, new) {
            (Some(_), Some(s)) => project.elements[self.index] = Element::Extrusion(s.clone()),
            (None, Some(s)) => project
                .elements
                .insert(self.index, Element::Extrusion(s.clone())),
            (Some(_), None) => {
                project.elements.remove(self.index);
            }
            (None, None) => unreachable!(),
        }
    }
}

impl SolidHistory {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Existing ID selects an update/delete. New solids must have a unique ID.
    pub fn edit(
        &mut self,
        project: &mut Project,
        existing: Option<&str>,
        new: Option<Extrusion>,
    ) -> Result<(), String> {
        let (index, before) = if let Some(id) = existing {
            let index = project
                .elements
                .iter()
                .position(|e| e.id() == id)
                .ok_or("Sólido inexistente")?;
            let Element::Extrusion(s) = &project.elements[index] else {
                return Err("Elemento legado".into());
            };
            (index, Some(s.clone()))
        } else {
            (project.elements.len(), None)
        };
        if let Some(s) = &new {
            if let Some(old) = existing {
                if old != s.id {
                    return Err("ID deve ser preservado".into());
                }
            } else if project.elements.iter().any(|e| e.id() == s.id) {
                return Err("ID de sólido repetido".into());
            }
            let level = project
                .levels
                .iter()
                .find(|l| l.id == s.level_id)
                .ok_or("Pavimento inexistente")?;
            s.validate(level.elevation_m)?;
        }
        if before == new {
            return Ok(());
        }
        let edit = Edit {
            index,
            before,
            after: new,
        };
        edit.apply(project, true);
        self.undo.push(edit);
        self.redo.clear();
        Ok(())
    }
    pub fn undo(&mut self, project: &mut Project) {
        if let Some(edit) = self.undo.pop() {
            edit.apply(project, false);
            self.redo.push(edit);
        }
    }
    pub fn redo(&mut self, project: &mut Project) {
        if let Some(edit) = self.redo.pop() {
            edit.apply(project, true);
            self.undo.push(edit);
        }
    }
}
