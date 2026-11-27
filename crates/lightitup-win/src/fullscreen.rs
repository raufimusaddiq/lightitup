use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};

/// Returns `true` when a fullscreen game, D3D exclusive app, or presentation is active.
///
/// Used to honor `window.pause_on_fullscreen = true` on decorative desktop widgets while
/// keeping gaming HUDs (`pause_on_fullscreen = false`) active.
pub fn is_fullscreen_active() -> bool {
    // SAFETY: Standard Windows shell query with no side effects.
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => {
            state == QUNS_BUSY
                || state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_PRESENTATION_MODE
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_query_does_not_panic() {
        let _ = is_fullscreen_active();
    }
}
