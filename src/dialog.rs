//! Windows: the questions and notes of a program that has no console to print to
//! (docs/concept-app-window.md section 9.5): a message box with a text, and one with a question
//! whose default button is *No*.

use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONQUESTION, MB_OK, MB_SETFOREGROUND, MB_YESNO,
    MessageBoxW,
};

const TITLE: &str = "BACnetIO";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Shows `text` until it is closed.
pub fn tell(text: &str) {
    // SAFETY: both texts end with the zero the call needs and outlive it; no owner window
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide(TITLE).as_ptr(),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

/// Asks `question` with the buttons of the system's language; *No* is the default. True for *Yes*.
pub fn ask(question: &str) -> bool {
    // SAFETY: as in `tell`
    let answer = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(question).as_ptr(),
            wide(TITLE).as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_SETFOREGROUND,
        )
    };
    answer == IDYES
}
