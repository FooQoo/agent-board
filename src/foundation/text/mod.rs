//! Text helpers: Markdown blocks, plain titles, and result titles. They know nothing of tasks.

pub mod markdown_blocks;
mod plain_title;
mod result_title;

pub use plain_title::{first_line_plain, strip_inline_markdown};
pub use result_title::{MAX_RESULT_TITLE_CHARS, derive_result_title};
