rove_i18n::catalog! {
	domain: "notebook",
	files: ["locales/messages.toml"],
}

#[cfg(test)]
mod tests {
	use rove_i18n::{Locale, with_locale};

	#[test]
	fn english_catalog_is_valid() {
		assert!(super::CATALOG.validate().is_ok());
	}

	#[test]
	fn pseudo_locale_changes_the_message() {
		let english = rove_i18n::tr!("kernel.exited");
		let pseudo = with_locale(Locale::EN_XA, || rove_i18n::tr!("kernel.exited"));
		assert_ne!(english, pseudo);
	}
}
