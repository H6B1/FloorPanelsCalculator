//! Web interface of the Floor Panels Calculator.
//!
//! The program starts in `main`, which places the [`App`] component on the web
//! page. The other modules are:
//!
//! - `app`: the title and the choice of screen.
//! - `plan_editor`: drawing rooms, doors and windows.
//! - `calculator`: the form and results of the rectangle calculator.
//! - `calculation`: turns the typed text into a result, using `floor-core`.
//! - `preview`: the drawing of the calculated floor.
//! - `field`: a shared input.

mod app;
mod calculation;
mod calculator;
mod field;
mod plan_editor;
mod preview;

use app::App;

fn main() {
    // Show readable error messages in the browser console if the app crashes.
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
