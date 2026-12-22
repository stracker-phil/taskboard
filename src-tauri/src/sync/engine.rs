//! The one sync task: runs queued jobs one at a time, coalesces duplicates and owns the sync state.

use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use tokio::sync::mpsc;

use super::backoff::Failures;
use super::delta::delta_sync;
use super::full::full_sync;
use super::reconcile::reconcile;
use super::store::last_full_at;
use super::{Job, SyncContext, SyncEvent, SyncState};
use crate::error::{AppError, AppResult, ErrorKind};
use crate::lock::MutexExt;
use crate::time::format_utc;

pub type Emit = Arc<dyn Fn(SyncEvent) + Send + Sync>;

enum Command {
    Run(Job),
    ConnectionChanged,
}

/// The handle to the sync task; cheap to share through Tauri state.
#[derive(Clone)]
pub struct SyncEngine {
    commands: mpsc::UnboundedSender<Command>,
    state: Arc<Mutex<SyncState>>,
}

impl SyncEngine {
    /// Starts the task and syncs right away: a full sync for a cache that was never synced, a delta otherwise.
    pub fn start(ctx: SyncContext, emit: Emit) -> Self {
        let (commands, receiver) = mpsc::unbounded_channel();
        let state = Arc::new(Mutex::new(SyncState::Idle { last_ok: None }));
        tauri::async_runtime::spawn(run(ctx, emit, state.clone(), receiver));
        Self { commands, state }
    }

    /// Queues `job` unless the same job is already waiting.
    pub fn queue(&self, job: Job) {
        let _ = self.commands.send(Command::Run(job));
    }

    /// Lifts the pause after Jira refused the credentials.
    pub fn connection_changed(&self) {
        let _ = self.commands.send(Command::ConnectionChanged);
    }

    pub fn state(&self) -> SyncState {
        self.state.lock_unpoisoned().clone()
    }
}

async fn run(
    ctx: SyncContext,
    emit: Emit,
    state: Arc<Mutex<SyncState>>,
    mut receiver: mpsc::UnboundedReceiver<Command>,
) {
    // Every announced state is also what `SyncEngine::state` returns, including `running` from `run_job`.
    let announce: Emit = {
        let state = state.clone();
        Arc::new(move |event: SyncEvent| {
            if let SyncEvent::State(next) = &event {
                *state.lock_unpoisoned() = next.clone();
            }
            emit(event);
        })
    };
    let set = |next: SyncState| announce(SyncEvent::State(next));
    let mut last_ok = last_full_sync(&ctx).await.unwrap_or_else(|e| {
        log::warn!("Couldn't read the last sync: {:?}", e.kind());
        None
    });
    let mut pending: VecDeque<Job> = VecDeque::new();
    pending.push_back(if last_ok.is_none() {
        Job::Full
    } else {
        Job::Delta
    });
    set(SyncState::Idle {
        last_ok: last_ok.clone(),
    });
    let mut failures = Failures::default();
    loop {
        if pending.is_empty() {
            let Some(command) = receiver.recv().await else {
                return;
            };
            apply(command, &mut pending, &state, &last_ok, &set);
        }
        while let Ok(command) = receiver.try_recv() {
            apply(command, &mut pending, &state, &last_ok, &set);
        }
        let Some(job) = pending.pop_front() else {
            continue;
        };
        if matches!(*state.lock_unpoisoned(), SyncState::Paused { .. }) {
            log::info!("Skipped a {job:?} sync: Jira refused the credentials");
            continue;
        }
        let (job_ctx, job_announce, since) = (ctx.clone(), announce.clone(), last_ok.clone());
        let outcome = isolated(job, last_ok.clone(), async move {
            run_job(&job_ctx, job, &*job_announce, since).await
        })
        .await;
        let next = failures.follow(outcome, Utc::now());
        if let SyncState::Idle { last_ok: ok } = &next {
            last_ok = ok.clone();
        }
        set(next);
    }
}

fn apply(
    command: Command,
    pending: &mut VecDeque<Job>,
    state: &Mutex<SyncState>,
    last_ok: &Option<String>,
    set: &impl Fn(SyncState),
) {
    match command {
        Command::Run(job) if !pending.contains(&job) => pending.push_back(job),
        Command::Run(_) => {}
        Command::ConnectionChanged => {
            let paused = matches!(*state.lock_unpoisoned(), SyncState::Paused { .. });
            if paused {
                set(SyncState::Idle {
                    last_ok: last_ok.clone(),
                });
            }
        }
    }
}

