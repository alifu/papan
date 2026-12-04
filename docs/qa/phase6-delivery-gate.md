# Papan redesign: Phase 6 Delivery Gate

**Verdict: one Hard Gate item (R-39, visible labels) fails and was accepted by the owner on 2026-12-04; every other line passes.** Parts of Phase 6 are still not verified (see the end).

Design Read and dials: `DESIGN.md` (ENERGY 1 / RHYTHM 2 / MOTION 2). Click-through record: `phase6-click-through.md` (Chromium on a fake backend, 66 screen and theme pairs, 1886 controls). "No" is the passing answer in blocks 1, 2 and 4.

## Block 1: Hard Gate
| Rule | Result | Evidence |
|---|---|---|
| R-02 em dash | PASS | `migrated.test.ts` "interface copy has no em dash" reads every non-test source file in `src`. |
| R-03 overflow | PASS | No overflow found at 1280x800 or 960x600 in any audited pair. Desktop app: no phone layout. |
| R-17 statistics | PASS | The interface shows only values from requests, runs and logs. |
| R-18 testimonials | PASS | None exist. |
| R-23 invented assets | PASS | Icons were drawn after your approval; no avatars, photos or statistics. |
| R-24 dead navigation | PASS | Rail and status bar items open existing screens in the click-through. |
| R-25 contrast | PASS | `contrast.test.ts` 282 tests; the audit's rendered text check found nothing in either theme. |
| R-26 dead controls | PASS | 8 controls without a result, all explained below. |
| R-27 empty, loading, error | PASS | `loadStates.test.tsx`: sidebar lists, the three module main areas, request logs and captures, and the variables, cookies, network and Git dialogs say "loading" before a read answers and offer Retry after a failure. Not driven by the click-through, whose fake backend does not fail reads. |
| R-28 FAQ | PASS | No FAQ. |
| R-32 keyboard and focus | PASS | 80 Tab presses per pair, each stop with a focus indicator; dialogs close on Escape; `e2e/keyboard.spec.ts` covers journey nodes, edges, connecting and list arrows. |
| R-33 patched by script | PASS | All changes are in source files; no script ships or rewrites CSS. |
| R-34 themes | PASS | Dark and light both clicked through. |
| R-35 run and click-through | PASS, with limits | Recorded in `phase6-click-through.md` against the fake backend. The desktop app was only launched (see below). Controls that appear after selecting a journey node ("Connect to") are covered by tests, not by the record. |
| R-36 claims | PASS | No security, compliance or performance claims. |
| R-37 direction | PASS | `DESIGN.md` and the signed-off design file. |
| R-38 fabricated content | PASS | Sample data exists only in tests. |
| R-39 semantics | **FAIL, accepted** (`DESIGN.md`) | Several fields have an accessible name but no visible label: Environment, Filter collections, request Method, Journey name, mock Method, Endpoint and Response mode, Find in response, cookie filter, message Format, Template name, Direction, Filter text, New branch name, and cells in key and value tables. The rest holds: `cursor: pointer` and `not-allowed` in `base.css` (no disabled control measured otherwise), `lang`, `title`, landmarks, no zoom block, reduced motion honoured; looping motion lasts only while a request or run can be cancelled. |
| R-40 performance mechanisms | PASS | The preview image and frame fill a pane of fixed size; no third party script. Performance: not measured. |

## Block 2: Purpose-Gate
| Rule | Result | Reason or evidence |
|---|---|---|
| R-01 gradients, glow | PASS | Gradients only draw 1 px splitter lines; glow marks the running node and live services. |
| R-04 icons | PASS | Own icon set; `lucide` is not a dependency. |
| R-06 type | PASS | Atkinson Hyperlegible, reason in `DESIGN.md`; no tracked capitals. |
| R-07 grid | PASS | Dot grid on the journey canvas only, for position while panning. |
| R-08 arrows | PASS | Arrows appear as data (ahead and behind, edge direction), not on buttons. |
| R-09 capsules | PASS | Pills only report status. |
| R-10 glass | PASS | None. |
| R-12 shadows | PASS | Only menus, dialogs, toasts and journey nodes. |
| R-13 glow everywhere | PASS | See R-01. |
| R-14 identical cards | PASS | List rows are alike because they are the same kind of record. |
| R-19 motion | PASS | `motion.css` only reports state, in line with MOTION 2. |
| R-22 illustrations | PASS | None. |

## Block 3: Liveliness
| Item | Result | Evidence |
|---|---|---|
| Dials declared | PASS | `DESIGN.md`. |
| Output matches dials | PASS | One shell, four main compositions, state-only motion. |
| Focal point per screen | PASS | URL bar and response; response editor; canvas; capture detail. |
| Structural whitespace | PASS, judged by eye | Browser screenshots of each screen. |
| One accent | PASS | Amber. |
| Motif | PASS | Amber means live or variable. |
| Design Read before building | PASS | Plan section 1. |

## Block 4: Craftsmanship and locks
| Rule | Result | Evidence |
|---|---|---|
| C-1 intentionality | PASS | Reasons in the plan and `DESIGN.md`. |
| C-2 completeness | PASS | See R-26. |
| C-3 filler sections | PASS | Every panel shows user data or acts on it. |
| C-4 resilience | PASS | R-27, R-32 and R-34. Desktop platforms are listed under "Not verified". |
| C-5 evidence | PASS | See R-36. |
| R-05 template layout | PASS | Tool layout. |
| R-11 all pills | PASS | Radius 4 to 12 px. |
| R-15 generic calls to action | PASS | Buttons name their action. |
| R-16 buzzwords | PASS | None in the interface copy. |
| R-20 swap test | PASS, judged by eye | Teak neutrals, amber meaning, Atkinson. |
| R-21 forced dark | PASS | Follows the system; both themes ship. |
| R-29 palette | PASS | Neutrals, one accent, meaningful method, status and code colours. |
| R-30 clone | PASS, judged by eye | Not modelled on one product. |
| R-31 unexplained decisions | PASS | Reasons recorded. |

## Controls without a result
- Method (gRPC) and Collection (Postman export): the sample data offers one option.
- "Mock · Shop :3000" and "Webhook :9123" in the status bar: pressed while that screen is already open.

## Fixed in this phase
- Lists and dialogs claimed to be empty, or loaded forever, while a read was pending or after it failed.
- Journey nodes and edges had no focus ring, could not be selected with Enter, and could only be connected by dragging. Added "Connect to" in the node panel (not in the design file).
- Git dialog: unstyled file buttons and layout, two em dashes, a skipped heading level.
- Scratch list did not mark the open request.
- Delete on the blank variable row did nothing.
- Sidebar lists had no arrow key movement.
- Journey screen had no `h1`; dialog fieldsets used the browser border; the response image had no reserved space.

## Checks run
Typecheck, lint, build; 1641 unit tests (coverage: lines 95.0%, branches 92.1%, functions 82.2%); 95 browser tests; `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` pass.

## Not verified
- **macOS app:** `npm run tauri dev` compiled and opened a window (1152x721) with no error in the log. Screen capture is not permitted for this session, so title bar, fonts, scrollbars and minimum window were not looked at.
- **Windows and Linux:** needs a push so CI can build; not done.
- **Mono font on Windows ClearType and Linux:** not checked.
- Screen readers and performance: not measured.
