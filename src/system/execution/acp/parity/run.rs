//! Running one recorded session, and what it leaves behind: the replay starts as the CLI of
//! our own ACP agent, the board's ACP client is connected to the agent over a tapped in-memory
//! transport, and the tapped conversation is read the way the board reads an ACP log.

use std::path::Path;
use std::pin::Pin;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_client_protocol::Lines;
use futures_util::sink::unfold;
use tokio::sync::mpsc::unbounded_channel;
use tokio::sync::oneshot;
use tokio_stream::wrappers::UnboundedReceiverStream;

use crate::system::execution::acp::channel::{AcpDialect, Command as Cmd};
use crate::system::execution::acp::client::{Session, Wiring, run};
use crate::system::execution::live::LiveInput;
use crate::system::execution::output::Observed;
use crate::system::providers::ResumeMode;
use crate::system::providers::acp_agent;
use crate::system::run_log::{ACP_LOG_MARKER, LogEvent, LogProvider, Normalizer};
use crate::system::scheduler::Provider;
use crate::system::store::SessionPhase;

/// What a run left behind.
#[derive(Debug, Default)]
pub(super) struct Outcome {
    pub events: Vec<LogEvent>,
    pub denied: Vec<String>,
    pub turns_ended: usize,
    pub session: Option<String>,
    pub rate_limited: bool,
    /// The usage the board heard for the attempt.
    pub usage: Option<crate::system::runs::usage::RunUsage>,
    /// The raw conversation of the adapter run, to show when a difference is found.
    pub raw: Vec<String>,
}

