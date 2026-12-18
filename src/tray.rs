//! Windows: bacnetio's icon in the notification area instead of a console window
//! (docs/concept-app-window.md section 9). The main thread runs the message loop the icon and its
//! menu need; the server runs with its runtime on a thread of its own.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use anyhow::Context;
use bacnetio::server::{self, Hosting, Open, Shared, Started};
use bacnetio::tray_text::{self, Language};
use bacnetio::{dialog, failure, messages};
use tokio::sync::Notify;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PostQuitMessage, PostThreadMessageW, TranslateMessage,
    WM_QUIT,
};

use crate::Cli;

/// The longest the quit waits for the server to finish, before the process ends anyway. Five
/// seconds is plenty for finishing the logs; a stuck server must not keep the icon on screen.
const STOP_WAIT: Duration = Duration::from_secs(5);
/// The icon embedded by build.rs: winresource gives the first icon the number 1.
const ICON_RESOURCE: u16 = 1;
/// The page the tray's *Show messages* opens (web/messages-actions.js).
const MESSAGES_HASH: &str = "#messages";

/// What the start without a command was asked for.
pub struct Start {
    port: u16,
    open: Option<Open>,
    data_dir: Option<PathBuf>,
    loopback: bool,
}

impl Start {
    pub fn of(cli: Cli) -> Self {
        Start {
            port: cli.web_port,
            open: cli.open(),
            data_dir: cli.data_dir.or_else(bacnetio::storage::default_dir),
            loopback: cli.test_loopback,
        }
    }
}

/// Serves with an icon in the notification area until the user quits it.
pub fn run(runtime: tokio::runtime::Runtime, start: Start) -> anyhow::Result<()> {
    install_panic_hook();
    let (started, told) = mpsc::channel();
    let (ended, done) = mpsc::channel();
    let stop = Arc::new(Notify::new());
    let hosting = Hosting {
        started,
        stop: Arc::clone(&stop),
    };
    // SAFETY: takes nothing and returns this thread's number
    let loop_thread = unsafe { GetCurrentThreadId() };
    let open_how = start.open.unwrap_or(Open::Window);
    std::thread::spawn(move || {
        let served = runtime.block_on(server::serve(
            start.port,
            start.open,
            start.data_dir,
            start.loopback,
            Some(hosting),
        ));
        let _ = ended.send(served);
        // a server that ends by itself ends the loop too
        // SAFETY: posts a message to the thread that runs the loop; no pointers
        unsafe { PostThreadMessageW(loop_thread, WM_QUIT, 0, 0) };
    });

    // told only when the server listens; not told when it failed or another bacnetio serves already
    let Ok(running) = told.recv() else {
        return finish(done.recv().context("the server ended without a word")?);
    };
    let icon = Icon::from_resource(ICON_RESOURCE, None)
        .map_err(anyhow::Error::from)
        .context("cannot load the icon");
    let held = icon.and_then(|icon| show_icon(icon, &running, open_how, &stop));
    if let Err(error) = &held {
        messages::write_notice(format!(
            "Warning: no icon in the notification area: {}",
            failure::chain(error)
        ));
    }
    loop_until_quit();
    drop(held);
    stop.notify_one();
    match done.recv_timeout(STOP_WAIT) {
        Ok(served) => finish(served),
        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => Ok(()),
    }
}

/// The end of a server: an error is told in a message box, as there is no console to print it to.
fn finish(served: anyhow::Result<()>) -> anyhow::Result<()> {
    if let Err(error) = &served {
        let text = format!("Error: {}", failure::chain(error));
        messages::write_notice(&text);
        dialog::tell(&text);
    }
    served
}

/// A panic is written to the messages and the log, and told in a message box.
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let text = format!("Error: {info}");
        messages::write_notice(&text);
        dialog::tell(&text);
    }));
}

/// Makes the icon with its menu and the handlers of its clicks. The icon lives as long as the
/// value returned.
fn show_icon(
    icon: Icon,
    running: &Started,
    open: Open,
    stop: &Arc<Notify>,
) -> anyhow::Result<TrayIcon> {
    let language = tray_text::system_language();
    let word = |key: &str| tray_text::text(language, key, &[]);
    let url = format!("http://127.0.0.1:{}/", running.address.port());
    let open_item = MenuItem::with_id("open", word("tray.open"), true, None);
    let messages_item = MenuItem::with_id("messages", word("tray.messages"), true, None);
    let quit_item = MenuItem::with_id("quit", word("tray.quit"), true, None);
    let menu = Menu::new();
    menu.append_items(&[
        &open_item,
        &messages_item,
        &PredefinedMenuItem::separator(),
        &quit_item,
    ])?;
    let tooltip = tray_text::text(language, "tray.tooltip", &[("address", &url)]);
    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip(tooltip)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .context("cannot make the icon")?;

    let (state, stop) = (Arc::clone(&running.state), Arc::clone(stop));
    let page = url.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let MenuId(id) = event.id;
        match id.as_str() {
            "open" => open_page(open, &page),
            "messages" => open_page(open, &format!("{page}{MESSAGES_HASH}")),
            "quit" => quit(&state, &stop, language),
            _ => {}
        }
    })));
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } = event
        {
            open_page(open, &url);
        }
    }));
    Ok(tray)
}

/// Opens the page as a start does, off the loop so that a slow browser holds nothing up.
fn open_page(open: Open, url: &str) {
    let url = url.to_string();
    std::thread::spawn(move || {
        server::open_page(open, &url);
    });
}

/// Quits at once when nothing runs; else asks, with *No* as the default.
fn quit(state: &Shared, stop: &Notify, language: Language) {
    let busy = server::busy(state);
    if busy.is_idle() || dialog::ask(&tray_text::quit_question(language, &busy)) {
        stop.notify_one();
        // SAFETY: ends the loop of this thread
        unsafe { PostQuitMessage(0) };
    }
}

/// The message loop of the icon, until the quit or the end of the server.
fn loop_until_quit() {
    // SAFETY: the standard message loop; `message` is written by GetMessageW before it is read
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}
