//! Web interface of the Floor Panels Calculator.
//!
//! The program starts in `main`, which places the [`App`] component on the web
//! page. The other modules are:
//!
//! - `calculation`: turns the typed text into a result, using `floor-core`.
//! - `app`: the form and the results.
//! - `preview`: the drawing of the floor.

mod app;
mod calculation;
mod preview;

use app::App;

fn main() {
    // Show readable error messages in the browser console if the app crashes.
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
