# Multiple desktop cats (Windows preview)

Windows 10/11 can show the main cat and up to three companions. Right-click
any cat and choose **Add companion**. Right-click a companion and choose
**Delete this cat**, then **Confirm deletion**. The main cat cannot be deleted.
Deleting a companion removes its saved instance and position, not its skin
from the shared library. The manager is still under **System → General
settings → Desktop Cats**.

Companions now use the main desktop renderer and interaction handlers, not a
separate 2D approximation. Each cat can select built-in or imported KuroCat
JSON skins, 2D/3D, keyboard layout, and continuous 20–150% size. The companion
profile also remembers visibility, position and edge dock. Older profiles keep
their IDs, skin, position, visibility and saved size; layout and render mode
inherit the app settings until changed. If a custom skin is missing, its saved
ID stays in the profile so reimporting it restores the selection. Existing
upstream compatibility rules for 2D-only skins and WebGL fallback still apply;
this build does not import arbitrary legacy PNG or sprite-sheet formats.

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
- The independent Rust transaction tests inject failures in prepare, save, and
  native completion for add/delete, test retries, and preserve multiple error
  messages when rollback itself fails.
- Native Windows acceptance still to run: start with the old profile JSON,
  verify both window sizes at 83% and 108-key layout, resize and drag only one
  cat, dock/undock each cat, change a companion to 3D, restart, check both
  displays and a mixed-DPI setup, and verify password mode does not expose
  bubbles. Run this with a disposable user/profile; this fork shares the
  original application's settings directory and single-instance lock.

Exit the old KuroCat from its tray before launching. Extract both the executable
and WebView2Loader.dll to a fresh directory, not over an installed copy. This is
an unsigned portable build and requires Microsoft Edge WebView2 Runtime.
