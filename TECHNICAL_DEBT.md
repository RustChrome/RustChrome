# Technical Debt

Live ledger of outstanding engineering problems. Ordered by severity/priority.
"Done" entries are removed, not commented out, unless a note is needed.

## Critical (security / privacy / data loss)

None currently tracked.

## High

1. **Linux external-protocol policy.** Clicked links to non-web schemes
   (e.g. `mailto:`, custom handlers) have no defined behaviour on Linux while
   Windows has a policy. A hostile page that can trigger an arbitrary external
   handler is a real vector; decide allow-list + UX, and keep it consistent.

2. **Interactive test harness coverage is still thin.** The first harness test
   passes on the Linux runner, but it drives only three buttons. Menu items,
   omnibox actions, find-in-page and bookmarks are not yet exercised; expand the
   harness over time rather than letting it stay a three-click smoke test.

3. **Linux has no settings UI for session mode or site rules.** `prefs.json`
   stores both, but only the search engine is selectable from the menu.

## Medium

4. **Linux download manager.** Downloads auto-save with collision renaming but
   cannot be viewed, cancelled, or re-opened from the UI (Windows has a
   downloads panel). Parity gap.

5. **`wire_events` too long** — `crates/rc-windows/src/app.rs`, 156 lines. The
   audit split the other oversized functions; this one remains.

6. **Windows cold startup ~7.8 s.** Need real-hardware measurement of WebView2
   init before any optimization; optimizing blind is prohibited.

7. **Memory 300–470 MB.** Must be reduced with measurement, not adjectives.

8. **Stale repo hygiene (partially resolved):** the three shipped epics (#2, #3,
   #4) are closed; the generated release artifacts committed under
   `rel2/…rel9/` still bloat history and should move to GitHub Releases.

## User-reported issues

* **#16 (fixed):** system title bar/window controls are unchanged; the tab strip
  and toolbar both expose a New tab button.
* **#18 (fixed):** the setup-created shortcut uses a stable working directory; an
  uninstall script removes both shortcut and install folder.
* **#19 (addressed, engine scope documented):** WebView2 Runtime is a shared
  Windows component, not the Edge browser; startup error and setup script now
  explain this and `setup-windows.ps1 -InstallWebView2` installs the runtime
  without Edge. Bundling a pure-Rust replacement engine is out of scope.
* **#20 (implemented, verified on `windows-11-arm`):** Windows ARM64 native build,
  smoke/probe/compat gates and portable `aarch64` zip in CI/QA; architecture-aware
  setup script; asset published in `v0.3.0`.

## Low

9. Stale doc micro-claims (README binary size, timing and line count). Corrected
   to match the measured QA numbers and current workspace layout.

10. **WebKitGTK 4.1 blocking is partial.** There is no request-level API, so
    Linux enforces navigation policy plus an injected `fetch`/XHR/`src` guard;
    parser-loaded subresources can still load. Do not describe Linux shields as
    full request blocking. The 0.3.0 implementation has not been compiled in
    the local environment; GitHub CI/QA verification is still required.

11. **No `.deb`/`.rpm` packages.** Linux ships as a portable tarball only.

## Interactive test harness — VERIFIED (real-runner, 2026-11-27)

`shell_tests::clicking_buttons_changes_state_when_a_display_exists` builds the
real `App` under xvfb, clicks the theme / `+` / ⋯ buttons by stable widget name,
and asserts state changes. **Passed on the Linux QA runner** (test printed
`ok`). Widgets got stable `set_widget_name` values (also an accessibility win).

## Linux permission enforcement — VERIFIED (real-runner, 2026-11-27)

`src/main.rs` consults `rc_core::features::site_decision` on every WebKitGTK
permission request. The only compile error the CI caught (missing
`UserMediaPermissionRequestExt` import for `is_for_*_device`) was fixed, and QA
Linux passed with clippy `-D warnings`. Deny-by-default preserved.

## Observability counters

Windows tracks `DROPPED_MESSAGES` and `BOUNDS_FAILURES` so silent failures become
countable. No equivalent exists on Linux or for download failures — a good place
to add parallel counters rather than swallowing `let _ =`.
