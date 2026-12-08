//! A board whose agent is a stand-in `claude` script on `PATH`, for the tests of answers that
//! continue the run of a card or an epic. The stand-in records the n-th start as `args-<n>.txt`
//! (its arguments) and `stdin-<n>.txt` (its first message), reports a session, and then plays
//! the snippet it was given for its first start (`first`) or for a later one (`later`). A
//! snippet may use `$AGB` (the `agboard` binary), `$CARD` (the first card), `$OUT`, and `ask`,
//! which files one decision of two choices for the card and does not wait for the answer. Each
//! test file holds one test, since the stand-in changes the process environment.

#![allow(dead_code)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use board_core::business::store::model::NewEpic;
use board_core::business::store::validate::EpicId;
use board_core::business::store::{AgentRoles, FileStore};
use board_core::domain::{Actor, Assignee, Column, NewTask, ProjectId};
use chrono::Utc;
use serde_json::Value;

use crate::common::Running;

pub struct Board {
    pub home: tempfile::TempDir,
    pub out: PathBuf,
    pub server: Running,
    pub project: ProjectId,
    pub cards: Vec<i64>,
    pub store: FileStore,
}

/// The stand-in `claude`. After its session is reported, the first start plays `first` and a
/// later one plays `later`; then the turn ends well and the session stays open for more input.
fn write_stand_in(bin: &Path, out: &Path, home: &Path, card: i64, first: &str, later: &str) {
    let script = format!(
        r#"#!/bin/sh
OUT="{out}"
AGB="{agboard}"
CARD={card}
export AGBOARD_HOME="{home}" AGBOARD_AUTOSTART=0 AGBOARD_OPEN_BROWSER=0 AGBOARD_WATCH=poll
ask() {{
  "$AGB" --project Alpha message ask --actor ai --no-wait --kind decision --task "$CARD" \
    --questions-json '{{"questions":[{{"body":"Which plan?","choices":[{{"id":"a","label":"Plan A"}},{{"id":"b","label":"Plan B"}}]}}]}}' > "$OUT/ask-$n.txt" 2>&1
}}
n=$(ls "$OUT" | grep -c '^args-')
n=$((n+1))
printf '%s\n' "$@" > "$OUT/args-$n.txt"
sid=x
prev=
for a in "$@"; do
  case "$prev" in --session-id|--resume) sid="$a" ;; esac
  prev="$a"
done
IFS= read -r first
printf '%s' "$first" > "$OUT/stdin-$n.txt"
echo '{{"type":"system","subtype":"init","session_id":"'"$sid"'"}}'
if [ "$n" = 1 ]; then
{first}
else
{later}
fi
echo '{{"type":"result","subtype":"success","session_id":"'"$sid"'","result":"ok","permission_denials":[]}}'
cat > /dev/null
"#,
        out = out.display(),
        home = home.display(),
        agboard = env!("CARGO_BIN_EXE_agboard"),
    );
    let path = bin.join("claude");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}");
}

const DESCRIPTION: &str =
    "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\ndo it";

