//! GPUI still visits the layout ancestors of a notified view. Give the costly
//! siblings their own fixed bounds so their layout, paint and handlers can be
//! reused. A normal Studio notification invalidates all panels (selection,
//! theme, snapshot, edits); a progress tick or a video frame targets one only.
use super::*;

type Draw = fn(&mut Studio, f32, &mut Context<Studio>) -> Div;

pub(super) struct Panel {
    owner: WeakEntity<Studio>,
    extent: Cell<f32>,
    draw: Draw,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.owner
            .update(cx, |studio, cx| {
                (self.draw)(studio, self.extent.get(), cx).size_full()
            })
            .unwrap_or_else(|_| div())
    }
}

pub(in crate::ui) struct Panels {
    pub(super) title: Entity<Panel>,
    pub(super) toolbar: Entity<Panel>,
    pub(super) status: Entity<Panel>,
    pub(super) browser: Entity<Panel>,
    pub(super) inspector: Entity<Panel>,
    pub(super) dock: Entity<Panel>,
    pub(super) board: Entity<Panel>,
    pub(super) history: Entity<Panel>,
    pub(super) detail: Entity<Panel>,
    pub(super) playback: Entity<Panel>,
    pub(super) generation: Entity<Panel>,
}

impl Panels {
    pub(in crate::ui) fn new(cx: &mut Context<Studio>) -> Self {
        let owner = cx.entity();
        let mut panel = |draw: Draw| {
            cx.new(|cx| {
                cx.observe(&owner, |_, _, cx| cx.notify()).detach();
                Panel {
                    owner: owner.downgrade(),
                    extent: Cell::new(0.),
                    draw,
                }
            })
        };
        Self {
            title: panel(|u, _, cx| div().child(u.titlebar(cx))),
            toolbar: panel(|u, width, cx| u.toolbar(width, cx)),
            status: panel(|u, _, cx| u.status_bar(cx)),
            browser: panel(|u, width, cx| u.browser_panel(width, cx)),
            inspector: panel(|u, width, cx| u.inspector_panel(width, cx)),
            dock: panel(|u, height, cx| {
                if u.workspace.queue_open {
                    u.queue_dock(height, cx)
                } else {
                    u.queue_strip(cx)
                }
            }),
            board: panel(|u, _, cx| u.storyboard_panel(cx)),
            history: panel(|u, _, cx| u.jobs_list(cx)),
            detail: panel(|u, width, cx| u.jobs_detail(width, cx)),
            playback: panel(|u, width, cx| {
                if u.preview.video_visible() {
                    u.refresh_preview_frame(cx);
                }
                u.viewer_content(width, cx)
            }),
            generation: panel(|u, width, cx| u.viewer_content(width, cx)),
        }
    }

    pub(in crate::ui) fn progress(&self, page: Page, cx: &mut App) {
        match page {
            Page::Jobs => cx.notify(self.detail.entity_id()),
            Page::Create | Page::Board => cx.notify(self.generation.entity_id()),
            _ => {}
        }
    }

    pub(super) fn playback_changed(&self, cx: &mut App) {
        cx.notify(self.playback.entity_id());
    }
}

// Pass only the dimension used by the original panel builder. It is part of
// the cached bounds, so dragging a splitter still relays the exact new size.
pub(super) fn cached(
    panel: &Entity<Panel>,
    extent: f32,
    style: StyleRefinement,
    cx: &App,
) -> AnyElement {
    panel.read(cx).extent.set(extent);
    panel.clone().cached(style).into_any_element()
}

pub(super) fn side(panel: &Entity<Panel>, width: f32, cx: &App) -> AnyElement {
    cached(
        panel,
        width,
        StyleRefinement::default()
            .w(px(width))
            .h_full()
            .flex_shrink_0(),
        cx,
    )
}

pub(super) fn strip(panel: &Entity<Panel>, height: f32, cx: &App) -> AnyElement {
    cached(
        panel,
        height,
        StyleRefinement::default()
            .w_full()
            .h(px(height))
            .flex_shrink_0(),
        cx,
    )
}
