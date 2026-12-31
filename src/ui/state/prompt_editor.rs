use super::*;
use crate::prompt_templates::{
    self, CustomPromptTemplate, InsertMode, PromptContext, ResolvedTemplate, TemplateScope,
};

fn editor_textarea(
    placeholder: &'static str,
    w: &mut Window,
    cx: &mut Context<Studio>,
) -> Entity<TextareaState> {
    cx.new(|cx| {
        let mut state = TextareaState::new(w, cx).placeholder(placeholder);
        state.set_scrollbar_renderer(Some(prompt_scrollbar()));
        state
    })
}

pub(in crate::ui) struct PromptEditorState {
    pub(in crate::ui) open: bool,
    pub(in crate::ui) text: Entity<TextareaState>,
    pub(in crate::ui) scope: TemplateScope,
    pub(in crate::ui) insert_mode: InsertMode,
    pub(in crate::ui) selected_id: Option<String>,
    pub(in crate::ui) adding: bool,
    pub(in crate::ui) confirm_clear: bool,
    pub(in crate::ui) new_title: Entity<InputState>,
    pub(in crate::ui) new_for_current_mode: bool,
    pub(in crate::ui) form_error: Option<String>,
    pub(in crate::ui) custom_templates: Vec<CustomPromptTemplate>,
    pub(in crate::ui) _subscriptions: Vec<Subscription>,
}

impl PromptEditorState {
    pub(super) fn new(state_dir: &Path, w: &mut Window, cx: &mut Context<Studio>) -> Self {
        let text = editor_textarea(tr!("common.prompt_placeholder"), w, cx);
        let new_title = cx.new(|cx| {
            InputState::new(w, cx).placeholder(tr!("ui.prompt_editor_template_title_placeholder"))
        });
        let observe_text = cx.observe(&text, |_, _, cx| cx.notify());
        Self {
            open: false,
            text,
            scope: TemplateScope::CurrentMode,
            insert_mode: InsertMode::Replace,
            selected_id: None,
            adding: false,
            confirm_clear: false,
            new_title,
            new_for_current_mode: true,
            form_error: None,
            custom_templates: prompt_templates::load(state_dir),
            _subscriptions: vec![observe_text],
        }
    }
}

impl Studio {
    pub(in crate::ui) fn prompt_context(&self, cx: &Context<Self>) -> PromptContext {
        let parse_u32 = |entity: &Entity<InputState>, fallback: u32| {
            entity
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .unwrap_or(fallback)
        };
        let duration_seconds =
            if self.form.supports_duration() && self.form.workflow.duration_seconds.is_some() {
                let selected = if self.form.custom_duration
                    || self
                        .form
                        .duration_select
                        .read(cx)
                        .selected_value()
                        .is_some_and(|v| v == "custom")
                {
                    parse_u32(&self.form.seconds, 5)
                } else {
                    self.form
                        .duration_select
                        .read(cx)
                        .selected_value()
                        .and_then(|v| v.parse::<u32>().ok())
                        .unwrap_or_else(|| parse_u32(&self.form.seconds, 5))
                };
                Some(selected)
            } else {
                None
            };
        PromptContext {
            family: self.form.family,
            mode: self.form.mode,
            duration_seconds,
            frames: parse_u32(&self.form.frames, 120),
            window: parse_u32(&self.form.window_frames, 73),
            overlap: parse_u32(&self.form.overlap, 5),
            joint_window: self.form.workflow.joint_window,
            pih3_dwd: self.form.workflow.pih3_dwd,
        }
    }

    pub(in crate::ui) fn open_prompt_editor(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let current = self.form.prompt.read(cx).value().to_string();
        self.prompt_editor.text.update(cx, |state, cx| {
            state.replace_all(current, w, cx);
        });
        self.prompt_editor.scope = TemplateScope::CurrentMode;
        self.prompt_editor.selected_id = None;
        self.prompt_editor.adding = false;
        self.prompt_editor.confirm_clear = false;
        self.prompt_editor.form_error = None;
        self.prompt_editor.open = true;
        let focus = self.prompt_editor.text.read(cx).focus_handle(cx);
        w.focus(&focus, cx);
        cx.notify();
    }

    pub(in crate::ui) fn close_prompt_editor(&mut self, cx: &mut Context<Self>) {
        self.prompt_editor.open = false;
        self.prompt_editor.adding = false;
        self.prompt_editor.confirm_clear = false;
        self.prompt_editor.form_error = None;
        cx.notify();
    }

    pub(in crate::ui) fn apply_prompt_editor(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let edited = self.prompt_editor.text.read(cx).value().to_string();
        self.form.prompt.update(cx, |state, cx| {
            state.replace_all(edited, w, cx);
        });
        self.prompt_editor.open = false;
        self.prompt_editor.adding = false;
        self.prompt_editor.confirm_clear = false;
        self.prompt_editor.form_error = None;
        cx.notify();
    }

    pub(in crate::ui) fn select_prompt_template(
        &mut self,
        template: &ResolvedTemplate,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt_editor.selected_id = Some(template.id.clone());
        let mode = self.prompt_editor.insert_mode;
        self.apply_template_into_editor(&template.text, mode, w, cx);
    }

