# Papan design direction

Read this before building or changing UI. Reasons and measurements are in `.claude/plans/papan-ui-redesign.plan.md`.

## Read
A local-first desktop developer tool (API client, mock servers, journeys, webhook listeners) for backend and QA engineers, in a warm-paper "teak" visual language. Dial: **ENERGY 1 / RHYTHM 2 / MOTION 2**.

- **ENERGY 1:** it stays open all day; requests, payloads and logs are the focus, not the chrome.
- **RHYTHM 2:** one shell; each module has its own main composition (split pane, list and editor, canvas, list and detail).
- **MOTION 2:** motion only reports state (sending, running, live, new). No entrance or page motion.

## Motif
Amber means "live or variable": `{{variables}}`, running steps, the one primary action per view and the active rail item. Any other use is a defect. Neutrals are warm paper tones.

## Decisions
| # | Decision |
|---|---|
| D1 | Atkinson Hyperlegible Next (UI) and Mono (code), bundled. It keeps I/l/1 and 0/O apart in tokens and URLs. |
| D2 | Only dark and light themes. |
| D3 | History is a group in the Requests sidebar, under Scratch. |
| D4 | No command palette for now. |
| D5 | The default theme follows the system. |
| D6 | No density setting. |

## Colour
`src/theme/tokens.css` is the source; use the tokens, never hex values in feature styles. Neutrals, one accent, and method, status and code colours that each carry a meaning. Every text pair passes WCAG AA (`src/theme/contrast.test.ts`).

## Type
UI 12 px on a 16 px line; code, URLs, paths and methods in the mono face without ligatures. Labels use sentence case: no tracked capitals.

## Shape and decoration
- Radius 4 to 12 px by element size. Pills only for status pills and switches.
- Shadow only on floating things: menus, dialogs, toasts, journey nodes.
- Glow only on the running journey node and the live dot.
- Dot grid only on the journey canvas.

## Icons
The app's own set (`src/ui/icons`), on a 16 px grid. Icon-only buttons need an `aria-label`.

## Motion
All of it lives in `src/theme/motion.css`, inside `prefers-reduced-motion: no-preference`. Nothing repeats forever unless something is in flight and can be stopped.

## Window and keyboard
Minimum 960 by 600; the sidebar collapses below 1100 px. Every control is reachable by Tab with a visible focus ring; arrow keys move within the rail, tabs, trees and sidebar lists; Escape closes dialogs.

## States
A view says "nothing here" only after a read succeeded. Until then it says it is loading, and after a failed read it says so and offers Retry (`ui/ListState`).

## Accepted exception: visible field labels (antislop R-39)
Accepted by the owner on 2026-12-04. Toolbar and filter fields (environment, collection filter, method, journey name, mock method, endpoint and response mode, find in response, cookie filter, message format, template name, direction, filter text, new branch name) and cells in key and value tables have an accessible name and a value, placeholder or column heading, but no visible `<label>`. This keeps the signed-off toolbars. New forms outside toolbars and tables still need visible labels.

## Copy
Plain sentences, no em dash, no invented numbers.
