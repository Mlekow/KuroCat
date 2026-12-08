// The companion profile is published only after a reversible native prepare.
// Neither an uncommitted add nor a failed delete may consume a visible slot.
#[cfg(any(windows, test))]
pub(crate) fn reconcile(
    prepare: impl FnOnce() -> Result<(), String>,
    commit: impl FnOnce() -> Result<(), String>,
    finish: impl FnOnce() -> Result<(), String>,
    rollback: impl FnOnce() -> Result<(), String>,
    restore_native: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if let Err(e) = prepare() {
        return Err(add_error(e, "native restore", restore_native()));
    }
    if let Err(e) = commit() {
        return Err(add_error(e, "native restore", restore_native()));
    }
    if let Err(e) = finish() {
        let e = add_error(e, "profile rollback", rollback());
        return Err(add_error(e, "native restore", restore_native()));
    }
    Ok(())
}

#[cfg(any(windows, test))]
fn add_error(error: String, step: &str, result: Result<(), String>) -> String {
    match result {
        Ok(()) => error,
        Err(secondary) => format!("{error}; {step} failed: {secondary}"),
    }
}

#[cfg(any(windows, test))]
use std::sync::{atomic::{AtomicBool, Ordering}, Mutex, MutexGuard};

/// A refresh requested during a native transaction is drained after that transaction,
/// never dropped and never allowed to block the GUI thread.
#[cfg(any(windows, test))]
pub(crate) struct SettingsRefresh(AtomicBool);

#[cfg(any(windows, test))]
impl SettingsRefresh {
    pub(crate) const fn new() -> Self { Self(AtomicBool::new(false)) }

    pub(crate) fn request(&self) { self.0.store(true, Ordering::Release); }

    pub(crate) fn try_begin<'a>(&self, serial: &'a Mutex<()>) -> Option<MutexGuard<'a, ()>> {
        if !self.0.load(Ordering::Acquire) { return None; }
        let guard = serial.try_lock().ok()?;
        self.0.swap(false, Ordering::AcqRel).then_some(guard)
    }
}

/// Window-menu preview lifetime, independent of frontend focus or a delayed repaint.
#[cfg(any(windows, test))]
pub(crate) struct ScalePreview {
    scope: u32,
    pending: Option<u32>,
}

#[cfg(any(windows, test))]
impl ScalePreview {
    pub(crate) const fn new() -> Self { Self { scope: 0, pending: None } }

    pub(crate) fn change_scope(&mut self, id: u32) -> Option<u32> {
        self.scope = id;
        self.pending.take()
    }

    pub(crate) fn accepts(&self, id: u32) -> bool { id != 0 && self.scope == id }

    pub(crate) fn remember(&mut self, id: u32) { self.pending = Some(id); }

    pub(crate) fn cancel(&mut self) -> Option<u32> { self.pending.take() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn add_failure_and_retry_never_duplicate_or_consume_a_slot() {
        for failure_at in [1, 2, 3] {
            let saved = Cell::new(0);
            let window = Cell::new("absent");
            let add = |fail| reconcile(
                || { window.set("staged"); check(fail, 1) },
                || { check(fail, 2)?; saved.set(1); Ok(()) },
                || { window.set("visible"); check(fail, 3) },
                || { saved.set(0); Ok(()) },
                || { window.set("absent"); Ok(()) },
            );
            assert!(add(failure_at).is_err());
            assert_eq!((saved.get(),window.get()), (0,"absent"));
            assert!(add(0).is_ok());
            assert_eq!((saved.get(),window.get()), (1,"visible"));
        }
    }

    #[test]
    fn remove_failure_preserves_the_same_cat_and_retry_removes_it() {
        for failure_at in [1, 2, 3] {
            let saved = Cell::new(Some(83));
            let window = Cell::new("visible");
            let remove = |fail| reconcile(
                || { window.set("hidden"); check(fail, 1) },
                || { check(fail, 2)?; saved.set(None); Ok(()) },
                || { check(fail, 3)?; window.set("absent"); Ok(()) },
                || { saved.set(Some(83)); Ok(()) },
                || { window.set("visible"); Ok(()) },
            );
            assert!(remove(failure_at).is_err());
            assert_eq!((saved.get(),window.get()), (Some(83),"visible"));
            assert!(remove(0).is_ok());
            assert_eq!((saved.get(),window.get()), (None,"absent"));
        }
    }

    #[test]
    fn reports_primary_and_recovery_failures() {
        let err = reconcile(|| Ok(()), || Ok(()), || Err("window destroy".into()),
            || Err("disk unavailable".into()), || Err("window restore".into())).unwrap_err();
        assert!(err.contains("window destroy"));
        assert!(err.contains("disk unavailable"));
        assert!(err.contains("window restore"));
    }

    #[test]
    fn refresh_contended_by_add_or_remove_stays_pending_and_coalesces() {
        let serial = Mutex::new(());
        let refresh = SettingsRefresh::new();
        let add_or_remove = serial.lock().unwrap();
        refresh.request();
        refresh.request();
        assert!(refresh.try_begin(&serial).is_none());
        drop(add_or_remove);
        let refreshing = refresh.try_begin(&serial).expect("queued refresh was lost");
        assert!(refresh.try_begin(&serial).is_none());
        refresh.request();
        assert!(refresh.try_begin(&serial).is_none());
        drop(refreshing);
        assert!(refresh.try_begin(&serial).is_some(), "an update during refresh was lost");
        assert!(refresh.try_begin(&serial).is_none());
    }

    #[test]
    fn switching_or_closing_menu_restores_only_previous_preview_owner() {
        let mut preview = ScalePreview::new();
        assert!(!preview.accepts(8));
        assert_eq!(preview.change_scope(8), None);
        assert!(preview.accepts(8));
        preview.remember(8);
        assert_eq!(preview.change_scope(9), Some(8));
        assert!(!preview.accepts(8));
        assert!(preview.accepts(9));
        preview.remember(9);
        assert_eq!(preview.change_scope(0), Some(9));
        assert!(!preview.accepts(9));
        assert_eq!(preview.cancel(), None);
        preview.change_scope(8);
        preview.remember(8);
        assert_eq!(preview.cancel(), Some(8));
        assert!(preview.accepts(8));
    }

    fn check(fail: u8, step: u8) -> Result<(), String> {
        if fail == step { Err("injected".into()) } else { Ok(()) }
    }
}
