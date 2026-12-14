use serde::{Deserialize, Serialize};
use super::cell::CellData;
use super::sheet::SheetData;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Action {
    SetCell {
        sheet_idx: usize,
        row: u32,
        col: u32,
        old_cell: Option<CellData>,
        new_cell: Option<CellData>,
    },
    SetRange {
        sheet_idx: usize,
        changes: Vec<(u32, u32, Option<CellData>, Option<CellData>)>,
    },
    /// Whole-sheet before/after copy, used by structural edits (insert, delete,
    /// merge). Simple and always correct.
    Snapshot {
        sheet_idx: usize,
        before: Box<SheetData>,
        after: Box<SheetData>,
    },
}

#[derive(Debug, Default)]
pub struct UndoRedoManager {
    undo_stack: Vec<Action>,
    redo_stack: Vec<Action>,
}

impl UndoRedoManager {
    pub fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn push(&mut self, action: Action) {
        self.undo_stack.push(action);
        self.redo_stack.clear();
    }

    pub fn pop_undo(&mut self) -> Option<Action> {
        let action = self.undo_stack.pop();
        if let Some(ref act) = action {
            self.redo_stack.push(act.clone());
        }
        action
    }

    pub fn pop_redo(&mut self) -> Option<Action> {
        let action = self.redo_stack.pop();
        if let Some(ref act) = action {
            self.undo_stack.push(act.clone());
        }
        action
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}
