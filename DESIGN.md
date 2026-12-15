# Design

## Source of truth
Active for the macOS desktop UI. Implemented in Rust + GPUI. Primary files:
`src/ui/view/workspace.rs` (shell and workspaces), `src/ui/view.rs` (form controls,
inspector content, job actions), `src/ui/appearance.rs` (semantic palette).

## Brand
A quiet local video studio: neutral graphite in Dark, cool paper in Light, and a
restrained teal accent. Teal marks selection, focus, progress and the primary next
action; it is not applied to every icon. Preserve the native window controls.

## Product goals
Make the workbench, selected result and queue visible at the same time. Keep all
workflows, advanced options, model setup, storyboard actions, history and output
actions reachable without changing generation contracts or persisted data.

## Information architecture
The shell has three persistent work areas in the title bar:

- **生成 (Generate):** shot browser, viewer, properties inspector and queue dock.
- **故事板 (Storyboard):** viewer above a storyboard strip, plus properties and queue strip.
- **作品 (Works):** contact sheet plus a read-only information panel and queue strip.

Utility surfaces sit behind the title bar and return to the previous work area:

- the bottom status bar's engine indicator opens **引擎与模型 (Engine & Models)**;
- help opens **参数说明 (Parameter Guide)**;
- the gear opens **外观与语言 (Settings)**;
- the queue dock expands into **生成任务 (Tasks)**.

The old sidebar is gone. The title bar carries the work-area switcher; the
context toolbar carries the generation-mode picker and the one primary action.
A persistent bottom status bar carries engine availability, per-status task
counts and the current selected task's status; task rows do not repeat those
status labels.

## Generate workspace
- The shot browser, properties and queue toggles sit at the right end of the
  context toolbar, after the primary action and a hairline divider. Help and
  settings stay in the title bar. Icon-only controls have accessible names.
- Shot browser: the current workbench row, saved storyboard shots and recent
  results. Saved shots load into the draft; recent results select a preview.
  Cancelled, failed and missing outputs stay in the queue/task history but are
  not offered as available recent results.
- Viewer: the poster or current frame for the selected job, or the latest completed
  job when nothing is selected. Video outputs use the design's transport bar:
  scrubber, frame timecode, previous/next frame, play/pause, mute and an in-app
  maximized preview. Maximizing hides the browser, inspector, queue and context
  toolbar while keeping the app title bar and bottom status bar, so the window
  itself never goes fullscreen.
  "Open in system player" uses the existing native player path. Still images keep
  the poster only and do not show video controls.
- Properties inspector: the current workbench draft, laid out as a compact
  production panel: prompt block with mode meta, **生成** with recipe and
  post-upscale fields, **画布与采样** as a two-column field grid, then a collapsed
  **高级** row for manual canvas and LoRA. A read-only spec/steps footer stays
  pinned at the bottom. Modes that need source media or references add a compact
  **输入与素材** section above **生成**. `高级` remains a real toggle rather than
  a duplicate form.
- Queue dock: recent jobs with thumbnail, title and spec. Click a row to preview
  it; expand to the full task list with the read-only details panel.

## Storyboard workspace
The viewer stays above a horizontal storyboard strip. Each card shows its order,
mode, prompt preview and the existing load / move up / move down / remove actions.
The add tile saves the current draft as a shot. The toolbar keeps the quiet
"save current workbench" action and the primary "queue board" action. Shots are
still independent: the board never implies a stitched sequence.

## Works workspace
Completed outputs appear as a contact sheet. Selection moves to the information
panel, which shows the cover, title, prompt, job message and the same reuse /
play / upscale / copy / delete actions previously shown on every card.
The queue strip remains visible. A selected result never overwrites the current
workbench draft unless the user explicitly reuses its settings.

## Visual language
- Surfaces: app `#101113`, title bar/toolbar `#141618`, panels `#191b1e`, raised
  controls `#24272b`, hairlines `#292c31` in Dark. Light mode uses paper
  `#f2f3f1`, white panels, `#e8e9e6` toolbars and `#d7d9d4` borders.
- Accent: `#5cb8a7` (Dark) / `#1e7a6a` (Light); primary fills use
  `#2b8071` / `#1f7a6a`.
- Type: system UI, 11–12 px for controls and metadata, 13–14 px for section
  titles and panel titles. Numeric summaries use tabular figures. Avoid page-level
  24 px headings in work areas.
- Shape: 4 px radii for panels and controls; 1 px separators instead of nested
  rounded cards. Panel headers are 30 px, the context toolbar is 40 px, controls
  are 26–28 px high and rows are 32–40 px.
- Buttons: quiet/off controls use the secondary surface; selected controls use a
  teal-tinted fill and teal text. Only the primary action (and a few explicit
  result actions) uses a filled teal button.

## Components
Shared shell header, workspace tabs, context toolbar, icon buttons, panel
headers, list rows, storyboard cards, gallery cards, job action groups, the queue
table and the bottom status bar. `card()` remains for utility pages; the work
areas use flat panel sections.

## Selection and editing
- The properties inspector always edits the current workbench draft.
- Clicking a recent result or queue row changes the viewer preview, the selected
  job used by read-only surfaces, and the status shown in the bottom status bar.
- Saved storyboard shots load their snapshot into the draft.
- **Reuse settings** from a completed job loads the snapshot into the draft; the
  original job, output and history remain untouched.
- A queued job uses an immutable request snapshot.

## Responsive behavior
- Default window 1240 × 780; minimum 960 × 640.
- Below 1120 px wide, the browser narrows to 196 px and the inspector to 300 px.
- The browser, inspector and queue can be toggled independently from the toolbar.
  Generate opens with all three; Storyboard and Works open with the browser
  collapsed and the queue as a 28 px strip. The queue expands to a 176 px dock.
- Utility pages use a centered 920 px column and their own scroll area.
- No work area stacks its panels into one long page; the inspector and lists scroll
  independently.

## Interaction states
- Empty viewer, empty browser result list, empty queue and empty gallery each have
  a text empty state; no placeholder media is shown.
- Job states use an icon plus text (done, running, queued, failed, cancelled,
  interrupted); colour is never the only signal.
- Missing engine state appears in the title bar and opens model setup. Missing
  FastH3 patch guidance appears inside the generation section when a FastH3
  request needs it.
- Notices remain a 28 px strip below the toolbar and above the panels.

## Accessibility
Workspace tabs, primary actions and destructive actions keep visible text.
Icon-only panel and title-bar controls carry accessible labels. Lists and rows retain
the native keyboard behaviour of their inputs. Validate three locales for every
new label and keep the character/translation coverage test passing.

## Content voice
Short, descriptive, localized. Do not translate saved prompts, job messages or
third-party logs. Use the existing locale catalogs; never bake translations into
Rust strings.

## Implementation constraints
- No new runtime dependencies; use the existing GPUI Kit components.
- Do not change weights, generation recipes, queue serialization, output validation
  or deletion recovery semantics.
- Inline preview playback uses AVPlayer decode output surfaced into GPUI; stills and
  non-video artifacts never show transport controls.
- The layout below 1120 px keeps all panels usable; avoid hiding core actions.

## Open questions
- [ ] Preview keyboard shortcuts and zoom/fit options beyond the compact transport.
- [ ] Visible hover tooltips for icon-only panel toggles.
- [ ] Optional saved panel widths and sort/filter controls for the contact sheet.
