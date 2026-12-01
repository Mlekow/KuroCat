// Passive desktop companions; the main pet retains the app's input hooks.
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

#[cfg(any(windows, test))]
const MAX_COMPANIONS: usize = 3;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Profile {
    id: u32,
    skin: String,
    visible: bool,
    position: Option<(i32, i32)>,
}

#[cfg(any(windows, test))]
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Profiles {
    next_id: u32,
    cats: Vec<Profile>,
}

#[cfg(windows)]
fn builtin_skin(id: &str) -> Option<crate::cats::CatSkinConfig> {
    crate::cats::builtin_cats()
        .into_iter()
        .find(|skin| skin.id == id)
}

#[cfg(any(windows, test))]
impl Profiles {
    fn normalize(&mut self, valid_skin: impl Fn(&str) -> bool) {
        let mut seen = std::collections::HashSet::new();
        self.cats.retain(|cat| cat.id != 0 && seen.insert(cat.id));
        self.cats.truncate(MAX_COMPANIONS);
        for cat in &mut self.cats {
            if !valid_skin(&cat.skin) {
                cat.skin = "ragdoll".into();
            }
        }
        self.next_id = self
            .next_id
            .max(self.cats.iter().map(|cat| cat.id).max().unwrap_or(0));
    }

    fn add(&mut self, skin: String) -> Result<u32, String> {
        if self.cats.len() >= MAX_COMPANIONS {
            return Err("The desktop supports up to four cats.".into());
        }
        let id = self
            .next_id
            .checked_add(1)
            .ok_or("Companion ID space exhausted.")?;
        self.next_id = id;
        self.cats.push(Profile {
            id,
            skin,
            visible: true,
            position: None,
        });
        Ok(id)
    }
}

#[cfg(any(windows, test))]
#[derive(Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}

#[cfg(any(windows, test))]
impl Rect {
    fn clamp(self, point: (i32, i32), size: (u32, u32)) -> (i32, i32) {
        let x = i64::from(self.x);
        let y = i64::from(self.y);
        (
            i64::from(point.0).clamp(x, x + i64::from(self.w.saturating_sub(size.0))) as i32,
            i64::from(point.1).clamp(y, y + i64::from(self.h.saturating_sub(size.1))) as i32,
        )
    }

    fn overlap(self, other: Self) -> i64 {
        let width = (i64::from(self.x) + i64::from(self.w))
            .min(i64::from(other.x) + i64::from(other.w))
            - i64::from(self.x.max(other.x));
        let height = (i64::from(self.y) + i64::from(self.h))
            .min(i64::from(other.y) + i64::from(other.h))
            - i64::from(self.y.max(other.y));
        width.max(0).saturating_mul(height.max(0))
    }
}

#[cfg(any(windows, test))]
fn frame(point: (i32, i32), size: (u32, u32)) -> Rect {
    Rect {
        x: point.0,
        y: point.1,
        w: size.0,
        h: size.1,
    }
}

#[cfg(any(windows, test))]
fn target_position(
    saved: Option<(i32, i32)>,
    anchor: Rect,
    work_areas: &[(Rect, (u32, u32))],
    near: usize,
    occupied: &[Rect],
    gap: i32,
) -> Option<(i32, i32)> {
    let (area, size) = *work_areas.get(near)?;
    if let Some(point) = saved {
        if let Some((best, best_size)) = work_areas
            .iter()
            .filter(|(area, size)| area.overlap(frame(point, *size)) > 0)
            .max_by_key(|(area, size)| area.overlap(frame(point, *size)))
        {
            return Some(best.clamp(point, *best_size));
        }
    }
    let (w, h) = (size.0 as i32, size.1 as i32);
    let y = anchor.y.saturating_add_unsigned(anchor.h).saturating_sub(h);
    let mut best = None;
    for distance in 0..=MAX_COMPANIONS as i32 {
        let shift = distance.saturating_mul(w.saturating_add(gap));
        let right = anchor
            .x
            .saturating_add_unsigned(anchor.w)
            .saturating_add(gap)
            .saturating_add(shift);
        let left = anchor
            .x
            .saturating_sub(w)
            .saturating_sub(gap)
            .saturating_sub(shift);
        for candidate in [
            (right, y),
            (left, y),
            (right, y.saturating_sub(h + gap)),
            (left, y.saturating_sub(h + gap)),
        ] {
            let point = area.clamp(candidate, size);
            let rect = frame(point, size);
            let score = occupied.iter().fold(anchor.overlap(rect), |score, r| {
                score.saturating_add(r.overlap(rect))
            });
            if score == 0 {
                return Some(point);
            }
            if best.is_none_or(|(prev, _)| score < prev) {
                best = Some((score, point));
            }
        }
    }
    best.map(|(_, point)| point)
}

