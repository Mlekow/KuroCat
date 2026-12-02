# Multiple desktop cats (Windows 10/11 preview)

In a Windows developer build, right-click the original cat or the tray icon,
open **System → General Settings → Desktop cats** (小猫管理), and choose **Add
a cat**. You can have one original pet and up to three companions. The main
pet retains its existing settings, custom skins, 2D/3D rendering and input
activity. Each companion can use built-in and custom 2D skins from the same catalog as the
main pet, and can be dragged independently by its head/body. Change its skin, hide/show it or remove it
in the manager. Hiding retains its slot and placement; removing frees the slot.

Custom skins use KuroCat's existing JSON appearance schema, stored in
`%APPDATA%\kuro-cat-pet\cats.json`. Use the existing `get_cat_schema` and
`upsert_cat` MCP commands to add a skin without switching the main cat
(`activate: false`). The selected companion updates when an installed skin
is edited. If a custom ID is removed, the companion shows a default skin
but remembers the selected ID and restores it if the skin is added back.
Image/sprite-sheet skin packs are not imported by this JSON path.

The app saves each companion's skin, position and hide/show preference in
the local `companions-v1.json` next to the main settings. Each companion also
saves its own size (50%, 75%, 100%, 125% or 150%). Older profiles start at 100%. A reopened app
restores visible companions. A removed monitor falls back to the visible
work area. Global hide/pause and click-through still apply to all cats.
Right-click a companion to open the full settings menu beside that cat.
The selected cat’s skin, size and visibility apply to that cat only; the
scope banner explains that other controls still apply to the main pet or
the app. Quick clicks pet the cat; a 6 logical-pixel move or a 320 ms hold
starts a drag. Dragging honors the app’s click-through lock.

Companions share the original pet’s keyboard and mouse feed for local visual
reactions. They track the cursor relative to their own window, including when
the pointer is outside it. They install no additional input hook, do not play duplicate input sounds,
and stay out of the Agent and OBS feeds. They honor the shared key-bubble
setting and suppress key animations and bubbles when hidden or when password
privacy is active. Bubbles are transient local key labels, not input history.

Exit upstream KuroCat before a developer test; the fork shares its app
identity, instance lock and settings. Test in a fresh Windows user/VM
if you want to preserve the original's configuration.

```powershell
npm ci
npm run tauri:dev
```

## Windows desktop acceptance checklist

1. Open the manager, add three companions and confirm that adding a fifth
   total cat is disabled. Give the companions different skins. Verify that
   changing one does not change its neighbors or the main cat.
2. Drag two cats to distinct locations, using two displays with different DPI
   if available. Confirm independent movement and keep one companion hidden.
   Quit from the tray, launch again and check the positions, skins and hidden
   state. Show the hidden companion and confirm it returns to its place.
3. Unplug a secondary display, with a companion on it. Check that it returns
   to the visible work area; also try restarting without that display.
4. Remove one companion and add a new one, then toggle global hide/show,
   pause/resume and click-through. A locally hidden companion should stay
   hidden on global show. Quit and confirm there are no leftover windows.
5. Type and click in a separate app, then move the pointer between two cats.
   Check typing and mouse animations, and that their eyes look toward the
   pointer independently. Enter global pause, then resume; no key gets stuck.
   Resize one companion and confirm the other and the main cat do not change.
   After a tray restart, confirm both companion sizes were restored.
6. Open the menu by right-clicking a companion. Switch its skin, size and
   visibility and confirm the main cat stays unchanged; open via the tray
   to confirm the menu resets to the main cat. Click, hold, and cross
   monitors while dragging only one companion. Toggle keyboard bubbles and
   verify password privacy clears existing bubbles and suppresses new ones.
7. Start with no companion settings: only the original launches and its
   existing appearance/position still work.
