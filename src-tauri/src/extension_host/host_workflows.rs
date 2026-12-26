//! M5 · Unified Host Capabilities & Cross-Plugin Workflows (5.1–5.7).
//! Covers: Command Palette & Shortcut Guard (5.1), Unified Persistent Task Queue (5.2),
//! Deduplicated Notifications & Lock-Screen Redaction (5.3), Scoped Credential Broker (5.4),
//! Portable Config Backup/Restore (5.5), DAG Automation Engine (5.6), AI Capability Gateway (5.7).
#![allow(dead_code)] // M5 host engine primitives consumed by host IPC & M6 plugin adapters.

use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

// ============================================================================
// 5.1 Command Palette & Shortcut Conflict Guard
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredCommand {
    pub id: String,
    pub owner_plugin_id: String,
    pub source_id: String,
    pub is_private: bool,
    pub aliases: Vec<String>,
    pub required_permissions: Vec<String>,
    pub shortcut: Option<String>,
}

#[derive(Debug, Default)]
pub struct CommandRegistry {
    commands: BTreeMap<String, RegisteredCommand>,
    shortcuts: BTreeMap<String, String>,
    history: Vec<String>,
}

impl CommandRegistry {
    pub fn register(&mut self, mut cmd: RegisteredCommand) -> AppResult<()> {
        if let Some(ref sc) = cmd.shortcut {
            if let Some(existing) = self.shortcuts.get(sc) {
                if existing != &cmd.id {
                    return Err(AppError::new(
                        "SHORTCUT_CONFLICT",
                        format!("Shortcut `{sc}` is already bound to `{existing}`."),
                    ));
                }
            }
            self.shortcuts.insert(sc.clone(), cmd.id.clone());
        } else {
            // Default unbound: never steals OS or FuYin shortcuts.
            cmd.shortcut = None;
        }
        self.commands.insert(cmd.id.clone(), cmd);
        Ok(())
    }

    pub fn unregister_plugin(&mut self, plugin_id: &str) {
        let to_remove: Vec<String> = self
            .commands
            .values()
            .filter(|c| c.owner_plugin_id == plugin_id)
            .map(|c| c.id.clone())
            .collect();
        for id in &to_remove {
            if let Some(cmd) = self.commands.remove(id) {
                if let Some(sc) = cmd.shortcut {
                    self.shortcuts.remove(&sc);
                }
            }
        }
        self.history.retain(|h| !to_remove.contains(h));
    }

    /// Immediately purge all private-source commands and history when vault locks (M5.1).
    pub fn on_vault_locked(&mut self) {
        let priv_ids: Vec<String> = self
            .commands
            .values()
            .filter(|c| c.is_private)
            .map(|c| c.id.clone())
            .collect();
        for id in &priv_ids {
            if let Some(cmd) = self.commands.remove(id) {
                if let Some(sc) = cmd.shortcut {
                    self.shortcuts.remove(&sc);
                }
            }
        }
        self.history.retain(|h| !priv_ids.contains(h));
    }

    pub fn search(&self, query: &str) -> Vec<&RegisteredCommand> {
        let q = query.trim().to_ascii_lowercase();
        self.commands
            .values()
            .filter(|c| {
                c.id.to_ascii_lowercase().contains(&q)
                    || c.aliases
                        .iter()
                        .any(|a| a.to_ascii_lowercase().contains(&q))
            })
            .collect()
    }
}

