// Companion windows share the main pet webview entry and desktop input hooks.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use crate::config::CatNameTagEntry;
use tauri::AppHandle;
use tauri::Manager;
#[cfg(windows)]
use tauri::Emitter;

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keyboard_layout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    render_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    peek_edge: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    wardrobe_loadouts: BTreeMap<String, WardrobeLoadout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    collar_color: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    cat_name_tags: BTreeMap<String, CatNameTagEntry>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WardrobeLoadout {
    accessories: serde_json::Value,
    asset_owner_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WardrobeEdit {
    skin: String,
    mode: String,
    loadout: WardrobeLoadout,
}

#[derive(Deserialize)]
pub(crate) struct NameTagEdit {
    skin: String,
    entry: CatNameTagEntry,
}

impl Profile {
    #[cfg(any(windows, test))]
    fn apply_name_tag(&mut self, edit: NameTagEdit) -> Result<(), String> {
        let items = crate::config::normalize_cat_name_tags(BTreeMap::from([(edit.skin, edit.entry)]));
        let (id, entry) = items.into_iter().next().ok_or("Invalid cat tag skin.")?;
        if self.cat_name_tags.len() >= 128 && !self.cat_name_tags.contains_key(&id) {
            return Err("Too many saved name tags for this companion.".into());
        }
        self.cat_name_tags.insert(id, entry);
        Ok(())
    }
}

fn default_size_percent() -> u16 {
    100
}

#[cfg(any(windows, test))]
fn normalize_size_percent(value: u16) -> u16 {
    value.clamp(20, 150)
}

#[cfg(any(windows, test))]
fn companion_dimensions(layout: &str, percent: u16) -> (f64, f64) {
    crate::window_dimensions(layout, f64::from(normalize_size_percent(percent)) / 100.0)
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

#[cfg(test)]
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

#[cfg(any(windows, test))]
impl Profiles {
    fn normalize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.cats.retain(|cat| cat.id != 0 && seen.insert(cat.id));
        self.cats.truncate(MAX_COMPANIONS);
        for cat in &mut self.cats {
            cat.size_percent = normalize_size_percent(cat.size_percent);
            cat.collar_color = cat.collar_color.take().map(|v| crate::config::normalize_collar_color(&v));
            cat.cat_name_tags = crate::config::normalize_cat_name_tags(std::mem::take(&mut cat.cat_name_tags));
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
            keyboard_layout: None,
            render_mode: None,
            peek_edge: None,
            wardrobe_loadouts: BTreeMap::new(),
            collar_color: None,
            cat_name_tags: BTreeMap::new(),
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
    use crate::companion_transaction::{ScalePreview, SettingsRefresh};
    use std::{
        fs, io,
        sync::{atomic::{AtomicBool, Ordering}, LazyLock, Mutex},
        time::Duration,
    };
    use tauri::{
        Emitter, EventTarget, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
        WebviewWindowBuilder,
    };

    const PREFIX: &str = "companion-cat-";
    const VISIBILITY: &str = "kuro-companion-visibility";
    const PROFILE: &str = "kuro-companion-profile";

    fn layout(app: &AppHandle, p: &Profile) -> String {
        p.keyboard_layout.clone().unwrap_or_else(|| {
            app.state::<AppState>().settings.lock().unwrap().keyboard_layout.clone()
        })
    }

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
    // Updated by settings broadcasts, drained only by the non-GUI companion worker.
    static SETTINGS_PENDING: SettingsRefresh = SettingsRefresh::new();
    static DISPLAY_PENDING: AtomicBool = AtomicBool::new(false);
    static MENU_PREVIEW: Mutex<ScalePreview> = Mutex::new(ScalePreview::new());

    fn path() -> std::path::PathBuf {
        crate::config::app_data_dir().join("companions-v1.json")
    }

    pub(super) fn edge(app: &AppHandle, cat: &WebviewWindow, edge: &'static str, preview: bool) {
        if !preview {
            let mut store = STORE.lock().unwrap();
            if let Some(p) = id_from_window(cat).and_then(|id| store.profiles.cats.iter_mut().find(|p| p.id == id)) {
                let edge = (edge != "none").then(|| edge.to_string());
                if p.peek_edge != edge {
                    p.peek_edge = edge;
                    store.dirty = true;
                }
            }
        }
        let _ = app.emit_to(EventTarget::window(cat.label()),
            if preview { "kuro-companion-peek-preview" } else { "kuro-companion-peek-edge" }, edge);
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
        profile: &Profile,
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
        let (width, height) = companion_dimensions(&layout(app, profile), profile.size_percent);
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
            let snapped = profile.peek_edge.as_deref().and_then(|edge| {
                let (area, size) = areas.iter().find(|(area, _)| {
                    i64::from(x) >= i64::from(area.x) && i64::from(x) < i64::from(area.x) + i64::from(area.w)
                      && i64::from(y) >= i64::from(area.y) && i64::from(y) < i64::from(area.y) + i64::from(area.h)
                }).copied().unwrap_or(areas[near]);
                crate::compute_edge_peek_snap_pos(edge, y, size.0 as i32, size.1 as i32,
                    area.x, area.y, area.w as i32, area.h as i32)
            }).unwrap_or((x, y));
            cat.set_position(PhysicalPosition::new(snapped.0, snapped.1))?;
        }
        Ok(())
    }

    pub(super) fn recover_offscreen(app: &AppHandle) {
        for profile in profiles() {
            if let Some(cat) = app.get_webview_window(&label(profile.id)) {
                let _ = place(app, &cat, None, &profile, true);
            }
        }
    }

    fn visible(cat: &WebviewWindow, value: bool) -> tauri::Result<()> {
        if !value {
            if let Some(id) = id_from_window(cat) {
                super::PLAYING.lock().unwrap().remove(&id);
            }
        }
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

    pub(super) fn request_settings_refresh() {
        SETTINGS_PENDING.request();
    }

    pub(super) fn request_display_move() {
        DISPLAY_PENDING.store(true, Ordering::Release);
    }

    fn reconcile_pending_display(app: &AppHandle) {
        if !DISPLAY_PENDING.load(Ordering::Acquire) || super::COMPANION_DRAG_ACTIVE.load(Ordering::Acquire) {
            return;
        }
        let Ok(_serial) = RECONCILING.try_lock() else { return; };
        if !DISPLAY_PENDING.swap(false, Ordering::AcqRel) { return; }
        if app.state::<AppState>().settings.lock().unwrap().windows_display_id.is_none() {
            return; // free placement released before processing this selection
        }
        // The main window is already on the chosen monitor. Reuse the normal
        // DPI-aware placement so the cats remain individually draggable afterwards.
        for mut p in profiles() {
            p.peek_edge = None;
            let next = match app.get_webview_window(&label(p.id)) {
                Some(cat) => {
                    if place(app, &cat, None, &p, false).is_err() { continue; }
                    cat.outer_position().ok().map(|pos| (pos.x, pos.y))
                }
                None => None, // next show uses the selected monitor as the anchor
            };
            let mut store = STORE.lock().unwrap();
            if let Some(saved) = store.profiles.cats.iter_mut().find(|saved| saved.id == p.id) {
                saved.position = next;
                saved.peek_edge = None;
                p = saved.clone();
                store.dirty = true;
            }
            drop(store);
            if let Some(cat) = app.get_webview_window(&label(p.id)) {
                let _ = emit_profile(&cat, &p);
            }
        }
    }

    fn reconcile_pending_settings(app: &AppHandle) {
        let Some(_serial) = SETTINGS_PENDING.try_begin(&RECONCILING) else { return; };
        let always_on_top = app.state::<AppState>().settings.lock().unwrap().always_on_top;
        for p in profiles() {
            if let Some(cat) = app.get_webview_window(&label(p.id)) {
                if !always_on_top {
                    // Promotion when enabled belongs to the per-window fullscreen guard.
                    let _ = cat.set_always_on_top(false);
                }
                if let Err(err) = sync_profile(app, &p, true, false) {
                    eprintln!("[kurocat] could not refresh companion {}: {err}", p.id);
                }
            }
        }
    }

    pub(super) fn visible_windows(app: &AppHandle) -> Vec<WebviewWindow> {
        let ids: Vec<u32> = STORE.lock().unwrap().profiles.cats.iter()
            .filter(|p| p.visible).map(|p| p.id).collect();
        ids.into_iter()
            .filter_map(|id| app.get_webview_window(&label(id)))
            .filter(|w| w.is_visible().unwrap_or(false))
            .collect()
    }

    pub(super) fn emit_cursor(app: &AppHandle, x: i32, y: i32, alt: bool) {
        use std::collections::HashMap;
        type CursorState = (i32, i32, u32, u32, i32, i32, bool, bool, bool, bool);
        static LAST: LazyLock<Mutex<HashMap<u32, CursorState>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
        let current = profiles();
        if current.is_empty() {
            LAST.lock().unwrap().clear();
            observe_pressed(app, None, x, y);
            return;
        }
        let (global_layout, global_mode, locked, hover_fade_mode) = {
            let state = app.state::<AppState>();
            let s = state.settings.lock().unwrap();
            (s.keyboard_layout.clone(), s.render_mode.clone(), s.click_through_locked, s.hover_fade_mode.clone())
        };
        let menu_open = app.state::<AppState>().menu_open.load(Ordering::Relaxed);
        let playing = super::PLAYING.lock().unwrap().clone();
        let ctrl_pressed = hover_fade_mode != "off" && crate::input_hook::is_ctrl_pressed();
        let mut last = LAST.lock().unwrap();
        let mut pressed_target = None;
        last.retain(|id, _| current.iter().any(|p| p.id == *id));
        for p in current {
            let Some(win) = app.get_webview_window(&label(p.id)) else { continue };
            if !p.visible || !win.is_visible().unwrap_or(false) {
                last.remove(&p.id);
                continue;
            }
            let Some(rect) = window_rect(&win) else { continue };
            let w = f64::from(rect.w.max(1));
            let h = f64::from(rect.h.max(1));
            let (mut rx, mut ry) = ((f64::from(x) - f64::from(rect.x))/w, (f64::from(y) - f64::from(rect.y))/h);
            let raw = (rx, ry);
            let layout = p.keyboard_layout.as_deref().unwrap_or(&global_layout);
            let dpi = win.scale_factor().unwrap_or(1.0).max(0.1);
            if (p.render_mode.as_deref().unwrap_or(&global_mode) == "2d" && p.skin != "naiwa") || p.skin == "dafeiyu" {
                let (bw, bh) = crate::base_dimensions(layout);
                let scale = f64::from(p.size_percent) / 100.0;
                let fx = (bw * scale * dpi / w).clamp(0.05, 1.0);
                let fy = (bh * scale * dpi / h).clamp(0.05, 1.0);
                (rx, ry) = ((rx - (1.0 - fx))/fx, (ry - (1.0 - fy))/fy);
            }
            let inside = (0.0..=1.0).contains(&rx) && (0.0..=1.0).contains(&ry);
            let (hit, over_cat) = if let Some(edge) = &p.peek_edge {
                crate::is_over_interactive_silhouette(raw.0, raw.1, layout, edge)
            } else if inside {
                crate::is_over_interactive_silhouette(rx, ry, layout, "none")
            } else {
                (false, false)
            };
            let effective_locked = locked && !alt;
            let pressed = crate::input_hook::win_async_primary_button_down();
            let was_interactive = last.get(&p.id).is_some_and(|s| !s.7);
            let hover_fade = crate::compute_hover_fade_active(
                &hover_fade_mode, if p.peek_edge.is_some() { (0.0..=1.0).contains(&raw.0) && (0.0..=1.0).contains(&raw.1) } else { inside },
                locked, alt, ctrl_pressed, menu_open || (pressed && was_interactive)
                    || super::COMPANION_DRAG_ACTIVE.load(Ordering::Acquire),
            );
            let play_hit = playing.get(&p.id).is_some_and(|flags| *flags != 0)
                && (0.0..=1.0).contains(&raw.0) && (0.0..=1.0).contains(&raw.1);
            let ignore = effective_locked || hover_fade || !(hit || play_hit || (pressed && was_interactive));
            if hit && !play_hit && !effective_locked && !hover_fade {
                use windows_sys::Win32::{
                    Foundation::POINT,
                    UI::WindowsAndMessaging::{GetAncestor, WindowFromPoint, GA_ROOT},
                };
                let root = unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) };
                if win.hwnd().is_ok_and(|hwnd| hwnd.0 as *mut std::ffi::c_void == root) {
                    pressed_target = Some(win.clone());
                }
            }
            let stamp = (x, y, rect.w, rect.h, rect.x, rect.y, alt, ignore, over_cat, hover_fade);
            if last.get(&p.id) != Some(&stamp) {
                if last.get(&p.id).is_none_or(|s| s.7 != ignore) {
                    let _ = win.set_ignore_cursor_events(ignore);
                }
                last.insert(p.id, stamp);
                let _ = win.emit_to(EventTarget::window(win.label()), "kuro-companion-cursor", crate::WindowCursorInfo {
                    rel_x: rx, rel_y: ry, inside_window: inside, over_cat: over_cat && !effective_locked && !hover_fade, alt_override: alt, hover_fade,
                });
            }
        }
        drop(last);
        observe_pressed(app, pressed_target, x, y);
    }

    // Same press qualification as the main window: never claim a press over an
    // overlapping app, and fall back only if an unfocused WebView lost the DOM event.
    fn observe_pressed(app: &AppHandle, target: Option<WebviewWindow>, x: i32, y: i32) {
        type Origin = (WebviewWindow, i32, i32, std::time::Instant);
        static PRESS: LazyLock<Mutex<(bool, Option<Origin>)>> = LazyLock::new(|| Mutex::new((false, None)));
        let mut state = PRESS.lock().unwrap();
        let down = crate::input_hook::win_async_primary_button_down() || crate::input_hook::win_hook_left_button_down();
        if down && !state.0 {
            state.1 = target.map(|win| (win, x, y, std::time::Instant::now()));
        }
        if super::COMPANION_DRAG_ACTIVE.load(Ordering::Acquire) {
            state.1 = None;
        }
        state.0 = down;
        let Some((win, px, py, began)) = state.1.as_ref() else { return; };
        let dragged = (f64::from(x) - f64::from(*px)).hypot(f64::from(y) - f64::from(*py)) >= 6.0;
        if down && dragged {
            let (win, px, py, _) = state.1.take().unwrap();
            if super::COMPANION_DRAG_ACTIVE.swap(true, Ordering::AcqRel) { return; }
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let guard = super::ReleaseCompanionDrag;
                let _ = win.emit_to(EventTarget::window(win.label()), "kuro-companion-native-drag", true);
                let result = super::drag_companion(app, win.clone(), Some((px, py)));
                let _ = win.emit_to(EventTarget::window(win.label()), "kuro-companion-native-drag", false);
                drop(guard);
                if let Err(e) = result { eprintln!("[kurocat] fallback companion drag: {e}"); }
            });
        } else if !down {
            if !dragged && began.elapsed() <= Duration::from_millis(320) {
                if let (Ok(rect), Ok(dpi)) = (win.outer_position(), win.scale_factor()) {
                    let client_x = f64::from(*px - rect.x) / dpi.max(0.1);
                    let client_y = f64::from(*py - rect.y) / dpi.max(0.1);
                    let _ = win.emit_to(EventTarget::window(win.label()), "kuro-companion-native-tap",
                        serde_json::json!({ "clientX": client_x, "clientY": client_y }));
                }
            }
            state.1 = None;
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

    fn emit_profile(cat: &WebviewWindow, p: &Profile) -> tauri::Result<()> {
        cat.emit_to(EventTarget::window(cat.label()), PROFILE, p)
    }

    fn emit_scale_preview(app: &AppHandle, id: u32, scale: f64) -> Result<(), String> {
        let cat = app.get_webview_window(&label(id)).ok_or("Companion is hidden.")?;
        cat.emit_to(EventTarget::window(cat.label()), "kuro-companion-scale-preview", scale)
            .map_err(|e| e.to_string())
    }

    fn restore_preview(app: &AppHandle, id: Option<u32>) -> Result<(), String> {
        let Some(id) = id else { return Ok(()); };
        if let Some(p) = profiles().into_iter().find(|p| p.id == id) {
            if app.get_webview_window(&label(id)).is_some() {
                emit_scale_preview(app, id, f64::from(p.size_percent) / 100.0)?;
            }
        }
        Ok(())
    }

    pub(super) fn change_menu_scope(app: &AppHandle, id: u32) {
        let mut preview = MENU_PREVIEW.lock().unwrap();
        if let Err(err) = restore_preview(app, preview.change_scope(id)) {
            eprintln!("[kurocat] could not restore companion scale preview: {err}");
        }
        app.state::<AppState>().menu_companion.store(id, Ordering::Release);
    }

    pub(super) fn preview_scale(app: &AppHandle, id: u32, scale: Option<f64>) -> Result<(), String> {
        let mut preview = MENU_PREVIEW.lock().unwrap();
        if !preview.accepts(id) {
            return Err("No companion selected for preview.".into());
        }
        if let Some(scale) = scale {
            if !scale.is_finite() { return Err("Invalid preview scale.".into()); }
            emit_scale_preview(app, id, scale.clamp(0.20, 1.50))?;
            preview.remember(id);
        } else {
            restore_preview(app, preview.cancel())?;
        }
        Ok(())
    }

    fn sync_profile(app: &AppHandle, p: &Profile, resize: bool, staged: bool) -> tauri::Result<()> {
        let name = label(p.id);
        if APP_SHUTTING_DOWN.load(Ordering::Acquire) {
            return Ok(());
        }
        let should_show = !staged && p.visible && crate::is_desktop_group_visible(app);
        let (width, height) = companion_dimensions(&layout(app, p), p.size_percent);
        if let Some(cat) = app.get_webview_window(&name) {
            if resize {
                crate::handover_stage::cancel_companion(app, &name);
                if let (Ok(pos), Ok(old), Ok(dpi)) =
                    (cat.outer_position(), cat.outer_size(), cat.scale_factor())
                {
                    let new = ((width * dpi).round() as i32, (height * dpi).round() as i32);
                    if (old.width as i32, old.height as i32) != new {
                        let anchor = (pos.x + old.width as i32 - new.0, pos.y + old.height as i32 - new.1);
                        cat.set_size(LogicalSize::new(width, height))?;
                        place(app, &cat, Some(anchor), p, false)?;
                    }
                } else {
                    cat.set_size(LogicalSize::new(width, height))?;
                }
            }
            emit_profile(&cat, p)?;
            return visible(&cat, should_show);
        }
        if !p.visible {
            return Ok(());
        }
        let cat = WebviewWindowBuilder::new(app, name, WebviewUrl::App("index.html".into()))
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
            place(app, &cat, p.position, p, false)?;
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
            if APP_SHUTTING_DOWN.load(Ordering::Acquire) {
                cat.destroy()
            } else {
                visible(&cat, should_show)
            }
        };
        if let Err(err) = finish() {
            let _ = cat.destroy();
            return Err(err);
        }
        Ok(())
    }

    fn fill_individual_defaults(app: &AppHandle, p: &mut Profile) -> bool {
        let (layout, mode, collar) = {
            let state = app.state::<AppState>();
            let s = state.settings.lock().unwrap();
            (s.keyboard_layout.clone(), s.render_mode.clone(), s.collar_color.clone())
        };
        let mut changed = false;
        if p.keyboard_layout.is_none() { p.keyboard_layout = Some(layout); changed = true; }
        if p.render_mode.is_none() { p.render_mode = Some(mode); changed = true; }
        if p.collar_color.is_none() { p.collar_color = Some(collar); changed = true; }
        changed
    }

    pub(super) fn start(app: AppHandle) {
        if !supported() {
            return;
        }
        std::thread::spawn(move || {
            {
                let _serial = RECONCILING.lock().unwrap();
                for mut p in profiles() {
                    if fill_individual_defaults(&app, &mut p) {
                        let mut store = STORE.lock().unwrap();
                        if let Some(saved) = store.profiles.cats.iter_mut().find(|saved| saved.id == p.id) {
                            *saved = p.clone();
                            store.dirty = true;
                        }
                    }
                    if let Err(err) = sync_profile(&app, &p, false, false) {
                        eprintln!("[kurocat] companion {} could not be restored: {err}", p.id);
                    }
                }
            }
            let mut next_flush = std::time::Instant::now() + Duration::from_millis(500);
            while !APP_SHUTTING_DOWN.load(Ordering::Acquire) {
                reconcile_pending_display(&app);
                reconcile_pending_settings(&app);
                if std::time::Instant::now() >= next_flush {
                    let delay = if let Err(err) = flush() {
                        eprintln!("[kurocat] could not save companion positions: {err}");
                        Duration::from_secs(4)
                    } else {
                        Duration::from_millis(500)
                    };
                    next_flush = std::time::Instant::now() + delay;
                }
                std::thread::sleep(Duration::from_millis(125));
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

    fn publish(next: &Profiles, reset_position: Option<u32>) -> Result<(), String> {
        let mut store = STORE.lock().unwrap();
        let mut next = next.clone();
        // Retain movements that arrived while the native window operation was running.
        for p in &mut next.cats {
            if Some(p.id) != reset_position {
                if let Some(old) = store.profiles.cats.iter().find(|old| old.id == p.id) {
                    p.position = old.position;
                    p.peek_edge = old.peek_edge.clone();
                }
            }
        }
        save(&path(), &next).map_err(|e| format!("Could not save companion settings: {e}"))?;
        store.profiles = next;
        store.dirty = false;
        Ok(())
    }

    pub(super) fn change(
        app: &AppHandle,
        action: &str,
        id: Option<u32>,
        skin: Option<String>,
        visible_value: Option<bool>,
        size_percent: Option<u16>,
        keyboard_layout: Option<String>,
        render_mode: Option<String>,
        collar_color: Option<String>,
        name_tag: Option<NameTagEdit>,
        wardrobe_edit: Option<WardrobeEdit>,
    ) -> Result<Vec<Profile>, String> {
        let _serial = RECONCILING.try_lock().map_err(|_| "Companion windows are busy. Try again.")?;
        if APP_SHUTTING_DOWN.load(Ordering::Acquire) {
            return Err("KuroCat is exiting.".into());
        }
        let previous = STORE.lock().unwrap().profiles.clone();
        let mut next = previous.clone();
        match action {
            "add" => {
                let id = next.add(checked_skin(skin.unwrap_or_else(|| DEFAULT_SKIN.into()))?)?;
                let next = std::cell::RefCell::new(next);
                // Stage the window hidden before consuming a persisted slot.
                crate::companion_transaction::reconcile(
                    || {
                        let mut next = next.borrow_mut();
                        let p = next.cats.last_mut().unwrap();
                        fill_individual_defaults(app, p);
                        sync_profile(app, p, false, true).map_err(|e| e.to_string())?;
                        let cat = app.get_webview_window(&label(id)).ok_or("Companion window did not open.")?;
                        p.position = cat.outer_position().ok().map(|pos| (pos.x, pos.y));
                        Ok(())
                    },
                    || publish(&next.borrow(), None),
                    || {
                        let cat = app.get_webview_window(&label(id)).ok_or("Companion window did not open.")?;
                        visible(&cat, crate::is_desktop_group_visible(app)).map_err(|e| e.to_string())?;
                        if let Some(p) = profiles().into_iter().find(|p| p.id == id) {
                            emit_profile(&cat, &p).map_err(|e| e.to_string())?;
                        }
                        Ok(())
                    },
                    || publish(&previous, None),
                    || app.get_webview_window(&label(id)).map_or(Ok(()), |cat| {
                        cat.destroy().map_err(|e| e.to_string())
                    }),
                )?;
            }
            "reset" => {
                let id = id.ok_or("A companion ID is required.")?;
                let p = next.cats.iter_mut().find(|p| p.id == id).ok_or("This companion no longer exists.")?;
                p.peek_edge = None;
                if let Some(cat) = app.get_webview_window(&label(id)) {
                    place(app, &cat, None, p, false).map_err(|e| e.to_string())?;
                    p.position = cat.outer_position().ok().map(|pos| (pos.x, pos.y));
                } else {
                    p.position = None;
                }
                publish(&next, Some(id))?;
                if let Some(cat) = app.get_webview_window(&label(id)) {
                    let _ = emit_profile(&cat, next.cats.iter().find(|p| p.id == id).unwrap());
                }
            }
            "set" | "remove" => {
                let id = id.ok_or("A companion ID is required.")?;
                let index = next.cats.iter().position(|p| p.id == id).ok_or("This companion no longer exists.")?;
                let old = &previous.cats[index];
                if action == "remove" {
                    next.cats.remove(index);
                    let cat = app.get_webview_window(&label(id));
                    crate::companion_transaction::reconcile(
                        || cat.as_ref().map_or(Ok(()), |cat| visible(cat, false).map_err(|e| e.to_string())),
                        || publish(&next, None),
                        || cat.as_ref().map_or(Ok(()), |cat| {
                            cat.destroy().map_err(|e| e.to_string())?;
                            crate::handover_stage::forget_companion(app, cat.label());
                            Ok(())
                        }),
                        || publish(&previous, None),
                        || sync_profile(app, old, false, false).map_err(|e| e.to_string()),
                    )?;
                } else {
                    let p = &mut next.cats[index];
                    if let Some(skin) = skin {
                        p.skin = checked_skin(skin)?;
                        // Match the main pet's mode selection without changing its wardrobe or settings.
                        let state = app.state::<crate::AppState>();
                        let shared_mode = state.settings.lock().unwrap().render_mode.clone();
                        let mut wardrobe = state.wardrobe.lock().unwrap().clone();
                        let requested = p.render_mode.as_deref().unwrap_or(&shared_mode);
                        if let Some(mode) = crate::wardrobe::apply_skin_loadout_in_memory(
                            &mut wardrobe, &p.skin, requested, false,
                        ) {
                            p.render_mode = Some(mode);
                        }
                    }
                    if let Some(value) = visible_value { p.visible = value; }
                    if let Some(value) = size_percent { p.size_percent = normalize_size_percent(value); }
                    if let Some(value) = keyboard_layout { p.keyboard_layout = Some(crate::config::normalize_keyboard_layout(&value)); }
                    if let Some(value) = render_mode {
                        let mode = crate::config::normalize_render_mode(&value);
                        if mode == "2d" && p.skin == "naiwa" { p.skin = "black".into(); }
                        p.render_mode = Some(mode);
                    }
                    if let Some(value) = collar_color { p.collar_color = Some(crate::config::normalize_collar_color(&value)); }
                    if let Some(edit) = name_tag { p.apply_name_tag(edit)?; }
                    if let Some(mut edit) = wardrobe_edit {
                        let state = app.state::<AppState>();
                        let global_mode = state.settings.lock().unwrap().render_mode.clone();
                        let mode = match p.skin.as_str() {
                            "naiwa" => "3d",
                            "dafeiyu" => "2d",
                            _ => p.render_mode.as_deref().unwrap_or(&global_mode),
                        };
                        if p.skin != edit.skin || mode != edit.mode {
                            return Err("The target cat's skin or render mode changed.".into());
                        }
                        let key = format!("{mode}:{}", p.skin);
                        if p.wardrobe_loadouts.len() >= 128 && !p.wardrobe_loadouts.contains_key(&key) {
                            return Err("Too many saved outfits for this companion.".into());
                        }
                        edit.loadout.accessories = crate::wardrobe::strip_heavy_accessory_fields(&edit.loadout.accessories);
                        p.wardrobe_loadouts.insert(key, edit.loadout);
                    }
                    if let Err(err) = publish(&next, None) {
                        let _ = sync_profile(app, old, false, false);
                        return Err(err);
                    }
                    let p = &next.cats[index];
                    if let Err(err) = sync_profile(app, p, true, false) {
                        let rollback = publish(&previous, None);
                        let restore = sync_profile(app, old, true, false);
                        return Err(format!("Could not update companion: {err}; rollback: {rollback:?}; window restore: {restore:?}"));
                    }
                }
            }
            _ => return Err("Unknown companion action.".into()),
        }
        Ok(profiles())
    }

    pub(super) fn refresh_skins(app: &AppHandle) {
        if APP_SHUTTING_DOWN.load(Ordering::Acquire) { return; }
        for p in profiles() {
            if let Some(cat) = app.get_webview_window(&label(p.id)) {
                let _ = emit_profile(&cat, &p);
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

#[cfg(windows)]
pub(crate) fn request_display_move() {
    if supported() { windows::request_display_move(); }
}

#[cfg(windows)]
pub(crate) fn request_settings_refresh(_app: &AppHandle) {
    if supported() { windows::request_settings_refresh(); }
}

pub(crate) fn change_menu_scope(app: &AppHandle, id: u32) {
    #[cfg(windows)]
    if supported() {
        windows::change_menu_scope(app, id);
        return;
    }
    app.state::<crate::AppState>().menu_companion.store(id, std::sync::atomic::Ordering::Release);
}

#[cfg(windows)]
pub(crate) fn visible_windows(app: &AppHandle) -> Vec<tauri::WebviewWindow> {
    windows::visible_windows(app)
}

#[cfg(windows)]
pub(crate) fn dispatch_input(app: &AppHandle, event: &crate::input_hook::InputEvent) {
    if !supported() { return; }
    // Hidden cats reset their held keys through their targeted visibility event.
    for cat in windows::visible_windows(app) {
        let _ = cat.emit_to(tauri::EventTarget::window(cat.label()), "kuro-input", event);
    }
}

#[cfg(windows)]
static PLAYING: std::sync::Mutex<BTreeMap<u32, u8>> = std::sync::Mutex::new(BTreeMap::new());

pub(crate) fn set_playing(_id: u32, _fishing: bool, _active: bool) {
    #[cfg(windows)]
    {
        let mut state = PLAYING.lock().unwrap();
        let bit = if _fishing { 1 } else { 2 };
        let flags = state.entry(_id).or_default();
        if _active { *flags |= bit; } else { *flags &= !bit; }
        if *flags == 0 { state.remove(&_id); }
    }
}

pub(crate) fn set_picking_tail(_id: u32, _active: bool) {
    #[cfg(windows)]
    {
        let mut state = PLAYING.lock().unwrap();
        let flags = state.entry(_id).or_default();
        if _active { *flags |= 4; } else { *flags &= !4; }
        if *flags == 0 { state.remove(&_id); }
    }
}

pub(crate) fn is_fishing(_id: u32) -> bool {
    #[cfg(windows)]
    { return PLAYING.lock().unwrap().get(&_id).is_some_and(|flags| flags & 1 != 0); }
    #[cfg(not(windows))]
    false
}

#[cfg(windows)]
pub(crate) fn is_dragging() -> bool {
    COMPANION_DRAG_ACTIVE.load(std::sync::atomic::Ordering::Acquire)
}

#[cfg(windows)]
pub(crate) fn refresh_skins(app: &AppHandle) {
    if supported() {
        windows::refresh_skins(app);
    }
}

pub(crate) fn handover_geometry(_app: &AppHandle, _cat: &tauri::WebviewWindow) -> Option<(f64, f64, f64)> {
    #[cfg(windows)]
    {
        let id = windows::id_from_window(_cat)?;
        if !supported() || is_dragging() || !_cat.is_visible().ok()? ||
            PLAYING.lock().ok()?.get(&id).is_some_and(|flags| *flags != 0) {
            return None;
        }
        let p = windows::profiles().into_iter().find(|p| p.id == id)?;
        if p.peek_edge.is_some() { return None; }
        let state = _app.state::<crate::AppState>();
        let settings = state.settings.lock().ok()?;
        if !settings.lao_wu_handover { return None; }
        let layout = p.keyboard_layout.as_deref().unwrap_or(&settings.keyboard_layout);
        let (w,h) = companion_dimensions(layout, p.size_percent);
        Some((f64::from(p.size_percent) / 100.0, w, h))
    }
    #[cfg(not(windows))]
    None
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Interaction {
    pub(crate) id: u32,
    pub(crate) locked: bool,
    show_key_bubbles: bool,
    privacy: bool,
    profile: Profile,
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
            locked: settings.click_through_locked && !crate::input_hook::is_alt_pressed(),
            show_key_bubbles: settings.show_key_bubbles,
            privacy: crate::input_hook::password_privacy_active(),
            profile,
        });
    }
    let _ = (app, caller);
    None
}

// The main pet has its own drag state and docking logic. Do not write either from a companion.
#[cfg(windows)]
static COMPANION_DRAG_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(windows)]
struct ReleaseCompanionDrag;
#[cfg(windows)]
impl Drop for ReleaseCompanionDrag {
    fn drop(&mut self) { COMPANION_DRAG_ACTIVE.store(false, std::sync::atomic::Ordering::Release); }
}

#[cfg(windows)]
fn drag_companion(app: AppHandle, cat: tauri::WebviewWindow, pressed_at: Option<(i32, i32)>) -> Result<(), String> {
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{HWND, POINT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetSystemMetrics, IsWindowVisible, SetWindowPos, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };

    let interaction = get_companion_interaction(app.clone(), cat.clone())
        .ok_or("No companion to drag.")?;
    if interaction.locked || !cat.is_visible().unwrap_or(false) {
        return Ok(());
    }
    let hwnd = cat.hwnd().map_err(|err| err.to_string())?.0 as HWND;
    let origin = cat.outer_position().map_err(|err| err.to_string())?;
    let mut start = POINT { x: 0, y: 0 };
    if let Some((x, y)) = pressed_at { start = POINT { x, y }; }
    else if unsafe { GetCursorPos(&mut start) } == 0 { return Err("Could not read the cursor position.".into()); }
    let mut suppressed_edge = interaction.profile.peek_edge.as_deref().unwrap_or("none");
    if suppressed_edge != "none" { windows::edge(&app, &cat, "none", false); }
    let size = cat.outer_size().map_err(|err| err.to_string())?;
    let (w, h) = (size.width as i32, size.height as i32);
    let (vx, vy, vw, vh) = unsafe { (
        GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN),
        GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN),
    ) };
    let monitors = cat.available_monitors().unwrap_or_default();
    let work_at = |x: i32, y: i32| {
        monitors.iter().find(|m| {
            let (p, s) = (m.position(), m.size());
            x >= p.x && x < p.x + s.width as i32 && y >= p.y && y < p.y + s.height as i32
        }).map(|m| {
            let a = m.work_area();
            (a.position.x, a.position.y, a.size.width as i32, a.size.height as i32)
        }).filter(|a| a.2 > 0 && a.3 > 0).unwrap_or((vx, vy, vw, vh))
    };
    let began = Instant::now();
    let mut last = (origin.x, origin.y);
    let mut candidate = "none";
    let mut since = began;
    let mut preview = "none";
    let mut last_work = work_at(start.x, start.y);
    while began.elapsed() < Duration::from_secs(60)
        && crate::input_hook::win_async_primary_button_down()
        && !windows::is_shutting_down()
        && app.get_webview_window(cat.label()).is_some()
        && unsafe { IsWindowVisible(hwnd) } != 0
    {
        if app.state::<crate::AppState>().settings.lock().map_or(true, |s| s.click_through_locked && !crate::input_hook::is_alt_pressed()) {
            break;
        }
        let mut cursor = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut cursor) } == 0 { break; }
        let next = crate::clamp_pet_drag_position(
            origin.x.saturating_add(cursor.x.saturating_sub(start.x)),
            origin.y.saturating_add(cursor.y.saturating_sub(start.y)),
            w, h, vx, vy, vw, vh,
        );
        if next != last {
            // Use a regular move, not the Windows caption drag (which can snap or tile).
            if unsafe { SetWindowPos(hwnd, std::ptr::null_mut(), next.0, next.1, 0, 0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER) } == 0 {
                windows::edge(&app, &cat, "none", true);
                return Err("Could not move the companion window.".into());
            }
            last = next;
        }
        last_work = work_at(cursor.x, cursor.y);
        let raw = crate::detect_corner_safe_peek_edge(cursor.x, cursor.y, last.0, last.1,
            w, h, last_work.0, last_work.1, last_work.2, last_work.3);
        if raw == "none" { suppressed_edge = "none"; }
        let next_edge = if raw == suppressed_edge { "none" } else { raw };
        if next_edge != candidate { candidate = next_edge; since = Instant::now(); }
        if preview != candidate && (candidate == "none" || since.elapsed() >= Duration::from_millis(200)) {
            preview = candidate;
            windows::edge(&app, &cat, preview, true);
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    windows::edge(&app, &cat, "none", true);
    if let Some((x, y)) = crate::compute_edge_peek_snap_pos(preview, last.1, w, h,
        last_work.0, last_work.1, last_work.2, last_work.3) {
        cat.set_position(tauri::PhysicalPosition::new(x, y)).map_err(|e| e.to_string())?;
        windows::edge(&app, &cat, preview, false);
    }
    windows::flush().map_err(|e| format!("Could not save companion position: {e}"))?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn start_companion_drag(app: AppHandle, caller: tauri::WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    {
        if COMPANION_DRAG_ACTIVE.swap(true, std::sync::atomic::Ordering::AcqRel) { return Ok(()); }
        return tauri::async_runtime::spawn_blocking(move || {
            let _guard = ReleaseCompanionDrag;
            drag_companion(app, caller, None)
        }).await.map_err(|err| err.to_string())?;
    }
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
pub(crate) fn preview_companion_scale(app: AppHandle, caller: tauri::WebviewWindow, id: u32, scale: Option<f64>) -> Result<(), String> {
    #[cfg(windows)]
    if caller.label() == "menu" && supported() {
        return windows::preview_scale(&app, id, scale);
    }
    let _ = (app, caller, id, scale);
    Err("No companion selected for preview.".into())
}

#[cfg(windows)]
pub(crate) fn emit_cursor(app: &AppHandle, x: i32, y: i32, alt: bool) {
    if supported() { windows::emit_cursor(app, x, y, alt); }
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
    keyboard_layout: Option<String>,
    render_mode: Option<String>,
    collar_color: Option<String>,
    name_tag: Option<NameTagEdit>,
    wardrobe_edit: Option<WardrobeEdit>,
) -> Result<Vec<Profile>, String> {
    #[cfg(windows)]
    if caller.label() == "menu" && supported() {
        return windows::change(&app, &action, id, skin, visible, size_percent, keyboard_layout, render_mode, collar_color, name_tag, wardrobe_edit);
    }
    let _ = (app, caller, action, id, skin, visible, size_percent, keyboard_layout, render_mode, collar_color, name_tag, wardrobe_edit);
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
    fn same_skin_name_tags_and_collars_persist_per_companion() {
        let mut profiles = Profiles::default();
        profiles.add("black".into()).unwrap();
        profiles.add("black".into()).unwrap();
        profiles.cats[0].collar_color = Some("red".into());
        profiles.cats[0].apply_name_tag(NameTagEdit {
            skin: "black".into(),
            entry: CatNameTagEntry { hidden: true, name: "First".into(), material: "gold".into() },
        }).unwrap();
        let saved = serde_json::to_vec(&profiles).unwrap();
        let mut restored: Profiles = serde_json::from_slice(&saved).unwrap();
        restored.normalize();
        assert_eq!(restored.cats[0].cat_name_tags["black"].name, "First");
        assert_eq!(restored.cats[0].collar_color.as_deref(), Some("red"));
        assert!(restored.cats[1].cat_name_tags.is_empty());
        assert!(restored.cats[1].collar_color.is_none());
    }

    #[test]
    fn old_profiles_default_to_full_size_and_new_sizes_round_trip_independently() {
        let json = r#"{"nextId":2,"cats":[{"id":1,"skin":"black","visible":true,"position":[9,10]},{"id":2,"skin":"custom-a","visible":false,"position":null,"sizePercent":125}]}"#;
        let mut profiles: Profiles = serde_json::from_str(json).unwrap();
        profiles.normalize();
        assert_eq!(profiles.cats[0].size_percent, 100);
        assert_eq!(profiles.cats[1].size_percent, 125);
        assert_eq!(companion_dimensions("98", 200), crate::window_dimensions("98", 1.5));
        assert_eq!(companion_dimensions("108", 0), crate::window_dimensions("108", 0.2));
        assert_eq!(companion_dimensions("65", 83), crate::window_dimensions("65", 0.83));
        assert_eq!(profiles.cats[0].keyboard_layout, None);
        profiles.cats[0].keyboard_layout = Some("108".into());
        profiles.cats[0].render_mode = Some("3d".into());
        profiles.cats[0].size_percent = 75;
        let loaded: Profiles = serde_json::from_str(&serde_json::to_string(&profiles).unwrap()).unwrap();
        assert_eq!(loaded.cats, profiles.cats);
    }

}
