use std::path::Path;

use rusqlite::{OptionalExtension, Transaction, params};

use super::capacity::PLANNING_ONLY;
use super::workspace::WorkspaceIdentity;
use super::{
    AttemptId, Claim, Provider, RuntimeError, SchedulerStore, SessionId, SessionPhase, WorkId,
};
use crate::system::{resources, store::AttemptState, store::BoardLane, store::WorkPhase};

/// Reads the top-level candidates directly from the board. A work item with an
/// outstanding reservation comes before fresh work. Rank and id stabilize ties.
const CANDIDATES: &str = "
    SELECT w.id, w.phase, w.workspace, sw.provider, c.id, w.project_id, sw.agent_id, b.task_id,
        b.request_id
    FROM work_items w JOIN scheduler_work sw ON sw.work_id = w.id
    LEFT JOIN board_runs b ON b.work_id = w.id
    LEFT JOIN execution_contracts c ON c.id = w.current_contract_id
        AND c.work_id = w.id AND c.revision_id IS w.current_revision_id
    LEFT JOIN scheduler_provider_wait gate ON gate.provider = sw.provider
    WHERE w.parent_epic_id IS NULL
        AND NOT EXISTS (
            SELECT 1 FROM scheduler_dispatches d WHERE d.work_id = w.id
                AND d.state != 'released'
        )
        AND (gate.retry_at IS NULL OR gate.retry_at <= ?1)
        AND (sw.waiting_reason IS NULL OR sw.retry_at <= ?1)
        AND (
            (w.lane = 'backlog' AND w.phase = 'requested' AND sw.planning_authorized = 1)
            OR (w.lane = 'doing' AND w.phase = 'revising' AND sw.planning_authorized = 1)
            OR (
                w.lane IN ('todo', 'doing') AND w.phase = 'ready' AND c.id IS NOT NULL
            )
        )
    ORDER BY (w.lane = 'doing') DESC, w.rank, w.id";

struct Candidate {
    work_id: WorkId,
    phase: WorkPhase,
    workspace: String,
    provider: String,
    contract_id: Option<i64>,
    project: String,
    /// The agent kept for a run without a card.
    agent_id: Option<String>,
    /// The card (or the key of an epic's run) the run was started from.
    task_id: Option<i64>,
    /// The request the run plans or revises a card for, which decides its kind of slot.
    request_id: Option<String>,
}

struct Reservation {
    work_id: WorkId,
    /// The work item only plans, which reads and never writes, so it blocks nobody.
    planning_only: bool,
    identity: WorkspaceIdentity,
}

impl SchedulerStore {
    /// Reserves one free slot and the workspace in the same write transaction
    /// that creates the attempt. The caller may only launch after this commits.
    #[cfg(test)]
    pub fn claim_next(
        &self,
        now: i64,
        available_providers: &[Provider],
    ) -> Result<Option<Claim>, RuntimeError> {
        self.claim_matching(None, now, available_providers)
    }

    /// Reserves one specific authorized work item immediately (for manual direct-run),
    /// started by a person, while enforcing slot limits, workspace exclusion, and document
    /// integrity.
    pub fn claim_work_now(
        &self,
        work_id: WorkId,
        now: i64,
        available_providers: &[Provider],
    ) -> Result<Option<Claim>, RuntimeError> {
        self.claim_matching(Some(work_id), now, available_providers)
    }

    fn claim_matching(
        &self,
        target: Option<WorkId>,
        now: i64,
        available_providers: &[Provider],
    ) -> Result<Option<Claim>, RuntimeError> {
        self.store.write(|tx| {
            let reservations = reservations(tx)?;
            let mut statement = tx.prepare(CANDIDATES)?;
            let candidates = statement.query_map([now], |row| {
                Ok(Candidate {
                    work_id: WorkId(row.get(0)?),
                    phase: row.get(1)?,
                    workspace: row.get(2)?,
                    provider: row.get(3)?,
                    contract_id: row.get(4)?,
                    project: row.get(5)?,
                    agent_id: row.get(6)?,
                    task_id: row.get(7)?,
                    request_id: row.get(8)?,
                })
            })?;

            for candidate in candidates {
                let candidate = candidate?;
                if target.is_some_and(|id| candidate.work_id != id) {
                    continue;
                }
                let provider = Provider::parse(&candidate.provider)?;
                if !available_providers.contains(&provider) {
                    continue;
                }
                // The agent is read now, not when the run was queued, so the card's agent as it
                // is when the run starts is the one that runs it and holds its slot.
                let agent = self.starting_agent(
                    &candidate.project,
                    candidate.agent_id.clone(),
                    candidate.task_id,
                );
                if self
                    .agent_limit_in(
                        tx,
                        &candidate.project,
                        agent.as_deref(),
                        candidate.request_id.as_deref(),
                    )?
                    .is_some()
                {
                    continue;
                }
                let Ok(identity) = WorkspaceIdentity::resolve(Path::new(&candidate.workspace))
                else {
                    continue;
                };
                if reservations.iter().any(|lease| {
                    lease.work_id != candidate.work_id
                        && !lease.planning_only
                        && lease.identity.overlaps(&identity)
                }) {
                    continue;
                }
                if self
                    .store
                    .verify_work_documents_in(tx, candidate.work_id)
                    .is_err()
                {
                    continue;
                }

                let claim = reserve(tx, candidate, provider, agent.as_deref(), identity)?;
                return Ok(Some(claim));
            }
            Ok(None)
        })
    }
}