/// Runs one job and returns the state after it. Without a connection or a token nothing runs.
pub async fn run_job(
    ctx: &SyncContext,
    job: Job,
    emit: &(dyn Fn(SyncEvent) + Send + Sync),
    last_ok: Option<String>,
) -> SyncState {
    let connection = ctx.settings.get().connection;
    if connection.site().is_err() || !ctx.access.has_token(&connection.email) {
        log::info!("Skipped a {job:?} sync: Jira isn't connected");
        return SyncState::Idle { last_ok };
    }
    emit(SyncEvent::State(SyncState::Running { job }));
    let result = match job {
        // A full sync ends with a reconciliation: it catches what the full sync can't see (deletions).
        Job::Full => match full_sync(ctx, emit).await {
            Ok(()) => {
                let reconciled = reconcile(ctx, emit).await;
                if reconciled.is_ok() {
                    tidy_after_full(ctx).await;
                }
                reconciled
            }
            failed => failed,
        },
        Job::Delta => delta_sync(ctx, emit).await,
        Job::Reconcile => reconcile(ctx, emit).await,
    };
    let now = format_utc(Utc::now());
    match result {
        Ok(()) => SyncState::Idle { last_ok: Some(now) },
        Err(AppError::Auth(message)) => {
            log::warn!("Sync paused: {:?}", ErrorKind::Auth);
            SyncState::Paused { message }
        }
        // The engine's `Failures` fills in the streak's `since` and the next try.
        Err(AppError::Offline(_)) => {
            log::info!("Sync skipped: {:?}", ErrorKind::Offline);
            SyncState::Offline {
                since: now.clone(),
                retry_at: now,
                last_ok,
            }
        }
        Err(e) => {
            log::error!("Sync failed: {:?}", e.kind());
            SyncState::Error {
                kind: e.kind(),
                message: e.to_string(),
                since: now.clone(),
                retry_at: now,
                last_ok,
            }
        }
    }
}

/// Runs a job in its own task, so a panic ends that sync, not the engine.
async fn isolated(
    job: Job,
    last_ok: Option<String>,
    run: impl Future<Output = SyncState> + Send + 'static,
) -> SyncState {
    match tokio::spawn(run).await {
        Ok(state) => state,
        Err(e) => {
            log::error!("A {job:?} sync stopped (panic: {})", e.is_panic());
            let now = format_utc(Utc::now());
            SyncState::Error {
                kind: ErrorKind::Internal,
                message: "The sync stopped on an internal error".into(),
                since: now.clone(),
                retry_at: now,
                last_ok,
            }
        }
    }
}

/// A full sync replaced much of the cache; stale planner statistics don't fail the sync.
async fn tidy_after_full(ctx: &SyncContext) {
    if let Err(e) = ctx.db.optimize().await {
        log::warn!(
            "The planner statistics weren't refreshed after the full sync: {:?}",
            e.kind()
        );
    }
}

async fn last_full_sync(ctx: &SyncContext) -> AppResult<Option<String>> {
    ctx.db.read(last_full_at).await
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAST_OK: &str = "2026-10-27T09:00:00.000Z";

    async fn panics() -> SyncState {
        panic!("a demo job panics");
    }

    #[tokio::test]
    async fn a_job_that_panics_ends_in_an_internal_error_that_keeps_the_last_success() {
        let state = isolated(Job::Delta, Some(LAST_OK.into()), panics()).await;

        match state {
            SyncState::Error {
                kind,
                since,
                retry_at,
                last_ok,
                ..
            } => {
                assert_eq!(kind, ErrorKind::Internal);
                assert_eq!(last_ok.as_deref(), Some(LAST_OK));
                assert_eq!(since, retry_at);
                assert!(since.ends_with('Z'), "{since}");
            }
            other => panic!("expected an error, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_job_that_panics_without_a_last_success_has_none_either() {
        let state = isolated(Job::Full, None, panics()).await;

        assert!(
            matches!(
                state,
                SyncState::Error {
                    kind: ErrorKind::Internal,
                    last_ok: None,
                    ..
                }
            ),
            "{state:?}"
        );
    }

    #[tokio::test]
    async fn the_state_of_a_job_that_finishes_is_passed_through() {
        let finished = SyncState::Idle {
            last_ok: Some("2026-10-28T10:00:00.000Z".into()),
        };
        let expected = finished.clone();

        let state = isolated(
            Job::Reconcile,
            Some(LAST_OK.into()),
            async move { finished },
        )
        .await;

        assert_eq!(state, expected);
    }
}
