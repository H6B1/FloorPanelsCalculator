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
//! - `units`, `preferences`: what the person chose: units and currency.
//! - `settings_dialog`: where they are changed (the settings dropdown).
//! - `field`: a shared input.
//! - `zoom_buttons`: plus, minus and focus for the drawings.

mod app;
mod background;
mod calculation;
mod field;
mod panels;
mod plan_editor;
mod preferences;
mod preview;
mod report;
mod settings_dialog;
mod storage;
mod units;
mod zoom_buttons;

use app::App;

fn main() {
    // Show readable error messages in the browser console if the app crashes.
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
