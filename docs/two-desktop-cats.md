# Multiple desktop cats (Windows 10/11 preview)

In a Windows developer build, right-click the original cat or the tray icon,
open **System → General Settings → Desktop cats** (小猫管理), and choose **Add
a cat**. You can have one original pet and up to three companions. The main
pet retains its existing settings, custom skins, 2D/3D rendering and input
activity. Each companion uses the built-in 2D skins and can be dragged
independently by its head/body. Change its skin, hide/show it or remove it
in the manager. Hiding retains its slot and placement; removing frees the slot.

The app saves each companion's skin, position and hide/show preference in
the local `companions-v1.json` next to the main settings. A reopened app
restores visible companions. A removed monitor falls back to the visible
work area. Global hide/pause and click-through still apply to all cats.
Companions do not register separate global input or agent listeners and
are not rendered in the OBS feed.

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
5. Start with no companion settings: only the original launches and its
   existing appearance/position still work.
