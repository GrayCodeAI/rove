//! A [`Client`] against the real Reflect CLI that `ROVE_TEST_REFLECT` names,
//! found through the catalog as a user's would be and talking to a scripted
//! model on this machine. Without the variable there is nothing to test.
#![cfg(unix)]

use std::{
	collections::VecDeque,
	io::{BufRead as _, BufReader, Read as _, Write as _},
	net::{TcpListener, TcpStream},
	path::{Path, PathBuf},
	time::{Duration, Instant},
};

use rove_acp::{
	Client, Dirs, Event, acp,
	catalog::{self, Inputs},
	launch,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// How long the whole exchange may take.
const DEADLINE: Duration = Duration::from_secs(60);

/// A turn that runs a tool, then the same session loaded by a second process.
#[test]
fn a_session_survives_a_restart() {
	let Some(reflect) = std::env::var_os("ROVE_TEST_REFLECT").map(PathBuf::from) else {
		eprintln!("skipped: ROVE_TEST_REFLECT names no Reflect CLI");
		return;
	};
	let home = Home::new(&reflect);
	home.reflect(&["trust", "add"]);

	let mut agent = home.start();
	let init: acp::InitializeResponse = agent.call("initialize", &json!({"protocolVersion": 1}));
	let sessions = &init.agent_capabilities.session_capabilities;
	assert!(init.agent_capabilities.load_session);
	assert!(sessions.list.is_some() && sessions.resume.is_some() && sessions.close.is_some());
	let new: acp::NewSessionResponse =
		agent.call("session/new", &json!({"cwd": home.project(), "mcpServers": []}));
	assert_eq!(new.modes.expect("modes").available_modes.len(), 3);
	let session = new.session_id;

	let prompt = json!({"sessionId": session, "prompt": [{"type": "text", "text": "read it"}]});
	let turn: acp::PromptResponse = agent.call("session/prompt", &prompt);
	assert_eq!(turn.stop_reason, acp::StopReason::EndTurn);
	assert_eq!(agent.tool_names(), ["Read"]);
	agent.client.shutdown();

	let mut agent = home.start();
	let _: acp::InitializeResponse = agent.call("initialize", &json!({"protocolVersion": 1}));
	let list: acp::ListSessionsResponse =
		agent.call("session/list", &json!({"cwd": home.project()}));
	let listed = list.sessions.first().expect("the session is listed");
	assert_eq!((&listed.session_id, &listed.cwd), (&session, &home.project()));
	let _: acp::LoadSessionResponse = agent.call(
		"session/load",
		&json!({"sessionId": session, "cwd": home.project(), "mcpServers": []}),
	);
	let calls = agent.tool_calls();
	let [call] = calls.as_slice() else {
		panic!("one replayed tool call: {calls:?}");
	};
	assert_eq!(call.status, acp::ToolCallStatus::Completed);
	assert_eq!(call.locations[0].path, home.project().join("notes.txt"));
	agent.client.shutdown();
}

/// A home with nothing of the user's in it.
struct Home {
	/// The home directory; a `bin`, a `project` and Reflect's state in it.
	root:  tempfile::TempDir,
	/// Where the scripted model listens.
	model: String,
}

impl Home {
	/// A home whose `bin` has `reflect` and whose settings name the model.
	fn new(reflect: &Path) -> Self {
		let root = tempfile::tempdir().expect("temp dir");
		for dir in ["bin", "project", "config"] {
			std::fs::create_dir(root.path().join(dir)).expect("dir");
		}
		std::os::unix::fs::symlink(reflect, root.path().join("bin/reflect")).expect("link");
		std::fs::write(root.path().join("project/notes.txt"), "one\n").expect("notes");
		let home = Self { root, model: scripted_model() };
		let settings = json!({"custom_providers": [
			{"name": "scripted", "base_url": home.model, "model": "scripted", "tools": true},
		]});
		std::fs::write(home.root.path().join("config/settings.json"), settings.to_string())
			.expect("settings");
		home
	}

	/// The session's folder, as Reflect names it: symlinks resolved.
	fn project(&self) -> PathBuf {
		self
			.root
			.path()
			.canonicalize()
			.expect("home")
			.join("project")
	}

	/// `reflect`'s environment: none of the user's keys or settings.
	fn env(&self) -> Vec<(&'static str, PathBuf)> {
		let root = self.root.path();
		vec![
			("PATH", root.join("bin")),
			("HOME", root.to_owned()),
			("REFLECT_CONFIG_DIR", root.join("config")),
			("REFLECT_STATE_DIR", root.join("state")),
			("REFLECT_CACHE_DIR", root.join("cache")),
			("RELAY_STATE_DIR", root.join("state")),
			("REFLECT_AUTO_REFRESH_CATALOG", "0".into()),
			("DBUS_SESSION_BUS_ADDRESS", "disabled:".into()),
		]
	}

	/// Runs a `reflect` command in the project.
	fn reflect(&self, args: &[&str]) {
		let out = std::process::Command::new(self.root.path().join("bin/reflect"))
			.args(args)
			.env_clear()
			.envs(self.env())
			.current_dir(self.project())
			.output()
			.expect("reflect runs");
		assert!(out.status.success(), "{args:?}: {out:?}");
	}

	/// Reflect as the catalog finds and starts it.
	fn start(&self) -> Agent {
		let root = self.root.path();
		let dirs = Dirs { agents: root.join("agents"), cache: root.join("rove-cache") };
		let bin = root.join("bin");
		let inputs =
			Inputs { path: bin.as_os_str(), dirs: &dirs, registry: None, custom: &[] };
		let agent = catalog::detect(&inputs)
			.into_iter()
			.find(|agent| agent.id == "reflect" && agent.available)
			.expect("the catalog finds reflect on PATH");
		let mut command = launch::spec(&agent, &dirs, bin.as_os_str())
			.expect("a launch")
			.command(&self.project());
		command.env_clear().envs(self.env());
		let (woke, wakes) = flume::unbounded();
		let client =
			Client::spawn(command, self.project(), rove_thread::Wake::Channel(woke)).expect("spawn");
		Agent {
			client,
			wakes,
			deadline: Instant::now() + DEADLINE,
			events: VecDeque::new(),
			updates: Vec::new(),
		}
	}
}

/// A running Reflect.
struct Agent {
	/// Rove's client of it.
	client:   Client,
	/// One message per wake.
	wakes:    flume::Receiver<()>,
	/// When the test gives up.
	deadline: Instant,
	/// Polled events not handed out yet.
	events:   VecDeque<Event>,
	/// The updates since the last request.
	updates:  Vec<acp::SessionUpdate>,
}

impl Agent {
	/// The next event.
	fn next(&mut self) -> Event {
		loop {
			if let Some(event) = self.events.pop_front() {
				return event;
			}
			self.events.extend(self.client.poll());
			if self.events.is_empty() {
				let woke = self.wakes.recv_deadline(self.deadline);
				assert!(woke.is_ok(), "Reflect stalled; its stderr: {:?}", self.client.stderr_tail());
			}
		}
	}

	/// `method`'s answer, read as Rove reads it; the updates before it are
	/// kept.
	fn call<T: DeserializeOwned>(&mut self, method: &str, params: &Value) -> T {
		self.updates.clear();
		let id = self.client.request(method, params);
		loop {
			match self.next() {
				Event::Answer { id: answered, result } if answered == id => {
					let answer = result.unwrap_or_else(|error| panic!("{method}: {error:?}"));
					return serde_json::from_value(answer).expect(method);
				},
				Event::Update(update) => self.updates.push(update.update),
				other => panic!("unexpected event {other:?}"),
			}
		}
	}

	/// The tool calls among the updates.
	fn tool_calls(&self) -> Vec<acp::ToolCall> {
		self
			.updates
			.iter()
			.filter_map(|update| match update {
				acp::SessionUpdate::ToolCall(call) => Some(call.clone()),
				_ => None,
			})
			.collect()
	}

	/// What Reflect calls the tools among the updates.
	fn tool_names(&self) -> Vec<String> {
		self
			.tool_calls()
			.iter()
			.filter_map(|call| Some(call.meta.as_ref()?.get("tool_name")?.as_str()?.to_owned()))
			.collect()
	}
}

/// An OpenAI-compatible model that reads `notes.txt`, then answers. Returns
/// its base URL.
fn scripted_model() -> String {
	let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
	let url = format!("http://{}/v1", listener.local_addr().expect("address"));
	rove_thread::Builder::new("scripted-model", rove_thread::Qos::User)
		.spawn(move || {
			for stream in listener.incoming().flatten() {
				rove_thread::Builder::new("scripted-model-conn", rove_thread::Qos::User)
					.spawn(move || answer(stream))
					.expect("spawn");
			}
		})
		.expect("spawn");
	url
}

/// Answers the one request on `stream`; a client that hangs up is fine.
fn answer(mut stream: TcpStream) {
	let mut reader = BufReader::new(stream.try_clone().expect("stream"));
	let mut length = 0;
	let mut line = String::new();
	while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
		if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
			length = value.trim().parse().expect("length");
		}
		line.clear();
	}
	let mut body = vec![0; length];
	if reader.read_exact(&mut body).is_err() {
		return;
	}
	let request: Value = serde_json::from_slice(&body).unwrap_or_default();
	let read = request["messages"]
		.as_array()
		.is_some_and(|messages| messages.iter().any(|message| message["role"] == "tool"));
	let (delta, finish) = if read {
		(json!({"content": "It says one."}), "stop")
	} else {
		let function = json!({"name": "Read", "arguments": r#"{"file_path":"notes.txt"}"#});
		(
			json!({"tool_calls": [{"index": 0, "id": "c1", "type": "function", "function": function}]}),
			"tool_calls",
		)
	};
	let first = json!({"choices": [{"index": 0, "delta": delta, "finish_reason": null}]});
	let last = json!({"choices": [{"index": 0, "delta": {}, "finish_reason": finish}]});
	let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
	let _ = write!(stream, "{head}data: {first}\n\ndata: {last}\n\ndata: [DONE]\n\n");
}
