use crate::model::annotation::Annotation;
use crate::model::document::PageEntry;

const MAX_UNDO_DEPTH: usize = 200;

/// Reversible command representing one discrete user edit.
#[derive(Debug, Clone)]
pub enum EditCommand {
    AddAnnotation(Annotation),
    RemoveAnnotation(Annotation),
    UpdateAnnotation {
        before: Annotation,
        after: Annotation,
    },
    ReorderPages {
        from: usize,
        to: usize,
    },
    RotatePage {
        page_index: usize,
        delta_deg: i32,
    },
    DeletePage {
        page_index: usize,
        page: PageEntry,
        removed_annotations: Vec<Annotation>,
    },
    InsertPage {
        page_index: usize,
        page: PageEntry,
    },
    InsertMergedPages {
        insert_at: usize,
        pages: Vec<PageEntry>,
    },
}

/// Bounded undo/redo stack for non-destructive editing.
#[derive(Debug, Default)]
pub struct UndoStack {
    undo_buf: Vec<EditCommand>,
    redo_buf: Vec<EditCommand>,
}

impl UndoStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, cmd: EditCommand) {
        self.redo_buf.clear();
        self.undo_buf.push(cmd);
        if self.undo_buf.len() > MAX_UNDO_DEPTH {
            self.undo_buf.remove(0);
        }
    }

    pub fn pop_undo(&mut self) -> Option<EditCommand> {
        let cmd = self.undo_buf.pop()?;
        self.redo_buf.push(cmd.clone());
        Some(cmd)
    }

    pub fn pop_redo(&mut self) -> Option<EditCommand> {
        let cmd = self.redo_buf.pop()?;
        self.undo_buf.push(cmd.clone());
        Some(cmd)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_buf.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_buf.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo_buf.clear();
        self.redo_buf.clear();
    }
}