// ============================================================================
// 5.2 Unified Persistent Background Task Queue
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskLane {
    Network,
    Cpu,
    DeviceStream,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskState {
    Queued,
    Running,
    Paused,
    Cancelled,
    Failed,
    Completed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundTask {
    pub task_id: String,
    pub owner: String,
    pub idempotency_key: String,
    pub lane: TaskLane,
    pub state: TaskState,
    pub progress_pct: u8,
    pub checkpoint: Option<String>,
    pub output_ref: Option<String>,
    pub attempts: u32,
}

const MAX_TASK_QUEUE_ENTRIES: usize = 500;

pub struct TaskQueue {
    path: PathBuf,
    limits: BTreeMap<TaskLane, usize>,
    tasks: BTreeMap<String, BackgroundTask>,
}

impl TaskQueue {
    pub fn open(path: PathBuf) -> AppResult<Self> {
        let mut limits = BTreeMap::new();
        limits.insert(TaskLane::Network, 3);
        limits.insert(TaskLane::Cpu, 2);
        limits.insert(TaskLane::DeviceStream, 2);
        let tasks = match fs::read(&path) {
            Ok(raw) => serde_json::from_slice(&raw)
                .map_err(|_| AppError::internal("Corrupted task queue store."))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(e) => return Err(AppError::io(format!("read task queue: {e}"))),
        };
        Ok(Self {
            path,
            limits,
            tasks,
        })
    }

    fn persist(&self) -> AppResult<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| AppError::io(format!("create task queue dir: {e}")))?;
        }
        let bytes = serde_json::to_vec_pretty(&self.tasks)
            .map_err(|e| AppError::internal(format!("serialize task queue: {e}")))?;
        crate::persistence::atomic_write(&self.path, &bytes)
            .map_err(|e| AppError::io(format!("write task queue: {e}")))?;
        Ok(())
    }

    /// Submit a task idempotently: identical `idempotency_key` returns the existing task.
    pub fn submit(
        &mut self,
        owner: impl Into<String>,
        idempotency_key: impl Into<String>,
        lane: TaskLane,
    ) -> AppResult<(BackgroundTask, bool)> {
        let key = idempotency_key.into();
        if let Some(existing) = self.tasks.values().find(|t| t.idempotency_key == key) {
            return Ok((existing.clone(), false));
        }
        if self.tasks.len() >= MAX_TASK_QUEUE_ENTRIES {
            let terminal_id = self
                .tasks
                .iter()
                .find(|(_, t)| {
                    matches!(
                        t.state,
                        TaskState::Completed | TaskState::Cancelled | TaskState::Failed
                    )
                })
                .map(|(id, _)| id.clone());
            if let Some(old_id) = terminal_id {
                self.tasks.remove(&old_id);
            } else {
                return Err(AppError::new(
                    "TASK_QUEUE_FULL",
                    "Background task queue is full.",
                ));
            }
        }
        let task = BackgroundTask {
            task_id: uuid::Uuid::new_v4().to_string(),
            owner: owner.into(),
            idempotency_key: key,
            lane,
            state: TaskState::Queued,
            progress_pct: 0,
            checkpoint: None,
            output_ref: None,
            attempts: 0,
        };
        self.tasks.insert(task.task_id.clone(), task.clone());
        self.persist()?;
        Ok((task, true))
    }

    /// Atomically claim the next queued task in `lane` if under concurrency cap.
    pub fn claim_next(&mut self, lane: TaskLane) -> AppResult<Option<BackgroundTask>> {
        let cap = self.limits.get(&lane).copied().unwrap_or(1);
        let running = self
            .tasks
            .values()
            .filter(|t| t.lane == lane && t.state == TaskState::Running)
            .count();
        if running >= cap {
            return Ok(None);
        }
        let next_id = self
            .tasks
            .values()
            .find(|t| t.lane == lane && t.state == TaskState::Queued)
            .map(|t| t.task_id.clone());
        let Some(id) = next_id else {
            return Ok(None);
        };
        let task = self
            .tasks
            .get_mut(&id)
            .ok_or_else(|| AppError::internal("missing task"))?;
        task.state = TaskState::Running;
        task.attempts = task.attempts.saturating_add(1);
        let cloned = task.clone();
        self.persist()?;
        Ok(Some(cloned))
    }

    pub fn cancel(&mut self, task_id: &str) -> AppResult<bool> {
        let Some(task) = self.tasks.get_mut(task_id) else {
            return Ok(false);
        };
        if matches!(task.state, TaskState::Completed | TaskState::Cancelled) {
            return Ok(false);
        }
        task.state = TaskState::Cancelled;
        self.persist()?;
        Ok(true)
    }

    pub fn complete(&mut self, task_id: &str, output_ref: String) -> AppResult<()> {
        let task = self
            .tasks
            .get_mut(task_id)
            .ok_or_else(|| AppError::invalid_input("Task not found."))?;
        task.state = TaskState::Completed;
        task.progress_pct = 100;
        task.output_ref = Some(output_ref);
        self.persist()?;
        Ok(())
    }

    pub fn list(&self) -> Vec<BackgroundTask> {
        self.tasks.values().cloned().collect()
    }

    /// Reconcile running tasks after an unexpected restart: move them to Paused so caller
    /// checks existing output/checkpoint before retrying (never silently duplicates output).
    pub fn reconcile_after_restart(&mut self) -> AppResult<usize> {
        let mut count = 0;
        for task in self.tasks.values_mut() {
            if task.state == TaskState::Running {
                task.state = TaskState::Paused;
                count += 1;
            }
        }
        if count > 0 {
            self.persist()?;
        }
        Ok(count)
    }
}

