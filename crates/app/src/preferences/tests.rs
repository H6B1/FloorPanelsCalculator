//! Storing the choices.

use super::*;

#[test]
fn choices_survive_being_stored() {
    let chosen = Preferences {
        units: Units::Centimetres,
        currency: String::from("PLN"),
    };

    assert_eq!(Preferences::from_json(&chosen.to_json()), chosen);
}

#[test]
fn damaged_or_missing_values_give_the_usual_choices() {
    for text in ["", "garbage", "{}", "[1, 2]", "{\"units\": 5}"] {
        assert_eq!(
            Preferences::from_json(text),
            Preferences::default(),
            "input: {text:?}"
        );
    }
}

#[test]
fn an_unknown_currency_is_not_accepted() {
    let preferences = Preferences::from_json("{\"units\": \"m\", \"currency\": \"XYZ\"}");

    assert_eq!(preferences.units, Units::Metres);
    assert_eq!(preferences.currency, "EUR");
}
