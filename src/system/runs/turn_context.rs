//! What the board adds to each message it sends a provider that has no hook: the current
//! progress table, as the hook would add it, and the few `agboard` commands a session needs to
//! report to the board. The client of an external provider does this on its own side, for
//! every turn, so the provider needs no plugin and no change of its configuration files.

use std::path::PathBuf;

pub(crate) const EXECUTION_COMMANDS: &str = "In a card worktree, use the Write tool to save temporary scripts and notes in the Git-ignored \
     `.agboard-scratch/` directory. Do not write them to `/tmp`. Run one operation per shell command. \
     Avoid long command chains, shell variables, and heredocs.";

/// The working rules every message of a card's session ends with: the same bullets the first
/// message of a run carries (see the run brief of the server).
pub fn working_rules(task_id: i64, project: &str) -> String {
    format!(
        "- Write only to your own cards.\n\
         - Record confirmed progress with `agboard --project \"{project}\" history add {task_id} --reason \"<what you confirmed>\"` \
         about every 30 minutes.\n\
         - Ask the user with `agboard --project \"{project}\" message ask` and wait for the answer; do not guess.\n"
    )
}

/// The board a session works on, for the messages the client sends it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardTurn {
    /// The shared folder of the data area.
    pub shared: PathBuf,
    pub project: String,
    /// The card the session works on; none for a planning run of a request.
    pub task_id: Option<i64>,
}

impl BoardTurn {
    /// `text` with the progress table in front and the usage block after it.
    pub fn wrap(&self, text: &str) -> String {
        let table = crate::system::runs::board_context::progress_for(&self.shared, &self.project);
        let mut message = String::new();
        if !table.is_empty() {
            message.push_str(&table);
            message.push_str("\n\n");
        }
        if let Some(task_id) = self.task_id {
            message.push_str(&format!(
                "## Working with the board\n\nYou are working on board task #{task_id}. The progress table above is the board as it is now.\n\n{}\
                 - Acknowledge each note of the user with `agboard --project \"{}\" message ack <id> --actor ai` once you have read it.\n\n---\n\n",
                working_rules(task_id, &self.project),
                self.project
            ));
        }
        message.push_str(text);
        message
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::store::FileStore;

    fn turn(shared: &std::path::Path, project: &str, task_id: Option<i64>) -> BoardTurn {
        BoardTurn {
            shared: shared.to_path_buf(),
            project: project.to_owned(),
            task_id,
        }
    }

    #[test]
    fn a_message_gets_the_progress_table_then_the_usage_then_its_own_text() {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        FileStore::open(&shared)
            .create_project("Alpha", chrono::Utc::now())
            .unwrap();
        let message = turn(&shared, "Alpha", Some(7)).wrap("Do the work.");
        let table = message.find(crate::env_name!("PROGRESS")).unwrap();
        let usage = message.find("board task #7").unwrap();
        let text = message.find("Do the work.").unwrap();
        assert!(table < usage && usage < text, "{message}");
        assert!(message.contains(r#"agboard --project "Alpha" history add 7"#));
        // A request's planning run has no card, so it gets the table alone.
        let plan = turn(&shared, "Alpha", None).wrap("Plan it.");
        assert!(plan.starts_with(crate::env_name!("PROGRESS")) && !plan.contains("board task #"));
    }

    #[test]
    fn a_board_that_cannot_be_read_says_so_instead_of_dropping_the_message() {
        let root = tempfile::tempdir().unwrap();
        let message = turn(&root.path().join("shared"), "Missing", Some(1)).wrap("Hello.");
        assert!(message.contains(crate::env_name!("ERROR")), "{message}");
        assert!(message.ends_with("Hello."));
    }
}
