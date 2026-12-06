//! The live channel of an ACP session. The hub talks to it like to any other (`Dialect`): a
//! message or an interrupt becomes a command for the client task that owns the connection,
//! and the call waits until the client has acted on it.

use std::sync::mpsc;
use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;

use crate::runtime::execution::live::{Dialect, LiveError, LiveInput};

/// How long a message or an interrupt waits for the client to act on it.
const ACT_WAIT: Duration = Duration::from_secs(30);

/// What the hub asks of the client task. The reply says whether it was done.
pub(super) enum Command {
    /// Deliver `text` to the session: into the running turn when one runs, else as a new turn.
    Note {
        text: String,
        reply: mpsc::Sender<Result<(), LiveError>>,
    },
    /// Cancel the running turn; the session stays.
    Cancel {
        reply: mpsc::Sender<Result<(), LiveError>>,
    },
}

pub(super) struct AcpDialect {
    pub(super) commands: UnboundedSender<Command>,
}

impl AcpDialect {
    fn ask(
        &self,
        make: impl FnOnce(mpsc::Sender<Result<(), LiveError>>) -> Command,
    ) -> Result<(), LiveError> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .send(make(reply))
            .map_err(|_| LiveError::Closed)?;
        answer
            .recv_timeout(ACT_WAIT)
            .unwrap_or(Err(LiveError::NotReady))
    }
}

impl Dialect for AcpDialect {
    fn send_user(&self, _input: &LiveInput, text: &str) -> Result<(), LiveError> {
        self.ask(|reply| Command::Note {
            text: text.to_owned(),
            reply,
        })
    }

    fn interrupt(&self, _input: &LiveInput) -> Result<(), LiveError> {
        self.ask(|reply| Command::Cancel { reply })
    }
}
