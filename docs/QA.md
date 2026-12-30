# Quality assurance

What RustChrome is tested against, what the numbers are, and what is known to be
broken. Everything below comes from a GitHub Actions run on a real operating
system — ubuntu-22.04 and windows-2022 — not from a developer machine.

Two workflows:

* `.github/workflows/ci.yml` — build, package, functional smoke test, privacy
  probe on both platforms.
* `.github/workflows/qa.yml` — the gates and the measurements: `cargo fmt
  --check`, `cargo clippy -- -D warnings`, `cargo test`, release build, `cargo
  audit`, a memory/idle-CPU/startup measurement, and a real-website
  compatibility run.

Nothing is skipped to obtain a green run. When a gate fails, the failure is
reported and the code is fixed.

## What is actually exercised

| Area | How | Platform |
|---|---|---|
| Clean compilation | `cargo build --release` with no warnings (`-D warnings` via clippy) | both |
| Formatting | `cargo fmt --all -- --check` | both |
| Unit tests | `cargo test` — `rc-core` plus interactive GTK shell tests under xvfb on Linux | both |
| Dependency advisories | `cargo audit` against the RustSec database | both |
| Startup | the browser logs `startup_ms` itself, first finished load | both |
| Memory | summed RSS/working set of the whole process tree | both |
| Idle CPU | two samples five seconds apart, no interaction | both |
| Navigation, multi-tab, shutdown | smoke test: launch, create tab, navigate, verify status 0, exit 0 | both |
| Real websites | `RUSTCHROME_COMPAT` loads example.com, Wikipedia, Hacker News and rust-lang.org, records status and title — 4/4 loaded, correct titles | both |
| Anti-fingerprinting | privacy probe, two fresh sessions, 18 invariants | both |
| Session cleanup | probe asserts storage is empty in a fresh session | both |

## Measurements

Run 42908753713, both jobs green. Four-core runners, software rendering, no GPU,
default start page.

| | Linux (ubuntu-22.04) | Windows (windows-2022) |
|---|---|---|
| Processes in the tree | 3 | 8 |
| Memory, whole tree | 474 MB | 306–313 MB |
| Memory, 5 s apart | unchanged | +7 MB |
| Idle CPU, 5 s window | ~0.4 % of one core | ~1.9 % of one core |
| Startup (first load finished) | 1.9 s | 7.8 s |
| Executable size | see CI artifact | 1.13 MB |

Read those honestly:

* **Summed resident memory overcounts.** Shared libraries and shared heap are
  counted once per process, so the true unique cost is lower than the total.
  Proportional set size would be the right metric and neither platform's shell
  makes it easy to get, so the number above is an upper bound on a sum, not a
  precise footprint.
* **The Linux figure is dominated by a fresh `google.com`.** A blank window
  measures much lower; the number here is "browser plus one real page".
* **Windows startup is 7.8 s on this hardware.** Almost all of it is WebView2
  runtime initialisation on a cold CI VM with no profile — the same build starts
  noticeably faster on a warm machine. It is not a good number, and it is the
  number we have.
* Both figures are software-rendered. Hardware compositing is untested.

## What is not covered

* **Limited GUI interaction.** The interactive GTK harness clicks the theme /
  `+` / ⋯ buttons and asserts state changes, but menu items, omnibox actions,
  find-in-page and bookmarks are not driven through the UI.
* **GTK shell tests are partial.** `src/main.rs` has a handful of tests (widget
  stylesheet parse, interactive harness, bookmark HTML escaping); most shell
  logic is still only covered by compilation.
* **No macOS or Android runners.** Only Linux and Windows are tested.
* **No accessibility testing.** Linux CI logs an AT-SPI warning because no
  accessibility bus exists on the runner; that is the extent of what is known
  about a11y.
* **No certificate tests.** Certificate validation is the engine's; there is no
  code path that weakens it, but nothing verifies that either.
* **No long-running soak test.** Memory is sampled for ten seconds, not hours.
* **No GPU paths.** CI runs software rendering, so hardware compositing,
  hardware video decode and GPU WebGL behaviour are untested.

## Known bugs and unsupported features

Reported honestly. Nothing here is a roadmap promise.

### Bugs

1. **Linux has no settings UI for session mode or site rules.** Search engines are
   selectable from the main menu (persisted in `prefs.json`); the session-mode and
   site-rule preferences are read but have no control, so in practice Linux is
   always a Private Session. Per-site permission rules *are* enforced by
   `connect_permission_request` via `rc_core::features::site_decision`
   (deny-by-default).
3. **Recently-closed depth differs.** 20 entries in the shared core, 10 in the
   GTK shell's own list.
4. **Linux downloads have no manager.** A completion dialog only: no list, no
   cancel, no progress, no resume.
5. **Windows window title only updates on load.** It shows the active page
   title, but a tab switch does not refresh it until the next title change.
6. **No "restore session?" prompt.** Crash recovery is silent: if the last run
   ended badly and restore is enabled, the tabs come back without asking.
