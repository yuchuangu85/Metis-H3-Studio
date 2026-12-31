use super::*;

mod audio;
mod board;
pub(super) mod brush;
mod compare;
mod jobs;
mod masks;
mod media;
mod notifications;
mod settings;

impl Studio {
    /// Switch the top-level work area and restore its default panel layout.
    /// Panel toggles remain available afterwards, so the defaults are only a
    /// starting point rather than a restriction.
    pub(in crate::ui) fn go_workspace(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.mask_editor.drag.is_some() {
            self.release_brush(cx);
        }
        if !self.workspace.activate(page) {
            return;
        }
        self.preview.maximized = false;
        cx.notify();
    }

    /// Settings, guide and the expanded task list are utility surfaces. They
    /// keep the previous workspace so Back returns to where the user was.
    pub(in crate::ui) fn open_aux(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.mask_editor.drag.is_some() {
            self.release_brush(cx);
        }
        self.workspace.open_aux(page);
        if page == Page::Jobs {
            self.jobs.page_index = 0;
        }
        self.preview.maximized = false;
        cx.notify();
    }

    pub(in crate::ui) fn back_to_workspace(&mut self, cx: &mut Context<Self>) {
        self.go_workspace(self.workspace.last_workspace, cx);
    }
}
