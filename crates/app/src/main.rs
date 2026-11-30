//! Web interface of the Floor Panels Calculator.
//!
//! The program starts in `main`, which places the [`App`] component on the web
//! page.

mod app;

use app::App;

fn main() {
    // Show readable error messages in the browser console if the app crashes.
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
