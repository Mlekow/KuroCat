# Two desktop cats (Windows 10/11 preview)

In a Windows developer build, right-click the original cat or its tray icon,
open **System → General Settings**, and turn on **Show a second cat**. A 2D
ragdoll appears beside the original where the current monitor's working area
allows it. Press and drag the ragdoll's head/body to put it somewhere else.
Turn the switch off to close just the ragdoll. The switch and the ragdoll's
position are session-only; turning it off and back on places it beside the
original again.

The original keeps its current skin, render mode, settings and input activity.
The companion has no global keyboard/mouse listener, agent activity or OBS
stream. The existing show/hide and pause controls hide both. The packaging
target and application identity are unchanged: exit the upstream application
before testing the developer build; this is not an independent installer.

```powershell
npm ci
npm run tauri:dev
```

## Windows desktop acceptance checklist

1. Start with one pet; enable the switch and see exactly two pets. Drag the
   companion, then drag the original. Confirm the other window stays put.
2. Try switching the original between 2D and 3D, then disable/re-enable the
   companion. The original keeps its settings and there is never a third pet.
3. Test hide/show, pause/resume, click-through lock/unlock and quitting. Check
   that the companion follows visibility, can be dragged again after unlock,
   and disappears on quit.
4. On a second monitor with different DPI, put the original near either work
   area edge and enable the companion. Check that it starts within view and
   can be dragged between monitors.
