//! The reason a refused start gives in the language the board saves its texts in.

use super::{Refusal, StartError};

impl StartError {
    /// Why the run was not started, for a history entry or a note the board saves in `lang`.
    /// A refusal whose kind fixes its meaning gets its own Japanese sentence; a busy slot or
    /// workspace, a failed workspace, and an error keep their text, which can carry the output
    /// of git or the runtime.
    pub(crate) fn reason_in(&self, lang: crate::foundation::lang::Lang) -> String {
        use crate::foundation::lang::Lang;
        match (self, lang) {
            (StartError::Refused { reason, .. }, Lang::En) => reason.clone(),
            (StartError::Refused { kind, reason }, Lang::Ja) => match kind {
                Refusal::NotAi => {
                    "このタスクは人の担当です。実行するにはエージェントの担当にしてください。"
                        .to_owned()
                }
                Refusal::NoAgentForRole => {
                    "実行の役割を持つエージェントがいません。設定でエージェントに実行の役割を付けてください。"
                        .to_owned()
                }
                Refusal::AgentDeleted => {
                    "このタスクのエージェントは削除されています。別のエージェントを選んでください。"
                        .to_owned()
                }
                Refusal::NoTool => {
                    "このタスクのエージェントにツールが設定されていません。設定でツールを選んでください。"
                        .to_owned()
                }
                Refusal::Order(blocker) => {
                    format!("エピックでこのカードより前のカード #{blocker} が完了していません。")
                }
                Refusal::Lane => {
                    "このカードは未着手か進行中にないため、実行できません。".to_owned()
                }
                Refusal::EpicRun(epic) => format!(
                    "このカードは計画エピック {epic} に属し、エピックの実行でまとめて進めます。エピックを実行してください。"
                ),
                Refusal::Busy | Refusal::Workspace => reason.clone(),
            },
            (StartError::Cli(error), _) => error.to_string(),
            (StartError::Runtime(error), _) => error.to_string(),
        }
    }
}
