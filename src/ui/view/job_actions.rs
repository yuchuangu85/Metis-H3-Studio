use super::components::*;
use super::*;
use crate::queue::Job;
use gpui_kit::{
    assets::IconName,
    component::{ActiveTheme, WindowExt, notification::Notification},
};

impl Studio {
    pub(super) fn reuse_button(&self, j: &Job, cx: &Context<Self>) -> impl IntoElement {
        let r = j.request.clone();
        btn(
            format!("reuse-{}", j.id),
            tr!("ui.reuse"),
            false,
            cx,
            move |u, w, cx| u.load(&r, w, cx),
        )
    }

    pub(super) fn job_actions(&self, j: &Job, gallery: bool, cx: &Context<Self>) -> Div {
        let mut actions = row().flex_wrap();
        if matches!(j.status, Status::Running | Status::Queued) {
            let id = j.id.clone();
            actions = actions.child(btn(
                format!("cancel-{id}"),
                tr!("ui.cancel_task"),
                false,
                cx,
                move |u, _, cx| u.cancel_job(id.clone(), cx),
            ));
        }
        if let Some(p) = j
            .output
            .clone()
            .filter(|_| j.status == Status::Done && j.request.mode == Mode::RefModBake)
        {
            actions = actions.child(primary_btn(
                format!("apply-{}", j.id),
                tr!("ui.apply_refmod"),
                cx,
                move |u, w, cx| {
                    u.mode(Mode::RefModVideo, w, cx);
                    u.form.workflow.source = Some(p.clone());
                    u.go_workspace(Page::Create, cx);
                },
            ));
        }
        if let Some(p) = j
            .output
            .clone()
            .filter(|_| j.status == Status::Done && j.request.mode != Mode::RefModBake)
        {
            let image = backend::image_output(&j.request);
            actions = actions.child(primary_btn(
                format!("open-{}", j.id),
                if image {
                    tr!("ui.view_image")
                } else {
                    tr!("ui.play_video")
                },
                cx,
                move |u, _, cx| u.open(&p, image, cx),
            ));
        }
        if !gallery {
            actions = actions.child(self.reuse_button(j, cx));
        }
        if gallery
            && j.request.mode != Mode::RefModBake
            && let Some(p) = &j.output
        {
            for m in [Mode::SeedVR2, Mode::RelayVSR] {
                let src = p.clone();
                actions = actions.child(btn(
                    format!("post-{}-{m:?}", j.id),
                    m.name(),
                    false,
                    cx,
                    move |u, w, cx| {
                        u.mode(m, w, cx);
                        u.form.workflow.source = Some(src.clone());
                        u.go_workspace(Page::Create, cx);
                    },
                ));
            }
        }
        if !gallery {
            actions = actions.child(self.delete_work_button(j, cx));
        }
        actions
    }

    pub(super) fn delete_work_button(&self, j: &Job, cx: &Context<Self>) -> Div {
        let id = j.id.clone();
        let (title, detail, notice) = Self::delete_confirmation(j);
        let theme = cx.theme();
        let color = theme.button_danger_foreground;
        let hover = theme.button_danger_hover;
        div().child(
            row()
                .id(format!("delete-work-{id}"))
                .h(px(BUTTON_HEIGHT))
                .px_3()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.button_secondary)
                .cursor_pointer()
                .text_sm()
                .text_color(color)
                .hover(move |s| s.bg(hover))
                .on_click(cx.listener(move |u, _, w, cx| {
                    u.confirm_delete_job(
                        id.clone(),
                        title.clone(),
                        detail.clone(),
                        notice.clone(),
                        w,
                        cx,
                    );
                }))
                .child(glyph(IconName::Trash, 14., color))
                .child(tr!("ui.delete_work")),
        )
    }

    pub(super) fn delete_confirmation(j: &Job) -> (String, String, String) {
        if let Some(output) = &j.output {
            (
                tr!("ui.delete_work_title").to_owned(),
                tr!("ui.delete_work_detail", output.display().to_string()),
                tr!("ui.work_deleted").to_owned(),
            )
        } else if j.status == Status::Running {
            (
                tr!("ui.delete_task_title").to_owned(),
                tr!("ui.delete_task_running_detail").to_owned(),
                tr!("ui.task_deleted").to_owned(),
            )
        } else {
            (
                tr!("ui.delete_task_title").to_owned(),
                tr!("ui.delete_task_detail").to_owned(),
                tr!("ui.task_deleted").to_owned(),
            )
        }
    }

    pub(super) fn copy_prompt_button(&self, j: &Job, cx: &Context<Self>) -> impl IntoElement {
        let request = j.request.clone();
        btn(
            format!("copy-prompt-{}", j.id),
            tr!("ui.copy_prompt"),
            false,
            cx,
            move |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(request.prompt.clone()));
                window.push_notification(
                    Notification::success(tr!("ui.prompt_copied")).id::<CopiedToast>(),
                    cx,
                );
                cx.notify();
            },
        )
    }

    pub(super) fn job_specs(j: &Job) -> String {
        if j.request.mode.upscale() {
            format!(
                "{}× · {}",
                j.request.advanced.scale,
                if backend::image_output(&j.request) {
                    "PNG"
                } else {
                    tr!("ui.keep_fps")
                }
            )
        } else if j.request.mode == Mode::RefModBake {
            tr!("ui.reusable_refmod").into()
        } else {
            tr!(
                "ui.job_specs",
                j.request.width,
                j.request.height,
                j.request.steps
            )
        }
    }
    /// Split the combined spec line into independently aligned table columns.
    pub(super) fn job_spec_columns(r: &Request) -> (String, String) {
        if r.mode.upscale() {
            (
                format!("{}×", r.advanced.scale),
                if backend::image_output(r) {
                    "PNG".to_owned()
                } else {
                    tr!("ui.keep_fps").to_owned()
                },
            )
        } else if r.mode == Mode::RefModBake {
            (tr!("ui.reusable_refmod").to_owned(), String::new())
        } else {
            (
                format!("{} × {}", r.width, r.height),
                tr!("ui.job_steps", r.steps),
            )
        }
    }
}
