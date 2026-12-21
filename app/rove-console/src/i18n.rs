rove_i18n::catalog! {
	domain: "rove-rove-console",
	files: ["locales/messages.toml"],
}

#[cfg(test)]
mod tests {
	use rove_i18n::{Locale, with_locale};

	use crate::unsupported_platform;

	#[test]
	fn validates_catalog() {
		super::CATALOG.validate().unwrap();
	}
	#[test]
	fn launcher_message_preserves_command_names() {
		assert_eq!(
			with_locale(Locale::EN, unsupported_platform),
			"rove-console is Rove's Windows console launcher (rove.com); run rove itself here",
		);
		let pseudo = with_locale(Locale::EN_XA, unsupported_platform);
		assert!(pseudo.starts_with('[') && pseudo.ends_with(']'), "{pseudo}");
		assert!(pseudo.contains("rove-console") && pseudo.contains("rove.com"), "{pseudo}");
		assert!(!pseudo.contains("run rove itself here"), "{pseudo}");
	}
}
