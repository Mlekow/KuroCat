# Multiple desktop cats (Windows preview)

Windows 10/11 can show the main cat and up to three companions. Right-click
any cat and choose **Add companion**. Right-click a companion and choose
**Delete this cat**, then **Confirm deletion**. The main cat cannot be deleted.
Deleting a companion removes its saved instance and position, not its skin
from the shared library. The manager is still under **System → General
settings → Desktop Cats**.

Companions now use the main desktop renderer and interaction handlers, not a
separate 2D approximation. Each cat can select built-in or imported KuroCat
skins, 2D/3D, keyboard layout, and continuous 20–150% size. Use the main
window's wardrobe to import an upstream 5.2.1 package into the shared library.
Select it from the target cat's skin picker. Companions load the selected
skin's art, not the main cat's currently equipped art. The companion
profile also remembers visibility, position and edge dock. Name tags are saved
per cat and skin, and companion collar changes do not change the main cat.
An unsaved scale preview is cleared when the menu closes or changes target.
Older profiles keep
their IDs, skin, position, visibility and saved size; layout and render mode
inherit the app settings until changed. If a custom skin is missing, its saved
ID stays in the profile so reimporting it restores the selection. Existing
upstream compatibility rules for 2D-only skins and WebGL fallback still apply;
this build does not import arbitrary legacy PNG or sprite-sheet formats.
The upstream wardrobe import/equip editor and fishing state remain main-cat controls.

One desktop input listener feeds all cats. Key and pointer animations, bubbles,
hover/tap/drag and pointer tracking use the same frontend handlers. Browser
windows do not make duplicate global sounds. Privacy, pause, and quit remain
app-wide, and OBS/Agent overlays, updater, and application-level controls
remain owned by the main cat. OS-level companion windows are only built on
Windows 10/11; unsupported platforms still have the original main window.

## Verification

- Run `npm run build`, then run the browser suite against the resulting Vite
  preview using `node scripts/test-companion-parity.cjs` with Playwright available.
  The suite uses mocked desktop IPC; it does not prove Windows native behavior.
  It includes a synthetic imported head texture that must draw on the selected
  companion after reload and not on the main cat. This bypasses the native
  importer and uses a mock profile on reload; it is not a real disk migration.
- The independent Rust transaction tests inject failures in prepare, save, and
  native completion for add/delete, test retries, and preserve multiple error
  messages when rollback itself fails. They also check that a settings refresh
  queued during add/delete is retained, and that a menu preview is reset for
  the correct companion when changing target or closing.
- Native Windows acceptance still to run: start with the old profile JSON,
  verify both window sizes at 83% and 108-key layout, resize and drag only one
  cat, dock/undock each cat, change a companion to 3D, restart, check both
  displays and a mixed-DPI setup, and verify password mode does not expose
  bubbles. Also check topmost restores after fullscreen on the same monitor
  and that cancelling the resize slider restores the saved scale. Run this
  with a disposable user/profile; this fork shares the
  original application's settings directory and single-instance lock.

Exit the old KuroCat from its tray before launching. Extract both the executable
and WebView2Loader.dll to a fresh directory, not over an installed copy. This is
an unsigned portable build and requires Microsoft Edge WebView2 Runtime.

## Windows packages from the fork

Pushes to `feat/multi-cat-windows-release` build an unsigned NSIS x64 installer
on GitHub Actions. In that run's **Artifacts**, download
`kurocat-multicat-windows-x64-unsigned`; it contains the installer and a
SHA-256 file. These are test builds, not public releases. Windows SmartScreen may
warn about unsigned software. The platform build is not a desktop interaction test.

When a release is approved, push a dedicated tag such as `multi-cat-v5.2.2-rc.1`
on this branch. The version must match the Tauri package version. The tag run
creates only a draft GitHub Release with the verified build outputs; publishing
it is a separate manual decision. Do not use upstream's `v*` release tags in
the fork. The release workflow uses no SignPath or personal credentials.

The built-in updater still references upstream. Do not use it to update this
fork; install a verified fork package instead. The upstream app and this fork
can share Windows profile data, so test upgrades in a disposable profile first.
Community accessory importing/equipping remains a main-cat operation in this
rebase; companions must not inherit that mutable equipment even with the same skin.
