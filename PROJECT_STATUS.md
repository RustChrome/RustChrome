# Project Status

Last verified: 2026-12-25 (branch `development` at `c95e602` + docs refresh; green CI/QA
runs 51658408317 / 51658408256 — Linux, Windows x64 and Windows ARM64).
Previous verified snapshot: 2026-12-19 (`3e41afa`, runs 50514307828 / 50514307866).

This file records the *verified* state of the repo on each steward session. It is
updated when reality changes, not when opinions do.

## Version and layout

* Current: **0.2.5** on `development` and `main` (same commit). Version bumped in
  the workspace, both crates, `Cargo.lock` and CI artifact names. Includes the PR
  #17 bookmarks-page security fix, new-user setup scripts and a landing page.
* Workspace: root package is the Linux shell; members `crates/rc-core`,
  `crates/rc-windows`.
* `src/main.rs` — Linux shell (GTK3 + WebKitGTK).
* `crates/rc-windows/` — Windows shell (Win32 + WebView2).
* `crates/rc-core/` — shared core, no GUI deps, 55 tests (11 more shell tests in
  `src/main.rs`).

## Privacy posture (as documented and observed)

One generic machine fingerprint; per-session canvas noise; UA matches the real
engine; WebGL/WebRTC neutralised in Strict mode; all permission requests denied
by default; ephemeral / InPrivate contexts; no telemetry, accounts, or sync.
The project correctly documents this is not anonymity and does not hide IPs.

## What is verified working

* Both shells build and release (Linux tarball, Windows x64 and ARM64 ZIPs with
  static CRT); Windows ARM64 build, smoke/probe/compat and packaging are green
  in CI/QA (1.2 s startup, ~402 MB summed tree, 4/4 compat, 18/18 privacy).
* Privacy dashboard rendered only in `rc-core`.
* `rc-core` typed, single-writer `prefs.json` store.
* **55 `rc-core` tests pass**, plus 11 GTK shell tests including the interactive
  harness under xvfb.
* CI runs fmt / clippy / test / audit / build on real Linux, Windows x64 and
  Windows ARM64 runners; CI 51658408317 and QA 51658408256 passed on
  `development` (`c95e602`). The interactive harness (`clicking_buttons...`) and
  the per-theme GTK stylesheet parse test ran and passed under xvfb on the QA
  runner.

## 0.2.3 — themes (DONE and verified on real runners)

* Shared theme registry in `rc-core/src/themes.rs`: Light, Dark (both
  byte-identical to 0.2.2), Graphite, Sepia, Midnight, Nord. One semantic
  `Palette` (window/chrome/surfaces/text/accent/hairlines/new-tab page).
* Linux shell: theme-agnostic GTK stylesheet over `@define-color rc_*`; the ⋯
  menu has a *Themes* submenu, the toolbar button cycles; new-tab page and tab
  backgrounds use the palette. `save_dark`/`.dark`-class plumbing removed.
* Windows shell: `chrome.rs` injects every theme into `chrome.html` at startup
  as `html[data-theme]` blocks; the page sets `data-theme` from the persisted
  id; the hardcoded `html.dark` block and `.dark` toast rule removed; new-tab
  and error pages take the palette. Theme menu item cycles with a label.
* **Verified on both real runners** (fmt, clippy `-D warnings`, tests, build).

## 0.2.3 — Linux permission-rule enforcement (done and verified)

`connect_permission_request` consults `rc_core::features::site_decision`, mapping
WebKitGTK request types to the same kind names Windows uses. Deny-by-default
preserved. Passed QA Linux with clippy `-D warnings`.

## 0.2.3 — interactive test harness (done and verified)

`shell_tests::clicking_buttons_changes_state_when_a_display_exists` builds the
real App under xvfb, clicks the theme/+/⋯ buttons and asserts state changes.
Passed on the QA Linux runner.

## Known gaps (open as of this session)

High priority:

1. **Linux has no settings UI for session mode or site rules.**
2. **Linux downloads have no manager UI** — still unaddressed.
3. **Interactive test harness coverage is thin** — three buttons only.
4. **Linux external-protocol policy** — no defined behaviour for non-web schemes.
5. **Windows cold startup ~7.8 s / memory 300–470 MB** — still open measurement.

Medium / hygiene:

6. Committed release artifacts under `rel2/…rel9/` bloat history.
7. `wire_events` in `rc-windows/src/app.rs` remains ~150 lines.
8. **#19 (WebView2 ≠ Edge):** documented and improved error/setup UX; replacing
   the shared WebView2 engine with a standalone pure-Rust engine remains out of scope.
9. **#20 (Windows ARM64):** native CI build and portable zip added; release asset
   publication happens with the next tagged release.

## Non-goals (deliberate)

Accounts/sync/telemetry; an extension ecosystem; an unaudited password manager;
merging the two shells into one abstraction; bundling a second browser engine.
