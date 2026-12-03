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

    fn check(fail: u8, step: u8) -> Result<(), String> {
        if fail == step { Err("injected".into()) } else { Ok(()) }
    }
}
