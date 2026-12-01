//! How the text typed into the form is understood.

use super::*;

/// The starting form with one change applied.
fn form(change: impl FnOnce(&mut FormValues)) -> FormValues {
    let mut values = FormValues::default();
    change(&mut values);
    values
}

#[test]
fn the_starting_form_holds_the_default_settings() {
    assert_eq!(FormValues::default().to_settings(), Ok(Settings::default()));
}

#[test]
fn loaded_settings_come_back_unchanged_from_the_form() {
    let settings = Settings {
        wall_gap_mm: 7.5,
        offset_mode: OffsetMode::FromFirstRow,
        row_offsets_mm: vec![0.0, 310.0, 655.0],
        price: Some(Price {
            amount: 89.99,
            per: PriceUnit::SquareMetre,
            currency: String::from("PLN"),
        }),
        ..Settings::default()
    };

    assert_eq!(
        FormValues::from_settings(&settings).to_settings(),
        Ok(settings)
    );
}

#[test]
fn an_empty_price_means_no_price() {
    let values = form(|f| f.price = String::from("  "));

    assert_eq!(values.to_settings().unwrap().price, None);
}

#[test]
fn a_decimal_comma_is_accepted() {
    assert_eq!(number("Wall gap", " 7,5 "), Ok(7.5));
}

#[test]
fn infinity_is_not_accepted() {
    // It could not be saved in a project file.
    assert!(number("Wall gap", "inf").is_err());
    assert!(number("Wall gap", "NaN").is_err());
}

#[test]
fn row_offsets_can_be_separated_in_several_ways() {
    for text in ["0 345 655", "0, 345, 655", "0;345;655", "  0   345 655 "] {
        assert_eq!(
            number_list("Row offsets", text),
            Ok(vec![0.0, 345.0, 655.0]),
            "input: {text:?}"
        );
    }
}

#[test]
fn the_message_names_the_wrong_field() {
    let values = form(|f| f.panel_width = String::from("abc"));

    assert_eq!(
        values.to_settings(),
        Err(String::from("Panel width: enter a number."))
    );
}