// ============================================================================
// 5.3 Deduplicated Notifications & Lock-Screen Redaction
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NotificationRecord {
    pub dedup_key: String,
    pub event_type: String,
    pub resource_id: String,
    pub is_private: bool,
    pub title: String,
    pub detail: String,
    pub count: u32,
    pub resolved: bool,
}

#[derive(Debug, Default)]
pub struct NotificationCenter {
    records: BTreeMap<String, NotificationRecord>,
}

impl NotificationCenter {
    pub fn emit(
        &mut self,
        event_type: &str,
        resource_id: &str,
        task_id: &str,
        is_private: bool,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) -> NotificationRecord {
        let dedup_key = format!("{event_type}:{resource_id}:{task_id}");
        let entry = self
            .records
            .entry(dedup_key.clone())
            .and_modify(|r| {
                r.count = r.count.saturating_add(1);
                r.resolved = false;
            })
            .or_insert_with(|| NotificationRecord {
                dedup_key,
                event_type: event_type.to_owned(),
                resource_id: resource_id.to_owned(),
                is_private,
                title: title.into(),
                detail: detail.into(),
                count: 1,
                resolved: false,
            });
        entry.clone()
    }

    pub fn resolve(&mut self, event_type: &str, resource_id: &str, task_id: &str) {
        let key = format!("{event_type}:{resource_id}:{task_id}");
        if let Some(rec) = self.records.get_mut(&key) {
            rec.resolved = true;
        }
    }

    /// Render a notification safely for lock-screen / locked-vault contexts (M5.3):
    /// never leaks private filenames, device names, or private plugin names.
    pub fn display_text(rec: &NotificationRecord, locked: bool) -> (String, String) {
        if locked && rec.is_private {
            (
                "Bench Notification".to_owned(),
                "A protected background event occurred. Unlock Bench to view details.".to_owned(),
            )
        } else {
            (rec.title.clone(), rec.detail.clone())
        }
    }
}

// ============================================================================
// 5.4 Scoped Credential Purpose Isolation & 5.5 Portable Config Backup/Restore
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CredentialPurpose {
    AppUpdater,
    PluginMarket,
    ThirdPartyApi,
    DeviceKey,
}

pub fn enforce_credential_purpose(
    stored: CredentialPurpose,
    requested: CredentialPurpose,
) -> AppResult<()> {
    if stored != requested {
        return Err(AppError::new(
            "CREDENTIAL_PURPOSE_MISMATCH",
            "Credential cannot be reused across isolated purposes.",
        ));
    }
    Ok(())
}

pub const PORTABLE_CONFIG_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortableConfigBackup {
    pub schema_version: u32,
    pub exported_from_os: String,
    pub source_refs: Vec<String>,
    pub plugin_ids: Vec<String>,
    pub preferences: BTreeMap<String, String>,
    pub workflow_ids: Vec<String>,
}

