# Multi-cat parity: Windows 10/11

The desktop uses one input capture and one catalogue. A companion is a window
with its own durable profile; it is not another input hook or an alias for
the main pet. Clicking from a companion menu must not overwrite the main pet.

| Scope | Expected behavior |
| --- | --- |
| App-wide | Volume, mute, opacity, placement on a selected display, key bubbles, privacy, pause, click-through/hover fade, topmost and fullscreen yield, FPS and app integration toggles. Preview and commit are distinct. Explicit display selection places the cats together; free placement preserves separate positions. |
| Per cat | Skin, per-dimension outfit, 2D/3D, layout, size, collar, name tag, position and visibility. New cats copy only initial layout/mode/collar defaults, not subsequent edits. Hide one cat without hiding siblings. The System management row and the Appearance menu both require confirmation before deleting a companion. |
| Per cat gameplay | Fishing and knitting progress use a profile-specific storage path. The stock used to feed a treat is from that cat's own fishing state. The tail-key editor opens on the selected cat; tail-key policy is shared. Handover animation has a separate native window session. |
| Shared integrations | One updater, one tray, one OBS source/server and one Live capture window remain. This pass does not implement choosing/capturing multiple cats in OBS/Live or companion-specific native Agent bubble expansion. A companion can render the shared Agent events within its own window. |

Physical typing/click audio has a single player so four cats do not produce
four copies of a click. Direct interaction sounds and idle sounds still use
the app-wide sound policy. The existing privacy gate remains upstream of
publication; never log key values or use a real password as a test fixture.

## Native acceptance (not equivalent to Playwright)

Use a fresh Windows user or disposable VM with WebView2 and no other KuroCat
process. An unzip folder does not isolate the user settings. First test
two pets, then the cap of four. Foreground a plain-text editor, press/release
a harmless key, move the pointer far from and then over the cats, and observe
each cat separately. Hide/pause during a held key, release in the editor, then
show/resume; no pet should retain the animation. In a local dummy password
field, check that plain key-specific visuals do not escape privacy mode.
Browser event injection cannot validate this production path.

From a companion menu, drag/cancel opacity (all previews revert); drag/save,
restart, and compare both the settings and all rendered cats. Select a
different monitor, validate every window and then unplug it; exercise mixed
DPI and fullscreen. From one cat, change size, skin, key layout and wardrobe:
siblings must not change even if they wear the same skin. Confirm position,
visibility, outfit and play progress after an actual restart. Test interactive
fishing and clicking the scoped tail-key picker, close then reopen the menu
on another cat, and check the progress/picker did not switch targets. Check
cancel then confirm on both delete paths and verify the remaining cat and shared
skins. Test both 2D and 3D and note any display or audio exceptions.

The original two legacy skin files were not supplied for format validation.
Do not install an unsigned fork over a profile that you have not backed up.
