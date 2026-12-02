// Passive desktop companions; the main pet retains the app's input hooks.
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
#[cfg(windows)]
use tauri::Manager;

#[cfg(any(windows, test))]
const MAX_COMPANIONS: usize = 3;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Profile {
    id: u32,
    skin: String,
    visible: bool,
    position: Option<(i32, i32)>,
    #[serde(default = "default_size_percent")]
    size_percent: u16,
}

fn default_size_percent() -> u16 {
    100
}

#[cfg(any(windows, test))]
fn normalize_size_percent(value: u16) -> u16 {
    value.clamp(50, 150)
}

#[cfg(any(windows, test))]
fn companion_dimensions(percent: u16) -> (f64, f64) {
    let factor = f64::from(normalize_size_percent(percent)) / 100.0;
    (260.0 * factor, 274.0 * factor)
}

#[cfg(any(windows, test))]
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Profiles {
    next_id: u32,
    cats: Vec<Profile>,
}

#[cfg(any(windows, test))]
const DEFAULT_SKIN: &str = "ragdoll";

#[cfg(any(windows, test))]
fn resolve_skin<'a, T>(
    catalog: &'a [T],
    id: &str,
    skin_id: impl Fn(&T) -> &str,
) -> Option<&'a T> {
    catalog
        .iter()
        .find(|skin| skin_id(skin) == id)
        .or_else(|| catalog.iter().find(|skin| skin_id(skin) == DEFAULT_SKIN))
}

#[cfg(windows)]
fn companion_skin<'a>(
    skins: &'a [crate::cats::CatSkinConfig],
    id: &str,
) -> Option<&'a crate::cats::CatSkinConfig> {
    resolve_skin(skins, id, |skin| &skin.id)
}