pub(crate) fn supported() -> bool {
    #[cfg(windows)]
    {
        !crate::win_needs_win7_ulw()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(any(windows, test))]
fn save(destination: &std::path::Path, profiles: &Profiles) -> std::io::Result<()> {
    use std::{fs, io};
    if let Some(dir) = destination.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = destination.with_extension(format!("json.{}.tmp", std::process::id()));
    let bytes = serde_json::to_vec_pretty(profiles).map_err(io::Error::other)?;
    let result = fs::write(&temporary, bytes).and_then(|()| fs::rename(&temporary, destination));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::{AppState, APP_SHUTTING_DOWN, WEBVIEW_BROWSER_ARGS};
    use std::{
        fs, io,
        sync::{atomic::Ordering, LazyLock, Mutex},
        time::Duration,
    };
    use tauri::{
        Emitter, EventTarget, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
        WebviewWindowBuilder,
    };

    const PREFIX: &str = "companion-cat-";
    const VISIBILITY: &str = "kuro-companion-visibility";
    const SKIN: &str = "kuro-companion-skin";

    struct Store {
        profiles: Profiles,
        dirty: bool,
    }
    static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| {
        let mut profiles: Profiles = fs::read_to_string(path())
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        profiles.normalize(|id| builtin_skin(id).is_some());
        Mutex::new(Store {
            profiles,
            dirty: false,
        })
    });
    // Keep native window calls outside the store lock (they may dispatch GUI events).
    static RECONCILING: Mutex<()> = Mutex::new(());

    fn path() -> std::path::PathBuf {
        crate::config::app_data_dir().join("companions-v1.json")
    }

    fn label(id: u32) -> String {
        format!("{PREFIX}{id}")
    }

    pub(super) fn id_from_window(window: &WebviewWindow) -> Option<u32> {
        window.label().strip_prefix(PREFIX)?.parse().ok()
    }

    pub(super) fn flush() -> io::Result<()> {
        if let Ok(mut store) = STORE.lock() {
            if store.dirty {
                save(&path(), &store.profiles)?;
                store.dirty = false;
            }
        }
        Ok(())
    }

    pub(super) fn profiles() -> Vec<Profile> {
        STORE.lock().unwrap().profiles.cats.clone()
    }

    fn window_rect(win: &WebviewWindow) -> Option<Rect> {
        let pos = win.outer_position().ok()?;
        let size = win.outer_size().ok()?;
        Some(frame((pos.x, pos.y), (size.width, size.height)))
    }

    fn place(
        app: &AppHandle,
        cat: &WebviewWindow,
        saved: Option<(i32, i32)>,
        reflow: bool,
    ) -> tauri::Result<()> {
        let Some(main) = app.get_webview_window("main") else {
            return cat.center();
        };
        let active = main
            .current_monitor()
            .ok()
            .flatten()
            .or(main.primary_monitor().ok().flatten());
        let monitors = main.available_monitors()?;
        let near = active
            .as_ref()
            .and_then(|m| {
                monitors
                    .iter()
                    .position(|other| other.position() == m.position())
            })
            .unwrap_or(0);
        let areas: Vec<_> = monitors
            .iter()
            .map(|m| {
                let a = m.work_area();
                let dpi = m.scale_factor();
                (
                    frame((a.position.x, a.position.y), (a.size.width, a.size.height)),
                    ((260.0 * dpi).ceil() as u32, (274.0 * dpi).ceil() as u32),
                )
            })
            .collect();
        if areas.is_empty() {
            return if reflow { Ok(()) } else { cat.center() };
        }
        if reflow
            && window_rect(cat)
                .is_some_and(|rect| areas.iter().any(|(area, _)| area.overlap(rect) > 0))
        {
            return Ok(());
        }
        let area = areas[near].0;
        let anchor = window_rect(&main).unwrap_or(frame((area.x, area.y), (1, 1)));
        let occupied: Vec<_> = app
            .webview_windows()
            .into_values()
            .filter(|w| {
                w.label() != cat.label()
                    && id_from_window(w).is_some()
                    && w.is_visible().unwrap_or(false)
            })
            .filter_map(|w| window_rect(&w))
            .collect();
        let gap = (12.0 * monitors[near].scale_factor()).ceil() as i32;
        if let Some((x, y)) = target_position(saved, anchor, &areas, near, &occupied, gap) {
            cat.set_position(PhysicalPosition::new(x, y))?;
        }
        Ok(())
    }

    pub(super) fn recover_offscreen(app: &AppHandle) {
        for cat in app
            .webview_windows()
            .into_values()
            .filter(|w| id_from_window(w).is_some())
        {
            let _ = place(app, &cat, None, true);
        }
    }

    fn visible(cat: &WebviewWindow, value: bool) -> tauri::Result<()> {
        if value {
            cat.show()?;
        } else {
            cat.hide()?;
        }
        cat.emit_to(EventTarget::window(cat.label()), VISIBILITY, value)
    }

    pub(super) fn set_visible(app: &AppHandle, value: bool) {
        for p in profiles() {
            if let Some(w) = app.get_webview_window(&label(p.id)) {
                let _ = visible(&w, value && p.visible);
            }
        }
    }

    pub(super) fn apply_settings(app: &AppHandle) {
        let (locked, top, yield_fs) = {
            let state = app.state::<AppState>();
            let s = state.settings.lock().unwrap();
            (
                s.click_through_locked,
                s.always_on_top,
                s.yield_on_fullscreen,
            )
        };
        for cat in app
            .webview_windows()
            .into_values()
            .filter(|w| id_from_window(w).is_some())
        {
            let _ = cat.set_always_on_top(top && !yield_fs);
            let _ = cat.set_ignore_cursor_events(locked);
        }
    }

    fn remember_position(id: u32, point: (i32, i32)) {
        let mut s = STORE.lock().unwrap();
        if let Some(profile) = s.profiles.cats.iter_mut().find(|c| c.id == id) {
            if profile.position != Some(point) {
                profile.position = Some(point);
                s.dirty = true;
            }
        }
    }

    fn sync_profile(app: &AppHandle, p: &Profile) -> tauri::Result<()> {
        let name = label(p.id);
        if APP_SHUTTING_DOWN.load(Ordering::Acquire) {
            return Ok(());
        }
        let should_show = p.visible && crate::is_pet_visible(app);
        if let Some(cat) = app.get_webview_window(&name) {
            cat.emit_to(
                EventTarget::window(cat.label()),
                SKIN,
                builtin_skin(&p.skin),
            )?;
            return visible(&cat, should_show);
        }
        if !p.visible {
            return Ok(());
        }
        let cat = WebviewWindowBuilder::new(app, name, WebviewUrl::App("second-cat.html".into()))
            .title("KuroCat Companion")
            .inner_size(260.0, 274.0)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .additional_browser_args(WEBVIEW_BROWSER_ARGS)
            .build()?;
        let finish = || -> tauri::Result<()> {
            place(app, &cat, p.position, false)?;
            let id = p.id;
            if let Ok(pos) = cat.outer_position() {
                remember_position(id, (pos.x, pos.y));
            }
            cat.on_window_event(move |event| {
                if let tauri::WindowEvent::Moved(pos) = event {
                    if !APP_SHUTTING_DOWN.load(Ordering::Acquire) {
                        remember_position(id, (pos.x, pos.y));
                    }
                }
            });
            apply_settings(app);
            if APP_SHUTTING_DOWN.load(Ordering::Acquire) {
                cat.destroy()
            } else {
                visible(&cat, p.visible && crate::is_pet_visible(app))
            }
        };
        if let Err(err) = finish() {
            let _ = cat.destroy();
            return Err(err);
        }
        Ok(())
    }

    pub(super) fn start(app: AppHandle) {
        if !supported() {
            return;
        }
        std::thread::spawn(move || {
            {
                let _serial = RECONCILING.lock().unwrap();
                for p in profiles() {
                    if let Err(err) = sync_profile(&app, &p) {
                        eprintln!("[kurocat] companion {} could not be restored: {err}", p.id);
                    }
                }
            }
            while !APP_SHUTTING_DOWN.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(500));
                if let Err(err) = flush() {
                    eprintln!("[kurocat] could not save companion positions: {err}");
                    std::thread::sleep(Duration::from_secs(4));
                }
            }
        });
    }

    pub(super) fn shutdown(app: &AppHandle) {
        if !supported() {
            return;
        }
        if let Err(err) = flush() {
            eprintln!("[kurocat] could not save companion positions on exit: {err}");
        }
        for cat in app
            .webview_windows()
            .into_values()
            .filter(|w| id_from_window(w).is_some())
        {
            let _ = cat.destroy();
        }
    }

    pub(super) fn change(
        app: &AppHandle,
        action: &str,
        id: Option<u32>,
        skin: Option<String>,
        visible: Option<bool>,
    ) -> Result<Vec<Profile>, String> {
        let _serial = RECONCILING
            .try_lock()
            .map_err(|_| "Companion windows are busy. Try again.")?;
        if APP_SHUTTING_DOWN.load(Ordering::Acquire) {
            return Err("KuroCat is exiting.".into());
        }
        let (changed, remove) = {
            let mut store = STORE.lock().unwrap();
            let mut next = store.profiles.clone();
            let (id, remove) = match action {
                "add" => (
                    next.add(checked_skin(skin.unwrap_or_else(|| "ragdoll".into()))?)?,
                    false,
                ),
                "set" | "remove" => {
                    let id = id.ok_or("A companion ID is required.")?;
                    let index = next
                        .cats
                        .iter()
                        .position(|p| p.id == id)
                        .ok_or("This companion no longer exists.")?;
                    if action == "remove" {
                        next.cats.remove(index);
                    } else {
                        if let Some(skin) = skin {
                            next.cats[index].skin = checked_skin(skin)?;
                        }
                        if let Some(value) = visible {
                            next.cats[index].visible = value;
                        }
                    }
                    (id, action == "remove")
                }
                _ => return Err("Unknown companion action.".into()),
            };
            save(&path(), &next).map_err(|e| format!("Could not save companion settings: {e}"))?;
            let changed = next.cats.iter().find(|p| p.id == id).cloned();
            store.profiles = next;
            store.dirty = false;
            (changed, remove.then_some(id))
        };
        if let Some(id) = remove {
            if let Some(cat) = app.get_webview_window(&label(id)) {
                cat.destroy().map_err(|e| e.to_string())?;
            }
        }
        if let Some(p) = changed {
            sync_profile(app, &p).map_err(|e| e.to_string())?;
        }
        Ok(profiles())
    }

    fn checked_skin(skin: String) -> Result<String, String> {
        if builtin_skin(&skin).is_some() {
            Ok(skin)
        } else {
            Err("Unknown built-in companion skin.".into())
        }
    }
}

