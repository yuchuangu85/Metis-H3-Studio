use gpui_kit::{component::ActiveTheme, prelude::FluentBuilder};

use super::*;
use crate::queue::Job;

const SIDEBAR_WIDTH: f32 = 184.;
const BODY_PADDING: f32 = 20.;
const GALLERY_GAP: f32 = 12.;
const GALLERY_TARGET_WIDTH: f32 = 224.;

fn gallery_columns(window_width: f32) -> u16 {
    let available = window_width - SIDEBAR_WIDTH - 2. * BODY_PADDING;
    (((available + GALLERY_GAP) / (GALLERY_TARGET_WIDTH + GALLERY_GAP)).floor() as u16).max(3)
}
fn col() -> Div {
    div().flex().flex_col().gap_3()
}
fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn card(cx: &Context<Studio>) -> Div {
    col()
        .p_4()
        .rounded_lg()
        .bg(cx.theme().group_box)
        .border_1()
        .border_color(cx.theme().border)
}
fn label(cx: &Context<Studio>, t: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(t.into())
}
fn title(t: &'static str) -> Div {
    div().text_2xl().child(t)
}
fn btn(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    on: bool,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let hover = if on {
        theme.button_primary_hover
    } else {
        theme.button_secondary_hover
    };
    div()
        .id(id.into())
        .px_3()
        .py_2()
        .rounded_md()
        .cursor_pointer()
        .text_sm()
        .bg(if on {
            theme.button_primary
        } else {
            theme.button_secondary
        })
        .text_color(if on {
            theme.button_primary_foreground
        } else {
            theme.button_secondary_foreground
        })
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(move |u, _, w, cx| f(u, w, cx)))
        .child(text.into())
}
fn num(cx: &Context<Studio>, name: &'static str, f: &Entity<InputState>) -> Div {
    col()
        .w(px(106.))
        .gap_1()
        .child(label(cx, name))
        .child(Input::new(f))
}
impl Studio {
    fn choose_row(
        &self,
        slot: Slot,
        name: &'static str,
        p: Option<&Path>,
        cx: &Context<Self>,
    ) -> Div {
        let val = shown(p);
        row()
            .child(btn(
                format!("pick-{name}"),
                name,
                false,
                cx,
                move |u, _, cx| u.choose(slot, cx),
            ))
            .child(div().flex_1().min_w_0().text_sm().child(val))
    }
    fn preferences(&self, cx: &Context<Self>) -> Div {
        let mut modes = row().flex_wrap();
        for (mode, name) in [
            (Appearance::Dark, "深色模式"),
            (Appearance::Light, "亮色模式"),
        ] {
            modes = modes.child(btn(
                format!("appearance-{mode:?}"),
                name,
                self.appearance == mode,
                cx,
                move |u, w, cx| u.set_appearance(mode, w, cx),
            ));
        }
        col().child(title("设置")).child(
            card(cx)
                .child("界面外观")
                .child(label(
                    cx,
                    "选择工作台的配色。立即生效，下次启动沿用；不会改变作品或任务参数。",
                ))
                .child(modes),
        )
    }