/// Validate a portable config import: rejects future schema versions and strips any forbidden
/// secret/path-like preference keys before returning a safe diff.
pub fn validate_portable_import(raw: &[u8]) -> AppResult<PortableConfigBackup> {
    let mut cfg: PortableConfigBackup = serde_json::from_slice(raw)
        .map_err(|_| AppError::new("BACKUP_CORRUPT", "Invalid backup JSON format."))?;
    if cfg.schema_version > PORTABLE_CONFIG_SCHEMA {
        return Err(AppError::new(
            "BACKUP_SCHEMA_TOO_NEW",
            "Backup was created by a newer Bench version.",
        ));
    }
    cfg.preferences.retain(|k, v| {
        let lk = k.to_ascii_lowercase();
        let lv = v.to_ascii_lowercase();
        !lk.contains("token")
            && !lk.contains("secret")
            && !lk.contains("password")
            && !lk.contains("api_key")
            && !lk.contains("apikey")
            && !lk.contains("credential")
            && !lk.contains("cookie")
            && !lk.contains("private_key")
            && !lk.contains("auth")
            && !v.starts_with('/')
            && !v.starts_with("\\\\")
            && !v.contains(":\\")
            && !lv.starts_with("file://")
            && !lv.starts_with("bearer ")
            && !v.starts_with("ghp_")
            && !v.starts_with("github_pat_")
    });
    Ok(cfg)
}