/// What the board does mid-turn in a scenario.
#[derive(Clone, Copy)]
pub(super) enum Action {
    Nothing,
    Cancel,
    Note(&'static str),
}

type Sink = Pin<Box<dyn futures_util::Sink<String, Error = std::io::Error> + Send>>;
type Tapped = Lines<Sink, UnboundedReceiverStream<std::io::Result<String>>>;

/// One end of the tapped transport: what it sends is appended to `log` and counted.
fn end(
    tx: tokio::sync::mpsc::UnboundedSender<std::io::Result<String>>,
    rx: tokio::sync::mpsc::UnboundedReceiver<std::io::Result<String>>,
    log: Arc<Mutex<Vec<String>>>,
    sent: Arc<AtomicUsize>,
) -> Tapped {
    let sink: Sink = Box::pin(unfold(
        (tx, log, sent),
        |(tx, log, sent), line: String| async move {
            log.lock().unwrap().push(line.clone());
            sent.fetch_add(1, Ordering::SeqCst);
            tx.send(Ok(line))
                .map_err(|_| std::io::Error::from(std::io::ErrorKind::BrokenPipe))?;
            Ok((tx, log, sent))
        },
    ));
    Lines::new(sink, UnboundedReceiverStream::new(rx))
}

/// Run the replay of `path` as the CLI of our agent for `provider`, and read what the board's
/// client made of it. `resume` is the session id of a saved session to resume.
pub(super) async fn adapter(
    provider: Provider,
    path: &Path,
    resume: Option<&str>,
    action: Action,
) -> Outcome {
    let (variable, flavor) = match provider {
        Provider::Codex => (crate::env_name!("CODEX_PATH"), "codex"),
        Provider::ClaudeCode => (crate::env_name!("CLAUDE_PATH"), "claude"),
        Provider::External(_) => panic!("the parity suite covers our own agents"),
    };
    let replay = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/replay_cli.py");
    // SAFETY: nextest runs each test in its own process.
    unsafe {
        std::env::set_var(variable, replay);
        std::env::set_var("REPLAY_FIXTURE", path);
        std::env::set_var("REPLAY_FLAVOR", flavor);
        std::env::set_var("REPLAY_ASK", "1");
    }
    let log = Arc::new(Mutex::new(vec![ACP_LOG_MARKER.to_owned()]));
    let (to_agent, agent_rx) = unbounded_channel();
    let (to_client, client_rx) = unbounded_channel();
    let client_sent = Arc::new(AtomicUsize::new(0));
    let client_end = end(to_agent, client_rx, log.clone(), client_sent.clone());
    let agent_end = end(
        to_client,
        agent_rx,
        log.clone(),
        Arc::new(AtomicUsize::new(0)),
    );

    let (commands, receiver) = unbounded_channel();
    // The client closes the child's input when a turn fails; any child will do for that.
    let mut idle = Command::new("cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    // The input's own channel, not ours: ours must close when the scenario is over.
    let (unused, _unused_rx) = unbounded_channel();
    let input = LiveInput::new(
        idle.stdin.take().unwrap(),
        Arc::new(AcpDialect { commands: unused }),
    );
    let (ended_tx, ended) = oneshot::channel();
    let observed = Observed::default();
    let observed_for_client = observed.clone();
    let session = Session {
        workspace: std::env::temp_dir(),
        native_id: resume.map(str::to_owned),
        permissions: crate::system::execution::acp::Permissions::session(
            SessionPhase::Execution,
            false,
        ),
        mode: (provider == Provider::ClaudeCode).then_some("acceptEdits"),
        prompt: "go".into(),
        new_session_prompt: None,
        log: std::env::temp_dir().join("parity-notices.log"),
        resume: ResumeMode::Advertised,
        queue_notes: false,
        board: None,
        lang: crate::foundation::lang::Lang::En,
    };
    let wiring = Wiring {
        commands: receiver,
        ended,
        written: client_sent,
    };
    let client_done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let finished = client_done.clone();
    let client = async move {
        let result = run(client_end, session, wiring, observed_for_client, input).await;
        finished.store(true, Ordering::SeqCst);
        result
    };
    let agent = async {
        let result = acp_agent::serve(acp_agent::adapter(provider).unwrap(), agent_end).await;
        let _ = ended_tx.send(());
        result
    };
    let observed_driver = observed.clone();
    let log_driver = log.clone();
    let driver = async move {
        let started = std::time::Instant::now();
        let mut acted = matches!(action, Action::Nothing);
        let mut last = (0, std::time::Instant::now());
        while started.elapsed() < Duration::from_secs(30) && !client_done.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let seen = log_driver.lock().unwrap().len();
            if seen != last.0 {
                last = (seen, std::time::Instant::now());
            }
            let done = observed_driver.turns_ended() > 0
                || observed_driver.rate_limit_until.lock().unwrap().is_some();
            // The replay is quiet and the turn has not ended: the recording's cancel or note
            // comes now.
            let quiet = last.1.elapsed() > Duration::from_millis(400) && seen > 5;
            if !acted && quiet && !done {
                acted = true;
                let (reply, _) = std::sync::mpsc::channel();
                let _ = match action {
                    Action::Cancel => commands.send(Cmd::Cancel { reply }),
                    Action::Note(text) => commands.send(Cmd::Note {
                        text: text.to_owned(),
                        reply,
                    }),
                    Action::Nothing => Ok(()),
                };
            }
            if acted && done {
                tokio::time::sleep(Duration::from_millis(200)).await;
                break;
            }
        }
        // Closing the commands ends the client, whose end ends the agent's connection.
        drop(commands);
    };
    let (client_result, agent_result, ()) = tokio::join!(client, agent, driver);
    let _ = (client_result, agent_result);
    let _ = idle.kill();
    let _ = idle.wait();

    let mut normalizer = Normalizer::for_provider(LogProvider::Acp);
    let mut outcome = Outcome {
        raw: log.lock().unwrap().clone(),
        ..Outcome::default()
    };
    for line in log.lock().unwrap().iter() {
        outcome.events.extend(normalizer.push_line(line));
    }
    outcome.events.extend(normalizer.finish());
    outcome.denied = observed.denied();
    outcome.turns_ended = observed.turns_ended();
    outcome.session = observed.native_id();
    outcome.rate_limited = observed.rate_limit_until.lock().unwrap().is_some();
    outcome.usage = observed.usage.lock().unwrap().current();
    outcome
}
