//! The lines the board writes about seeding a new worktree, in the board's language. They are
//! kept with the worktree and shown at the top of the card's run log. What `cp` or the setup
//! command printed keeps its own text.

use crate::foundation::lang::Lang;

/// What happened to one folder, or to seeding as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SeedNote<'a> {
    /// The folder was copied.
    Seeded(&'a str),
    /// The folder was copied by cloning its files.
    SeededByClone(&'a str),
    /// The copy failed, with what the copier said.
    Failed(&'a str, &'a str),
    /// The folder is larger than the limit, in bytes.
    TooLarge(&'a str, u64),
    /// The volume cannot clone files, so no folder is copied.
    NoClone,
}

impl SeedNote<'_> {
    /// The line in `lang`.
    pub(super) fn line(&self, lang: Lang) -> String {
        match (self, lang) {
            (Self::Seeded(path), Lang::En) => format!("seeded {path}"),
            (Self::Seeded(path), Lang::Ja) => format!("{path} をコピーしました"),
            (Self::SeededByClone(path), Lang::En) => format!("seeded {path} (copy-on-write)"),
            (Self::SeededByClone(path), Lang::Ja) => {
                format!("{path} をコピーしました(コピーオンライト)")
            }
            (Self::Failed(path, why), Lang::En) => format!("could not seed {path}: {why}"),
            (Self::Failed(path, why), Lang::Ja) => {
                format!("{path} をコピーできませんでした: {why}")
            }
            (Self::TooLarge(path, max), Lang::En) => {
                format!("not seeding {path}: it is larger than {max} bytes")
            }
            (Self::TooLarge(path, max), Lang::Ja) => {
                format!("{path} はコピーしません: {max} バイトより大きいため")
            }
            (Self::NoClone, Lang::En) => {
                "dependencies not copied: copy-on-write is not available on this volume".to_owned()
            }
            (Self::NoClone, Lang::Ja) => {
                "依存フォルダーはコピーしていません: このボリュームではコピーオンライトを使えません"
                    .to_owned()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_keeps_its_english_and_has_a_japanese_one() {
        let notes = [
            SeedNote::Seeded("node_modules"),
            SeedNote::SeededByClone("node_modules"),
            SeedNote::Failed("node_modules", "No space left on device"),
            SeedNote::TooLarge("target", 10),
            SeedNote::NoClone,
        ];
        let english: Vec<String> = notes.iter().map(|n| n.line(Lang::En)).collect();
        assert_eq!(
            english,
            [
                "seeded node_modules",
                "seeded node_modules (copy-on-write)",
                "could not seed node_modules: No space left on device",
                "not seeding target: it is larger than 10 bytes",
                "dependencies not copied: copy-on-write is not available on this volume",
            ]
        );
        let japanese: Vec<String> = notes.iter().map(|n| n.line(Lang::Ja)).collect();
        assert_eq!(
            japanese,
            [
                "node_modules をコピーしました",
                "node_modules をコピーしました(コピーオンライト)",
                "node_modules をコピーできませんでした: No space left on device",
                "target はコピーしません: 10 バイトより大きいため",
                "依存フォルダーはコピーしていません: このボリュームではコピーオンライトを使えません",
            ]
        );
    }
}
