//! Quitting from the tray icon (docs/concept-app-window.md section 9.6): the server stops when asked,
//! gives up its note in the data folder first, and says what runs for the question.

use std::sync::Arc;
use std::time::Duration;

use bacnetio::server::{self, Hosting};
use tokio::sync::Notify;

/// Each test has its own: the tests run at the same time, and one emptying the folder would take the
/// note of the other's running server.
fn folder(test: &str) -> std::path::PathBuf {
    let path =
        std::env::temp_dir().join(format!("bacnetio-shutdown-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[tokio::test]
async fn the_server_stops_when_asked_and_leaves_no_note_behind() {
    let dir = folder("stop");
    let (started, told) = std::sync::mpsc::channel();
    let stop = Arc::new(Notify::new());
    let hosting = Hosting {
        started,
        stop: Arc::clone(&stop),
    };
    let serving = tokio::spawn(server::serve(
        0,
        None,
        Some(dir.clone()),
        true,
        Some(hosting),
    ));

    let running = tokio::task::spawn_blocking(move || told.recv_timeout(Duration::from_secs(10)))
        .await
        .unwrap()
        .expect("the server tells that it listens");
    assert_eq!(server::already_running(&dir).await, Some(running.address));
    assert!(
        server::busy(&running.state).is_idle(),
        "nothing runs in a new server"
    );

    stop.notify_one();
    let ended = tokio::time::timeout(Duration::from_secs(5), serving)
        .await
        .expect("the server ends within five seconds")
        .unwrap();
    assert!(ended.is_ok());
    assert_eq!(server::already_running(&dir).await, None);
}

#[tokio::test]
async fn a_second_start_does_not_tell_that_it_listens() {
    let dir = folder("second");
    let (started, told) = std::sync::mpsc::channel();
    let first = Hosting {
        started,
        stop: Arc::new(Notify::new()),
    };
    let stop_first = Arc::clone(&first.stop);
    let serving = tokio::spawn(server::serve(0, None, Some(dir.clone()), true, Some(first)));
    tokio::task::spawn_blocking(move || told.recv_timeout(Duration::from_secs(10)))
        .await
        .unwrap()
        .unwrap();

    let (started, second_told) = std::sync::mpsc::channel();
    let second = Hosting {
        started,
        stop: Arc::new(Notify::new()),
    };
    tokio::time::timeout(
        Duration::from_secs(10),
        server::serve(0, None, Some(dir), true, Some(second)),
    )
    .await
    .expect("the second start ends by itself")
    .unwrap();
    assert!(
        second_told.try_recv().is_err(),
        "the second start tells nothing"
    );
    stop_first.notify_one();
    serving.await.unwrap().unwrap();
}