pub(crate) fn start(_app: AppHandle) {
    #[cfg(windows)]
    windows::start(_app);
}

pub(crate) fn shutdown(_app: &AppHandle) {
    #[cfg(windows)]
    windows::shutdown(_app);
}

#[cfg(windows)]
pub(crate) fn recover_offscreen(app: &AppHandle) {
    if supported() {
        windows::recover_offscreen(app);
    }
}

pub(crate) fn set_visible(_app: &AppHandle, _visible: bool) {
    #[cfg(windows)]
    if supported() {
        windows::set_visible(_app, _visible);
    }
}

pub(crate) fn apply_settings(_app: &AppHandle) {
    #[cfg(windows)]
    if supported() {
        windows::apply_settings(_app);
    }
}

#[tauri::command]
pub(crate) fn get_companion_profiles(caller: tauri::WebviewWindow) -> Vec<Profile> {
    #[cfg(windows)]
    if caller.label() == "menu" && supported() {
        return windows::profiles();
    }
    let _ = caller;
    Vec::new()
}

#[tauri::command]
pub(crate) fn get_companion_skin(
    caller: tauri::WebviewWindow,
) -> Option<crate::cats::CatSkinConfig> {
    #[cfg(windows)]
    if supported() {
        let id = windows::id_from_window(&caller)?;
        return builtin_skin(&windows::profiles().into_iter().find(|p| p.id == id)?.skin);
    }
    let _ = caller;
    None
}

