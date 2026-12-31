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
        if j.status == Status::Done
            && let Some(path) = j.output.as_deref()
        {
            actions = if j.request.mode == Mode::RefModBake {
                refmod_actions(actions, &j.id, path, !self.board.shots.is_empty(), cx)
            } else {
                media_actions(actions, j, path, self.form.family, cx)
            };
        }
        if !gallery {
            return actions
                .child(self.reuse_button(j, cx))
                .child(self.delete_work_button(j, cx));
        }
        if j.request.mode != Mode::RefModBake
            && let Some(path) = j.output.as_deref()
        {
            for m in [Mode::SeedVR2, Mode::RelayVSR] {
                actions = actions.child(btn(
                    format!("post-{}-{m:?}", j.id),
                    m.name(),
                    false,
                    cx,
                    use_as_source(path.to_owned(), m),
                ));
            }
        }
        actions
    }

    pub(super) fn delete_work_button(&self, j: &Job, cx: &Context<Self>) -> Div {
        let id = &j.id;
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
                .on_click(cx.listener(delete_job_on_click(j)))
                .child(glyph(IconName::Trash, 14., color))
                .child(tr!("ui.delete_work")),
        )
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
}

fn use_as_source(
    source: PathBuf,
    mode: Mode,
) -> impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) {
    move |u, w, cx| {
        u.mode(mode, w, cx);
        if u.form.mode != mode {
            return;
        }
        u.form.workflow.source = Some(source.clone());
        u.go_workspace(Page::Create, cx);
    }
}

fn refmod_actions(
    mut actions: Div,
    id: &str,
    path: &Path,
    has_shots: bool,
    cx: &Context<Studio>,
) -> Div {
    actions = actions.child(primary_btn(
        format!("apply-{id}"),
        tr!("ui.apply_refmod"),
        cx,
        use_as_source(path.to_owned(), Mode::RefModVideo),
    ));
    if has_shots {
        let board_path = path.to_owned();
        actions = actions.child(btn(
            format!("mount-board-{id}"),
            tr!("ui.mount_refmod_board"),
            false,
            cx,
            move |u, _, cx| {
                u.mount_refmod_on_board(board_path.clone(), cx);
            },
        ));
    }
    actions
}

fn media_actions(
    mut actions: Div,
    j: &Job,
    path: &Path,
    family: ModelFamily,
    cx: &Context<Studio>,
) -> Div {
    let image = backend::image_output(&j.request);
    let open_path = path.to_owned();
    actions = actions.child(primary_btn(
        format!("open-{}", j.id),
        if image {
            tr!("ui.view_image")
        } else {
            tr!("ui.play_video")
        },
        cx,
        move |u, _, cx| u.open(&open_path, image, cx),
    ));
    if image {
        actions = image_actions(actions, &j.id, path, family, cx);
    }
    if family.supports_mode(Mode::Reference) {
        let drive_path = path.to_owned();
        actions = actions.child(btn(
            format!("audio-drive-{}", j.id),
            tr!("audio.drive"),
            false,
            cx,
            move |u, w, cx| {
                u.start_audio_drive(drive_path.clone(), w, cx);
            },
        ));
    }
    if !image {
        for (button, label, mix) in [
            (
                format!("replace-audio-{}", j.id),
                tr!("audio.replace"),
                false,
            ),
            (format!("mix-audio-{}", j.id), tr!("audio.mix"), true),
        ] {
            let source = path.to_owned();
            actions = actions.child(btn(button, label, false, cx, move |u, _, cx| {
                u.remux_job_audio(source.clone(), mix, cx)
            }));
        }
    }
    actions
}

fn image_actions(
    mut actions: Div,
    id: &str,
    path: &Path,
    family: ModelFamily,
    cx: &Context<Studio>,
) -> Div {
    let image_button =
        |button: String,
         label: &'static str,
         on_click: fn(&mut Studio, PathBuf, &mut Window, &mut Context<Studio>)| {
            let source = path.to_owned();
            btn(button, label, false, cx, move |u, w, cx| {
                on_click(u, source.clone(), w, cx)
            })
        };
    if family.supports_endpoints(Mode::FirstLast) {
        actions = actions.child(image_button(
            format!("as-first-{id}"),
            tr!("ui.use_as_first"),
            |u, path, w, cx| u.use_image_as_endpoint(path, true, w, cx),
        ));
    }
    if family.supports_last_frame(Mode::FirstLast) {
        actions = actions.child(image_button(
            format!("as-last-{id}"),
            tr!("ui.use_as_last"),
            |u, path, w, cx| u.use_image_as_endpoint(path, false, w, cx),
        ));
    }
    if family.supports_mode(Mode::Reference) {
        actions = actions.child(image_button(
            format!("as-ref-{id}"),
            tr!("ui.use_as_ref"),
            Studio::use_image_as_reference,
        ));
    }
    if family.supports_mode(Mode::RefModBake) {
        actions = actions.child(image_button(
            format!("bake-refmod-{id}"),
            tr!("ui.bake_refmod"),
            Studio::bake_refmod_from_image,
        ));
    }
    actions
}

pub(super) fn delete_job_on_click(
    j: &Job,
) -> impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + use<> {
    let id = j.id.clone();
    let (title, detail, notice) = delete_confirmation(j);
    move |u, _, w, cx| {
        u.confirm_delete_job(
            id.clone(),
            title.clone(),
            detail.clone(),
            notice.clone(),
            w,
            cx,
        );
    }
}

fn delete_confirmation(j: &Job) -> (String, String, String) {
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