    pub(in crate::ui) fn apply_template_into_editor(
        &mut self,
        text: &str,
        mode: InsertMode,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt_editor.confirm_clear = false;
        let existing = self.prompt_editor.text.read(cx).value().to_string();
        let next = prompt_templates::apply_template_text(&existing, text, mode);
        self.prompt_editor.text.update(cx, |state, cx| {
            state.replace_all(next, w, cx);
        });
        let focus = self.prompt_editor.text.read(cx).focus_handle(cx);
        w.focus(&focus, cx);
        cx.notify();
    }

    pub(in crate::ui) fn insert_next_time_range(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut ctx = self.prompt_context(cx);
        if ctx.duration_seconds.is_none() && self.form.supports_duration() {
            let seconds = (ctx.frames / 24).clamp(1, 300);
            self.sync_duration_from_script(seconds, w, cx);
            ctx = self.prompt_context(cx);
        }
        let existing = self.prompt_editor.text.read(cx).value().to_string();
        let snippet = prompt_templates::next_time_range_snippet(&existing, ctx);
        if snippet.is_empty() {
            return;
        }
        let next = if existing.trim().is_empty() {
            snippet
        } else {
            format!("{existing}{snippet}")
        };
        self.prompt_editor.text.update(cx, |state, cx| {
            state.replace_all(next, w, cx);
        });
        let focus = self.prompt_editor.text.read(cx).focus_handle(cx);
        w.focus(&focus, cx);
        cx.notify();
    }

    pub(in crate::ui) fn start_add_prompt_template(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt_editor.adding = true;
        self.prompt_editor.confirm_clear = false;
        self.prompt_editor.form_error = None;
        self.prompt_editor.new_for_current_mode = true;
        self.prompt_editor.new_title = cx.new(|cx| {
            InputState::new(w, cx).placeholder(tr!("ui.prompt_editor_template_title_placeholder"))
        });
        let focus = self.prompt_editor.new_title.read(cx).focus_handle(cx);
        w.focus(&focus, cx);
        cx.notify();
    }

    pub(in crate::ui) fn save_custom_prompt_template(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.prompt_editor.new_title.read(cx).value().to_string();
        let text = self.prompt_editor.text.read(cx).value().to_string();
        let mode = self
            .prompt_editor
            .new_for_current_mode
            .then_some(self.form.mode);
        let mut updated = self.prompt_editor.custom_templates.clone();
        match prompt_templates::add_custom(&mut updated, &title, &text, mode) {
            Ok(added) => match prompt_templates::save(&self.state_dir, &updated) {
                Ok(()) => {
                    self.prompt_editor.custom_templates = updated;
                    self.prompt_editor.selected_id = Some(added.id);
                    self.prompt_editor.adding = false;
                    self.prompt_editor.form_error = None;
                    let focus = self.prompt_editor.text.read(cx).focus_handle(cx);
                    w.focus(&focus, cx);
                }
                Err(error) => {
                    self.prompt_editor.form_error = Some(error);
                }
            },
            Err(error) => {
                self.prompt_editor.form_error = Some(error);
            }
        }
        cx.notify();
    }

    pub(in crate::ui) fn delete_custom_prompt_template(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) {
        let mut updated = self.prompt_editor.custom_templates.clone();
        if !prompt_templates::delete_custom(&mut updated, id) {
            return;
        }
        match prompt_templates::save(&self.state_dir, &updated) {
            Ok(()) => {
                self.prompt_editor.custom_templates = updated;
                if self.prompt_editor.selected_id.as_deref() == Some(id) {
                    self.prompt_editor.selected_id = None;
                }
            }
            Err(error) => {
                self.prompt_editor.form_error = Some(error);
            }
        }
        cx.notify();
    }

    pub(in crate::ui) fn can_sync_script_duration(&self, seconds: u32) -> bool {
        (1..=300).contains(&seconds)
            && self.form.supports_duration()
            && self
                .form
                .max_duration_seconds()
                .is_none_or(|max| seconds <= max)
    }

    pub(in crate::ui) fn sync_duration_from_script(
        &mut self,
        seconds: u32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !(1..=300).contains(&seconds) || !self.form.supports_duration() {
            return;
        }
        if self
            .form
            .max_duration_seconds()
            .is_some_and(|max| seconds > max)
        {
            return;
        }
        let max_preset = self
            .form
            .family
            .max_preset_duration_seconds(self.form.mode, &self.form.workflow);
        let in_presets = crate::timed::DURATIONS.contains(&seconds)
            && max_preset.is_none_or(|max| seconds <= max);
        let custom = !in_presets;
        self.form.workflow.duration_seconds = Some(seconds);
        self.form.custom_duration = custom;
        if seconds != 5 {
            self.form.workflow.sol_turbo = false;
        }
        self.set_seconds_value(seconds, w, cx);
        let value = if custom {
            "custom".to_owned()
        } else {
            seconds.to_string()
        };
        let family = self.form.family;
        let mode = self.form.mode;
        let items = Self::duration_options(family, mode, &self.form.workflow);
        self.form.duration_select.update(cx, |state, cx| {
            state.set_items(items, w, cx);
            state.set_selected_value(&value, w, cx);
        });
        let frames = if family == ModelFamily::LtxVideo {
            crate::ltx::frames_for_seconds(seconds)
        } else {
            seconds * 24
        };
        self.set_frames_value(frames, w, cx);
        cx.notify();
    }
}
