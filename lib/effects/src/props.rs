//! The shared clocks effects read: `-rove-progress` (a number, 1 by
//! default: glyph reveals sample it) and `-rove-time` (seconds, 0 by
//! default: color fields, ripples and CSS particles advance with it).
//!
//! Both
//! animate like any number or time, so `@keyframes` drive them.

use std::sync::LazyLock;

use rove_ui::{
	ComputedStyle,
	css::{Invalidation, PResult, Parser, Property, PropertyDesc, Syntax, Value, grammar, invalid},
};

/// `-rove-progress`.
static PROGRESS: LazyLock<Property> = LazyLock::new(|| {
	rove_ui::css::register_property(PropertyDesc {
		name:         "-rove-progress",
		syntax:       Syntax::Number,
		initial:      "1",
		inherited:    false,
		animatable:   true,
		invalidation: Invalidation::Paint,
	})
});

/// `-rove-time`.
static TIME: LazyLock<Property> = LazyLock::new(|| {
	rove_ui::css::register_property(PropertyDesc {
		name:         "-rove-time",
		syntax:       Syntax::Native { parse: finite_time, interpolate: None },
		initial:      "0s",
		inherited:    false,
		animatable:   true,
		invalidation: Invalidation::Paint,
	})
});

/// Parses a finite `<time>`.
fn finite_time(input: &mut Parser<'_>) -> PResult<Value> {
	let t = grammar::time(input)?;
	if !t.is_finite() {
		return invalid(rove_i18n::tr!("css.time-finite"));
	}
	Ok(Value::Time(t))
}

/// Registers both clocks.
pub(crate) fn register() {
	LazyLock::force(&PROGRESS);
	LazyLock::force(&TIME);
}

/// `-rove-progress`: explicit effect progress, `Value::Number`.
pub fn progress() -> Property {
	*PROGRESS
}

/// `-rove-time`: the effect clock, `Value::Time` in seconds.
pub fn time() -> Property {
	*TIME
}

/// `style`'s `-rove-time` in seconds; static styles stay at zero.
pub fn seconds(style: &ComputedStyle) -> f32 {
	match style.get(*TIME) {
		Value::Time(t) => *t,
		_ => 0.0,
	}
}
