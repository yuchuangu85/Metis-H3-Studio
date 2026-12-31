use super::*;

mod components;
mod controls;
mod job_actions;
mod pages;
mod workspace;
pub(super) use workspace::Panels;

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
        #[cfg(test)]
        self.renders.root.set(self.renders.root.get() + 1);
        let started = self.frame_stats.as_ref().map(|_| std::time::Instant::now());
        self.sync_model_snapshot(cx);
        if self.models.refresh_patch {
            self.refresh_recipe(window, cx);
        }
        self.sync_preview_video();
        let shell = self.shell(window, cx);
        if let (Some(stats), Some(start)) = (&mut self.frame_stats, started) {
            stats.record(
                self.workspace.page,
                self.preview.playing && self.preview.video_visible(),
                start,
            );
        }
        shell
    }
}
