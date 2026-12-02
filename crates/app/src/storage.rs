//! Keeping the project: in the browser, and in files.
//!
//! This is the only module that knows where projects are kept. A server can be
//! added here later.

use floor_core::Project;

use crate::preferences::Preferences;
use leptos::web_sys;
use wasm_bindgen_futures::JsFuture;

/// Name under which the browser keeps the current project.
const KEY: &str = "floor-panels-calculator.project";
/// Name under which the browser keeps the choices of the person.
const PREFERENCES_KEY: &str = "floor-panels-calculator.preferences";
/// A stored project that could not be read is moved aside under this name.
const BACKUP_KEY: &str = "floor-panels-calculator.unreadable";
/// Project files are small; anything bigger was chosen by mistake.
const MAX_FILE_BYTES: f64 = 5_000_000.0;

/// What was found in the browser at start.
pub enum Stored {
    Nothing,
    Project(Box<Project>),
    /// Something was stored but cannot be read. It has been kept as a backup.
    Unreadable(String),
}

/// The browser's storage for this web page. `None` if it is switched off.
fn browser_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Reads the project saved in this browser.
pub fn load() -> Stored {
    let Some(storage) = browser_storage() else {
        return Stored::Nothing;
    };
    let Ok(Some(text)) = storage.get_item(KEY) else {
        return Stored::Nothing;
    };
    match Project::from_json(&text) {
        Ok(project) => Stored::Project(Box::new(project)),
        Err(error) => {
            // The next automatic save would overwrite it, so keep a copy first.
            let kept = storage.set_item(BACKUP_KEY, &text).is_ok();
            let note = if kept {
                " A copy was kept in the browser storage."
            } else {
                ""
            };
            Stored::Unreadable(format!(
                "The saved project could not be loaded. {error}{note}"
            ))
        }
    }
}

/// Reads the choices of the person: units and currency.
pub fn load_preferences() -> Preferences {
    browser_storage()
        .and_then(|storage| storage.get_item(PREFERENCES_KEY).ok().flatten())
        .map_or_else(Preferences::default, |text| Preferences::from_json(&text))
}

/// Keeps the choices of the person. A browser that does not allow it just forgets.
pub fn save_preferences(preferences: &Preferences) {
    if let Some(storage) = browser_storage() {
        let _ = storage.set_item(PREFERENCES_KEY, &preferences.to_json());
    }
}

/// Saves the project in this browser. Returns `false` if that is not possible.
pub fn save(project: &Project) -> bool {
    browser_storage().is_some_and(|storage| storage.set_item(KEY, &project.to_json()).is_ok())
}

/// A link that downloads the project as a file.
pub fn download_url(project: &Project) -> String {
    let content = String::from(js_sys::encode_uri_component(&project.to_json()));
    format!("data:application/json;charset=utf-8,{content}")
}

/// Reads a project file chosen by the user. `async` because the browser reads
/// files in the background.
pub async fn read_file(file: web_sys::File) -> Result<Project, String> {
    if file.size() > MAX_FILE_BYTES {
        return Err(String::from("The file is too large to be a project."));
    }
    let text = JsFuture::from(file.text())
        .await
        .ok()
        .and_then(|value| value.as_string())
        .ok_or_else(|| String::from("The file could not be read."))?;
    Project::from_json(&text).map_err(|error| error.to_string())
}
