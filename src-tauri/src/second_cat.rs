// A companion window, not another instance of the desktop app or input hook.
use tauri::AppHandle;

pub(crate) const LABEL: &str = "second-cat";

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

#[cfg(windows)]
mod windows {
    use super::LABEL;
    use crate::{AppState, APP_SHUTTING_DOWN, WEBVIEW_BROWSER_ARGS};
    use std::sync::atomic::{AtomicBool, Ordering};
    use tauri::{
        AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    };

    static TOGGLING: AtomicBool = AtomicBool::new(false);

    #[derive(Clone, Copy)]
    struct Rect {
        x: i32,
        y: i32,
        w: u32,
        h: u32,
    }

    fn place(main: Rect, area: Rect, (w, h): (u32, u32), gap: i64) -> (i32, i32) {
        let (left, top) = (i64::from(area.x), i64::from(area.y));
        let right = left + i64::from(area.w);
        let max_x = (right - i64::from(w)).max(left);
        let max_y = (top + i64::from(area.h) - i64::from(h)).max(top);
        let (mx, my) = (i64::from(main.x), i64::from(main.y));
        let to_right = mx + i64::from(main.w) + gap;
        let to_left = mx - i64::from(w) - gap;
        let x = if (left..=max_x).contains(&to_right) {
            to_right
        } else if (left..=max_x).contains(&to_left) {
            to_left
        } else if mx + i64::from(main.w) / 2 < left + i64::from(area.w) / 2 {
            max_x
        } else {
            left
        };
        let y = (my + i64::from(main.h) - i64::from(h)).clamp(top, max_y);
        (x as i32, y as i32)
    }

    fn initial_position(main: &WebviewWindow, cat: &WebviewWindow) -> tauri::Result<()> {
        let Some(monitor) = main.current_monitor()?.or(main.primary_monitor()?) else {
            return cat.center();
        };
        let p = main.outer_position()?;
        let m = main.outer_size()?;
        let area = monitor.work_area();
        // Compute the new window's physical size on the destination monitor, not
        // the DPI where WebView2 happened to create the hidden window.
        let dpi = monitor.scale_factor();
        let (x, y) = place(
            Rect {
                x: p.x,
                y: p.y,
                w: m.width,
                h: m.height,
            },
            Rect {
                x: area.position.x,
                y: area.position.y,
                w: area.size.width,
                h: area.size.height,
            },
            ((260.0 * dpi).ceil() as u32, (274.0 * dpi).ceil() as u32),
            (12.0 * dpi).ceil() as i64,
        );
        cat.set_position(PhysicalPosition::new(x, y))
    }

    pub(super) fn apply_settings(app: &AppHandle) {
        let Some(cat) = app.get_webview_window(LABEL) else {
            return;
        };
        let state = app.state::<AppState>();
        let (locked, on_top, yield_fullscreen) = {
            let settings = state.settings.lock().unwrap();
            (
                settings.click_through_locked,
                settings.always_on_top,
                settings.yield_on_fullscreen,
            )
        };
        // Avoid placing the preview above fullscreen apps when upstream is
        // configured to yield. Never change the primary pet's z-order logic.
        let _ = cat.set_always_on_top(on_top && !yield_fullscreen);
        let _ = cat.set_ignore_cursor_events(locked);
    }

    pub(super) fn set_enabled(app: &AppHandle, enabled: bool) -> Result<(), String> {
        if TOGGLING.swap(true, Ordering::AcqRel) {
            return Err("The second cat is already being opened or closed.".into());
        }
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                TOGGLING.store(false, Ordering::Release);
            }
        }
        let _guard = Reset;
        let run = || -> tauri::Result<()> {
            if let Some(cat) = app.get_webview_window(LABEL) {
                return if enabled { Ok(()) } else { cat.destroy() };
            }
            if !enabled || APP_SHUTTING_DOWN.load(Ordering::Acquire) {
                return Ok(());
            }
            let Some(main) = app.get_webview_window("main") else {
                return Ok(());
            };
            let cat =
                WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("second-cat.html".into()))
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
                initial_position(&main, &cat)?;
                apply_settings(app);
                if !APP_SHUTTING_DOWN.load(Ordering::Acquire) && crate::is_pet_visible(app) {
                    cat.show()?;
                }
                Ok(())
            };
            if let Err(err) = finish() {
                let _ = cat.destroy();
                return Err(err);
            }
            Ok(())
        };
        run().map_err(|err| err.to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        const AREA: Rect = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1040,
        };
        #[test]
        fn places_on_the_open_side_and_keeps_bottom_in_work_area() {
            assert_eq!(
                place(
                    Rect {
                        x: 100,
                        y: 100,
                        w: 420,
                        h: 440
                    },
                    AREA,
                    (260, 274),
                    12
                ),
                (532, 266)
            );
            assert_eq!(
                place(
                    Rect {
                        x: 1500,
                        y: 780,
                        w: 420,
                        h: 440
                    },
                    AREA,
                    (260, 274),
                    12
                ),
                (1228, 766)
            );
        }
        #[test]
        fn keeps_companion_on_negative_origin_and_handles_small_work_area() {
            let left = Rect {
                x: -1920,
                y: -100,
                w: 1920,
                h: 1040,
            };
            assert_eq!(
                place(
                    Rect {
                        x: -1800,
                        y: -88,
                        w: 630,
                        h: 660
                    },
                    left,
                    (390, 411),
                    18
                ),
                (-1152, 161)
            );
            let small = Rect {
                x: -80,
                y: 60,
                w: 120,
                h: 140,
            };
            assert_eq!(place(small, small, (260, 274), 12), (-80, 60));
        }
    }
}

pub(crate) fn apply_settings(_app: &AppHandle) {
    #[cfg(windows)]
    windows::apply_settings(_app);
}

pub(crate) fn set_visible(app: &AppHandle, visible: bool) {
    use tauri::{Emitter, EventTarget, Manager};
    if let Some(cat) = app.get_webview_window(LABEL) {
        let _ = if visible { cat.show() } else { cat.hide() };
        let _ = app.emit_to(
            EventTarget::window(LABEL),
            "kuro-second-cat-visibility",
            visible,
        );
    }
}

#[tauri::command]
pub(crate) async fn set_second_cat_enabled(
    app: AppHandle,
    caller: tauri::WebviewWindow,
    enabled: bool,
) -> Result<crate::PetRuntimeStatus, String> {
    if caller.label() != "menu" || !supported() {
        return Err(
            "The second cat is only available from the Windows 10/11 settings menu.".into(),
        );
    }
    #[cfg(windows)]
    windows::set_enabled(&app, enabled)?;
    #[cfg(not(windows))]
    let _ = enabled;
    Ok(crate::current_pet_runtime_status(&app))
}
