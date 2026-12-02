//! How the text typed into forms is understood.

use super::*;

#[test]
fn the_starting_form_holds_the_default_settings() {
    assert_eq!(FormValues::default().to_settings(), Ok(Settings::default()));
}

#[test]
fn loaded_settings_come_back_unchanged_from_the_form() {
    let settings = Settings {
        wall_gap_mm: 7.5,
        ..Settings::default()
    };

    assert_eq!(
        FormValues::from_settings(&settings).to_settings(),
        Ok(settings)
    );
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
fn whole_numbers_must_be_whole() {
    assert_eq!(whole_number("Panels per pack", " 8 "), Ok(8));
    assert!(whole_number("Panels per pack", "8.5").is_err());
    assert!(whole_number("Panels per pack", "-1").is_err());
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
    let values = FormValues {
        spare_percent: String::from("abc"),
        ..FormValues::default()
    };

    assert_eq!(
        values.to_settings(),
        Err(String::from("Spare: enter a number."))
    );
}

#[test]
fn numbers_are_shown_without_a_pointless_decimal_part() {
    assert_eq!(trimmed(900.0), "900");
    assert_eq!(trimmed(34.5), "34.5");
    assert_eq!(trimmed(0.0), "0");
    assert_eq!(trimmed(1234.567), "1234.57");
}

#[test]
fn numbers_can_be_shown_with_more_or_fewer_decimals() {
    assert_eq!(trimmed_to(1.23456, 4), "1.2346");
    assert_eq!(trimmed_to(1.5, 0), "2");
    assert_eq!(trimmed_to(-0.0001, 2), "0");
}