#[cfg(any(windows, test))]
impl Profiles {
    fn normalize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.cats.retain(|cat| cat.id != 0 && seen.insert(cat.id));
        self.cats.truncate(MAX_COMPANIONS);
        for cat in &mut self.cats {
            cat.size_percent = normalize_size_percent(cat.size_percent);
            if cat.skin.trim().is_empty() {
                cat.skin = DEFAULT_SKIN.into();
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
            size_percent: default_size_percent(),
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
        Emitter, EventTarget, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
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
        profiles.normalize();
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

    pub(super) fn is_shutting_down() -> bool {
        APP_SHUTTING_DOWN.load(Ordering::Acquire)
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
        size_percent: u16,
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
        let (width, height) = companion_dimensions(size_percent);
        let areas: Vec<_> = monitors
            .iter()
            .map(|m| {
                let a = m.work_area();
                let dpi = m.scale_factor();
                (
                    frame((a.position.x, a.position.y), (a.size.width, a.size.height)),
                    ((width * dpi).ceil() as u32, (height * dpi).ceil() as u32),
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
        for profile in profiles() {
            if let Some(cat) = app.get_webview_window(&label(profile.id)) {
                let _ = place(app, &cat, None, profile.size_percent, true);
            }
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

    fn sync_profile(app: &AppHandle, p: &Profile, resize: bool) -> tauri::Result<()> {
        let name = label(p.id);
        if APP_SHUTTING_DOWN.load(Ordering::Acquire) {
            return Ok(());
        }
        let should_show = p.visible && crate::is_pet_visible(app);
        let (width, height) = companion_dimensions(p.size_percent);
        if let Some(cat) = app.get_webview_window(&name) {
            if resize {
                let position = cat.outer_position().ok().map(|pos| (pos.x, pos.y));
                cat.set_size(LogicalSize::new(width, height))?;
                place(app, &cat, position.or(p.position), p.size_percent, false)?;
            }
            cat.emit_to(
                EventTarget::window(cat.label()),
                SKIN,
                companion_skin(&crate::cats::all_cats(), &p.skin),
            )?;
            return visible(&cat, should_show);
        }
        if !p.visible {
            return Ok(());
        }
        let cat = WebviewWindowBuilder::new(app, name, WebviewUrl::App("second-cat.html".into()))
            .title("KuroCat Companion")
            .inner_size(width, height)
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
            place(app, &cat, p.position, p.size_percent, false)?;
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
                    if let Err(err) = sync_profile(&app, &p, false) {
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
        size_percent: Option<u16>,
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
                    next.add(checked_skin(skin.unwrap_or_else(|| DEFAULT_SKIN.into()))?)?,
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
                        if let Some(value) = size_percent {
                            next.cats[index].size_percent = normalize_size_percent(value);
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
            sync_profile(app, &p, size_percent.is_some()).map_err(|e| e.to_string())?;
        }
        Ok(profiles())
    }

    pub(super) fn refresh_skins(app: &AppHandle) {
        if APP_SHUTTING_DOWN.load(Ordering::Acquire) {
            return;
        }
        let catalog = crate::cats::all_cats();
        for profile in profiles() {
            if let Some(cat) = app.get_webview_window(&label(profile.id)) {
                let _ = cat.emit_to(
                    EventTarget::window(cat.label()),
                    SKIN,
                    companion_skin(&catalog, &profile.skin),
                );
            }
        }
    }

    fn checked_skin(skin: String) -> Result<String, String> {
        if crate::cats::all_cats().iter().any(|candidate| candidate.id == skin) {
            Ok(skin)
        } else {
            Err("The selected skin is not in the KuroCat skin library.".into())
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

#[cfg(windows)]
pub(crate) fn refresh_skins(app: &AppHandle) {
    if supported() {
        windows::refresh_skins(app);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Interaction {
    pub(crate) id: u32,
    pub(crate) locked: bool,
    show_key_bubbles: bool,
    privacy: bool,
}

#[tauri::command]
pub(crate) fn get_companion_interaction(app: AppHandle, caller: tauri::WebviewWindow) -> Option<Interaction> {
    #[cfg(windows)]
    if supported() {
        let id = windows::id_from_window(&caller)?;
        let profile = windows::profiles().into_iter().find(|p| p.id == id)?;
        // A hidden profile still needs a snapshot so it can be shown later without reloading.
        let state = app.state::<crate::AppState>();
        let settings = state.settings.lock().ok()?;
        return Some(Interaction {
            id: profile.id,
            locked: settings.click_through_locked,
            show_key_bubbles: settings.show_key_bubbles,
            privacy: crate::input_hook::password_privacy_active(),
        });
    }
    let _ = (app, caller);
    None
}

// The main pet has its own drag state and docking logic. Do not write either from a companion.
#[cfg(windows)]
fn drag_companion(app: AppHandle, cat: tauri::WebviewWindow) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{HWND, POINT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, IsWindowVisible, SetWindowPos, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
        SWP_NOSIZE, SWP_NOZORDER,
    };

    static DRAGGING: AtomicBool = AtomicBool::new(false);
    struct ResetDrag;
    impl Drop for ResetDrag {
        fn drop(&mut self) { DRAGGING.store(false, Ordering::Release); }
    }

    let interaction = get_companion_interaction(app.clone(), cat.clone())
        .ok_or("No companion to drag.")?;
    if interaction.locked || !cat.is_visible().unwrap_or(false) {
        return Ok(());
    }
    if DRAGGING.swap(true, Ordering::AcqRel) { return Ok(()); }
    let _reset = ResetDrag;
    let hwnd = cat.hwnd().map_err(|err| err.to_string())?.0 as HWND;
    let origin = cat.outer_position().map_err(|err| err.to_string())?;
    let mut start = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut start) } == 0 { return Err("Could not read the cursor position.".into()); }
    let began = Instant::now();
    let mut last = (origin.x, origin.y);
    while began.elapsed() < Duration::from_secs(60)
        && crate::input_hook::win_async_primary_button_down()
        && !windows::is_shutting_down()
        && app.get_webview_window(cat.label()).is_some()
        && unsafe { IsWindowVisible(hwnd) } != 0
    {
        if app.state::<crate::AppState>().settings.lock().map_or(true, |s| s.click_through_locked) {
            break;
        }
        let mut cursor = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut cursor) } == 0 { break; }
        let next = (
            origin.x.saturating_add(cursor.x.saturating_sub(start.x)),
            origin.y.saturating_add(cursor.y.saturating_sub(start.y)),
        );
        if next != last {
            // Use a regular move, not the Windows caption drag (which can snap or tile).
            if unsafe { SetWindowPos(hwnd, std::ptr::null_mut(), next.0, next.1, 0, 0,
                SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER) } == 0 {
                return Err("Could not move the companion window.".into());
            }
            last = next;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn start_companion_drag(app: AppHandle, caller: tauri::WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(move || drag_companion(app, caller))
        .await.map_err(|err| err.to_string())?;
    #[cfg(not(windows))]
    {
        let _ = (app, caller);
        Err("Companion drag requires Windows.".into())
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
        let profile = windows::profiles().into_iter().find(|p| p.id == id)?;
        return companion_skin(&crate::cats::all_cats(), &profile.skin).cloned();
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
    size_percent: Option<u16>,
) -> Result<Vec<Profile>, String> {
    #[cfg(windows)]
    if caller.label() == "menu" && supported() {
        return windows::change(&app, &action, id, skin, visible, size_percent);
    }
    let _ = (app, caller, action, id, skin, visible, size_percent);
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
    fn duplicate_saved_ids_are_normalized_without_losing_missing_skin_id() {
        let mut p = Profiles::default();
        p.add("gone".into()).unwrap();
        p.cats.push(p.cats[0].clone());
        p.next_id = 0;
        p.normalize();
        assert_eq!(p.cats.len(), 1);
        assert_eq!(p.cats[0].skin, "gone");
        assert_eq!(p.add("ragdoll".into()).unwrap(), 2);
    }

    #[test]
    fn independent_custom_skins_survive_missing_catalog_entry_and_reimport() {
        let mut profiles = Profiles::default();
        let a = profiles.add("custom-a".into()).unwrap();
        let b = profiles.add("custom-b".into()).unwrap();
        let stored = serde_json::to_string(&profiles).unwrap();
        let mut loaded: Profiles = serde_json::from_str(&stored).unwrap();
        loaded.normalize();
        let fallback = [(DEFAULT_SKIN, "default"), ("custom-b", "B")];
        let reimported = [(DEFAULT_SKIN, "default"), ("custom-a", "edited A"), ("custom-b", "B")];
        assert_eq!(loaded.cats[0].id, a);
        assert_eq!(loaded.cats[1].id, b);
        assert_eq!(resolve_skin(&fallback, &loaded.cats[0].skin, |entry| entry.0).unwrap().1, "default");
        assert_eq!(resolve_skin(&fallback, &loaded.cats[1].skin, |entry| entry.0).unwrap().1, "B");
        assert_eq!(resolve_skin(&reimported, &loaded.cats[0].skin, |entry| entry.0).unwrap().1, "edited A");
    }

    #[test]
    fn old_profiles_default_to_full_size_and_new_sizes_round_trip_independently() {
        let json = r#"{"nextId":2,"cats":[{"id":1,"skin":"black","visible":true,"position":[9,10]},{"id":2,"skin":"custom-a","visible":false,"position":null,"sizePercent":125}]}"#;
        let mut profiles: Profiles = serde_json::from_str(json).unwrap();
        profiles.normalize();
        assert_eq!(profiles.cats[0].size_percent, 100);
        assert_eq!(profiles.cats[1].size_percent, 125);
        assert_eq!(companion_dimensions(200), (390.0, 411.0));
        assert_eq!(companion_dimensions(0), (130.0, 137.0));
        profiles.cats[0].size_percent = 75;
        let loaded: Profiles = serde_json::from_str(&serde_json::to_string(&profiles).unwrap()).unwrap();
        assert_eq!(loaded.cats, profiles.cats);
    }

}
