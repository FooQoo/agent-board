//! The inventory reminder: about every 30 minutes the hook asks the agent to take stock of the
//! project's tasks in progress. Hooks run on agent events, not on a clock, so the hook asks only
//! when it runs after a tool and the interval has passed. The time of the last inventory is one
//! row of `app_hook_sessions` per project, shared by every session, so two chats that work at
//! the same time are not both asked. The reminder never blocks: it is extra context only.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::domain::ProjectId;
use crate::foundation::database::{documents, hook_sessions};

/// Seconds between two reminders for one project.
pub(crate) const EVERY_SECONDS: i64 = 30 * 60;

fn key(project: &ProjectId) -> String {
    format!("inventory:{}", project.as_str())
}

fn database(data_dir: &Path) -> Option<PathBuf> {
    Some(documents::database_in(data_dir)).filter(|path| path.is_file())
}

fn unix_seconds(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Whether the project is due for an inventory at `now`. A `true` also restarts the interval,
/// so only one caller gets it. The first time a project is seen only starts the clock. Any
/// failure to read or write the row means "not due".
pub(crate) fn claim(data_dir: &Path, project: &ProjectId, now: SystemTime) -> bool {
    database(data_dir).is_some_and(|db| {
        hook_sessions::claim_interval(&db, &key(project), unix_seconds(now), EVERY_SECONDS)
            .unwrap_or(false)
    })
}

/// Restarts the interval after an inventory was taken with `agboard inventory`.
pub(crate) fn taken(data_dir: &Path, project: &ProjectId, now: SystemTime) {
    if let Some(db) = database(data_dir) {
        let _ = hook_sessions::write(&db, &key(project), "{}", unix_seconds(now));
    }
}

/// The reminder text for project `name` with the tasks in progress `doing` (ID and title).
pub(crate) fn reminder(name: &str, doing: &[(i64, String)]) -> String {
    let project = serde_json::to_string(name).unwrap_or_else(|_| format!("\"{name}\""));
    let tasks = doing
        .iter()
        .map(|(id, title)| format!("- #{id} {title}"))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "AGBOARD_INVENTORY\n\
         At least 30 minutes have passed since the last inventory of the project {project}. \
         Do not stop or change your current work for this. At your next natural pause, take stock \
         of every task in progress and update the board in one call:\n\
         {tasks}\n\
         Read them with `agboard --project {project} ls --json`, then send the updates as JSON on \
         standard input to `agboard --project {project} inventory --file -` \
         (for example {{\"items\":[{{\"id\":12,\"lane\":\"done\",\"history\":\"Merged.\"}}]}}). \
         Include a task with only a history note when nothing else changed."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn data_area() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        crate::foundation::database::open(&documents::database_in(dir.path())).unwrap();
        dir
    }

    fn project() -> ProjectId {
        "0123456789abcdef0123456789abcdef".parse().unwrap()
    }

    #[test]
    fn the_first_sighting_starts_the_clock_and_the_reminder_comes_once_per_interval() {
        let dir = data_area();
        let start = SystemTime::now();
        assert!(!claim(dir.path(), &project(), start));
        assert!(!claim(
            dir.path(),
            &project(),
            start + Duration::from_secs(60)
        ));
        let later = start + Duration::from_secs(EVERY_SECONDS as u64);
        assert!(claim(dir.path(), &project(), later));
        assert!(!claim(dir.path(), &project(), later));
        assert!(claim(
            dir.path(),
            &project(),
            later + Duration::from_secs(EVERY_SECONDS as u64)
        ));
    }

    #[test]
    fn an_inventory_taken_restarts_the_interval() {
        let dir = data_area();
        let start = SystemTime::now();
        assert!(!claim(dir.path(), &project(), start));
        let later = start + Duration::from_secs(EVERY_SECONDS as u64);
        taken(dir.path(), &project(), later);
        assert!(!claim(
            dir.path(),
            &project(),
            later + Duration::from_secs(60)
        ));
    }

    #[test]
    fn concurrent_sessions_get_one_reminder() {
        let dir = data_area();
        let start = SystemTime::now();
        assert!(!claim(dir.path(), &project(), start));
        let later = start + Duration::from_secs(EVERY_SECONDS as u64);
        let path = dir.path().to_path_buf();
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || claim(&path, &project(), later))
            })
            .collect();
        let claimed = handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .filter(|got| *got)
            .count();
        assert_eq!(claimed, 1);
    }

    #[test]
    fn a_data_area_without_a_database_is_never_due() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!claim(dir.path(), &project(), SystemTime::now()));
    }

    #[test]
    fn the_reminder_names_the_project_and_its_tasks() {
        let text = reminder("demo", &[(3, "Write docs".into())]);
        assert!(text.starts_with("AGBOARD_INVENTORY\n"));
        assert!(text.contains("- #3 Write docs"));
        assert!(text.contains("agboard --project \"demo\" inventory --file -"));
    }
}