    fn guide(&self, cx: &Context<Self>) -> Div {
        let sections = super::guide::SECTIONS;
        let mut tabs = row().flex_wrap();
        for (i, section) in sections.iter().enumerate() {
            tabs = tabs.child(btn(
                format!("guide-tab-{i}"),
                section.title,
                i == self.guide_index,
                cx,
                move |u, _, cx| {
                    u.guide_index = i;
                    cx.notify()
                },
            ));
        }
        let section = &sections[self.guide_index];
        col()
            .child(title("参数说明"))
            .child(label(
                cx,
                "按工作流查看参数的作用和使用条件。这里只提供说明，不会修改当前任务。",
            ))
            .child(tabs)
            .child(
                card(cx)
                    .child(title(section.title))
                    .children(section.entries.iter().map(|(name, desc)| {
                        col()
                            .gap_1()
                            .py_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(*name)
                            .child(label(cx, *desc))
                    })),
            )
    }
    fn setup(&self, cx: &Context<Self>) -> Div {
        let mut inventory = card(cx).child(title("权重清单")).child(label(
            cx,
            "按文件路径和大小检查，不代表权重数值验证。视频 VAE 的 INT8 / FP16 二选一。",
        ));
        for path in [
            backend::FL,
            backend::RF,
            backend::VIGGLE,
            backend::VIGGLE_EDIT,
            backend::IM,
            backend::TE,
            backend::AV,
            backend::VV,
            backend::FV,
            backend::IV,
            backend::FAST,
        ] {
            let size = self
                .settings
                .models
                .join(path)
                .metadata()
                .ok()
                .filter(|m| m.is_file() && m.len() > 0)
                .map(|m| format!("{:.2} GB", m.len() as f64 / 1e9))
                .unwrap_or_else(|| "未找到".into());
            inventory = inventory.child(
                row()
                    .justify_between()
                    .child(label(cx, path))
                    .child(label(cx, size)),
            );
        }
        col()
            .child(title("引擎与模型"))
            .child(label(
                cx,
                "模型保存在本机。已有 ComfyUI 模型库可直接选择，无需复制。",
            ))
            .child(
                card(cx)
                    .child(self.choose_row(
                        Slot::Engine,
                        "选择 mmh3",
                        Some(&self.settings.engine),
                        cx,
                    ))
                    .child(self.choose_row(
                        Slot::Models,
                        "模型根目录",
                        Some(&self.settings.models),
                        cx,
                    ))
                    .child(self.choose_row(
                        Slot::Outputs,
                        "作品输出目录",
                        Some(&self.settings.outputs),
                        cx,
                    )),
            )
            .when(!self.mode.upscale(), |p| p.child(self.download_panel(cx)))
            .child(inventory)
    }
    fn review_download(&mut self, cx: &mut Context<Self>) {
        match crate::download::plan(
            &self.settings.models,
            &Request {
                mode: self.mode,
                fast: self.fast,
                advanced: self.workflow.clone(),
                references: self.refs.clone(),
                ..Default::default()
            },
        ) {
            Ok(v) if v.is_empty() => self.notice = "所需文件均已存在；未重新校验外部文件".into(),
            Ok(v) => {
                self.notice.clear();
                self.download_review = Some((self.settings.models.clone(), v));
            }
            Err(e) => self.notice = e,
        }
        cx.notify()
    }
    fn download_panel(&self, cx: &Context<Self>) -> Div {
        let (active, msg) = self.downloads.snapshot();
        let mut panel =
            card(cx).child(label(cx, "按当前创作模式补齐权重 · 官方 Hugging Face 文件"));
        if active {
            panel = panel.child(btn(
                "stop-download",
                "取消下载（保留进度）",
                false,
                cx,
                |u, _, cx| {
                    u.downloads.cancel();
                    cx.notify()
                },
            ));
        } else if let Some((root, items)) = &self.download_review {
            let root = root.clone();
            let items = items.clone();
            let size = items.iter().map(|e| e.bytes).sum::<u64>();
            panel = panel.child(label(
                cx,
                format!(
                    "目标：{} · {} 个文件 · 清单总大小 {:.2} GB。下载不覆盖已有文件。",
                    root.display(),
                    items.len(),
                    size as f64 / 1e9
                ),
            ));
            for e in &items {
                panel = panel.child(label(cx, e.path.clone()));
            }
            let has_viggle = items
                .iter()
                .any(|e| e.path == backend::VIGGLE || e.path == backend::VIGGLE_EDIT);
            panel = panel.child(
                row()
                    .when(has_viggle, |r| {
                        r.child(btn(
                            "viggle-license",
                            "Viggle 模型许可",
                            false,
                            cx,
                            |_, _, _| {
                                if let Ok(mut c) = Command::new("/usr/bin/open")
                                    .arg("https://huggingface.co/Viggle/Viggle-Remake")
                                    .spawn()
                                {
                                    std::thread::spawn(move || c.wait());
                                }
                            },
                        ))
                    })
                    .child(btn(
                        "download-license",
                        "查看模型许可",
                        false,
                        cx,
                        |_, _, _| {
                            if let Ok(mut c) = Command::new("/usr/bin/open")
                                .arg(
                                    "https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE",
                                )
                                .spawn()
                            {
                                std::thread::spawn(move || c.wait());
                            }
                        },
                    ))
                    .child(btn(
                        "confirm-download",
                        "确认许可并下载",
                        true,
                        cx,
                        move |u, _, cx| {
                            u.download_review = None;
                            u.notice = u
                                .downloads
                                .start(root.clone(), items.clone())
                                .err()
                                .unwrap_or_default();
                            cx.notify()
                        },
                    ))
                    .child(btn("skip-download", "返回", false, cx, |u, _, cx| {
                        u.download_review = None;
                        cx.notify()
                    })),
            );
        } else {
            panel = panel.child(btn(
                "plan-download",
                format!("检查「{}」所需下载", self.mode.name()),
                false,
                cx,
                |u, _, cx| u.review_download(cx),
            ));
        }
        let profile = match self.mode {
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip if self.fast => Some("fasth3"),
            Mode::TextVideo if !self.fast => Some("h3"),
            Mode::ViggleSwap if self.workflow.viggle_edit => Some("edit"),
            Mode::ViggleSwap => Some("swap"),
            _ => None,
        };
        if !active
            && !self.verifying_weights
            && let Some(profile) = profile
        {
            panel = panel.child(btn(
                "verify-production",
                format!("离线校验生产权重 · {profile}"),
                false,
                cx,
                move |u, _, cx| u.verify_weights(profile, cx),
            ));
        }
        if !msg.is_empty() {
            panel = panel.child(label(cx, msg))
        };
        panel
    }
    fn create(&self, cx: &Context<Self>) -> Div {
        let mut modes = row().flex_wrap();
        for m in [
            Mode::TextVideo,
            Mode::FirstLast,
            Mode::Reference,
            Mode::Image,
            Mode::ViggleSwap,
            Mode::Replace,
            Mode::Repaint,
            Mode::SeedVR2,
            Mode::RelayVSR,
            Mode::RefModBake,
            Mode::RefModVideo,
            Mode::LongClip,
        ] {
            modes = modes.child(btn(
                format!("mode-{m:?}"),
                m.name(),
                m == self.mode,
                cx,
                move |u, w, cx| u.mode(m, w, cx),
            ));
        }
        let mut prompt = card(cx)
            .on_drop(cx.listener(|u, drag: &ExternalPaths, _, cx| {
                let paths = drag.paths();
                match u.mode {
                    Mode::FirstLast | Mode::LongClip => {
                        if let Some(p) = paths.first() {
                            u.first = Some(p.clone())
                        }
                        if let Some(p) = paths.get(1) {
                            u.last = Some(p.clone())
                        }
                        u.notice = "已按顺序填入首尾帧；入队前将检查格式".into();
                    }
                    Mode::Image | Mode::Reference => {
                        u.refs.extend_from_slice(paths);
                        u.notice = format!("已加入 {} 个参考素材", paths.len());
                    }
                    Mode::Repaint
                    | Mode::ViggleSwap
                    | Mode::Replace
                    | Mode::SeedVR2
                    | Mode::RelayVSR => {
                        for p in paths {
                            let ext = p
                                .extension()
                                .and_then(|s| s.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase();
                            match ext.as_str() {
                                "mp4" | "m4v" | "mov"
                                    if u.mode == Mode::Repaint && u.workflow.source.is_some() =>
                                {
                                    if u.workflow.mask.is_none() {
                                        u.workflow.mask = Some(p.clone())
                                    } else {
                                        u.notice =
                                            "素材已齐，请用选择按钮指定要替换的源片或蒙版".into()
                                    }
                                }
                                "mp4" | "m4v" | "mov" => u.workflow.source = Some(p.clone()),
                                "png" | "jpg" | "jpeg" if u.mode.upscale() => {
                                    u.workflow.source = Some(p.clone())
                                }
                                "png" | "jpg" | "jpeg" if u.mode == Mode::Repaint => {
                                    u.workflow.mask = Some(p.clone())
                                }
                                "png" | "jpg" | "jpeg"
                                    if matches!(u.mode, Mode::ViggleSwap | Mode::Replace) =>
                                {
                                    if u.mode == Mode::ViggleSwap {
                                        u.refs.push(p.clone())
                                    } else {
                                        u.refs = vec![p.clone()]
                                    }
                                }
                                _ => {
                                    u.notice = "请选择视频或对应模式的图片素材".into();
                                }
                            }
                        }
                    }
                    Mode::RefModBake => u.refs.extend_from_slice(paths),
                    Mode::RefModVideo => {
                        u.workflow.source = paths.first().cloned();
                    }
                    Mode::TextVideo => {
                        u.notice = "使用素材请先切换至首尾帧、多模态参考或 H3 生图".into();
                    }
                }
                cx.notify()
            }))
            .child(label(cx, "01    创作方式"))
            .child(modes)
            .child(label(cx, "02    输入 · 本地素材可拖入"))
            .when(
                !(self.mode.upscale() || self.mode == Mode::RefModBake),
                |p| p.child(Textarea::new(&self.prompt)),
            );
        if matches!(self.mode, Mode::FirstLast | Mode::LongClip) {
            prompt = prompt
                .child(self.choose_row(Slot::First, "选择首帧", self.first.as_deref(), cx))
                .child(self.choose_row(Slot::Last, "选择尾帧", self.last.as_deref(), cx));
            if self.first.is_some() || self.last.is_some() {
                prompt = prompt.child(btn("clear-fl", "清除首尾帧", false, cx, |u, _, cx| {
                    u.first = None;
                    u.last = None;
                    cx.notify()
                }));
            }
        }
        if matches!(self.mode, Mode::Repaint | Mode::Replace | Mode::ViggleSwap)
            || self.mode.upscale()
        {
            prompt = prompt.child(self.choose_row(
                Slot::Source,
                if self.mode.upscale() {
                    "源图像或视频"
                } else {
                    "源视频"
                },
                self.workflow.source.as_deref(),
                cx,
            ));
        }
        match self.mode{
            Mode::RefModBake=>prompt=prompt.child(label(cx, "按顺序添加图像、短视频或声音。单成员写 v4，多个成员写 v5；视频只取画面，声音请单独添加。")),
            Mode::RefModVideo=>prompt=prompt.child(label(cx, "使用本地 v4 / v5 RefMod，不需要原素材。可叠加模块并分别调节强度。")).child(self.choose_row(Slot::Source,"选择 RefMod",self.workflow.source.as_deref(),cx)),
            Mode::Repaint=>prompt=prompt.child(label(cx, "不选蒙版时编辑整片；有蒙版时黑保留、白重绘。PNG/JPEG 或逐帧视频蒙版；采样时约束源片 latent，导出时合成像素边缘。")).child(self.choose_row(Slot::Mask,"图像或视频蒙版",self.workflow.mask.as_deref(),cx)),
            Mode::ViggleSwap=>prompt=prompt.child(label(cx, "Swap 与 Edit 使用不同的专用 INT8 权重和六步配方。可选锚帧须按角色图顺序填写，如 none,12；留空则只作角色参考。未验生产画质。")).child(num(cx, "锚帧", &self.pins)),
            Mode::Replace=>prompt=prompt.child(label(cx, "Ref2VA 经典换人，不是 Viggle Remake。用 <Video 1> 指定动作来源，<Picture 1> 指定新角色。")).child(self.choose_row(Slot::Character,"角色参考图",self.refs.first().map(|p|p.as_path()),cx)),
            Mode::LongClip=>prompt=prompt.child(label(cx, "联合去噪：各窗共用音视频时间线，每步融合，最后只解码一次。接力：每窗可用 || 指定剧情。")).child(row().child(num(cx, "总帧数",&self.frames)).child(num(cx, "每窗帧数",&self.window_frames)).child(num(cx, "重叠帧数",&self.overlap))),
            _=>{}
        }
        if !self.mode.upscale() && self.mode != Mode::RefModBake {
            let mut controls = row().child(label(cx, "成片后自动超分"));
            for (i, m) in [None, Some(Mode::RelayVSR), Some(Mode::SeedVR2)]
                .into_iter()
                .enumerate()
            {
                controls = controls.child(btn(
                    format!("post-model-{i}"),
                    m.map_or("关闭", Mode::name),
                    self.workflow.post_upscale == m,
                    cx,
                    move |u, _, cx| {
                        if u.workflow.post_upscale != m {
                            u.workflow.post_upscale = m;
                            u.workflow.weights = None;
                            u.workflow.helper = m.and_then(crate::upscale::built_helper);
                        }
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(controls);
        }
        let sr_mode = if self.mode.upscale() {
            Some(self.mode)
        } else {
            self.workflow.post_upscale
        };
        if let Some(m) = sr_mode {
            prompt=prompt.child(label(cx, if m==Mode::SeedVR2{"实验性 MLX · 按快照识别 SeedVR2 3B / 7B / 7B Sharp。选择 seedvr2-package-smoke 与已下载的本地快照。"}else{"实验性 MLX · RelayVSR BF16。选择 relayvsr-smoke 与已转换的本地快照。"}))
                .child(self.choose_row(Slot::Helper,"MLX 执行程序",self.workflow.helper.as_deref(),cx))
                .child(self.choose_row(Slot::Weights,"MLX 权重目录",self.workflow.weights.as_deref(),cx))
                .child(row().child(label(cx, "图像输出 PNG；视频保留帧数和音轨")).child(btn("sr2","2×",self.workflow.scale==2,cx,|u,_,cx|{u.workflow.scale=2;cx.notify()})).child(btn("sr4","4×",self.workflow.scale==4,cx,|u,_,cx|{u.workflow.scale=4;cx.notify()})));
        }
        if matches!(self.mode, Mode::RefModVideo | Mode::RefModBake) {
            let mut weights = row().child(label(
                cx,
                if self.mode == Mode::RefModBake {
                    "写入成员保留率"
                } else {
                    "主模块强度"
                },
            ));
            for n in [15, 40, 70, 100] {
                weights = weights.child(btn(
                    format!("ref-strength-{n}"),
                    format!("{n}%"),
                    self.workflow.ref_strength == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.ref_strength = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(weights);
            if self.mode == Mode::RefModVideo {
                prompt = prompt.child(btn(
                    "more-refmods",
                    "叠加其他模块…",
                    false,
                    cx,
                    |u, _, cx| u.choose(Slot::Modules, cx),
                ));
                for (i, (p, level)) in self.workflow.extra_modules.iter().enumerate() {
                    let mut r = row().child(label(cx, p.display().to_string()));
                    for n in [15, 40, 70, 100] {
                        r = r.child(btn(
                            format!("extra-mod-{i}-{n}"),
                            format!("{n}%"),
                            *level == n,
                            cx,
                            move |u, _, cx| {
                                if let Some(m) = u.workflow.extra_modules.get_mut(i) {
                                    m.1 = n;
                                }
                                cx.notify()
                            },
                        ));
                    }
                    prompt = prompt.child(r.child(btn(
                        format!("rm-mod-{i}"),
                        "移除",
                        false,
                        cx,
                        move |u, _, cx| {
                            if i < u.workflow.extra_modules.len() {
                                u.workflow.extra_modules.remove(i);
                            }
                            cx.notify()
                        },
                    )));
                }
            }
        }
        if self.mode == Mode::Repaint {
            prompt = prompt.child(btn(
                "facefix",
                "局部精修 · 按蒙版裁剪放大",
                self.workflow.facefix,
                cx,
                |u, _, cx| {
                    u.workflow.facefix = !u.workflow.facefix;
                    cx.notify()
                },
            ));
            let mut r = row().child(label(cx, "重绘强度"));
            for n in [25, 50, 75, 85, 100] {
                r = r.child(btn(
                    format!("denoise-{n}"),
                    format!("{n}%"),
                    self.workflow.denoise == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.denoise = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(r);
            if self.workflow.mask.is_some() {
                prompt = prompt.child(btn(
                    "clear-mask",
                    "清除蒙版 · 整片重绘",
                    false,
                    cx,
                    |u, _, cx| {
                        u.workflow.mask = None;
                        cx.notify()
                    },
                ));
            }
        }
        if self.mode == Mode::LongClip {
            prompt = prompt.child(
                row()
                    .child(btn(
                        "joint",
                        "联合去噪",
                        self.workflow.joint_window,
                        cx,
                        |u, _, cx| {
                            u.workflow.joint_window = true;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "carry",
                        "逐窗接力",
                        !self.workflow.joint_window,
                        cx,
                        |u, _, cx| {
                            u.workflow.joint_window = false;
                            cx.notify()
                        },
                    )),
            );
        }
        if self.mode == Mode::ViggleSwap {
            prompt = prompt.child(
                row()
                    .child(btn(
                        "use-swap",
                        "Swap 换人",
                        !self.workflow.viggle_edit,
                        cx,
                        |u, _, cx| {
                            u.workflow.viggle_edit = false;
                            u.download_review = None;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "use-edit",
                        "Edit 编辑",
                        self.workflow.viggle_edit,
                        cx,
                        |u, _, cx| {
                            u.workflow.viggle_edit = true;
                            u.download_review = None;
                            cx.notify()
                        },
                    )),
            );
            for (name, sizes) in [
                (
                    "0.38 MP",
                    [(832, 480), (480, 832), (704, 544), (544, 704), (608, 608)],
                ),
                (
                    "0.57 MP",
                    [(1024, 576), (576, 1024), (864, 640), (640, 864), (768, 768)],
                ),
            ] {
                let mut r = row().child(label(cx, name));
                for ((x, y), ratio) in sizes.into_iter().zip(["16:9", "9:16", "4:3", "3:4", "1:1"])
                {
                    r = r.child(btn(
                        format!("viggle-{x}-{y}"),
                        ratio,
                        self.width.read(cx).value().as_ref() == x.to_string()
                            && self.height.read(cx).value().as_ref() == y.to_string(),
                        cx,
                        move |u, w, cx| {
                            u.width = field(x, w, cx);
                            u.height = field(y, w, cx);
                            cx.notify()
                        },
                    ));
                }
                prompt = prompt.child(r);
            }
            let mut opts = row().child(label(cx, "锚帧释放阈值"));
            for n in [0, 50, 85, 90, 100] {
                opts = opts.child(btn(
                    format!("pin-until-{n}"),
                    format!("{n}%"),
                    self.workflow.keyframe_until == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.keyframe_until = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(opts);
        }
        if sr_mode == Some(Mode::RelayVSR) {
            let mut presets = row().child(label(cx, "关键帧间隔"));
            for n in [1, 7, 15, 31] {
                presets = presets.child(btn(
                    format!("relay-{n}"),
                    format!("{n} 帧"),
                    self.workflow.relay_interval == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.relay_interval = n;
                        cx.notify()
                    },
                ));
            }
            let mut detail = row().child(label(cx, "残差细节"));
            for n in [0, 50, 85, 100] {
                detail = detail.child(btn(
                    format!("detail-{n}"),
                    format!("{n}%"),
                    self.workflow.relay_detail == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.relay_detail = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt
                .child(presets)
                .child(detail)
                .child(num(cx, "超分种子", &self.seed));
        } else if sr_mode == Some(Mode::SeedVR2) {
            let mut windows = row().child(label(cx, "时窗（帧）"));
            for n in [1, 5, 9, 13] {
                windows = windows.child(btn(
                    format!("srw-{n}"),
                    n.to_string(),
                    self.workflow.sr_window == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.sr_window = n;
                        cx.notify()
                    },
                ));
            }
            let mut tiles = row().child(label(cx, "图块 / 重叠 px"));
            for (n, k) in [(128, 16), (256, 32), (512, 64)] {
                tiles = tiles.child(btn(
                    format!("srt-{n}"),
                    format!("{n}/{k}"),
                    self.workflow.tile_size == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.tile_size = n;
                        u.workflow.tile_overlap = k;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt
                .child(windows)
                .child(tiles)
                .child(num(cx, "超分种子", &self.seed));
            prompt = prompt.child(
                row()
                    .child(btn(
                        "seed-quant",
                        if self.workflow.seed_fp16 {
                            "FP16 权重"
                        } else {
                            "INT8 权重"
                        },
                        true,
                        cx,
                        |u, _, cx| {
                            u.workflow.seed_fp16 = !u.workflow.seed_fp16;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "seed-color",
                        "LAB 色彩校正",
                        !self.workflow.no_color_correct,
                        cx,
                        |u, _, cx| {
                            u.workflow.no_color_correct = !u.workflow.no_color_correct;
                            cx.notify()
                        },
                    )),
            );
        }
        if matches!(
            self.mode,
            Mode::Reference | Mode::Image | Mode::RefModBake | Mode::ViggleSwap | Mode::Repaint
        ) {
            prompt = prompt.child(
                row()
                    .child(btn(
                        "add-ref",
                        "添加参考素材…",
                        false,
                        cx,
                        |u, _, cx| u.choose(Slot::References, cx),
                    ))
                    .child(label(
                        cx,
                        if self.mode == Mode::Image {
                            "可选 · PNG / JPEG"
                        } else {
                            if self.mode == Mode::Repaint {
                                "选填：最多 6 张图、1 个参考视频、1 段音频；使用 Ref2VA 重绘"
                            } else if self.mode == Mode::ViggleSwap {
                                "按顺序添加角色参考图（PNG / JPEG）"
                            } else {
                                "按选择顺序编号，可分别添加图像、音频、H.264 MP4"
                            }
                        },
                    )),
            );
            for (i, p) in self.refs.iter().enumerate() {
                prompt = prompt.child(
                    row()
                        .child(label(cx, format!("{:02}   {}", i + 1, p.display())))
                        .when(i > 0, |r| {
                            r.child(btn(
                                format!("up-ref-{i}"),
                                "↑",
                                false,
                                cx,
                                move |u, w, cx| {
                                    if i < u.refs.len() {
                                        u.refs.swap(i - 1, i);
                                        u.clear_pins(w, cx);
                                    }
                                    cx.notify()
                                },
                            ))
                        })
                        .when(i + 1 < self.refs.len(), |r| {
                            r.child(btn(
                                format!("down-ref-{i}"),
                                "↓",
                                false,
                                cx,
                                move |u, w, cx| {
                                    if i + 1 < u.refs.len() {
                                        u.refs.swap(i, i + 1);
                                        u.clear_pins(w, cx);
                                    }
                                    cx.notify()
                                },
                            ))
                        })
                        .child(btn(
                            format!("rm-ref-{i}"),
                            "移除",
                            false,
                            cx,
                            move |u, w, cx| {
                                if i < u.refs.len() {
                                    u.refs.remove(i);
                                    u.clear_pins(w, cx);
                                }
                                cx.notify()
                            },
                        )),
                );
            }
        }
        let mut spec = card(cx).child(
            row()
                .justify_between()
                .child(label(cx, "03    画布与采样"))
                .child(btn(
                    "adv",
                    if self.advanced {
                        "切换新手模式"
                    } else {
                        "切换专业模式"
                    },
                    self.advanced,
                    cx,
                    |u, _, cx| {
                        u.advanced = !u.advanced;
                        cx.notify()
                    },
                )),
        );
        let timed = self.mode == Mode::TextVideo && self.workflow.duration_seconds.is_some();
        if self.mode == Mode::TextVideo {
            if timed {
                let selected = self.seconds.read(cx).value().parse::<u32>().ok();
                let mut times = row().flex_wrap().child(label(cx, "成片时长"));
                for sec in crate::timed::DURATIONS {
                    let name = if sec >= 120 {
                        format!("{} 分钟", sec / 60)
                    } else {
                        format!("{sec} 秒")
                    };
                    times = times.child(btn(
                        format!("duration-{sec}"),
                        name,
                        selected == Some(sec),
                        cx,
                        move |u, w, cx| {
                            u.seconds = field(sec, w, cx);
                            cx.notify()
                        },
                    ));
                }
                let mut sizes = row().flex_wrap().child(label(cx, "横屏分辨率"));
                for h in crate::timed::HEIGHTS {
                    let (_, (width, _)) = crate::timed::sizes(h).unwrap();
                    sizes = sizes.child(btn(
                        format!("height-{h}"),
                        format!("{h}p"),
                        self.height.read(cx).value().as_ref() == h.to_string(),
                        cx,
                        move |u, w, cx| {
                            u.width = field(width, w, cx);
                            u.height = field(h, w, cx);
                            cx.notify()
                        },
                    ));
                }
                spec = spec.child(times).child(sizes).child(label(
                    cx,
                    "24 fps。长片自动分窗接力；1080p 和长时长会显著增加生成时间。",
                ));
                if self.advanced {
                    spec = spec.child(
                        row()
                            .child(num(cx, "时长 · 秒", &self.seconds))
                            .child(label(cx, "5–300 秒"))
                            .child(btn(
                                "manual-canvas",
                                "切换原生帧数设置",
                                false,
                                cx,
                                |u, w, cx| {
                                    u.manual_canvas(w, cx);
                                    cx.notify()
                                },
                            )),
                    );
                }
            } else {
                spec = spec.child(btn(
                    "timed-canvas",
                    "使用时长和分辨率预设",
                    false,
                    cx,
                    |u, w, cx| {
                        u.timed_preset(5, 480, w, cx);
                        cx.notify()
                    },
                ));
            }
        }
        if self.advanced {
            let mut fields = row().flex_wrap();
            if !timed {
                fields = fields.child(num(cx, "宽度 px", &self.width)).child(num(
                    cx,
                    "高度 px",
                    &self.height,
                ));
                if !matches!(self.mode, Mode::Image | Mode::LongClip) {
                    fields = fields.child(num(cx, "帧数 · 24fps", &self.frames));
                }
            }
            spec = spec.child(
                fields
                    .when(self.mode != Mode::ViggleSwap, |p| {
                        p.child(num(cx, "步数", &self.steps))
                    })
                    .child(num(cx, "随机种子", &self.seed)),
            );
            if !self.fast && self.mode != Mode::ViggleSwap {
                spec =
                    spec.child(self.choose_row(Slot::Lora, "选择 LoRA", self.lora.as_deref(), cx));
                if self.lora.is_some() {
                    spec = spec.child(btn("clear-lora", "清除 LoRA", false, cx, |u, _, cx| {
                        u.lora = None;
                        cx.notify()
                    }));
                }
            }
        } else {
            spec = spec.child(label(
                cx,
                format!(
                    "{} × {}   /   {} 步   /   {}",
                    self.width.read(cx).value(),
                    self.height.read(cx).value(),
                    self.steps.read(cx).value(),
                    if self.mode == Mode::Image {
                        "静态图像".to_string()
                    } else if timed {
                        format!("{} 秒 · 24 fps", self.seconds.read(cx).value())
                    } else {
                        format!("{} 帧 · 24 fps", self.frames.read(cx).value())
                    }
                ),
            ));
        }
        if matches!(
            self.mode,
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip
        ) {
            let patch_present = backend::file(&self.settings.models.join(backend::FAST));
            spec = spec.child(
                row()
                    .flex_wrap()
                    .child(btn(
                        "recipe",
                        if self.fast {
                            "恢复基础配方"
                        } else {
                            "使用 FastH3 · 4 步"
                        },
                        self.fast,
                        cx,
                        |u, w, cx| {
                            u.download_review = None;
                            u.fast = !u.fast;
                            u.steps = field(if u.fast { 4 } else { 20 }, w, cx);
                            u.lora = None;
                            cx.notify()
                        },
                    ))
                    .child(label(
                        cx,
                        if self.fast && patch_present {
                            "已找到 VSA 补丁"
                        } else if self.fast {
                            "缺少 FastH3 VSA 补丁（2.70 GB）"
                        } else {
                            "基础模型 · 无补丁"
                        },
                    ))
                    .when(self.fast && !patch_present, |row| {
                        row.child(btn(
                            "review-fast-patch",
                            "查看所需下载",
                            false,
                            cx,
                            |u, _, cx| {
                                u.page = Page::Setup;
                                u.review_download(cx);
                            },
                        ))
                    }),
            );
        }
        col()
            .child(title("创作工作台"))
            .child(label(cx, "选择生成方式，写下画面与声音，再交给本地 GPU。"))
            .child(label(
                cx,
                "全部工作流只在本机执行；专用 Viggle 六步和 Ref2VA 经典换人是不同配方。",
            ))
            .child(prompt)
            .when(
                !(self.mode.upscale() || self.mode == Mode::RefModBake),
                |p| p.child(spec),
            )
            .child(
                row()
                    .child(btn(
                        "submit",
                        "加入生成队列   →",
                        true,
                        cx,
                        |u, _, cx| u.submit(cx),
                    ))
                    .child(btn("setup", "检查模型", false, cx, |u, _, cx| {
                        u.page = Page::Setup;
                        cx.notify()
                    })),
            )
    }
    fn board(&self, cx: &Context<Self>) -> Div {
        let mut pane=col().child(title("分镜故事板")).child(label(cx, "将工作台当前配方保存为镜头，按顺序逐镜生成独立文件。不会拼接成片或自动保持角色连续性。"));
        let mut actions = row().child(btn(
            "shot-add",
            "保存当前工作台为一镜",
            true,
            cx,
            |u, _, cx| {
                let res = u.request(cx).and_then(|r| {
                    if !(r.mode.upscale() || r.mode == Mode::RefModBake)
                        && r.prompt.trim().is_empty()
                    {
                        return Err("请先在创作工作台填写提示词".into());
                    }
                    crate::board::edit(&u.state_dir, &mut u.shots, |v| v.push(r))
                });
                u.notice = res.err().unwrap_or_else(|| "镜头已保存".into());
                cx.notify();
            },
        ));
        if !self.shots.is_empty() {
            actions = actions.child(btn(
                "shot-submit",
                "整板加入队列",
                false,
                cx,
                |u, _, cx| {
                    match u.queue.submit_batch(u.settings.clone(), u.shots.clone()) {
                        Ok(ids) => {
                            u.notice = format!("{} 个镜头已入队", ids.len());
                            u.page = Page::Jobs
                        }
                        Err(e) => u.notice = e,
                    };
                    cx.notify()
                },
            ));
        }
        pane = pane.child(actions);
        if self.shots.is_empty() {
            pane = pane.child(card(cx).child(label(
                cx,
                "暂无镜头。先在工作台编辑提示词、素材和画布，再回到这里保存。",
            )));
        }
        for (i, r) in self.shots.iter().enumerate() {
            let shot = r.clone();
            let mut bar = row().child(btn(
                format!("shot-load-{i}"),
                "复制到工作台",
                false,
                cx,
                move |u, w, cx| u.load(&shot, w, cx),
            ));
            for (label, diff) in [("上移", -1isize), ("下移", 1), ("移除", 0)] {
                let dest = i as isize + diff;
                if dest < 0 || dest >= self.shots.len() as isize {
                    continue;
                }
                bar = bar.child(btn(
                    format!("shot-{diff}-{i}"),
                    label,
                    false,
                    cx,
                    move |u, _, cx| {
                        let res = crate::board::edit(&u.state_dir, &mut u.shots, |v| {
                            if diff == 0 {
                                v.remove(i);
                            } else {
                                v.swap(i, dest as usize)
                            }
                        });
                        u.notice = res.err().unwrap_or_default();
                        cx.notify()
                    },
                ));
            }
            pane = pane.child(
                card(cx)
                    .child(label(
                        cx,
                        format!(
                            "镜头 {:02}   /   {}   /   {}",
                            i + 1,
                            r.mode.name(),
                            if r.mode.upscale() {
                                format!("{}×", r.advanced.scale)
                            } else if r.mode == Mode::RefModBake {
                                "RefMod".into()
                            } else {
                                format!("{} × {}", r.width, r.height)
                            }
                        ),
                    ))
                    .child(r.prompt.chars().take(350).collect::<String>())
                    .child(bar),
            );
        }
        pane
    }
    fn job_actions(&self, j: &Job, gallery: bool, cx: &Context<Self>) -> Div {
        let r = j.request.clone();
        let mut actions = row().flex_wrap().child(btn(
            format!("reuse-{}", j.id),
            "复用参数",
            false,
            cx,
            move |u, w, cx| u.load(&r, w, cx),
        ));
        if matches!(j.status, Status::Running | Status::Queued) {
            let id = j.id.clone();
            actions = actions.child(btn(
                format!("cancel-{id}"),
                "取消任务",
                false,
                cx,
                move |u, _, cx| {
                    u.notice = u
                        .queue
                        .cancel(&id)
                        .err()
                        .unwrap_or_else(|| "已请求取消".into());
                    cx.notify()
                },
            ));
        }
        if let Some(p) = j
            .output
            .clone()
            .filter(|_| j.status == Status::Done && j.request.mode == Mode::RefModBake)
        {
            actions = actions.child(btn(
                format!("apply-{}", j.id),
                "用于生成视频",
                true,
                cx,
                move |u, w, cx| {
                    u.mode(Mode::RefModVideo, w, cx);
                    u.workflow.source = Some(p.clone());
                    u.page = Page::Create;
                    cx.notify()
                },
            ));
        }
        if let Some(p) = j
            .output
            .clone()
            .filter(|_| j.status == Status::Done && j.request.mode != Mode::RefModBake)
        {
            let image = backend::image_output(&j.request);
            actions = actions.child(btn(
                format!("open-{}", j.id),
                if image {
                    "查看图像"
                } else {
                    "播放成片"
                },
                true,
                cx,
                move |u, _, cx| u.open(&p, image, cx),
            ));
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
                        u.workflow.source = Some(src.clone());
                        u.page = Page::Create;
                        cx.notify()
                    },
                ));
            }
        }
        actions
    }

    fn job_specs(j: &Job) -> String {
        if j.request.mode.upscale() {
            format!(
                "{}× · {}",
                j.request.advanced.scale,
                if backend::image_output(&j.request) {
                    "PNG"
                } else {
                    "保留源片帧率"
                }
            )
        } else if j.request.mode == Mode::RefModBake {
            "可复用 RefMod".into()
        } else {
            format!(
                "{} × {}  ·  {} 步",
                j.request.width, j.request.height, j.request.steps
            )
        }
    }

    fn jobs_view(&self, cx: &Context<Self>) -> Div {
        let jobs = self.queue.jobs();
        let mut list = col().child(title("生成任务")).child(label(
            cx,
            "单 GPU 串行执行；可取消、查看后端日志或复用历史参数。",
        ));
        if jobs.is_empty() {
            return list.child(card(cx).child(label(cx, "队列为空。可在创作工作台提交任务。")));
        }
        for j in jobs.iter().take(120) {
            list = list.child(
                card(cx)
                    .child(
                        row()
                            .justify_between()
                            .child(label(
                                cx,
                                format!("{}   /   {}", status(j.status), j.request.mode.name()),
                            ))
                            .child(label(cx, Self::job_specs(j))),
                    )
                    .child(j.request.prompt.chars().take(400).collect::<String>())
                    .child(label(
                        cx,
                        j.message
                            .lines()
                            .rev()
                            .take(4)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ))
                    .child(self.job_actions(j, false, cx)),
            );
        }
        if jobs.len() > 120 {
            list = list.child(label(cx, format!("显示最近 120 条，共 {} 条", jobs.len())));
        }
        list
    }

    fn gallery(&self, window_width: f32, cx: &Context<Self>) -> Div {
        let jobs = self.queue.jobs();
        let done = jobs.iter().filter(|j| j.status == Status::Done);
        let count = done.clone().count();
        let pane = col().child(title("作品画廊")).child(label(
            cx,
            format!("{} 件已完成 · 仅显示通过校验的作品与参考模块。", count),
        ));
        if count == 0 {
            return pane.child(card(cx).child(label(cx, "还没有已完成的作品。")));
        }
        let mut grid = div()
            .grid()
            .grid_cols(gallery_columns(window_width))
            .gap(px(GALLERY_GAP))
            .w_full();
        for j in done.take(120) {
            let poster = j
                .settings
                .outputs
                .join(".metis-previews")
                .join(format!("{}.jpg", j.id));
            let mut cover = div()
                .w_full()
                .aspect_ratio(16. / 9.)
                .flex_shrink_0()
                .rounded_md()
                .overflow_hidden()
                .bg(cx.theme().background)
                .flex()
                .items_center()
                .justify_center();
            if poster.is_file() {
                cover = cover.child(img(poster).size_full().object_fit(ObjectFit::Contain));
            } else {
                cover = cover.child(label(
                    cx,
                    if j.request.mode == Mode::RefModBake {
                        "参考模块 · RefMod"
                    } else {
                        "暂无预览"
                    },
                ));
            }
            let tile = card(cx)
                .min_w_0()
                .p_2()
                .gap_2()
                .child(cover)
                .child(label(cx, j.request.mode.name()).truncate())
                .child(label(cx, Self::job_specs(j)).truncate())
                .child(
                    div()
                        .text_sm()
                        .line_clamp(2)
                        .child(j.request.prompt.chars().take(400).collect::<String>()),
                )
                .child(label(cx, j.message.lines().last().unwrap_or("").to_owned()).truncate())
                .child(div().flex_1())
                .child(self.job_actions(j, true, cx));
            grid = grid.child(tile);
        }
        pane.child(grid).when(count > 120, |p| {
            p.child(label(cx, format!("显示最近 120 条，共 {count} 条")))
        })
    }
}
impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let nav_button = |p, t: &'static str| {
            btn(
                format!("nav-{t}"),
                t,
                self.page == p,
                cx,
                move |u, _, cx| {
                    u.page = p;
                    u.notice.clear();
                    cx.notify()
                },
            )
        };
        let nav = col().gap_2().children(
            [
                (Page::Create, "创作工作台"),
                (Page::Board, "分镜故事板"),
                (Page::Jobs, "生成任务"),
                (Page::Library, "作品画廊"),
                (Page::Setup, "引擎与模型"),
            ]
            .into_iter()
            .map(|(p, t)| nav_button(p, t)),
        );
        let utilities = col()
            .gap_2()
            .pt_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(nav_button(Page::Guide, "参数说明"))
            .child(nav_button(Page::Preferences, "设置"));
        let content = match self.page {
            Page::Preferences => self.preferences(cx),
            Page::Guide => self.guide(cx),
            Page::Create => self.create(cx),
            Page::Setup => self.setup(cx),
            Page::Board => self.board(cx),
            Page::Jobs => self.jobs_view(cx),
            Page::Library => self.gallery(window.viewport_size().width.into(), cx),
        };
        let mut body = col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p(px(BODY_PADDING))
            .child(
                div()
                    .id("studio-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content),
            );
        if !self.notice.is_empty() {
            body = body.child(
                div()
                    .bg(cx.theme().muted)
                    .p_3()
                    .rounded_md()
                    .text_sm()
                    .child(self.notice.clone()),
            );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                TitleBar::new()
                    .bg(cx.theme().background)
                    .border_color(cx.theme().background)
                    .text_color(cx.theme().foreground)
                    .child(div().text_sm().child("Metis H3 Studio")),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .bg(cx.theme().background)
                    .text_color(cx.theme().foreground)
                    .child(
                        col()
                            .w(px(SIDEBAR_WIDTH))
                            .flex_shrink_0()
                            .h_full()
                            .bg(cx.theme().sidebar)
                            .p_4()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().link)
                                    .child("METIS   /   LOCAL"),
                            )
                            .child(title("H3 Studio"))
                            .child(label(cx, "音视频创作工作台"))
                            .child(nav)
                            .child(div().flex_1())
                            .child(utilities),
                    )
                    .child(body),
            )
    }
}

#[cfg(test)]
mod gallery_tests {
    use super::{BODY_PADDING, GALLERY_GAP, GALLERY_TARGET_WIDTH, SIDEBAR_WIDTH, gallery_columns};
    #[test]
    fn adapts_to_window_not_library_size() {
        for (width, expected) in [(810., 3), (1120., 3), (1200., 4), (1440., 5), (1920., 7)] {
            assert_eq!(gallery_columns(width), expected);
        }
        let four = SIDEBAR_WIDTH + 2. * BODY_PADDING + 4. * GALLERY_TARGET_WIDTH + 3. * GALLERY_GAP;
        assert_eq!(gallery_columns(four - 1.), 3);
        assert_eq!(gallery_columns(four), 4);
    }
}