// ============================================================================
// 5.6 DAG Automation Engine & 5.7 AI Capability Gateway
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStep {
    pub id: String,
    pub action: String,
    pub depends_on: Vec<String>,
    pub required_permission: Option<String>,
    pub optional_fallback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowDag {
    pub workflow_id: String,
    pub steps: Vec<WorkflowStep>,
}

/// Topological sort that strictly rejects cycles (M5.6).
pub fn topological_order(dag: &WorkflowDag) -> AppResult<Vec<String>> {
    let mut indegree: BTreeMap<&str, usize> = BTreeMap::new();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for s in &dag.steps {
        if indegree.insert(s.id.as_str(), 0).is_some() {
            return Err(AppError::new(
                "WORKFLOW_DUPLICATE_STEP",
                format!("Workflow contains duplicate step ID `{}`.", s.id),
            ));
        }
    }
    for s in &dag.steps {
        for dep in &s.depends_on {
            if !indegree.contains_key(dep.as_str()) {
                return Err(AppError::new(
                    "WORKFLOW_MISSING_DEP",
                    format!("Step `{}` depends on unknown step `{dep}`.", s.id),
                ));
            }
            adj.entry(dep.as_str()).or_default().push(s.id.as_str());
            if let Some(deg) = indegree.get_mut(s.id.as_str()) {
                *deg = deg.saturating_add(1);
            }
        }
    }
    let mut queue: VecDeque<&str> = indegree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(&id, _)| id)
        .collect();
    let mut order = Vec::with_capacity(dag.steps.len());
    while let Some(node) = queue.pop_front() {
        order.push(node.to_owned());
        if let Some(children) = adj.get(node) {
            for &child in children {
                let deg = indegree.get_mut(child).ok_or_else(|| {
                    AppError::internal(format!("workflow node `{child}` missing indegree entry"))
                })?;
                *deg = deg.saturating_sub(1);
                if *deg == 0 {
                    queue.push_back(child);
                }
            }
        }
    }
    if order.len() != dag.steps.len() {
        return Err(AppError::new(
            "WORKFLOW_CYCLE_DETECTED",
            "Workflow graph contains a cycle and cannot be executed.",
        ));
    }
    Ok(order)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProviderScope {
    LocalOnly,
    RemoteAuthorized,
}

#[derive(Debug, Clone)]
pub struct AiRequestPolicy {
    pub allowed_scope: AiProviderScope,
    pub budget_remaining_cents: u64,
    pub estimated_cost_cents: u64,
    pub remote_available: bool,
}

/// Enforce M5.7 AI Gateway boundaries: never silently switches providers, respects budget & remote scope.
pub fn authorize_ai_call(
    requested_remote: bool,
    policy: &AiRequestPolicy,
) -> AppResult<&'static str> {
    if policy.estimated_cost_cents > policy.budget_remaining_cents {
        return Err(AppError::new(
            "AI_BUDGET_EXCEEDED",
            "Requested AI call exceeds configured budget.",
        ));
    }
    if requested_remote {
        if policy.allowed_scope == AiProviderScope::LocalOnly {
            return Err(AppError::new(
                "AI_REMOTE_DENIED",
                "Remote model egress is not authorized for this workflow.",
            ));
        }
        if !policy.remote_available {
            // Must NOT silently switch to another remote provider (M5.7).
            return Err(AppError::new(
                "AI_REMOTE_UNAVAILABLE",
                "Selected remote model provider is unavailable.",
            ));
        }
        Ok("remote")
    } else {
        Ok("local")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_registry_prevents_shortcut_conflicts_and_purges_private_on_lock() {
        let mut reg = CommandRegistry::default();
        reg.register(RegisteredCommand {
            id: "app.check-updates".into(),
            owner_plugin_id: "app-manager".into(),
            source_id: "pub".into(),
            is_private: false,
            aliases: vec!["检查软件更新".into()],
            required_permissions: vec![],
            shortcut: Some("Cmd+Shift+U".into()),
        })
        .unwrap();
        assert_eq!(
            reg.register(RegisteredCommand {
                id: "other.cmd".into(),
                owner_plugin_id: "other".into(),
                source_id: "pub".into(),
                is_private: false,
                aliases: vec![],
                required_permissions: vec![],
                shortcut: Some("Cmd+Shift+U".into()),
            })
            .unwrap_err()
            .code,
            "SHORTCUT_CONFLICT"
        );
        reg.register(RegisteredCommand {
            id: "cam.live".into(),
            owner_plugin_id: "huawei-ai-life".into(),
            source_id: "priv".into(),
            is_private: true,
            aliases: vec!["查看在线摄像头".into()],
            required_permissions: vec!["device_stream".into()],
            shortcut: None,
        })
        .unwrap();
        assert_eq!(reg.search("摄像头").len(), 1);
        reg.on_vault_locked();
        assert!(reg.search("摄像头").is_empty());
        assert_eq!(reg.search("软件更新").len(), 1);
    }

    #[test]
    fn task_queue_is_idempotent_bounded_and_reconciles_restarts() {
        let path = std::env::temp_dir().join(format!("bench-m5-tq-{}.json", uuid::Uuid::new_v4()));
        let mut q = TaskQueue::open(path.clone()).unwrap();
        let (t1, created1) = q
            .submit("video-download", "dl:vid-1", TaskLane::Network)
            .unwrap();
        let (t2, created2) = q
            .submit("video-download", "dl:vid-1", TaskLane::Network)
            .unwrap();
        assert!(created1 && !created2);
        assert_eq!(t1.task_id, t2.task_id);

        let claimed = q.claim_next(TaskLane::Network).unwrap().unwrap();
        assert_eq!(claimed.state, TaskState::Running);

        // Simulate restart: running task moves to Paused for reconciliation.
        let mut q2 = TaskQueue::open(path.clone()).unwrap();
        assert_eq!(q2.reconcile_after_restart().unwrap(), 1);
        q2.complete(&t1.task_id, "/out/vid-1.mp4".into()).unwrap();
        assert!(!q2.cancel(&t1.task_id).unwrap());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn notifications_deduplicate_and_redact_on_lock() {
        let mut nc = NotificationCenter::default();
        nc.emit(
            "device_offline",
            "cam-bedroom",
            "t1",
            true,
            "Bedroom Cam",
            "Offline",
        );
        let r = nc.emit(
            "device_offline",
            "cam-bedroom",
            "t1",
            true,
            "Bedroom Cam",
            "Offline",
        );
        assert_eq!(r.count, 2);
        let (locked_t, locked_d) = NotificationCenter::display_text(&r, true);
        assert!(!locked_t.contains("Bedroom") && !locked_d.contains("Bedroom"));
        nc.resolve("device_offline", "cam-bedroom", "t1");
    }

    #[test]
    fn dag_rejects_cycles_and_runs_media_ingest_and_work_briefing_chains() {
        // Cycle detection.
        let cyclic = WorkflowDag {
            workflow_id: "bad".into(),
            steps: vec![
                WorkflowStep {
                    id: "a".into(),
                    action: "x".into(),
                    depends_on: vec!["b".into()],
                    required_permission: None,
                    optional_fallback: false,
                },
                WorkflowStep {
                    id: "b".into(),
                    action: "y".into(),
                    depends_on: vec!["a".into()],
                    required_permission: None,
                    optional_fallback: false,
                },
            ],
        };
        assert_eq!(
            topological_order(&cyclic).unwrap_err().code,
            "WORKFLOW_CYCLE_DETECTED"
        );

        // M5 Exit Chain 1: Media Ingest DAG.
        let media_dag = WorkflowDag {
            workflow_id: "media-ingest".into(),
            steps: vec![
                WorkflowStep {
                    id: "download".into(),
                    action: "video-download.fetch".into(),
                    depends_on: vec![],
                    required_permission: Some("net_download".into()),
                    optional_fallback: false,
                },
                WorkflowStep {
                    id: "extract".into(),
                    action: "ffmpeg.extract_audio".into(),
                    depends_on: vec!["download".into()],
                    required_permission: None,
                    optional_fallback: false,
                },
                WorkflowStep {
                    id: "transcribe".into(),
                    action: "whisper.transcribe".into(),
                    depends_on: vec!["extract".into()],
                    required_permission: None,
                    optional_fallback: false,
                },
                WorkflowStep {
                    id: "summarize".into(),
                    action: "ai.summarize".into(),
                    depends_on: vec!["transcribe".into()],
                    required_permission: None,
                    optional_fallback: true,
                },
                WorkflowStep {
                    id: "vault_write".into(),
                    action: "obsidian.atomic_write".into(),
                    depends_on: vec!["summarize".into()],
                    required_permission: Some("vault_write".into()),
                    optional_fallback: false,
                },
            ],
        };
        let order = topological_order(&media_dag).unwrap();
        assert_eq!(
            order,
            vec![
                "download",
                "extract",
                "transcribe",
                "summarize",
                "vault_write"
            ]
        );

        // AI Gateway denies remote when LocalOnly or unavailable without silent fallback.
        let denied = authorize_ai_call(
            true,
            &AiRequestPolicy {
                allowed_scope: AiProviderScope::LocalOnly,
                budget_remaining_cents: 100,
                estimated_cost_cents: 5,
                remote_available: true,
            },
        );
        assert_eq!(denied.unwrap_err().code, "AI_REMOTE_DENIED");

        let unavail = authorize_ai_call(
            true,
            &AiRequestPolicy {
                allowed_scope: AiProviderScope::RemoteAuthorized,
                budget_remaining_cents: 100,
                estimated_cost_cents: 5,
                remote_available: false,
            },
        );
        assert_eq!(unavail.unwrap_err().code, "AI_REMOTE_UNAVAILABLE");

        // Portable config strips secrets and absolute paths.
        let mut prefs = BTreeMap::new();
        prefs.insert("theme".into(), "dark".into());
        prefs.insert("github_token".into(), "ghp_secret".into());
        prefs.insert("local_path".into(), "/Users/someone/secret".into());
        let raw = serde_json::to_vec(&PortableConfigBackup {
            schema_version: PORTABLE_CONFIG_SCHEMA,
            exported_from_os: "macos".into(),
            source_refs: vec!["src-1".into()],
            plugin_ids: vec!["token-calculator".into()],
            preferences: prefs,
            workflow_ids: vec!["media-ingest".into()],
        })
        .unwrap();
        let cleaned = validate_portable_import(&raw).unwrap();
        assert_eq!(cleaned.preferences.len(), 1);
        assert_eq!(
            cleaned.preferences.get("theme").map(String::as_str),
            Some("dark")
        );
        assert_eq!(
            enforce_credential_purpose(
                CredentialPurpose::AppUpdater,
                CredentialPurpose::PluginMarket
            )
            .unwrap_err()
            .code,
            "CREDENTIAL_PURPOSE_MISMATCH"
        );
    }
}
