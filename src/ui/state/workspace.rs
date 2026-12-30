use super::*;
use std::{cell::Cell, rc::Rc};

pub(in crate::ui) struct WorkspaceState {
    pub(in crate::ui) page: Page,
    pub(in crate::ui) last_workspace: Page,
    pub(in crate::ui) browser_open: bool,
    pub(in crate::ui) inspector_open: bool,
    pub(in crate::ui) queue_open: bool,
    pub(in crate::ui) browser_width: Option<f32>,
    pub(in crate::ui) inspector_width: Option<f32>,
    pub(in crate::ui) queue_height: Option<f32>,
    pub(in crate::ui) layout_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::ui) browser_scroll: ScrollHandle,
    pub(in crate::ui) appearance: Appearance,
    pub(in crate::ui) settings_section: SettingsSection,
    pub(in crate::ui) setup_section: SetupSection,
    pub(in crate::ui) guide_index: usize,
    pub(in crate::ui) inspector_output_open: bool,
    pub(in crate::ui) inspector_sampling_open: bool,
    pub(in crate::ui) inspector_advanced_open: bool,
}

impl WorkspaceState {
    pub(super) fn new(appearance: Appearance) -> Self {
        Self {
            page: Page::Create,
            last_workspace: Page::Create,
            browser_open: true,
            inspector_open: true,
            queue_open: true,
            browser_width: None,
            inspector_width: None,
            queue_height: None,
            layout_bounds: Rc::new(Cell::new(None)),
            browser_scroll: ScrollHandle::default(),
            appearance,
            settings_section: SettingsSection::General,
            setup_section: SetupSection::MiniMaxH3,
            guide_index: 0,
            inspector_output_open: true,
            inspector_sampling_open: true,
            inspector_advanced_open: false,
        }
    }

    pub(super) fn activate(&mut self, page: Page) -> bool {
        if !page.workspace() {
            return false;
        }
        self.page = page;
        self.last_workspace = page;
        self.browser_open = page == Page::Create;
        self.inspector_open = true;
        self.queue_open = page == Page::Create;
        true
    }

    pub(super) fn open_aux(&mut self, page: Page) {
        if self.page.workspace() {
            self.last_workspace = self.page;
        }
        self.page = page;
    }
}

#[cfg(test)]
mod tests {
    use super::{Appearance, Page, WorkspaceState};

    #[test]
    fn nested_utility_pages_remember_the_workspace_and_restore_the_layout() {
        let mut state = WorkspaceState::new(Appearance::Light);
        assert!(state.browser_open && state.inspector_open && state.queue_open);
        assert!(state.activate(Page::Board));
        assert!(!state.browser_open && state.inspector_open && !state.queue_open);
        state.inspector_open = false;
        state.open_aux(Page::Jobs);
        state.open_aux(Page::Preferences);
        assert!(!state.activate(Page::Guide));
        assert_eq!(state.page, Page::Preferences);
        assert_eq!(state.last_workspace, Page::Board);
        assert!(state.activate(state.last_workspace));
        assert!(state.inspector_open);
        assert_eq!(state.appearance, Appearance::Light);
    }
}