fn reservations(tx: &Transaction<'_>) -> Result<Vec<Reservation>, RuntimeError> {
    let mut statement = tx.prepare(&format!(
        "SELECT r.work_id, r.path, r.fingerprint, {},
                EXISTS (SELECT 1 FROM scheduler_dispatches d
                        WHERE d.work_id = r.work_id AND d.state != 'released')
         FROM scheduler_workspaces r",
        PLANNING_ONLY.replace("{w}", "r.work_id")
    ))?;
    let rows = statement.query_map([], |row| {
        Ok((
            WorkId(row.get(0)?),
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, bool>(3)?,
            row.get::<_, bool>(4)?,
        ))
    })?;
    let mut reservations = Vec::new();
    for row in rows {
        let (work_id, path, expected, planning_only, held) = row?;
        // If a reserved directory moved or was replaced, a child may still write through its
        // old cwd, so a reservation held by a dispatch holds all new claims until reconciled.
        // A reservation no dispatch holds has no child to write through it (a run that waits
        // for input or a retry): it holds nothing, and its own run resolves its folder again
        // when it is claimed.
        let identity = match WorkspaceIdentity::resolve(Path::new(&path)) {
            Ok(identity) if identity.fingerprint() == expected => identity,
            Ok(_) if held => {
                return Err(RuntimeError::Conflict(
                    "workspace reservation identity changed",
                ));
            }
            Err(_) if held => {
                return Err(RuntimeError::Conflict(
                    "workspace reservation could not be reconciled",
                ));
            }
            Ok(_) | Err(_) => continue,
        };
        reservations.push(Reservation {
            work_id,
            planning_only,
            identity,
        });
    }
    Ok(reservations)
}

fn reserve(
    tx: &Transaction<'_>,
    candidate: Candidate,
    provider: Provider,
    agent: Option<&str>,
    identity: WorkspaceIdentity,
) -> Result<Claim, RuntimeError> {
    let work_id = candidate.work_id;
    let phase = if candidate.phase == WorkPhase::Ready {
        SessionPhase::Execution
    } else {
        SessionPhase::Planning
    };
    let contract_id = if phase == SessionPhase::Execution {
        candidate.contract_id
    } else {
        None
    };

    let (session_id, native_id) = reserve_session(tx, work_id, phase, provider, contract_id)?;
    let epoch: i64 = tx.query_row(
        "SELECT COALESCE(MAX(epoch), 0) + 1 FROM attempts WHERE session_id = ?1",
        [session_id.0],
        |row| row.get(0),
    )?;
    let (attempt_id,): (i64,) = tx.query_row(
        "INSERT INTO attempts (session_id, epoch, state, owner_token, contract_id)
         VALUES (?1, ?2, ?3, lower(hex(randomblob(32))), ?4) RETURNING id",
        params![session_id.0, epoch, AttemptState::Starting, contract_id],
        |row| Ok((row.get(0)?,)),
    )?;
    resources::slot::allocate(tx, AttemptId(attempt_id), work_id, agent)?;
    resources::reservation::allocate(tx, work_id, &candidate.workspace, &identity.fingerprint())?;
    match phase {
        SessionPhase::Execution => {
            tx.execute(
                "UPDATE work_items SET lane = ?1, phase = ?2, version = version + 1 WHERE id = ?3",
                params![BoardLane::Doing, WorkPhase::Executing, work_id.0],
            )?;
        }
        SessionPhase::Planning if candidate.phase == WorkPhase::Requested => {
            tx.execute(
                "UPDATE work_items SET phase = ?1, version = version + 1 WHERE id = ?2",
                params![WorkPhase::Planning, work_id.0],
            )?;
        }
        SessionPhase::Planning => {}
    }
    Ok(Claim {
        work_id,
        session_id,
        attempt_id: AttemptId(attempt_id),
        epoch,
        phase,
        provider,
        workspace: identity.path().to_owned(),
        contract_id,
        native_id,
    })
}

fn reserve_session(
    tx: &Transaction<'_>,
    work_id: WorkId,
    phase: SessionPhase,
    provider: Provider,
    contract_id: Option<i64>,
) -> Result<(SessionId, Option<String>), RuntimeError> {
    let reusable = tx
        .query_row(
            "SELECT s.id, s.native_id FROM sessions s JOIN attempts a ON a.session_id = s.id
             WHERE s.work_id = ?1 AND s.phase = ?2 AND s.provider = ?3
                AND a.contract_id IS ?4 AND a.state IN ('suspended', 'retry_wait')
                AND a.epoch = (SELECT MAX(epoch) FROM attempts WHERE session_id = s.id)
             ORDER BY s.id DESC LIMIT 1",
            params![work_id.0, phase, provider.as_str(), contract_id],
            |row| Ok((SessionId(row.get(0)?), row.get(1)?)),
        )
        .optional()?;
    match reusable {
        Some(session) => Ok(session),
        None => {
            let id = tx.query_row(
                "INSERT INTO sessions (work_id, phase, provider) VALUES (?1, ?2, ?3)
                 RETURNING id",
                params![work_id.0, phase, provider.as_str()],
                |row| row.get(0),
            )?;
            Ok((SessionId(id), None))
        }
    }
}
