//! Backdrop sensing's grammar: `-rove-backdrop-sense` and the
//! `:-rove-backdrop-dark` / `-light` / `-busy` pseudo-classes.

use rove_css::{DeclValue, Property, Value, parse_selectors, parse_stylesheet};

#[test]
fn sense_pseudo_classes_round_trip() {
	for src in [
		".pop:-rove-backdrop-busy",
		".bar:-rove-backdrop-dark > .ink",
		".bar:-rove-backdrop-light .ink",
		":is(.pop, .card):not(:-rove-backdrop-dark):-rove-backdrop-busy",
		":is(.pop, .card):-rove-backdrop-light:-rove-backdrop-busy",
	] {
		let selectors = parse_selectors(src).unwrap();
		assert_eq!(selectors[0].to_string(), src);
	}
	let upper = parse_selectors(".pop:-ROVE-Backdrop-Busy").unwrap();
	assert_eq!(upper[0].to_string(), ".pop:-rove-backdrop-busy");
	assert!(parse_selectors(".pop:-rove-backdrop-loud").is_err());
}

#[test]
fn sense_takes_none_or_auto() {
	let (sheet, errors) = parse_stylesheet(".a { -rove-backdrop-sense: auto }", "t.css");
	assert!(errors.is_empty(), "{errors:?}");
	let d = &sheet.rules[0].declarations[0];
	assert_eq!(d.property, Property::RoveBackdropSense);
	assert!(matches!(&d.value, DeclValue::Value(v @ Value::Keyword(_)) if v.to_string() == "auto"));
	let (_, errors) = parse_stylesheet(".a { -rove-backdrop-sense: on }", "t.css");
	assert!(!errors.is_empty());
}
