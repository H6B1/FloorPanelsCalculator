//! How the text typed into the form is understood.

use super::*;

/// The starting form with one change applied.
fn form(change: impl FnOnce(&mut FormValues)) -> FormValues {
    let mut values = FormValues::default();
    change(&mut values);
    values
}

#[test]
fn the_starting_form_gives_a_result() {
    let result = calculate(&FormValues::default()).unwrap();

    assert!(result.summary.panels > 0);
}

#[test]
fn a_decimal_comma_is_accepted() {
    assert_eq!(number("Wall gap", " 7,5 "), Ok(7.5));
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
        calculate(&values),
        Err(String::from("Panel width: enter a number."))
    );
}

#[test]
fn empty_row_offsets_are_reported() {
    let values = form(|f| f.row_offsets = String::new());

    assert_eq!(
        calculate(&values),
        Err(String::from("Enter at least one row offset."))
    );
}

#[test]
fn negative_minimums_are_rejected() {
    let values = form(|f| f.min_piece = String::from("-1"));

    assert_eq!(
        calculate(&values),
        Err(String::from("Minimum end piece: enter zero or more."))
    );
}
