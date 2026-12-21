rove_i18n::catalog! {
	domain: "rove-carly",
	files: ["locales/messages.toml"],
}

#[cfg(test)]
mod tests {
	use rove_i18n::{Locale, with_locale};

	#[test]
	fn validates() {
		assert!(super::CATALOG.validate().is_ok());
	}

	#[test]
	fn pseudo_localizes() {
		with_locale(Locale::EN_XA, || {
			let text = rove_i18n::tr!("status.stopped");
			assert!(text.starts_with('['), "{text}");
			assert_ne!(text, "Stopped");
		});
	}
}
