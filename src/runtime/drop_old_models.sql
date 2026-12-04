-- Drops the tables of models that no code reads or writes any more: questions and answers,
-- Sleep mode and delegated decisions, results, notifications, the file-to-SQLite migration
-- records, change requests, and completion evidence.
DROP TABLE IF EXISTS rap_questions;
DROP TABLE IF EXISTS delegated_decisions;
DROP TABLE IF EXISTS sleep_mode;
DROP TABLE IF EXISTS rap_results;
DROP TABLE IF EXISTS rap_notifications;
DROP TABLE IF EXISTS legacy_history;
DROP TABLE IF EXISTS legacy_id_map;
DROP TABLE IF EXISTS change_requests;
DROP TABLE IF EXISTS completion_evidence;