7. **Private Session on Windows is InPrivate tabs, not an ephemeral profile.**
   Page data is not persisted, but the user-data folder still exists on disk
   with its cache and GPU caches.
8. **Bookmarks are flat.** No folders in the UI, no drag and drop, no "save as"
   for export.


### Post-release issue fixes (2026-12-30, #23 / #24 / #25)

* **#23:** tab-strip separators added on Windows and Linux.
* **#24:** persistent bookmarks-bar toggle in Windows Settings, Linux ⋯ menu and
  `Ctrl+Shift+B`; bookmark pins still persist in `bookmarks.json`.
* **#25:** background-tab suspension/low-memory target on WebView2 and
  `about:blank` sleeping + lean default cache on WebKitGTK.
* **#26** (experimental macOS shell) was deliberately left untouched.
* Local verification: `cargo fmt --check`, `cargo clippy --all-targets -- -D
  warnings`, `cargo test --all-targets` (56 rc-core + 10 shell tests), and cross
  `cargo check/clippy` for `rustchrome-win` on `x86_64-pc-windows-gnu` passed.
  Authoritative CI/QA results are recorded on the `development` push.

### 0.2.5 runs

CI: https://github.com/RustChrome/RustChrome/actions/runs/50514307828 (Linux + Windows x64, pass)
QA: https://github.com/RustChrome/RustChrome/actions/runs/50514307866 (Linux + Windows x64, pass)

### Current `main` / `development` runs (ARM64 added, #19/#20, rebuilt release assets)

CI: https://github.com/RustChrome/RustChrome/actions/runs/51661052934 (main; Linux, Windows x64, Windows ARM64 — pass)
QA: https://github.com/RustChrome/RustChrome/actions/runs/51661053095 (main; Linux, Windows x64, Windows ARM64 — pass)

Windows ARM64 (`windows-11-arm`, 4 vCPU, software rendering): 1.2 s startup,
~402 MB summed process-tree memory (8 processes), ~1% idle CPU over 5 s,
973 KB executable, 4/4 website compatibility, privacy probe 18/18.
Artifacts: `rustchrome-windows-arm64` (portable zip + SHA-256), `qa-windows-arm64`.

### Fixes in 0.2.5 (development)

- **#16 (Linux):** the system title bar and its window controls are unchanged;
  a dedicated toolbar **New tab** button and a clear tab-strip **+** ensure new
  tabs are always reachable. The setup page was redesigned.
- **#18 (Windows):** setup sets the Start Menu shortcut's working directory to a
  path that always exists, so deleting the app folder no longer makes Explorer
  open. `scripts/uninstall-windows.ps1` removes the shortcut and install folder.

- **PR #17 (security):** bookmark titles/URLs are HTML-escaped on the internal
  bookmarks page and only HTTP(S) links are clickable; `javascript:` and other
  schemes render as inert text. Regression tests added.
- New-user setup scripts and landing page added (`scripts/setup-*.{sh,ps1}`,
  `site/index.html`, `docs/SETUP.md`).

### Fixes prepared for 0.2.4 (local, not published)

- **#11 (enhancement):** Added GronnFalk as a built-in search engine preset in `rc-core` (shared by Windows shell); the Linux shell now reads `prefs.engine`, gets a **Search engine** menu, and builds its new-tab form from the active engine template.
- **#12 (bug, Linux):** Ignore WebKit "Frame load interrupted" load failures to avoid false error pages when navigation is superseded/downloaded.
- **#13 (bug, Windows):** Removed literal `</style>` text from `chrome.html` comment and made theme injection use a concatenated closing tag to avoid layout breakage/parsing issues.
- **Verification (local):** `cargo fmt --check` passed; `cargo clippy --all-targets -- -D warnings` passed; `cargo test -p rc-core` passed (47 tests); shell tests passed (8, interactive GTK harness run with a display); Linux release build passed; privacy probe passed 18/18 checks. Windows build/tests are expected to be green in CI (see CI for authoritative cross-platform results).

### Unsupported, by design or by absence

* No GPU/hardware acceleration verification — untested, may be used or not
  depending on the engine.
* No extensions beyond userscripts. No Web Store, no `chrome.*` APIs.
* No password manager, no autofill, no sync, no accounts, no telemetry.
* Ad and tracker blocking is partial on both engines, with no blocked-request
  count shown because neither exposes one. Windows uses WebView2
  `WebResourceRequested` (request-level) plus tracking prevention; WebKitGTK 4.1
  has no request-level API, so Linux uses navigation policy decisions and an
  injected JS guard, which cannot stop every parser-loaded subresource.
* No Tor integration and no claim of anonymity. IP address is untouched.
* No macOS or Android target.
* No PDF viewer beyond what the engine renders inline.
* CI produces portable tarballs for Linux x86_64 and ARM64; no `.deb`, `.rpm`,
  Flatpak or AppImage is produced.
