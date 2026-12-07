use crate::{Element, Project, geometry::Extrusion};

/// Each entry owns only the edited solid. Navigator, metadata and camera edits stay independent.
struct Edit {
    index: usize,
    before: Option<Element>,
    after: Option<Element>,
}

#[derive(Default)]
pub struct SolidHistory {
    undo: Vec<Vec<Edit>>,
    redo: Vec<Vec<Edit>>,
}

impl Edit {
    fn apply(&self, project: &mut Project, forward: bool) {
        let (old, new) = if forward {
            (&self.before, &self.after)
        } else {
            (&self.after, &self.before)
        };
        match (old, new) {
            (Some(_), Some(s)) => project.elements[self.index] = s.clone(),
            (None, Some(s)) => project.elements.insert(self.index, s.clone()),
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
        self.edit_element(project, existing, new.map(Element::Extrusion))
    }
    pub fn edit_element(
        &mut self,
        project: &mut Project,
        existing: Option<&str>,
        new: Option<Element>,
    ) -> Result<(), String> {
        let (index, before) = if let Some(id) = existing {
            let i = project
                .elements
                .iter()
                .position(|e| e.id() == id)
                .ok_or("Elemento inexistente")?;
            if new.as_ref().is_some_and(|s| s.id() != id) {
                return Err("ID deve ser preservado".into());
            }
            (i, Some(project.elements[i].clone()))
        } else {
            (project.elements.len(), None)
        };
        if before == new {
            return Ok(());
        }
        let edit = Edit {
            index,
            before,
            after: new,
        };
        edit.apply(project, true);
        if let Err(e) = project.validate() {
            edit.apply(project, false);
            return Err(e);
        }
        self.undo.push(vec![edit]);
        self.redo.clear();
        Ok(())
    }
    pub fn insert_batch(
        &mut self,
        project: &mut Project,
        items: Vec<Element>,
    ) -> Result<(), String> {
        self.replace_and_insert(project, None, items)
    }
    pub fn replace_and_insert(
        &mut self,
        project: &mut Project,
        replacement: Option<Element>,
        items: Vec<Element>,
    ) -> Result<(), String> {
        if items.is_empty() && replacement.is_none() {
            return Ok(());
        }
        let mut edits = vec![];
        if let Some(new) = replacement {
            let index = project
                .elements
                .iter()
                .position(|e| e.id() == new.id())
                .ok_or("Face a dividir não encontrada")?;
            edits.push(Edit {
                index,
                before: Some(project.elements[index].clone()),
                after: Some(new),
            });
        }
        let start = project.elements.len();
        edits.extend(items.into_iter().enumerate().map(|(i, e)| Edit {
            index: start + i,
            before: None,
            after: Some(e),
        }));
        for edit in &edits {
            edit.apply(project, true);
        }
        if let Err(e) = project.validate() {
            for edit in edits.iter().rev() {
                edit.apply(project, false);
            }
            return Err(e);
        }
        self.undo.push(edits);
        self.redo.clear();
        Ok(())
    }
    pub fn undo(&mut self, project: &mut Project) {
        if let Some(edit) = self.undo.pop() {
            for change in edit.iter().rev() {
                change.apply(project, false);
            }
            if project.validate().is_err() {
                for change in &edit {
                    change.apply(project, true);
                }
                self.undo.push(edit);
                return;
            }
            self.redo.push(edit);
        }
    }
    pub fn redo(&mut self, project: &mut Project) {
        if let Some(edit) = self.redo.pop() {
            for change in &edit {
                change.apply(project, true);
            }
            if project.validate().is_err() {
                for change in edit.iter().rev() {
                    change.apply(project, false);
                }
                self.redo.push(edit);
                return;
            }
            self.undo.push(edit);
        }
    }
}