#[tauri::command]
pub(crate) async fn change_companion(
    app: AppHandle,
    caller: tauri::WebviewWindow,
    action: String,
    id: Option<u32>,
    skin: Option<String>,
    visible: Option<bool>,
) -> Result<Vec<Profile>, String> {
    #[cfg(windows)]
    if caller.label() == "menu" && supported() {
        return windows::change(&app, &action, id, skin, visible);
    }
    let _ = (app, caller, action, id, skin, visible);
    Err("Companion management requires the Windows 10/11 settings menu.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORK: Rect = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1040,
    };
    const LEFT: Rect = Rect {
        x: -1920,
        y: -100,
        w: 1920,
        h: 1040,
    };
    const SIZE: (u32, u32) = (260, 274);
    const ANCHOR: Rect = Rect {
        x: 100,
        y: 100,
        w: 420,
        h: 440,
    };

    #[test]
    fn first_three_companions_do_not_overlap_when_space_is_available() {
        let mut occupied = Vec::new();
        for _ in 0..3 {
            let point = target_position(None, ANCHOR, &[(WORK, SIZE)], 0, &occupied, 12).unwrap();
            let rect = frame(point, SIZE);
            assert_eq!(rect.overlap(ANCHOR), 0);
            assert!(occupied.iter().all(|r| rect.overlap(*r) == 0));
            occupied.push(rect);
        }
    }
    #[test]
    fn saved_position_handles_mixed_dpi_and_unplugged_screen() {
        let areas = &[(WORK, SIZE), (LEFT, (390, 411))];
        assert_eq!(
            target_position(Some((-1500, 40)), ANCHOR, areas, 0, &[], 12),
            Some((-1500, 40))
        );
        assert_eq!(
            target_position(Some((-1500, 40)), ANCHOR, &[(WORK, SIZE)], 0, &[], 12),
            Some((532, 266))
        );
        assert_eq!(
            target_position(Some((1880, 1020)), ANCHOR, areas, 0, &[], 12),
            Some((1660, 766))
        );
    }
    #[test]
    fn round_trip_preserves_individual_skins_positions_and_visibility() {
        let mut p = Profiles::default();
        p.add("ragdoll".into()).unwrap();
        p.add("black".into()).unwrap();
        p.cats[0].position = Some((-500, 300));
        p.cats[1].position = Some((1200, 200));
        p.cats[1].visible = false;
        let r: Profiles = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(r.cats, p.cats);
    }
    #[test]
    fn atomic_save_replaces_an_existing_profile_file() {
        let dir =
            std::env::temp_dir().join(format!("kurocat-companion-test-{}", std::process::id()));
        let path = dir.join("companions-v1.json");
        let mut p = Profiles::default();
        p.add("ragdoll".into()).unwrap();
        save(&path, &p).unwrap();
        p.cats[0].skin = "calico".into();
        p.cats[0].position = Some((701, 8));
        save(&path, &p).unwrap();
        let r: Profiles = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(r.cats, p.cats);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn limit_counts_hidden_profiles_and_removed_ids_are_not_reused() {
        let mut p = Profiles::default();
        for _ in 0..3 {
            p.add("ragdoll".into()).unwrap();
        }
        p.cats[0].visible = false;
        assert!(p.add("black".into()).is_err());
        p.cats.remove(0);
        assert_eq!(p.add("black".into()).unwrap(), 4);
    }
    #[test]
    fn invalid_skin_and_duplicate_saved_ids_are_normalized() {
        let mut p = Profiles::default();
        p.add("gone".into()).unwrap();
        p.cats.push(p.cats[0].clone());
        p.next_id = 0;
        p.normalize(|id| id == "ragdoll");
        assert_eq!(p.cats.len(), 1);
        assert_eq!(p.cats[0].skin, "ragdoll");
        assert_eq!(p.add("ragdoll".into()).unwrap(), 2);
    }
}