impl Board {
    /// A project in a git repository with one agent that has the tool `claude-code` (or none),
    /// and `cards` AI cards: standing alone in Doing, or the cards of the epic `RUN`.
    pub fn start(with_tool: bool, cards: usize, epic: bool, first: &str, later: &str) -> Board {
        let home = tempfile::tempdir().unwrap();
        let store = FileStore::open(&home.path().join("shared"));
        let project = store.create_project("Alpha", Utc::now()).unwrap().id;
        let repo = home.path().join("workspace");
        std::fs::create_dir(&repo).unwrap();
        let repo = std::fs::canonicalize(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.name", "Test"]);
        git(&repo, &["config", "user.email", "test@example.com"]);
        std::fs::write(repo.join("a.txt"), "a\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "first"]);
        store.bind_folder(&project, &repo).unwrap();
        let tool = with_tool.then_some("claude-code");
        let agent = store
            .register_agent(&project, "Coder", AgentRoles::BOTH, tool, Utc::now())
            .unwrap();
        let run_epic = EpicId::normalize("RUN").unwrap();
        if epic {
            store
                .create_epic(
                    &project,
                    NewEpic {
                        id: "RUN".into(),
                        name: "Run it".into(),
                        color: None,
                        draft: None,
                        document: Some("Goal: ship the cards.\n".into()),
                    },
                    Utc::now(),
                )
                .unwrap();
        }
        let mut ids = Vec::new();
        for index in 0..cards {
            let id = store
                .create_task(
                    &project,
                    NewTask {
                        title: format!("Card {}", index + 1),
                        description: DESCRIPTION.into(),
                        assignee: Assignee::Ai,
                        actor: Actor::Human,
                        draft: None,
                    },
                    Utc::now(),
                )
                .unwrap()
                .id;
            store
                .assign_task_agent(
                    &project,
                    id,
                    Some(&agent.id),
                    &board_core::system::runs::state::overlay_tasks,
                    Utc::now(),
                )
                .unwrap();
            if epic {
                store
                    .set_task_epic(&project, id, Some(&run_epic), Actor::Human, Utc::now())
                    .unwrap();
            } else {
                store
                    .move_work_task_for_user(
                        &project,
                        id,
                        Column::Doing,
                        board_core::domain::ChangeContext {
                            actor: Actor::Human,
                            reason: String::new(),
                        },
                        Utc::now(),
                    )
                    .unwrap();
            }
            ids.push(id);
        }
        if epic {
            store
                .set_epic_waves(&project, &run_epic, &[ids.clone()], false, Utc::now())
                .unwrap();
        }
        let out = home.path().join("out");
        let bin = home.path().join("bin");
        std::fs::create_dir(&out).unwrap();
        std::fs::create_dir(&bin).unwrap();
        write_stand_in(&bin, &out, home.path(), ids[0], first, later);
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        // SAFETY: each test binary holds one test, so nothing else reads the environment.
        unsafe { std::env::set_var("PATH", path) };
        unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
        let server = Running::start(home.path());
        Board {
            home,
            out,
            server,
            project,
            cards: ids,
            store,
        }
    }

    pub fn url(&self, tail: &str) -> String {
        format!("/api/projects/{}/{tail}", self.project)
    }

    pub fn json(&self, tail: &str) -> Value {
        serde_json::from_str(&self.server.get(&self.url(tail)).body).unwrap_or(Value::Null)
    }

    /// Starts the run of the first card, or of the epic.
    pub fn run(&self, epic: bool) -> u16 {
        let tail = if epic {
            "epics/RUN/run".to_owned()
        } else {
            format!("tasks/{}/run", self.cards[0])
        };
        self.server
            .write("POST", &self.url(&tail), Some("{}"))
            .status
    }

    /// The state of the card's run, or of the epic's run, as the board's run route says.
    pub fn run_state(&self, epic: bool) -> String {
        let tail = if epic {
            "epics/RUN/run".to_owned()
        } else {
            format!("tasks/{}/run", self.cards[0])
        };
        self.json(&tail)["state"].as_str().unwrap_or("").to_owned()
    }

    /// Every question of the board, oldest first.
    pub fn questions(&self) -> Vec<Value> {
        let all = self.json("messages?status=all");
        all["messages"]
            .as_array()
            .or_else(|| all.as_array())
            .cloned()
            .unwrap_or_default()
    }

    pub fn answer(&self, question: &str, choice: &str) {
        let body = serde_json::json!({"answers": [{"questionId": question, "choiceId": choice}]})
            .to_string();
        let reply = self
            .server
            .write("POST", &self.url("messages/answers"), Some(&body));
        assert_eq!(reply.status, 200, "{}", reply.body);
    }

    pub fn accepted(&self, question: &str) -> bool {
        !self.json(&format!("messages/{question}"))["question"]["reply"]["acceptedAt"].is_null()
    }

    /// The reasons of the history of a card, oldest first.
    pub fn history(&self, card: i64) -> Vec<String> {
        self.store
            .task(&self.project, card)
            .unwrap()
            .history
            .into_iter()
            .map(|entry| entry.reason)
            .collect()
    }

    /// The run state the board shows on the card: derived from its runs.
    pub fn card_state(&self, card: i64) -> String {
        let view =
            board_core::system::runs::state::view::task(&self.store, &self.project, card).unwrap();
        serde_json::to_value(view).unwrap()["agentStatus"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    }

    pub fn starts(&self) -> usize {
        std::fs::read_dir(&self.out)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("args-"))
            .count()
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.out.join(name)).unwrap_or_default()
    }

    pub fn wait_for(&self, what: &str, done: impl Fn(&Board) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = std::fs::write(self.out.join("go"), "");
        let _ = &self.home;
    }
}
