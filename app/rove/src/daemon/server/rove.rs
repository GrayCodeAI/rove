//! The Rove account's access tokens for programs in panes: the JSON
//! script protocol's rove op ([`json::Message::Rove`]), which omp
//! sends for the Rove services it calls (Spotlight, `omp stream`, `omp
//! skill`) when it has no Rove sign-in of its own. A local window
//! signs in; the daemon answers from that session with a guest account
//! worker of its own ([`crate::account::Worker::guest`], started at the
//! first op) on the windows' secret store: it hands out the access token it
//! got last again while that lasts, else refreshes the session under the
//! lock the windows take too, and never deletes or downgrades the session
//! when the issuer refuses it (the windows' own checks do). The refresh
//! token never leaves Rove; a program gets a token good for an hour at most
//! and asks again for the next.
//!
//! JSON scripts are this machine's processes of the daemon's user (a
//! client over the network never speaks the protocol), which can type
//! into its shells already. A daemon on a server answers from that
//! machine's session (usually none), never from a window attached to it
//! from elsewhere.

use super::{
	Daemon, Note,
	json::{self, Bearer, NoToken},
	wire,
};

impl Daemon {
	/// Answers client `from`'s rove op `id` once there is a token or a
	/// reason for none; a client that said no hello yet is dropped.
	pub(super) fn rove(&mut self, from: u64, id: u64) {
		let Some(client) = self.clients.get(&from) else {
			return;
		};
		if !client.conn.ready {
			tracing::warn!(id = from, "daemon request before hello");
			self.note(Note::Gone(from));
			return;
		}
		let tx = client.conn.tx.clone();
		let say = move |answer: Result<Bearer, NoToken>| {
			let payload = json::rove_answer(id, &answer);
			match wire::frame(&payload) {
				Ok(frame) => {
					let _ = tx.send(frame);
				},
				Err(error) => tracing::warn!(%error, "cannot frame a rove answer"),
			}
		};
		#[cfg(desktop)]
		self.rove_token(say);
		#[cfg(not(desktop))]
		say(Err(NoToken::SignedOut(String::from("Rove keeps no Rove account on this device"))));
	}

	/// Asks the account worker for a token, starting it first, and `say`s
	/// what it answers.
	#[cfg(desktop)]
	fn rove_token(&mut self, say: impl FnOnce(Result<Bearer, NoToken>) + Send + 'static) {
		use crate::account::{Check, Worker, no_token};

		let worker = match &mut self.hubs.account {
			Some(worker) => worker,
			None => match Worker::guest(rove_secrets::secrets()) {
				Ok(worker) => self.hubs.account.insert(worker),
				Err(error) => {
					tracing::error!(%error, "cannot start the daemon's account worker");
					say(Err(NoToken::Failed(error.to_string())));
					return;
				},
			},
		};
		// Its events are for a window to show; the daemon has none.
		drop(worker.poll());
		worker.access().request(move |answer| {
			say(
				answer
					.map(|access| Bearer { token: access.token, expires: access.expires })
					.map_err(|check| {
						let message = no_token(&check);
						match check {
							Check::SignedOut => NoToken::SignedOut(message),
							Check::Refreshed(_) | Check::Unreachable(_) => NoToken::Failed(message),
						}
					}),
			);
		});
	}
}
