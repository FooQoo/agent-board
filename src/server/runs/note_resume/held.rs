//! Why the board kept a note for a card without starting an agent for it.

/// Why the board kept a note without starting the card's run, in both languages: the person
/// who sent it is told, and the card's history says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Held {
    pub english: String,
    pub japanese: String,
}

impl Held {
    /// The card's agent could not be started, for `reason` (the board's English reason).
    pub(super) fn not_started(reason: &str) -> Self {
        Self {
            english: format!(
                "The board could not start this card's agent: {reason} The note waits for the card's next run."
            ),
            japanese: format!(
                "このカードのエージェントを起動できませんでした: {reason} この依頼は、カードの次の実行で渡します。"
            ),
        }
    }

    /// A card of the planned epic `epic`, which runs in the epic's run; `before` is the card
    /// before it in the epic's order that is not done yet, if any.
    pub(super) fn epic_run(epic: &str, before: Option<i64>) -> Self {
        match before {
            Some(id) => Self {
                english: format!(
                    "This card runs in the run of its epic {epic}, and card #{id} before it is not done, so the board did not start its agent. The note goes to the agent when the epic's run reaches this card."
                ),
                japanese: format!(
                    "このカードはエピック {epic} の実行で順に進めるカードで、前のカード #{id} が終わっていないため、エージェントを起動していません。エピックの実行がこのカードに来たときに、この依頼を渡します。"
                ),
            },
            None => Self {
                english: format!(
                    "This card runs in the run of its epic {epic}, so the board did not start its agent alone. The note goes to the agent when the epic's run reaches this card."
                ),
                japanese: format!(
                    "このカードはエピック {epic} の実行で進めるカードのため、単独ではエージェントを起動していません。エピックの実行がこのカードに来たときに、この依頼を渡します。"
                ),
            },
        }
    }

    /// The reason in the language the board writes in.
    pub(crate) fn in_lang(&self, lang: crate::foundation::lang::Lang) -> &str {
        lang.pick(&self.english, &self.japanese)
    }
}
