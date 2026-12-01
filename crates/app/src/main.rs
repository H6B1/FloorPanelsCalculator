//! Web interface of the Floor Panels Calculator.
//!
//! The program starts in `main`, which places the [`App`] component on the web
//! page. The other modules are:
//!
//! - `app`: the project, file buttons and the choice of screen.
//! - `plan_editor`: drawing rooms, doors and windows.
//! - `panels`: the product form and the results.
//! - `calculation`: turns the typed text into engine settings.
//! - `preview`: the drawing of the calculated floor.
//! - `storage`: saving in the browser and in files.
//! - `field`: a shared input.

mod app;
mod calculation;
mod field;
mod panels;
mod plan_editor;
mod preview;
mod storage;

use app::App;

fn main() {
    // Show readable error messages in the browser console if the app crashes.
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
