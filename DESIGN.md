# Design

## Source of truth
Active for the macOS desktop UI. Reviewed the existing GPUI views, the settings palette and the gallery's native-window evidence. This is a design direction for Metis, not a copy of Tela.

## Brand
A quiet local video studio: deep navy in Dark, cool paper in Light, teal for selection and the main next action. Preserve the native window controls and avoid decorative metrics, heavy gradients or promotional banners.

## Product goals
Make it clear where to start, what is selected and how to submit or view a result. Preserve generation contracts, saved data and all existing workflow actions. This is not an inference or queue rewrite.

## Personas and jobs
Local creators drafting a prompt, adjusting a generation recipe, monitoring the GPU queue and reviewing or managing outputs.

## Information architecture
Icon-led sidebar: Studio, Storyboard, Tasks, Gallery, Engine & Models; keep Parameter Guide above Settings at the bottom. Each page has a consistent heading. Studio separates workflow choice, input, output/sampling and the submit toolbar. Gallery puts the artifact before its actions.

## Design principles
Prefer structure over decoration. Show one next action prominently; secondary actions remain quiet, and destructive actions remain explicit and confirmed. Keep workflows discoverable without changing them when browsing.

## Visual language
Use semantic theme tokens, restrained borders, consistent icon strokes and compact controls. Preserve the existing dark navy identity and titlebar color. Use larger type for page headings, standard weight for explanatory copy, and compact badges for metadata.

## Components
Shared page header, section heading, navigation item, panel, empty state and task status. Studio's output inspector uses the same controls in wide and stacked layouts. Gallery uses preview-first cards and keeps existing actions.

## Accessibility
Pair icons with visible text for navigation and destructive actions. Do not use color alone for status. Preserve native keyboard behavior and verify text wrapping in all three locale resources. Full accessibility audit is separate.

## Responsive behavior
Use adjacent input and output panels only when the window can fit both; otherwise stack them. Gallery stays at a minimum of three columns and adds columns using available space. Control groups wrap; long paths truncate.

## Interaction states
Queue and gallery show dedicated empty states. Task states use text labels. Submit stays reachable when the page scrolls. Existing download, validation, cancellation, playback and delete confirmation rules remain in force.

## Content voice
Short, descriptive, localized in the external catalogs; do not translate saved prompts or logs.

## Implementation constraints
Native GPUI, no new dependencies; no changes to weights, generation options or persisted queue schema. Verify with format, lint, tests, and real macOS window captures in an isolated state directory.

## Open questions
- [ ] Revisit denser gallery actions and accessibility after creator feedback; the current pass prioritizes visible existing actions.
