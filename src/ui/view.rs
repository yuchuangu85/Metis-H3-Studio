use super::*;

mod components;
mod controls;
mod job_actions;
mod pages;
mod workspace;

impl Studio {
    fn page_title(&self) -> &'static str {
        match self.workspace.page {
            Page::Create => tr!("ui.workspace"),
            Page::Board => tr!("ui.storyboard"),
            Page::Jobs => tr!("ui.jobs"),
            Page::Library => tr!("ui.gallery"),
            Page::Setup => tr!("ui.engine_models"),
            Page::Guide => tr!("ui.guide"),
            Page::Preferences => tr!("ui.settings"),
        }
    }
}
impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.models.refresh_patch {
            self.refresh_recipe(window, cx);
        }
        self.sync_preview_video(window);
        self.shell(window, cx)
    }
}
