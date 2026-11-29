//! Windows: started by double click, the console is a second window beside bacnetio's. Once its
//! app window has loaded the page, the console goes to the taskbar; closing it still quits
//! (docs/concept-app-window.md). A terminal bacnetio was started from stays as it is.

use std::sync::{Arc, Once};

use axum::Router;
use axum::extract::Request;
use axum::middleware::{self, Next};

/// `app`, minimising bacnetio's own console when the page is first asked for: only then is the
/// window there, and minimising earlier could leave it behind other windows.
pub fn minimise_when_loaded(app: Router) -> Router {
    if is_own() {
        on_first_page(app, minimise)
    } else {
        app
    }
}

fn on_first_page(app: Router, action: impl Fn() + Clone + Send + Sync + 'static) -> Router {
    let once = Arc::new(Once::new());
    app.layer(middleware::from_fn(move |request: Request, next: Next| {
        if request.uri().path() == "/" {
            once.call_once(&action);
        }
        next.run(request)
    }))
}

/// Whether the console was opened for this process: nobody else is attached to it.
#[cfg(windows)]
fn is_own() -> bool {
    let mut processes = [0; 2];
    // SAFETY: the list has room for the two entries named
    let attached = unsafe {
        windows_sys::Win32::System::Console::GetConsoleProcessList(processes.as_mut_ptr(), 2)
    };
    attached == 1
}

#[cfg(windows)]
fn minimise() {
    use windows_sys::Win32::System::Console::GetConsoleWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_SHOWMINNOACTIVE, ShowWindow};

    // SAFETY: both only take the handle the system gave; ShowWindow ignores a null one.
    // Not activating anything keeps the app window in front.
    unsafe { ShowWindow(GetConsoleWindow(), SW_SHOWMINNOACTIVE) };
}

#[cfg(not(windows))]
fn is_own() -> bool {
    false
}

#[cfg(not(windows))]
fn minimise() {}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::body::Body;
    use axum::routing::get;
    use tower::ServiceExt;

    use super::*;

    #[tokio::test]
    async fn the_action_runs_once_when_the_page_is_first_asked_for() {
        let runs = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&runs);
        let app = on_first_page(
            Router::new()
                .route("/", get(|| async {}))
                .route("/api/info", get(|| async {})),
            move || {
                counted.fetch_add(1, Ordering::SeqCst);
            },
        );
        for (path, expected) in [("/api/info", 0), ("/", 1), ("/", 1)] {
            let request = Request::get(path).body(Body::empty()).unwrap();
            app.clone().oneshot(request).await.unwrap();
            assert_eq!(runs.load(Ordering::SeqCst), expected, "after {path}");
        }
    }
}
