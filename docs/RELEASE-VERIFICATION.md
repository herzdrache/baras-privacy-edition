# Release verification

## v2026.12.3 integration and verification

- Upstream tag: 43b30ba54a7f4b2dbcb6c43ce1da962dd306cad6. This candidate applies the full Privacy patch from the v2026.11.27 worktree in the separate update/v2026.12.3 worktree. Reference patch SHA-256: CF350CA51F440D34A472A15C19185E06F45830E6AB71702FD813D9480D3DC00F.
- The raid-frame effect wipe, numeric alignment, heatmap legend, individual challenge windows, shielding attribution and analysis changes come from upstream. One common renderer applies the Privacy labels to both total and individual challenge cards. The PvP scorecard stays local, along with notes, alerts and Timers A/B.
- Archive paths are checked before use. The original BARAS profile and legacy Privacy folder are excluded. The isolated test archive must stay within its own test profile. Moves and restores preserve existing destinations. The retry command accepts the previously recorded source, and cleanup handles recognized combat log artifacts.
- The test build runs with a separate Tauri application identifier, an isolated profile, bundled parser and OBS port 47685. Use a separate OBS preview scene with the private URL copied from the test window. The portable v2026.11.13 backup and the v2026.11.27 worktree remain available as rollback points.
- On Windows, 474 workspace library tests passed with six existing core tests ignored. Native workspace Clippy passed with warnings denied. The WASM frontend passed Clippy in debug and release profiles. Rust formatting and CSS collision and size checks passed, including all 20 CSS lint tests.
- The Windows executable reports product version 2026.12.3 and includes the parser, encounter definitions, sounds and icons. A fresh synthetic profile started its OBS service on IPv4 loopback port 47685. Unauthenticated scene and frame requests returned 403. With the token, the scene returned 200 and the Raidframe returned a valid 280 × 200 PNG. Subsequent builds started with a separate profile while the existing OBS port was in use.
- The OBS menu lists the current combat metrics roster when present. A grant matches both entity ID and name and resets on log-file changes. Selecting **Anonymize other players** revokes all individual grants. The two-player regression test checks that returning to **Show selected names** leaves both players aliased and keeps the local character visible.
- The maintainer verified the three modes and individual reveals in OBS with a selected encounter on 2026-12-03. After the reset change, the maintainer confirmed the expected behavior when returning from **Anonymize other players** to **Show selected names**. The resulting build was accepted for source preparation. The OBS test did not cover in-game magnifier matching, Linux or macOS installers, or migration of an existing production profile.
- RustSec database snapshot 95ffa3a6e dated 2026-12-03 reported yanked pin-project-lite 0.2.17. Updating to 0.2.19 leaves zero known vulnerabilities and nine warnings (eight unmaintained packages and one unsound GTK3 binding). These warnings apply to the full lockfile. The GTK3 binding glib 0.18.5 is absent from the Windows dependency tree.
- The current WebView bundles Font Awesome locally. The CSP keeps the stylesheet and font requests on the app origin and permits a separate development connection on loopback. The Windows test launcher is versioned as [a CMD file](../scripts/Start-Privacy-Test.cmd). Its profiles, private URL tokens and build outputs live under the ignored target directory when using the [documented build steps](PRIVACY-EDITION.md#windows-test-build-with-fictional-players).

- OBS Privacy settings now open the active profile folder and can renew and copy the private OBS URL. A Windows regression test checked that the running listener rejects the old key and accepts the replacement, and that reloading the token file returns the new key. The desktop backend passed all 42 tests after this change. Key files and temporary replacement files are excluded from Git.

### Final Windows x64 package

- The December header mascot is a transparent green variant with a red Santa hat. The compiled executable embeds the matching artwork. The Windows application and installer contain the orange icon.
- The final source passed 475 Windows workspace library tests with six existing tests ignored. The final RustSec recheck returned zero known vulnerabilities and nine warnings at advisory snapshot 95ffa3a6e.
- The NSIS installer is unsigned. Extraction verified the v2026.12.3 executable, release parser, original MIT licence, definitions, sounds and icons. The 530 extracted files contain no OBS access token, local profile, roster or private combat log. The unpacked Release executable started with a separate profile. On the running release listener, the OBS scene returned HTTP 403 without the key and HTTP 200 with it.
- The bundle CLI emitted a warning about the optional updater bundle-type marker. The upstream updater is disabled. The release executable was tested from the unpacked installer. Installation and migration of a live profile remain separate checks.

- The release upload contains the verified Windows installer and a SHA-256 manifest. The local test profiles, combat-log copies, OBS test keys and scratch test-output folders were removed before publication. Download the assets from the [GitHub release](https://github.com/herzdrache/baras-privacy-edition/releases/tag/privacy-v2026.12.3).

### Git integration for v2026.12.3

The release integration preserves two parents. The first is the previously published Privacy Edition at c498603aa0852aa87a989b85421b4f7699c2d18f. The second is the BARAS upstream tag at 43b30ba54a7f4b2dbcb6c43ce1da962dd306cad6. The prepared merge tree matches the verified Privacy worktree based on that tag. This keeps the published fork history and the upstream tag in the ancestry of the source update. The staged-source review checked new and modified text files for credential patterns and local artifact paths. The documentation captures contain fictional test identities, and the newly inherited combat fixtures match the upstream tag.

Source review targets the fork's privacy-edition branch. The build workflow creates a published release only on explicit dispatch with publishing enabled from that branch. The previous working binaries and their compatible profiles are the rollback reference. Recheck packaging and profile migration on the intended platforms before replacing an installed version.

## Security review of the v2026.11.27 update worktree

The review covered the native Tauri application, its localhost OBS source, the external Parsely upload, local analysis and file operations, build configuration, and Git history. The production installation and its files were outside the test scope.

| Area | Findings and changes |
| --- | --- |
| OBS authentication and transport | The scene and PNG routes previously served data to callers on loopback without authentication. They now require a 256-bit OS-generated bearer token tied to the Privacy profile. The browser URL stores the token in its fragment and sends it in the Authorization header. The bootstrap is public and contains no overlay data. The bind address stays IPv4 loopback. External Parsely uploads use HTTPS with redirects disabled. |
| Browser policy and revocation | The loopback server requires the expected Host and rejects foreign Origin or Fetch Metadata values, duplicate critical headers and request bodies. It emits a CSP, no-store, no-referrer, frame denial, nosniff and same-origin resource policy. It exposes no CORS grants. The browser clears displayed images when it receives a new privacy revision. The server checks the revision again before starting a reply. Previously transmitted bytes and the interval before the next browser poll remain outside this guarantee. |
| Rate limits and monitoring | The OBS listener limits request headers to 8 KiB, concurrent connections to 64, new connections to 600 per one-second window and connection lifetime to three seconds. The existing local logging pipeline receives aggregated rejected-request counts. It receives no authorization values, request bodies or URLs from the transport. No external monitoring service was configured. |
| Local IPC and XSS | The WebView has a CSP with WebAssembly and IPC allowances. Clipboard and combat-log selection use browser APIs without eval. Release-note HTML is escaped and link schemes filtered. TOML pick/save operations require an OS dialog. Definition paths, combat-log archive and delete inputs are constrained to their respective directories. The app no longer grants broad WebView access to the opener and dialog plugins. |
| Credentials and uploads | A legacy Parsely password is read for the running session and removed from subsequent configuration serialization. The backend rewrites a successfully loaded legacy config and reports failure locally. The password can be set or cleared for a session via dedicated IPC and is omitted from generic IPC replies and Debug output. Parsely verifies its own password, so the app forwards the original value from memory over HTTPS. Upload options, canonical log paths, file type, timestamp, maximum input size (128 MiB), result URLs and response size are validated. Uploads default to Private. TOML imports and exports are capped at 4 MiB. |
| Storage and SQL | Analysis uses in-process DataFusion over Arrow and local Parquet, with no database listener. Query execution rejects DDL, DML and SQL statements. Player-name filters in GCD, usage and death recap bind parameters. Other generated filters still use typed values or the existing string-literal escaping and were not all migrated to bound parameters. Local profiles and Parquet files remain subject to operating-system permissions. |
| Production configuration | Debug logging requires a debug build and DEBUG_LOGGING=1. OCR capture diagnostics and the explicit development map directory are debug-only. The dedicated test profile continues to accept an absolute path for isolated release testing, and the synthetic raid remains debug-only. No database or API environment values were printed. |
| Accounts, sessions and commerce | The inspected application has no account service, admin web routes, password-reset endpoints, session cookies, payment system or pricing endpoint. The OBS interface is read-only and uses a bearer header rather than browser cookies, so a foreign form has no ambient session credential and cannot trigger a mutation. |
| Git and package inventory | Ten redacted provider and heuristic secret patterns scanned 9,454 text blobs from the update clone's reachable local history and index and 7,244 text blobs in a full independent clone of the origin branches. No matching credential was found. The scopes overlap. Each scan skipped 614 binary blobs. A path inventory found no tracked credential file or runtime profile snapshot in the current tree. External provider accounts, expired refs, GitHub secrets and credentials outside Git were not inspected. There was no confirmed key to revoke. |
| Dependencies | A fresh RustSec scan returned zero known vulnerabilities and nine warnings at advisory database commit 3eebb903b. The unmaintained entries are chrono, chrono-tz, humantime, proc-macro-error, ttf-parser, zbus_names, zvariant and zvariant_derive. The unsound entry is glib 0.18.5 in the Linux GTK/WebKit dependency chain. This is not the separate historical vulnerability total from v2026.11.13. Unused JavaScript bindings and frontend plugin permissions were removed; the nine warned packages still have callers in the resolved dependency graph. |

### Remaining RustSec warnings

| Package | Version | Advisory | Finding |
| --- | --- | --- | --- |
| chrono | 0.4.45 | RUSTSEC-2026-0543 | Unmaintained |
| chrono-tz | 0.10.4 | RUSTSEC-2026-0555 | Unmaintained |
| humantime | 2.4.0 | RUSTSEC-2026-0542 | Unmaintained |
| proc-macro-error | 1.0.4 | RUSTSEC-2024-0370 | Unmaintained |
| ttf-parser | 0.25.1 | RUSTSEC-2026-0192 | Unmaintained |
| zbus_names | 4.3.5 | RUSTSEC-2026-0371 | Unmaintained |
| zvariant | 5.15.1 | RUSTSEC-2026-0370 | Unmaintained |
| zvariant_derive | 5.15.1 | RUSTSEC-2026-0372 | Unmaintained |
| glib | 0.18.5 | RUSTSEC-2024-0429 | Unsound iterator implementation for VariantStrIter |

These packages have dependents. Chrono and chrono-tz enter through the parser and Arrow/DataFusion. Humantime enters through object_store. Ttf-parser enters through the overlay font stack. The zbus packages are in Linux portal integration. Glib and proc-macro-error enter through the Linux GUI stack, including GTK and WebKitGTK. Plan a compatible dependency-chain update before replacing the affected Linux GUI libraries.

In v2026.11.27, the WebView CSP permitted the Font Awesome stylesheet and fonts from cdnjs. It grants the development server a separate localhost/WebSocket connection allowance. See the [Tauri CSP documentation](https://v2.tauri.app/security/csp/).

Verification passed on Windows with the final lockfile. The combined suite passed 33 Tauri, eight overlay and 19 shared-type tests. A separate DataFusion regression confirmed text binding and blocked a DDL operation. The archive example restored a synthetic combat-log copy byte for byte with its modification time. The loopback socket test exercised authorization, response headers and an oversized request. A JavaScript harness confirmed that the token travels as a header and that previously rendered object URLs are removed on revision change. WASM type checking, Rust formatting, JavaScript syntax and CSS checks passed.

Installed OBS, live Parsely upload and production WebView startup require separate runtime validation. Linux GTK/WebKit packaging, normal OBS polling under load, and ACLs of actual installed profiles also remain outside this review. Use copies or synthetic input for file-operation tests. Existing private configuration backups can still contain an old Parsely password until the profile owner accounts for them.

## v2026.11.27 integration candidate

The common base is v2026.11.13, commit 0191d33eed86c29444970e63831320950d18290b. The Privacy Edition starts from c498603aa0852aa87a989b85421b4f7699c2d18f. The stable upstream tag v2026.11.27 resolves to 410f66daf582b843577fedde4ed1cffdbcab181d. Integration is in the separate update/v2026.11.27 worktree. The three-way merge had 40 conflicted files.

The integration uses the upstream service and settings modules. The centralized path API uses the established baras-privacy data namespace and the absolute BARAS_PRIVACY_TEST_PROFILE override. Fresh isolated profiles require an explicitly configured test log directory. The installer identity and disabled updater were retained. The build workflow keeps generic AppImage and AppDir discovery and uses privacy-v tags for a future authorized release.

The OBS browser source still renders separately from native overlays and uses an explicit list of permitted overlay types. It excludes Notes, Alerts, and countdown timers A/B. Numeric metric presets continue to work in OBS. Custom metric templates omit literal text outside a small set of punctuation in the OBS output. Changing OBS alias settings invalidates cached frames.

RustSec snapshot 3eebb903b dated 2026-11-27 flagged cookie 0.18.2 and url 2.5.8. Updating to cookie 0.18.3 and url 2.5.9, which also moved form_urlencoded to 1.2.3, produced zero known vulnerabilities in that snapshot. Eight unmaintained and one unsound warning remain. Audit the actual release lockfile again before publishing.

The Windows parse-worker build and the WASM frontend check passed. The integrated source passed 19 shared-type tests and eight overlay tests. All four focused Windows OBS tests passed with the final lockfile. The isolated archive test restored a synthetic combat log byte for byte and preserved its modification time. Upstream corrected the compact-number assertion that failed in the v2026.11.13 baseline. The AppImage discovery script was exercised with a renamed fixture containing spaces and rejected an ambiguous pair of images.

The Windows OBS tests use the Rust test harness. A passing cache test establishes that stale entries are excluded when the server selects a scene or PNG. End-to-end OBS tests must cover requests already in flight and images already displayed when a name is revoked. The existing restrictions of numeric identity, activity boundaries and custom effect text still need review before release. Full Linux packaging, SWTOR/OBS interaction and installation or profile-migration testing remain release validation work.

The existing installation and its profile remain the production reference. Rollback for the integration work uses the unchanged privacy-edition branch. Preserve the previous verified binaries and a copy of the Privacy Edition profile before testing a real-profile migration. Deployment rollback must restore the matching profile copy along with the earlier binary if the new version changes the data format.

## v2026.11.13 publication baseline

The publication source is derived from upstream BARAS v2026.11.13 and the local Privacy Edition changes. The Rust dependency refresh resolved all 27 vulnerabilities reported by the initial RustSec scan. The rescan reported zero vulnerabilities and nine warnings (seven unmaintained and two unsound). These counts are specific to the advisory snapshot used.

The roster is runtime data in characters.json under the user's BARAS Privacy Edition data directory. The release sources and configured bundle resources contain no roster snapshot, combat-log copies, or personal configuration. A fresh Privacy Edition profile starts with an empty roster and can populate it by reading that user's logs. An existing installation continues to read its existing profile.

For isolated release validation, BARAS_PRIVACY_TEST_PROFILE accepts an absolute path to a dedicated profile directory. Synthetic raid entries remain debug-only.
