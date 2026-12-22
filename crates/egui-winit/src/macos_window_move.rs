//! Gradespace: moving a window by a title bar the app draws itself, on macOS.
//!
//! [`egui::ViewportCommand::StartDrag`] used to hand the move to `AppKit`
//! (`winit::window::Window::drag_window`, which is `performWindowDragWithEvent` with the
//! application's current event). The command is carried out after the frame that asked for it,
//! and by then the press is no longer the event `AppKit` is handling: it logs
//! "Window move completed without beginning" and the window stays where it is.
//!
//! So the window is moved here instead. While the button that started the move is held, the
//! window's corner follows the pointer by as far as the pointer has gone since the move began.
//! The pointer is read from the screen (`NSEvent::mouseLocation`), not from the window's own
//! events: a position measured inside a window that is itself moving would feed back.

use std::sync::Mutex;

use objc2_app_kit::NSEvent;
use winit::dpi::LogicalPosition;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::window::{Window, WindowId};

struct Move {
    window: WindowId,
    /// Where the pointer was on the screen when the move began: points, y up.
    pointer: (f64, f64),
    /// Where the window's corner was then: points, y down.
    corner: LogicalPosition<f64>,
}

static MOVE: Mutex<Option<Move>> = Mutex::new(None);

/// Where the corner goes for a pointer now at `pointer`. Screen y runs up and window y down.
fn corner_for(start: &Move, pointer: (f64, f64)) -> LogicalPosition<f64> {
    LogicalPosition::new(
        start.corner.x + (pointer.0 - start.pointer.0),
        start.corner.y - (pointer.1 - start.pointer.1),
    )
}

fn pointer_on_screen() -> (f64, f64) {
    let at = NSEvent::mouseLocation();
    (at.x, at.y)
}

/// Begins moving `window` with the pointer. Returns false when the window's place is unknown.
pub(crate) fn start(window: &Window) -> bool {
    let Ok(corner) = window.outer_position() else {
        return false;
    };
    let started = Move {
        window: window.id(),
        pointer: pointer_on_screen(),
        corner: corner.to_logical(window.scale_factor()),
    };
    if let Ok(mut current) = MOVE.lock() {
        *current = Some(started);
    }
    true
}

/// Every window event passes through here: the pointer moving carries the window along, and
/// the button going up, or the window losing focus, ends the move.
pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    let Ok(mut current) = MOVE.lock() else {
        return;
    };
    let Some(moving) = current.as_ref() else {
        return;
    };
    if moving.window != window.id() {
        return;
    }
    match event {
        WindowEvent::CursorMoved { .. } => {
            window.set_outer_position(corner_for(moving, pointer_on_screen()));
        }
        WindowEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Left,
            ..
        }
        | WindowEvent::Focused(false)
        | WindowEvent::CloseRequested
        | WindowEvent::Destroyed => *current = None,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corner_follows_the_pointer_with_screen_y_turned_over() {
        let start = Move {
            // A dummy id is enough: only the arithmetic is under test.
            window: WindowId::dummy(),
            pointer: (500.0, 800.0),
            corner: LogicalPosition::new(100.0, 50.0),
        };
        // 40 right and 25 down on screen is +40 in x and -25 in screen y.
        assert_eq!(corner_for(&start, (540.0, 775.0)), LogicalPosition::new(140.0, 75.0));
        assert_eq!(corner_for(&start, (500.0, 800.0)), start.corner);
    }
}
