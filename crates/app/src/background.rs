//! The picture under the plan: a photo or scan of the floor seen from above, to
//! trace the walls from. It is saved in the project file and plays no part in the
//! calculation.

use floor_core::Background;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::wasm_bindgen::{JsCast, JsValue};
use leptos::web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement, HtmlInputElement, Url,
};
use wasm_bindgen_futures::JsFuture;

use crate::calculation::number;
use crate::plan_editor::ViewBox;
use crate::preferences::prefs;

/// Larger pictures are made smaller, so that the project file and the browser's
/// storage stay small. 2000 pixels is plenty to trace walls from.
const MAX_SIDE_PX: f64 = 2000.0;
/// A new picture is made this wide compared with what is on screen.
const START_SHARE: f64 = 0.6;

/// Reads a picture file, shrinks it if it is large and returns it as a `data:` URL
/// with its height divided by its width.
async fn load_picture(file: web_sys::File) -> Result<(String, f64), String> {
    let failed = || String::from("The picture could not be read. Use a PNG, JPEG or WebP file.");
    let url = Url::create_object_url_with_blob(&file).map_err(|_| failed())?;
    let image = HtmlImageElement::new().map_err(|_| failed())?;
    image.set_src(&url);
    let decoded = JsFuture::from(image.decode()).await;
    // The browser keeps the file in memory until this is called.
    let _ = Url::revoke_object_url(&url);
    decoded.map_err(|_| failed())?;

    let (width, height) = (
        f64::from(image.natural_width()),
        f64::from(image.natural_height()),
    );
    if width < 1.0 || height < 1.0 {
        return Err(failed());
    }
    let scale = (MAX_SIDE_PX / width.max(height)).min(1.0);
    let document = web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(failed)?;
    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .map_err(|_| failed())?
        .dyn_into()
        .map_err(|_| failed())?;
    canvas.set_width((width * scale).round() as u32);
    canvas.set_height((height * scale).round() as u32);
    let context: CanvasRenderingContext2d = canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|c| c.dyn_into().ok())
        .ok_or_else(failed)?;
    // JPEG has no transparency, so the picture is laid on white.
    context.set_fill_style_str("#ffffff");
    context.fill_rect(0.0, 0.0, width * scale, height * scale);
    context
        .draw_image_with_html_image_element_and_dw_and_dh(
            &image,
            0.0,
            0.0,
            width * scale,
            height * scale,
        )
        .map_err(|_| failed())?;
    let data = canvas
        .to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(0.85))
        .map_err(|_| failed())?;
    Ok((data, height / width))
}

/// A length field of the picture: shown in the chosen unit, applied when left.
fn length_field(
    label: &'static str,
    background: RwSignal<Option<Background>>,
    get: fn(&Background) -> f64,
    set: fn(&mut Background, f64),
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let units = prefs().units;
    view! {
        <label>
            <span>{label}</span>
            <input
                type="text"
                inputmode="decimal"
                prop:value=move || {
                    background.with(|b| b.as_ref().map(|b| units.get().field(get(b))))
                }
                on:change=move |event| {
                    match number(label, &event_target_value(&event)) {
                        Ok(typed) => {
                            error.set(None);
                            let mm = units.get_untracked().to_mm(typed);
                            background
                                .update(|b| {
                                    if let Some(b) = b {
                                        set(b, mm);
                                    }
                                });
                        }
                        Err(message) => error.set(Some(message)),
                    }
                }
            />
            <span class="unit">{move || units.get().label()}</span>
        </label>
    }
}

/// The form for the picture, on the plan design tab.
#[component]
pub fn BackgroundSection(
    background: RwSignal<Option<Background>>,
    view_box: RwSignal<ViewBox>,
) -> impl IntoView {
    let error = RwSignal::new(None::<String>);

    let choose = move |event: leptos::ev::Event| {
        let input: HtmlInputElement = event_target(&event);
        let file = input.files().and_then(|files| files.get(0));
        // Emptied so that choosing the same file again is noticed.
        input.set_value("");
        let Some(file) = file else {
            return;
        };
        spawn_local(async move {
            match load_picture(file).await {
                Ok((image, aspect)) => {
                    // Placed in the middle of what is on screen.
                    let view = view_box.get_untracked();
                    let width = view.width * START_SHARE;
                    let centre = view.centre();
                    error.set(None);
                    background.set(Some(Background {
                        image,
                        x_mm: (centre.x - width / 2.0).round(),
                        y_mm: (centre.y - width * aspect / 2.0).round(),
                        width_mm: width.round(),
                        aspect,
                        opacity: 0.5,
                    }));
                }
                Err(message) => error.set(Some(message)),
            }
        });
    };

    view! {
        <fieldset class="background-section">
            <legend>"Background picture"</legend>
            <label class="file">
                {move || if background.with(Option::is_some) { "Change picture" } else { "Add picture" }}
                <input type="file" accept="image/*" on:change=choose />
            </label>
            {move || {
                background
                    .with(Option::is_some)
                    .then(|| {
                        view! {
                            {length_field("Width", background, |b| b.width_mm, |b, v| {
                                if v > 0.0 {
                                    b.width_mm = v;
                                }
                            }, error)}
                            {length_field("Left", background, |b| b.x_mm, |b, v| b.x_mm = v, error)}
                            {length_field("Top", background, |b| b.y_mm, |b, v| b.y_mm = v, error)}
                            <label>
                                <span>"Opacity"</span>
                                <input
                                    type="range"
                                    min="5"
                                    max="100"
                                    prop:value=move || {
                                        background
                                            .with(|b| b.as_ref().map_or(50.0, |b| (b.opacity * 100.0).round()))
                                            .to_string()
                                    }
                                    on:input=move |event| {
                                        if let Ok(percent) = event_target_value(&event).parse::<f64>() {
                                            background
                                                .update(|b| {
                                                    if let Some(b) = b {
                                                        b.opacity = (percent / 100.0).clamp(0.05, 1.0);
                                                    }
                                                });
                                        }
                                    }
                                />
                            </label>
                            <div class="buttons">
                                <button type="button" on:click=move |_| background.set(None)>
                                    "Remove picture"
                                </button>
                            </div>
                        }
                    })
            }}
            <p class="error">{move || error.get()}</p>
            <small>
                "A top view of the floor (a scan, photo or drawing). Set its width to a length "
                "you know, move it into place and trace the walls on top. It is saved in "
                "the project file but plays no part in the calculation."
            </small>
        </fieldset>
    }
}
