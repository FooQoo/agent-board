//! Arguments that switch a provider's own permission checks off. The board never adds one: the
//! provider's permission requests are answered from the board's own table. A user may still
//! write one into `providers.json`; that is the user's choice and the user's responsibility, and
//! it is reported wherever the registration is shown or used.

use super::ExternalProvider;

/// The spellings of the arguments that approve everything without asking. An argument matches
/// when it is one of these, or one of these followed by `=` and a value. The list is the
/// patterns the board knows of; it is a help to the user, not a guarantee.
pub const AUTO_APPROVE_PATTERNS: &[&str] = &[
    "--dangerously-skip-permissions",
    "--dangerously-bypass-approvals-and-sandbox",
    "--allow-dangerously-skip-permissions",
    "--bypass-permissions",
    "--yolo",
    "--auto-approve",
    "--auto-accept",
    "--allow-all",
    "--allow-all-tools",
    "--approve-all",
    "--trust-all-tools",
];

/// Whether `arg` is one of [`AUTO_APPROVE_PATTERNS`], with or without `=value`.
fn matches_pattern(arg: &str) -> bool {
    let name = arg.split_once('=').map_or(arg, |(name, _)| name);
    AUTO_APPROVE_PATTERNS.contains(&name.to_ascii_lowercase().as_str())
}

/// The arguments of `provider` (its `args` and `cwdArg`) that approve everything.
pub fn auto_approve_args(provider: &ExternalProvider) -> Vec<String> {
    provider
        .args
        .iter()
        .chain(&provider.cwd_arg)
        .filter(|arg| matches_pattern(arg))
        .cloned()
        .collect()
}

/// The sentence that reports `args` for `agboard setup`; the settings screen words it itself.
pub fn auto_approve_message(label: &str, args: &[String]) -> String {
    format!(
        "{label} is registered with {}, which approves every action without asking. The board does not add this and does not check it; it is your choice and your responsibility.",
        args.join(", ")
    )
}

/// The same sentence for the run log, in the board's language `lang`.
pub fn auto_approve_message_in(
    label: &str,
    args: &[String],
    lang: crate::foundation::lang::Lang,
) -> String {
    match lang {
        crate::foundation::lang::Lang::En => auto_approve_message(label, args),
        crate::foundation::lang::Lang::Ja => format!(
            "{label} は {} 付きで登録されており、確認なしにすべての操作を承認します。ボードはこれを追加せず、確認もしません。利用者の選択であり、利用者の責任です。",
            args.join(", ")
        ),
    }
}

/// The warning of each registered provider of the data area `data_dir` that has an argument
/// approving everything, as a sentence for `agboard setup`.
pub fn warnings_in(data_dir: &std::path::Path) -> Vec<String> {
    super::registered(data_dir)
        .iter()
        .filter_map(|provider| {
            let flagged = auto_approve_args(provider);
            (!flagged.is_empty()).then(|| auto_approve_message(&provider.label, &flagged))
        })
        .collect()
}
