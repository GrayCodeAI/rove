# ACP agent CLIs for the nushell integration: with ROVE_ACP set (Rove's
# executable), `claude`, `codex`, `copilot`, `agy` and `reflect` open as ACP
# chats through `rove acp`. The terminal has nu read this file after
# rove-integration.nu only while ROVE_ACP is set, so the commands stand in for
# ones the user's own files define. A ROVE_ACP that no longer runs leaves the
# CLI itself.

def --wrapped claude [...args] {
	if (which ($env.ROVE_ACP? | default "") | is-not-empty) {
		^$env.ROVE_ACP acp --typed=claude ...$args
	} else {
		^claude ...$args
	}
}

def --wrapped codex [...args] {
	if (which ($env.ROVE_ACP? | default "") | is-not-empty) {
		^$env.ROVE_ACP acp --typed=codex ...$args
	} else {
		^codex ...$args
	}
}

def --wrapped copilot [...args] {
	if (which ($env.ROVE_ACP? | default "") | is-not-empty) {
		^$env.ROVE_ACP acp --typed=copilot ...$args
	} else {
		^copilot ...$args
	}
}

def --wrapped agy [...args] {
	if (which ($env.ROVE_ACP? | default "") | is-not-empty) {
		^$env.ROVE_ACP acp --typed=agy ...$args
	} else {
		^agy ...$args
	}
}

def --wrapped reflect [...args] {
	if (which ($env.ROVE_ACP? | default "") | is-not-empty) {
		^$env.ROVE_ACP acp --typed=reflect ...$args
	} else {
		^reflect ...$args
	}
}
