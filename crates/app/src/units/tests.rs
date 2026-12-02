//! Showing lengths in different units.

use super::*;

#[test]
fn lengths_convert_both_ways() {
    for unit in Units::ALL {
        let mm = 1285.0;
        assert!((unit.to_mm(unit.in_unit(mm)) - mm).abs() < 1e-9, "{unit:?}");
    }
    assert_eq!(Units::Centimetres.in_unit(345.0), 34.5);
    assert_eq!(Units::Metres.in_unit(2500.0), 2.5);
    assert_eq!(Units::Inches.in_unit(25.4), 1.0);
}

#[test]
fn fields_show_the_number_without_a_pointless_decimal_part() {
    assert_eq!(Units::Millimetres.field(1285.0), "1285");
    assert_eq!(Units::Centimetres.field(1285.0), "128.5");
    assert_eq!(Units::Metres.field(1285.0), "1.285");
    assert_eq!(Units::Inches.field(25.4 * 12.0), "12");
}

#[test]
fn labels_show_a_rough_value_with_the_unit() {
    assert_eq!(Units::Millimetres.short(4000.4), "4000 mm");
    assert_eq!(Units::Centimetres.short(4000.0), "400 cm");
    assert_eq!(Units::Metres.short(4000.0), "4 m");
    assert_eq!(Units::Inches.short(1000.0), "39.4 in");
}

#[test]
fn units_are_found_by_their_short_name_and_default_to_millimetres() {
    for unit in Units::ALL {
        assert_eq!(Units::from_label(unit.label()), unit);
    }
    assert_eq!(Units::from_label("furlongs"), Units::Millimetres);
}

#[test]
fn negative_zero_is_never_shown() {
    assert_eq!(Units::Millimetres.field(-0.0), "0");
    assert_eq!(Units::Metres.short(-0.0001), "0 m");
}
