use crate::audit::{AuditEntry, AuditLog};
use crate::command::{component_type_name, Command, TerrainGridTile};
use crate::diff::{compute_diff, Diff};
use crate::error::{BusError, BusResult};
use base64::Engine;
use ir::terrain::*;
use ir::types::*;
use ir::validate::{has_errors, validate_project, IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Actor {
    /// `user`, `agent` or `system`.
    pub kind: String,
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub token_cost: Option<u64>,
}

impl Actor {
    pub fn user() -> Self {
        Self {
            kind: "user".into(),
            tool: None,
            token_cost: None,
        }
    }
    pub fn agent(tool: impl Into<String>, token_cost: u64) -> Self {
        Self {
            kind: "agent".into(),
            tool: Some(tool.into()),
            token_cost: Some(token_cost),
        }
    }
    pub fn system() -> Self {
        Self {
            kind: "system".into(),
            tool: None,
            token_cost: None,
        }
    }
}

impl Default for Actor {
    fn default() -> Self {
        Self::user()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Confirmation {
    pub required: bool,
    pub message_fa: Option<String>,
    pub message_en: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TransactionPreview {
    pub diff: Diff,
    pub confirmation: Confirmation,
    pub warnings: Vec<ValidationIssue>,
    pub before_hash: String,
    pub after_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitOutcome {
    pub diff: Diff,
    pub audit: AuditEntry,
    pub hash: String,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub project: Project,
}

pub type ChangeOutcome = CommitOutcome;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CancelOutcome {
    pub cancelled: bool,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistorySummary {
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub undo_label_fa: Option<String>,
    pub undo_label_en: Option<String>,
    pub redo_label_fa: Option<String>,
    pub redo_label_en: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub before: Project,
    pub after: Project,
    pub commands: Vec<Command>,
    pub actor: Actor,
    pub label_fa: String,
    pub label_en: String,
    pub coalesce_key: Option<String>,
    pub transaction_id: String,
}

pub struct Transaction {
    base: Project,
    staged: Project,
    commands: Vec<Command>,
    inverses: Vec<Vec<Command>>,
    actor: Actor,
    warnings: Vec<ValidationIssue>,
    coalesce_key: Option<String>,
    transaction_id: String,
    parent_transaction_id: Option<String>,
}

impl Transaction {
    pub fn actor(&self) -> &Actor {
        &self.actor
    }

    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Inverse commands computed from pre-state at apply time (one group per
    /// staged command). The session Undo uses exact snapshots; these inverses
    /// are available for replay/journal/agent tooling and are contract-tested.
    pub fn inverses(&self) -> &[Vec<Command>] {
        &self.inverses
    }

    pub fn staged_project(&self) -> &Project {
        &self.staged
    }

    pub fn transaction_id(&self) -> &str {
        &self.transaction_id
    }

    pub fn set_coalesce_key(&mut self, key: Option<String>) {
        self.coalesce_key = key;
    }

    pub fn requires_confirmation(&self) -> bool {
        self.commands
            .iter()
            .any(|c| c.is_confirmation_worthy(&self.base))
    }

    pub fn confirmation(&self) -> Confirmation {
        if !self.requires_confirmation() {
            return Confirmation {
                required: false,
                message_fa: None,
                message_en: None,
            };
        }
        let (fa, en) = self
            .commands
            .iter()
            .find_map(|c| c.confirmation_text())
            .unwrap_or_else(|| {
                (
                    "این تغییر بزرگه؛ اول تأییدش کن.".into(),
                    "This is a broad change; confirm it first.".into(),
                )
            });
        Confirmation {
            required: true,
            message_fa: Some(fa),
            message_en: Some(en),
        }
    }

    /// Stage one command. On error the transaction stays at its previous
    /// staged state (atomic at command granularity).
    pub fn stage(&mut self, cmd: Command) -> BusResult<Diff> {
        if cmd.is_internal() {
            return Err(BusError::new(
                "INTERNAL_COMMAND",
                "این فرمان داخلیه و از بیرون پذیرفته نمی‌شه.",
                "This internal command is not accepted from outside the bus.",
                "از خود برنامه یا کنش‌های معمولی استفاده کن.",
                "Use a regular editor or agent action.",
            ));
        }
        let before = self.staged.clone();
        let inverse = match apply_command(&mut self.staged, &cmd) {
            Ok(inverse) => inverse,
            Err(err) => {
                self.staged = before;
                return Err(err);
            }
        };
        let issues = validate_project(&self.staged);
        if has_errors(&issues) {
            self.staged = before;
            return Err(validation_error(issues));
        }
        self.warnings = issues
            .into_iter()
            .filter(|i| i.severity == IssueSeverity::Warning)
            .collect();
        let diff = compute_diff(&before, &self.staged, self.warnings.clone());
        self.commands.push(cmd);
        self.inverses.push(inverse);
        Ok(diff)
    }

    /// Stage a batch atomically; validates once and returns a diff for the
    /// whole batch. On any error the transaction is unchanged.
    pub fn stage_batch<I: IntoIterator<Item = Command>>(&mut self, cmds: I) -> BusResult<Diff> {
        let before = self.staged.clone();
        let before_len = self.commands.len();
        let mut first_err: Option<BusError> = None;
        for cmd in cmds {
            if cmd.is_internal() {
                first_err = Some(BusError::new(
                    "INTERNAL_COMMAND",
                    "این فرمان داخلیه و از بیرون پذیرفته نمی‌شه.",
                    "This internal command is not accepted from outside the bus.",
                    "از خود برنامه یا کنش‌های معمولی استفاده کن.",
                    "Use a regular editor or agent action.",
                ));
                break;
            }
            match apply_command(&mut self.staged, &cmd) {
                Ok(inverse) => {
                    self.commands.push(cmd);
                    self.inverses.push(inverse);
                }
                Err(err) => {
                    first_err = Some(err);
                    break;
                }
            }
        }
        if let Some(err) = first_err {
            self.staged = before;
            self.commands.truncate(before_len);
            self.inverses.truncate(before_len);
            return Err(err);
        }
        let issues = validate_project(&self.staged);
        if has_errors(&issues) {
            self.staged = before;
            self.commands.truncate(before_len);
            self.inverses.truncate(before_len);
            return Err(validation_error(issues));
        }
        self.warnings = issues
            .into_iter()
            .filter(|i| i.severity == IssueSeverity::Warning)
            .collect();
        Ok(compute_diff(&before, &self.staged, self.warnings.clone()))
    }

    pub fn preview(&self) -> TransactionPreview {
        let diff = compute_diff(&self.base, &self.staged, self.warnings.clone());
        let before_hash = diff.before_hash.clone();
        let after_hash = diff.after_hash.clone();
        TransactionPreview {
            diff,
            confirmation: self.confirmation(),
            warnings: self.warnings.clone(),
            before_hash,
            after_hash,
        }
    }

    pub fn rollback(self) -> CancelOutcome {
        CancelOutcome {
            cancelled: true,
            hash: ir::content_hash(&self.base).unwrap_or_default(),
        }
    }

    pub fn cancel(self) -> CancelOutcome {
        self.rollback()
    }

    pub fn commit(mut self, bus: &mut CommandBus, confirmed: bool) -> BusResult<CommitOutcome> {
        if self.commands.is_empty() {
            return Err(BusError::new(
                "NO_COMMANDS",
                "هیچ تغییری برای ثبت نیست.",
                "There are no changes to commit.",
                "اول یک تغییر بساز.",
                "Make a change first.",
            ));
        }
        if self.requires_confirmation() && !confirmed {
            let c = self.confirmation();
            return Err(BusError::new(
                "CONFIRMATION_REQUIRED",
                c.message_fa
                    .unwrap_or_else(|| "این تغییر بزرگه؛ اول تأییدش کن.".into()),
                c.message_en
                    .unwrap_or_else(|| "This is a broad change; confirm it first.".into()),
                "اول از کاربر تأیید بگیر.",
                "Ask the user to confirm first.",
            ));
        }
        let base_hash = ir::content_hash(&self.base).unwrap_or_default();
        if base_hash != bus.project_hash() {
            return Err(BusError::new(
                "STALE_TRANSACTION",
                "پروژه از وقتی این پیش‌نمایش ساخته شد عوض شده؛ دوباره پیش‌نمایش بگیر.",
                "The project changed since this preview was opened; preview again.",
                "پیش‌نمایش رو تازه کن.",
                "Refresh the preview.",
            ));
        }
        let issues = validate_project(&self.staged);
        if has_errors(&issues) {
            return Err(validation_error(issues));
        }
        self.warnings = issues
            .into_iter()
            .filter(|i| i.severity == IssueSeverity::Warning)
            .collect();
        let diff = compute_diff(&self.base, &self.staged, self.warnings.clone());
        let after_hash = diff.after_hash.clone();
        let label_fa = if diff.summary_fa.trim().is_empty() {
            "تغییر در پروژه".to_string()
        } else {
            diff.summary_fa.clone()
        };
        let label_en = if diff.summary_en.trim().is_empty() {
            "Project changed".to_string()
        } else {
            diff.summary_en.clone()
        };
        let transaction_id = self.transaction_id.clone();
        let mut audit = AuditEntry {
            id: uuid::Uuid::new_v4().to_string(),
            transaction_id: transaction_id.clone(),
            timestamp_ms: now_ms(),
            actor_kind: self.actor.kind.clone(),
            tool: self.actor.tool.clone(),
            label_fa: label_fa.clone(),
            label_en: label_en.clone(),
            command_kinds: self.commands.iter().map(|c| c.kind().to_string()).collect(),
            token_cost: self.actor.token_cost,
            reversible: true,
            before_hash: diff.before_hash.clone(),
            after_hash: after_hash.clone(),
            parent_transaction_id: self.parent_transaction_id.clone(),
        };
        // Persist audit first; if persistence fails, nothing in session changes.
        bus.audit.append(audit.clone())?;

        let coalesced = if let Some(key) = &self.coalesce_key {
            if let Some(last) = bus.undo.back_mut() {
                if last.coalesce_key.as_deref() == Some(key.as_str()) {
                    last.after = self.staged.clone();
                    last.commands.extend(self.commands.clone());
                    last.label_fa = label_fa.clone();
                    last.label_en = label_en.clone();
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };
        if coalesced {
            audit.transaction_id = transaction_id;
        } else {
            bus.undo.push_back(HistoryEntry {
                before: self.base.clone(),
                after: self.staged.clone(),
                commands: self.commands.clone(),
                actor: self.actor.clone(),
                label_fa,
                label_en,
                coalesce_key: self.coalesce_key.clone(),
                transaction_id,
            });
            while bus.undo.len() > bus.depth_cap {
                bus.undo.pop_front();
            }
        }
        bus.redo.clear();
        bus.project = self.staged.clone();
        Ok(CommitOutcome {
            diff,
            audit,
            hash: after_hash,
            can_undo: bus.can_undo(),
            can_redo: bus.can_redo(),
            undo_depth: bus.undo.len(),
            redo_depth: bus.redo.len(),
            project: bus.project.clone(),
        })
    }
}

pub struct CommandBus {
    project: Project,
    undo: VecDeque<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    depth_cap: usize,
    audit: AuditLog,
}

impl CommandBus {
    pub fn new(project: Project) -> Self {
        Self {
            project,
            undo: VecDeque::new(),
            redo: Vec::new(),
            depth_cap: 64,
            audit: AuditLog::new(None).expect("in-memory audit log"),
        }
    }

    pub fn with_audit_path(project: Project, path: PathBuf) -> BusResult<Self> {
        Ok(Self {
            project,
            undo: VecDeque::new(),
            redo: Vec::new(),
            depth_cap: 64,
            audit: AuditLog::new(Some(path))?,
        })
    }

    pub fn with_audit(project: Project, audit: AuditLog) -> Self {
        Self {
            project,
            undo: VecDeque::new(),
            redo: Vec::new(),
            depth_cap: 64,
            audit,
        }
    }

    pub fn set_audit_path(&mut self, path: Option<PathBuf>) -> BusResult<()> {
        self.audit.set_path(path)
    }

    pub fn set_depth_cap(&mut self, cap: usize) {
        self.depth_cap = cap.max(1);
        while self.undo.len() > self.depth_cap {
            self.undo.pop_front();
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn project_hash(&self) -> String {
        ir::content_hash(&self.project).unwrap_or_default()
    }

    pub fn audit(&self) -> &AuditLog {
        &self.audit
    }

    pub fn audit_entries(&self) -> &[AuditEntry] {
        self.audit.entries()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    pub fn history_summary(&self) -> HistorySummary {
        HistorySummary {
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
            undo_depth: self.undo.len(),
            redo_depth: self.redo.len(),
            undo_label_fa: self.undo.back().map(|e| e.label_fa.clone()),
            undo_label_en: self.undo.back().map(|e| e.label_en.clone()),
            redo_label_fa: self.redo.last().map(|e| e.label_fa.clone()),
            redo_label_en: self.redo.last().map(|e| e.label_en.clone()),
        }
    }

    pub fn begin(&self, actor: Actor) -> Transaction {
        Transaction {
            base: self.project.clone(),
            staged: self.project.clone(),
            commands: Vec::new(),
            inverses: Vec::new(),
            actor,
            warnings: Vec::new(),
            coalesce_key: None,
            transaction_id: uuid::Uuid::new_v4().to_string(),
            parent_transaction_id: self.undo.back().map(|e| e.transaction_id.clone()),
        }
    }

    pub fn preview(&self, cmd: &Command) -> BusResult<Diff> {
        let mut staged = self.project.clone();
        if cmd.is_internal() {
            return Err(BusError::new(
                "INTERNAL_COMMAND",
                "این فرمان داخلیه و از بیرون پذیرفته نمی‌شه.",
                "This internal command is not accepted from outside the bus.",
                "از خود برنامه یا کنش‌های معمولی استفاده کن.",
                "Use a regular editor or agent action.",
            ));
        }
        apply_command(&mut staged, cmd)?;
        let issues = validate_project(&staged);
        if has_errors(&issues) {
            return Err(validation_error(issues));
        }
        let warnings = issues
            .into_iter()
            .filter(|i| i.severity == IssueSeverity::Warning)
            .collect();
        Ok(compute_diff(&self.project, &staged, warnings))
    }

    pub fn preview_transaction(&self, commands: &[Command]) -> BusResult<TransactionPreview> {
        let mut txn = self.begin(Actor::user());
        txn.stage_batch(commands.iter().cloned())?;
        Ok(txn.preview())
    }

    pub fn apply(
        &mut self,
        actor: Actor,
        cmd: Command,
        confirmed: bool,
    ) -> BusResult<CommitOutcome> {
        let mut txn = self.begin(actor);
        txn.stage(cmd)?;
        txn.commit(self, confirmed)
    }

    pub fn apply_batch(
        &mut self,
        actor: Actor,
        commands: Vec<Command>,
        confirmed: bool,
        coalesce_key: Option<String>,
    ) -> BusResult<CommitOutcome> {
        let mut txn = self.begin(actor);
        txn.set_coalesce_key(coalesce_key);
        txn.stage_batch(commands)?;
        txn.commit(self, confirmed)
    }

    pub fn undo(&mut self) -> BusResult<Project> {
        let Some(entry) = self.undo.pop_back() else {
            return Err(BusError::new(
                "NOTHING_TO_UNDO",
                "چیزی برای برگشت نیست.",
                "Nothing to undo.",
                "الان کاری برای برگشت نیست.",
                "There is nothing to undo right now.",
            ));
        };
        let before_hash = self.project_hash();
        let after_hash = ir::content_hash(&entry.before).unwrap_or_default();
        let audit = AuditEntry {
            id: uuid::Uuid::new_v4().to_string(),
            transaction_id: uuid::Uuid::new_v4().to_string(),
            timestamp_ms: now_ms(),
            actor_kind: "system".into(),
            tool: None,
            label_fa: format!("برگشت: {}", entry.label_fa),
            label_en: format!("Undo: {}", entry.label_en),
            command_kinds: vec!["undo".into()],
            token_cost: None,
            reversible: true,
            before_hash,
            after_hash,
            parent_transaction_id: Some(entry.transaction_id.clone()),
        };
        self.audit.append(audit)?;
        self.project = entry.before.clone();
        self.redo.push(entry);
        Ok(self.project.clone())
    }

    pub fn redo(&mut self) -> BusResult<Project> {
        let Some(entry) = self.redo.pop() else {
            return Err(BusError::new(
                "NOTHING_TO_REDO",
                "چیزی برای دوباره‌انجام وجود نداره.",
                "Nothing to redo.",
                "الان کاری برای دوباره‌انجام نیست.",
                "There is nothing to redo right now.",
            ));
        };
        let before_hash = self.project_hash();
        let after_hash = ir::content_hash(&entry.after).unwrap_or_default();
        let audit = AuditEntry {
            id: uuid::Uuid::new_v4().to_string(),
            transaction_id: uuid::Uuid::new_v4().to_string(),
            timestamp_ms: now_ms(),
            actor_kind: "system".into(),
            tool: None,
            label_fa: format!("دوباره: {}", entry.label_fa),
            label_en: format!("Redo: {}", entry.label_en),
            command_kinds: vec!["redo".into()],
            token_cost: None,
            reversible: true,
            before_hash,
            after_hash,
            parent_transaction_id: Some(entry.transaction_id.clone()),
        };
        self.audit.append(audit)?;
        self.project = entry.after.clone();
        self.undo.push_back(entry);
        while self.undo.len() > self.depth_cap {
            self.undo.pop_front();
        }
        Ok(self.project.clone())
    }
}

fn validation_error(issues: Vec<ValidationIssue>) -> BusError {
    let first_fa = issues
        .iter()
        .find(|i| i.severity == IssueSeverity::Error)
        .map(|i| i.message_fa.clone())
        .unwrap_or_else(|| "تغییر نامعتبره.".into());
    let first_en = issues
        .iter()
        .find(|i| i.severity == IssueSeverity::Error)
        .map(|i| i.message_en.clone())
        .unwrap_or_else(|| "The change is invalid.".into());
    BusError::new(
        "VALIDATION_FAILED",
        first_fa,
        first_en,
        "مقادیر تغییر رو درست کن و دوباره امتحان کن.",
        "Fix the values in the change and try again.",
    )
    .with_issues(issues)
}

fn node_not_found(id: &str) -> BusError {
    BusError::new(
        "NODE_NOT_FOUND",
        format!("جسمی با شناسهٔ «{id}» پیدا نشد."),
        format!("No entity with id \"{id}\" was found."),
        "شاید حذف شده؛ فهرست اجسام رو تازه کن.",
        "It may have been deleted; refresh the entity list.",
    )
}

fn scene_index(project: &Project, scene_id: Option<&str>) -> BusResult<usize> {
    match scene_id {
        Some(id) => project
            .scenes
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| {
                BusError::new(
                    "SCENE_NOT_FOUND",
                    format!("صحنهٔ «{id}» پیدا نشد."),
                    format!("Scene \"{id}\" was not found."),
                    "صحنه‌های پروژه رو دوباره بخون.",
                    "Reload the project scenes.",
                )
            }),
        None => {
            if project.scenes.is_empty() {
                Err(BusError::new(
                    "NO_SCENE",
                    "این پروژه هیچ صحنه‌ای نداره.",
                    "This project has no scene.",
                    "اول یک صحنه بساز.",
                    "Create a scene first.",
                ))
            } else {
                Ok(0)
            }
        }
    }
}

fn find_node(project: &Project, node_id: &str) -> BusResult<(usize, usize)> {
    for (si, scene) in project.scenes.iter().enumerate() {
        if let Some(ni) = scene.nodes.iter().position(|n| n.id == node_id) {
            return Ok((si, ni));
        }
    }
    Err(node_not_found(node_id))
}

/// Apply a command to a project and return the inverse command(s) computed
/// from the pre-state.
pub fn apply_command(project: &mut Project, cmd: &Command) -> BusResult<Vec<Command>> {
    match cmd {
        Command::CreateNode { scene_id, node } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene = &mut project.scenes[si];
            if scene.nodes.iter().any(|n| n.id == node.id) {
                return Err(BusError::new(
                    "DUPLICATE_NODE_ID",
                    format!("جسمی با شناسهٔ «{}» از قبل هست.", node.id),
                    format!("An entity with id \"{}\" already exists.", node.id),
                    "یک شناسهٔ تازه برای جسم انتخاب کن.",
                    "Use a fresh id for the entity.",
                ));
            }
            scene.nodes.push(node.clone());
            if node.parent_id.is_none() && !scene.root_node_ids.contains(&node.id) {
                scene.root_node_ids.push(node.id.clone());
            }
            Ok(vec![Command::DeleteNodes {
                scene_id: Some(scene.id.clone()),
                node_ids: vec![node.id.clone()],
            }])
        }
        Command::DeleteNodes { scene_id, node_ids } => {
            let mut removal_by_scene: Vec<Option<BTreeSet<String>>> =
                vec![None; project.scenes.len()];
            let mut any_removed = false;
            for (si, scene) in project.scenes.iter().enumerate() {
                if let Some(sid) = scene_id {
                    if &scene.id != sid {
                        continue;
                    }
                }
                let mut to_remove: BTreeSet<String> = node_ids
                    .iter()
                    .filter(|id| scene.nodes.iter().any(|n| &n.id == *id))
                    .cloned()
                    .collect();
                if to_remove.is_empty() {
                    continue;
                }
                loop {
                    let mut added = false;
                    for node in &scene.nodes {
                        if let Some(parent) = &node.parent_id {
                            if to_remove.contains(parent) && !to_remove.contains(&node.id) {
                                to_remove.insert(node.id.clone());
                                added = true;
                            }
                        }
                    }
                    if !added {
                        break;
                    }
                }
                any_removed = true;
                removal_by_scene[si] = Some(to_remove);
            }
            if !any_removed {
                return Err(BusError::new(
                    "NODE_NOT_FOUND",
                    "هیچ‌کدوم از جسم‌های انتخاب‌شده پیدا نشد.",
                    "None of the selected entities were found.",
                    "فهرست اجسام رو تازه کن و دوباره انتخاب کن.",
                    "Refresh the entity list and select again.",
                ));
            }
            let all_removed: BTreeSet<String> = removal_by_scene
                .iter()
                .flatten()
                .flatten()
                .cloned()
                .collect();
            let removed_behaviors: Vec<BehaviorDef> = project
                .behaviors
                .iter()
                .filter(|b| all_removed.contains(&b.target_node_id))
                .cloned()
                .collect();
            let behavior_ids: Vec<String> =
                removed_behaviors.iter().map(|b| b.id.clone()).collect();
            project.behaviors.retain(|b| !behavior_ids.contains(&b.id));

            let mut inverse = Vec::new();
            for (si, maybe_remove) in removal_by_scene.into_iter().enumerate() {
                let Some(to_remove) = maybe_remove else {
                    continue;
                };
                let scene = &mut project.scenes[si];
                let removed_nodes: Vec<Node> = scene
                    .nodes
                    .iter()
                    .filter(|n| to_remove.contains(&n.id))
                    .cloned()
                    .collect();
                let removed_spawn_points: Vec<SpawnPoint> = scene
                    .spawn_points
                    .iter()
                    .filter(|s| to_remove.contains(&s.node_id))
                    .cloned()
                    .collect();
                scene.nodes.retain(|n| !to_remove.contains(&n.id));
                scene
                    .spawn_points
                    .retain(|s| !to_remove.contains(&s.node_id));
                scene.root_node_ids = scene
                    .nodes
                    .iter()
                    .filter(|n| n.parent_id.is_none())
                    .map(|n| n.id.clone())
                    .collect();
                let mut restore_components: Vec<(String, usize, Component)> = Vec::new();
                for node in &mut scene.nodes {
                    let mut idx = 0usize;
                    while idx < node.components.len() {
                        let is_ref = matches!(
                            &node.components[idx],
                            Component::Behavior { behavior_id } if behavior_ids.contains(behavior_id)
                        );
                        if is_ref {
                            let comp = node.components.remove(idx);
                            restore_components.push((node.id.clone(), idx, comp));
                        } else {
                            idx += 1;
                        }
                    }
                }
                inverse.push(Command::RestoreNodes {
                    scene_id: Some(scene.id.clone()),
                    nodes: removed_nodes,
                    behaviors: Vec::new(),
                    spawn_points: removed_spawn_points,
                    restore_components,
                });
            }
            if let Some(Command::RestoreNodes { behaviors, .. }) = inverse.first_mut() {
                *behaviors = removed_behaviors;
            }
            Ok(inverse)
        }
        Command::RestoreNodes {
            scene_id,
            nodes,
            behaviors,
            spawn_points,
            restore_components,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene = &mut project.scenes[si];
            for node in nodes {
                if !scene.nodes.iter().any(|n| n.id == node.id) {
                    scene.nodes.push(node.clone());
                }
                if node.parent_id.is_none() && !scene.root_node_ids.contains(&node.id) {
                    scene.root_node_ids.push(node.id.clone());
                }
            }
            for sp in spawn_points {
                if !scene.spawn_points.iter().any(|s| s.id == sp.id) {
                    scene.spawn_points.push(sp.clone());
                }
            }
            for b in behaviors {
                if !project.behaviors.iter().any(|x| x.id == b.id) {
                    project.behaviors.push(b.clone());
                }
            }
            for (node_id, index, comp) in restore_components {
                for node in &mut scene.nodes {
                    if &node.id == node_id {
                        let at = (*index).min(node.components.len());
                        node.components.insert(at, comp.clone());
                        break;
                    }
                }
            }
            Ok(Vec::new())
        }
        Command::DuplicateNodes {
            scene_id,
            node_ids,
            id_namespace,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene = &mut project.scenes[si];
            let mut map: BTreeMap<String, String> = BTreeMap::new();
            for id in node_ids {
                if !scene.nodes.iter().any(|n| &n.id == id) {
                    return Err(node_not_found(id));
                }
                let new_id = ir::stable_id(id_namespace, id);
                if scene.nodes.iter().any(|n| n.id == new_id) || map.values().any(|v| v == &new_id)
                {
                    return Err(BusError::new(
                        "DUPLICATE_NODE_ID",
                        "شناسهٔ کپی تکراری شد؛ دوباره امتحان کن.",
                        "The duplicate id collided; try again.",
                        "دوباره دکمهٔ تکرار رو بزن.",
                        "Press duplicate again.",
                    ));
                }
                map.insert(id.clone(), new_id);
            }
            let originals: Vec<Node> = scene
                .nodes
                .iter()
                .filter(|n| node_ids.contains(&n.id))
                .cloned()
                .collect();
            let mut new_ids = Vec::new();
            for mut copy in originals {
                let old_id = copy.id.clone();
                let new_id = map.get(&old_id).cloned().unwrap();
                copy.id = new_id.clone();
                if let Some(parent) = &copy.parent_id {
                    if let Some(mapped) = map.get(parent) {
                        copy.parent_id = Some(mapped.clone());
                    }
                }
                if copy.parent_id.is_none() {
                    scene.root_node_ids.push(new_id.clone());
                }
                new_ids.push(new_id);
                scene.nodes.push(copy);
            }
            Ok(vec![Command::DeleteNodes {
                scene_id: Some(scene.id.clone()),
                node_ids: new_ids,
            }])
        }
        Command::ReparentNode {
            node_id,
            new_parent_id,
        } => {
            let (si, ni) = find_node(project, node_id)?;
            let old_parent = project.scenes[si].nodes[ni].parent_id.clone();
            if let Some(parent_id) = new_parent_id {
                if parent_id == node_id {
                    return Err(BusError::new(
                        "HIERARCHY_CYCLE",
                        "یک جسم نمی‌تونه والد خودش باشه.",
                        "An entity cannot be its own parent.",
                        "یک والد دیگه انتخاب کن.",
                        "Pick another parent.",
                    ));
                }
                let (psi, _) = find_node(project, parent_id)?;
                if psi != si {
                    return Err(BusError::new(
                        "CROSS_SCENE_PARENT",
                        "والد باید در همون صحنه باشه.",
                        "The parent must be in the same scene.",
                        "از جسم‌های همین صحنه انتخاب کن.",
                        "Pick an entity from this scene.",
                    ));
                }
                let mut cursor = Some(parent_id.clone());
                let mut guard = 0usize;
                while let Some(cid) = cursor {
                    if cid == *node_id {
                        return Err(BusError::new(
                            "HIERARCHY_CYCLE",
                            "این جابه‌جایی حلقهٔ والد می‌سازه.",
                            "This reparent would create a parent cycle.",
                            "یکی از فرزندهای این جسم رو والد نکن.",
                            "Do not parent it under its own descendant.",
                        ));
                    }
                    guard += 1;
                    if guard > project.scenes[psi].nodes.len() + 1 {
                        break;
                    }
                    cursor = project.scenes[psi]
                        .nodes
                        .iter()
                        .find(|n| n.id == cid)
                        .and_then(|n| n.parent_id.clone());
                }
            }
            let scene = &mut project.scenes[si];
            scene.nodes[ni].parent_id = new_parent_id.clone();
            if old_parent.is_none() {
                scene.root_node_ids.retain(|id| id != node_id);
            }
            if new_parent_id.is_none() && !scene.root_node_ids.contains(node_id) {
                scene.root_node_ids.push(node_id.clone());
            }
            Ok(vec![Command::ReparentNode {
                node_id: node_id.clone(),
                new_parent_id: old_parent,
            }])
        }
        Command::RenameNode { node_id, name } => {
            let (si, ni) = find_node(project, node_id)?;
            let old = std::mem::replace(&mut project.scenes[si].nodes[ni].name, name.clone());
            Ok(vec![Command::RenameNode {
                node_id: node_id.clone(),
                name: old,
            }])
        }
        Command::SetTransform { node_id, transform } => {
            let (si, ni) = find_node(project, node_id)?;
            let old = std::mem::replace(&mut project.scenes[si].nodes[ni].transform, *transform);
            Ok(vec![Command::SetTransform {
                node_id: node_id.clone(),
                transform: old,
            }])
        }
        Command::SetVisible { node_id, visible } => {
            let (si, ni) = find_node(project, node_id)?;
            let old = std::mem::replace(&mut project.scenes[si].nodes[ni].visible, *visible);
            Ok(vec![Command::SetVisible {
                node_id: node_id.clone(),
                visible: old,
            }])
        }
        Command::SetLocked { node_id, locked } => {
            let (si, ni) = find_node(project, node_id)?;
            let old = std::mem::replace(&mut project.scenes[si].nodes[ni].locked, *locked);
            Ok(vec![Command::SetLocked {
                node_id: node_id.clone(),
                locked: old,
            }])
        }
        Command::SetTags { node_id, tags } => {
            let (si, ni) = find_node(project, node_id)?;
            let old = std::mem::replace(&mut project.scenes[si].nodes[ni].tags, tags.clone());
            Ok(vec![Command::SetTags {
                node_id: node_id.clone(),
                tags: old,
            }])
        }
        Command::AddComponent {
            node_id,
            component,
            index,
        } => {
            let (si, ni) = find_node(project, node_id)?;
            let comps = &mut project.scenes[si].nodes[ni].components;
            let at = index.unwrap_or(comps.len()).min(comps.len());
            comps.insert(at, component.clone());
            Ok(vec![Command::RemoveComponentAt {
                node_id: node_id.clone(),
                index: at,
            }])
        }
        Command::RemoveComponentAt { node_id, index } => {
            let (si, ni) = find_node(project, node_id)?;
            let comps = &mut project.scenes[si].nodes[ni].components;
            if *index >= comps.len() {
                return Err(BusError::new(
                    "COMPONENT_NOT_FOUND",
                    "قطعهٔ موردنظر در این جایگاه نیست.",
                    "No component exists at that index.",
                    "فهرست قطعه‌ها رو تازه کن.",
                    "Refresh the component list.",
                ));
            }
            let removed = comps.remove(*index);
            Ok(vec![Command::AddComponent {
                node_id: node_id.clone(),
                component: removed,
                index: Some(*index),
            }])
        }
        Command::RemoveComponent {
            node_id,
            component_type,
        } => {
            let (si, ni) = find_node(project, node_id)?;
            let comps = &mut project.scenes[si].nodes[ni].components;
            let idx = comps
                .iter()
                .position(|c| component_type_name(c) == component_type)
                .ok_or_else(|| {
                    BusError::new(
                        "COMPONENT_NOT_FOUND",
                        format!("قطعهٔ «{component_type}» روی این جسم نیست."),
                        format!("Component \"{component_type}\" is not on this entity."),
                        "فهرست قطعه‌ها رو ببین و دوباره انتخاب کن.",
                        "Check the component list and pick again.",
                    )
                })?;
            let removed = comps.remove(idx);
            Ok(vec![Command::AddComponent {
                node_id: node_id.clone(),
                component: removed,
                index: Some(idx),
            }])
        }
        Command::SetComponentAtIndex {
            node_id,
            index,
            component,
        } => {
            let (si, ni) = find_node(project, node_id)?;
            let comps = &mut project.scenes[si].nodes[ni].components;
            if *index >= comps.len() {
                return Err(BusError::new(
                    "COMPONENT_NOT_FOUND",
                    "قطعهٔ موردنظر در این جایگاه نیست.",
                    "No component exists at that index.",
                    "فهرست قطعه‌ها رو تازه کن.",
                    "Refresh the component list.",
                ));
            }
            let old = std::mem::replace(&mut comps[*index], component.clone());
            Ok(vec![Command::SetComponentAtIndex {
                node_id: node_id.clone(),
                index: *index,
                component: old,
            }])
        }
        Command::RestoreComponents { entries } => {
            for (node_id, index, component) in entries {
                let (si, ni) = find_node(project, node_id)?;
                let comps = &mut project.scenes[si].nodes[ni].components;
                if *index >= comps.len() {
                    return Err(BusError::new(
                        "COMPONENT_NOT_FOUND",
                        "قطعهٔ موردنظر در این جایگاه نیست.",
                        "No component exists at that index.",
                        "فهرست قطعه‌ها رو تازه کن.",
                        "Refresh the component list.",
                    ));
                }
                comps[*index] = component.clone();
            }
            Ok(Vec::new())
        }
        Command::SetComponentField {
            node_id,
            component_type,
            field,
            value,
        } => {
            let (si, ni) = find_node(project, node_id)?;
            let comps = &mut project.scenes[si].nodes[ni].components;
            let idx = comps
                .iter()
                .position(|c| component_type_name(c) == component_type)
                .ok_or_else(|| {
                    BusError::new(
                        "COMPONENT_NOT_FOUND",
                        format!("قطعهٔ «{component_type}» روی این جسم نیست."),
                        format!("Component \"{component_type}\" is not on this entity."),
                        "فهرست قطعه‌ها رو ببین و دوباره انتخاب کن.",
                        "Check the component list and pick again.",
                    )
                })?;
            let old_component = comps[idx].clone();
            let mut as_value = serde_json::to_value(&comps[idx]).map_err(|e| {
                BusError::new(
                    "COMPONENT_SERIALIZE",
                    format!("خواندن قطعه نشد: {e}"),
                    format!("Could not read the component: {e}"),
                    "دوباره تلاش کن.",
                    "Try again.",
                )
            })?;
            let obj = as_value.as_object_mut().ok_or_else(|| {
                BusError::new(
                    "COMPONENT_FIELD",
                    "ساختار قطعه قابل ویرایش نیست.",
                    "The component shape is not editable.",
                    "قطعهٔ دیگه‌ای انتخاب کن.",
                    "Pick another component.",
                )
            })?;
            if !obj.contains_key(field) {
                return Err(BusError::new(
                    "FIELD_NOT_FOUND",
                    format!("فیلد «{field}» در این قطعه وجود نداره."),
                    format!("Field \"{field}\" does not exist on this component."),
                    "اسم فیلد رو بررسی کن.",
                    "Check the field name.",
                ));
            }
            obj.insert(field.clone(), value.clone());
            let updated: Component = serde_json::from_value(as_value).map_err(|e| {
                BusError::new(
                    "INVALID_FIELD_VALUE",
                    format!("مقدار «{field}» با این قطعه جور نیست: {e}"),
                    format!("The value for \"{field}\" is not valid: {e}"),
                    "یک مقدار در محدودهٔ درست وارد کن.",
                    "Enter a value in the valid range.",
                )
            })?;
            comps[idx] = updated;
            Ok(vec![Command::SetComponentAtIndex {
                node_id: node_id.clone(),
                index: idx,
                component: old_component,
            }])
        }
        Command::AddBehaviorCard { behavior } => {
            if project.behaviors.iter().any(|b| b.id == behavior.id) {
                return Err(BusError::new(
                    "DUPLICATE_BEHAVIOR_ID",
                    "این کارت رفتار از قبل هست.",
                    "This behavior card already exists.",
                    "یک کارت دیگه اضافه کن.",
                    "Add a different card.",
                ));
            }
            project.behaviors.push(behavior.clone());
            Ok(vec![Command::RemoveBehaviorCard {
                behavior_id: behavior.id.clone(),
            }])
        }
        Command::RemoveBehaviorCard { behavior_id } => {
            let idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "این کارت رفتار پیدا نشد.",
                        "That behavior card was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let removed = project.behaviors.remove(idx);
            Ok(vec![Command::AddBehaviorCard { behavior: removed }])
        }
        Command::SetBehaviorCard { behavior } => {
            let idx = project
                .behaviors
                .iter()
                .position(|b| b.id == behavior.id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "این کارت رفتار پیدا نشد.",
                        "That behavior card was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let old = std::mem::replace(&mut project.behaviors[idx], behavior.clone());
            Ok(vec![Command::SetBehaviorCard { behavior: old }])
        }
        Command::InstallAsset { asset } => {
            if project.assets.iter().any(|a| a.id == asset.id) {
                return Err(BusError::new(
                    "DUPLICATE_ASSET_ID",
                    "این دارایی از قبل نصب شده.",
                    "This asset is already installed.",
                    "دارایی موجود رو انتخاب کن.",
                    "Pick the existing asset.",
                ));
            }
            project.assets.push(asset.clone());
            Ok(vec![Command::RemoveAsset {
                asset_id: asset.id.clone(),
            }])
        }
        Command::RemoveAsset { asset_id } => {
            let idx = project
                .assets
                .iter()
                .position(|a| &a.id == asset_id)
                .ok_or_else(|| {
                    BusError::new(
                        "ASSET_NOT_FOUND",
                        "این دارایی پیدا نشد.",
                        "That asset was not found.",
                        "فهرست دارایی‌ها رو تازه کن.",
                        "Refresh the asset list.",
                    )
                })?;
            let removed = project.assets.remove(idx);
            Ok(vec![Command::InstallAsset { asset: removed }])
        }
        Command::SetTexture {
            node_id,
            texture_asset_id,
        } => {
            let (si, ni) = find_node(project, node_id)?;
            let comps = &mut project.scenes[si].nodes[ni].components;
            let mat = comps
                .iter_mut()
                .find_map(|c| match c {
                    Component::Material {
                        texture_asset_id: tex,
                        ..
                    } => Some(tex),
                    _ => None,
                })
                .ok_or_else(|| {
                    BusError::new(
                        "MATERIAL_NOT_FOUND",
                        "این جسم متریال نداره که بافت بگیره.",
                        "This entity has no material to apply a texture to.",
                        "اول یک متریال به جسم اضافه کن.",
                        "Add a material component first.",
                    )
                })?;
            let old = std::mem::replace(mat, texture_asset_id.clone());
            Ok(vec![Command::SetTexture {
                node_id: node_id.clone(),
                texture_asset_id: old,
            }])
        }
        Command::SetEnvironment {
            scene_id,
            environment,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let old = std::mem::replace(&mut project.scenes[si].environment, environment.clone());
            Ok(vec![Command::SetEnvironment {
                scene_id: Some(project.scenes[si].id.clone()),
                environment: old,
            }])
        }
        Command::SetPreset { preset } => {
            let old = std::mem::replace(&mut project.settings.preset, *preset);
            Ok(vec![Command::SetPreset { preset: old }])
        }
        Command::SetAdvancedGraphics { advanced } => {
            let old = std::mem::replace(&mut project.settings.advanced, advanced.clone());
            Ok(vec![Command::SetAdvancedGraphics { advanced: old }])
        }
        Command::SetProjectName { name_fa, name_en } => {
            let old_fa = std::mem::replace(&mut project.name_fa, name_fa.clone());
            let old_en = std::mem::replace(&mut project.name_en, name_en.clone());
            Ok(vec![Command::SetProjectName {
                name_fa: old_fa,
                name_en: old_en,
            }])
        }
        Command::SetStrings { locale, entries } => {
            if locale.is_empty()
                || !locale
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(BusError::new(
                    "INVALID_LOCALE",
                    "کد زبان معتبر نیست.",
                    "The locale key is not valid.",
                    "از fa یا en استفاده کن.",
                    "Use fa or en.",
                ));
            }
            let old = project.strings.get(locale).cloned();
            project.strings.insert(locale.clone(), entries.clone());
            let inverse = match old {
                Some(old_map) => Command::SetStrings {
                    locale: locale.clone(),
                    entries: old_map,
                },
                None => Command::RemoveLocale {
                    locale: locale.clone(),
                },
            };
            Ok(vec![inverse])
        }
        Command::RemoveLocale { locale } => {
            let old = project.strings.remove(locale);
            match old {
                Some(entries) => Ok(vec![Command::SetStrings {
                    locale: locale.clone(),
                    entries,
                }]),
                None => Ok(Vec::new()),
            }
        }
        Command::SetExportSettings { export } => {
            let old = std::mem::replace(&mut project.settings.export, export.clone());
            Ok(vec![Command::SetExportSettings { export: old }])
        }
        Command::SetSceneName {
            scene_id,
            name_fa,
            name_en,
        } => {
            let si = project
                .scenes
                .iter()
                .position(|s| &s.id == scene_id)
                .ok_or_else(|| {
                    BusError::new(
                        "SCENE_NOT_FOUND",
                        format!("صحنهٔ «{scene_id}» پیدا نشد."),
                        format!("Scene \"{scene_id}\" was not found."),
                        "صحنه‌های پروژه رو دوباره بخون.",
                        "Reload the project scenes.",
                    )
                })?;
            let old_fa = std::mem::replace(&mut project.scenes[si].name_fa, name_fa.clone());
            let old_en = std::mem::replace(&mut project.scenes[si].name_en, name_en.clone());
            Ok(vec![Command::SetSceneName {
                scene_id: scene_id.clone(),
                name_fa: old_fa,
                name_en: old_en,
            }])
        }
        Command::SetSpawnPoints {
            scene_id,
            spawn_points,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let old = std::mem::replace(&mut project.scenes[si].spawn_points, spawn_points.clone());
            Ok(vec![Command::SetSpawnPoints {
                scene_id: Some(project.scenes[si].id.clone()),
                spawn_points: old,
            }])
        }
        Command::SetInputMap { input } => {
            let old = std::mem::replace(&mut project.settings.input, input.clone());
            Ok(vec![Command::SetInputMap { input: old }])
        }
        Command::SetAudioSettings { audio } => {
            let old = std::mem::replace(&mut project.settings.audio, audio.clone());
            Ok(vec![Command::SetAudioSettings { audio: old }])
        }
        Command::ReplaceScene { scene_id, scene } => {
            if scene.id != *scene_id {
                return Err(BusError::new(
                    "INVALID_SCENE_ID",
                    "شناسهٔ صحنهٔ تازه با صحنهٔ قبلی یکی نیست.",
                    "The replacement scene id does not match the scene being replaced.",
                    "شناسهٔ صحنه رو عوض نکن.",
                    "Keep the scene id unchanged.",
                ));
            }
            let si = project
                .scenes
                .iter()
                .position(|s| &s.id == scene_id)
                .ok_or_else(|| {
                    BusError::new(
                        "SCENE_NOT_FOUND",
                        format!("صحنهٔ «{scene_id}» پیدا نشد."),
                        format!("Scene \"{scene_id}\" was not found."),
                        "صحنه‌های پروژه رو دوباره بخون.",
                        "Reload the project scenes.",
                    )
                })?;
            let old = std::mem::replace(&mut project.scenes[si], scene.clone());
            Ok(vec![Command::ReplaceScene {
                scene_id: scene_id.clone(),
                scene: old,
            }])
        }
        Command::BulkRematerial {
            scene_id,
            node_ids,
            color,
            roughness,
            metalness,
        } => {
            if node_ids.is_empty() {
                return Err(BusError::new(
                    "NO_NODES",
                    "هیچ جسمی انتخاب نشده.",
                    "No entities were selected.",
                    "چند تا جسم انتخاب کن.",
                    "Select some entities.",
                ));
            }
            let mut entries: Vec<(String, usize, Component)> = Vec::new();
            let mut touched = 0usize;
            for (si, scene) in project.scenes.iter_mut().enumerate() {
                if let Some(sid) = scene_id {
                    if &scene.id != sid {
                        continue;
                    }
                }
                let _ = si;
                for node in &mut scene.nodes {
                    if !node_ids.contains(&node.id) {
                        continue;
                    }
                    let Some(ci) = node
                        .components
                        .iter()
                        .position(|c| matches!(c, Component::Material { .. }))
                    else {
                        continue;
                    };
                    let old = node.components[ci].clone();
                    if let Component::Material {
                        color: c,
                        roughness: r,
                        metalness: m,
                        ..
                    } = &mut node.components[ci]
                    {
                        if let Some(new_c) = color {
                            *c = new_c.clone();
                        }
                        if let Some(new_r) = roughness {
                            *r = new_r.clamp(0.0, 1.0);
                        }
                        if let Some(new_m) = metalness {
                            *m = new_m.clamp(0.0, 1.0);
                        }
                        entries.push((node.id.clone(), ci, old));
                        touched += 1;
                    }
                }
            }
            if touched == 0 {
                return Err(BusError::new(
                    "MATERIAL_NOT_FOUND",
                    "هیچ‌کدام از جسم‌های انتخاب‌شده متریال نداشتن.",
                    "None of the selected entities had a material.",
                    "اجسامی رو انتخاب کن که متریال دارن.",
                    "Select entities that have a material.",
                ));
            }
            Ok(vec![Command::RestoreComponents { entries }])
        }
        Command::CreateTerrain {
            scene_id,
            resolution,
            size,
            height_scale,
            seed,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            if project.scenes[si].terrain.is_some() {
                return Err(terrain_cmd_error(
                    "TERRAIN_EXISTS",
                    "این صحنه از قبل زمین داره؛ اول زمین قبلی رو پاک کن.",
                    "This scene already has a terrain; delete the old one first.",
                ));
            }
            if !(TERRAIN_MIN_RES..=TERRAIN_MAX_RES).contains(resolution) {
                return Err(terrain_cmd_error(
                    "TERRAIN_RESOLUTION",
                    &format!("رزولوشن زمین باید بین {TERRAIN_MIN_RES} تا {TERRAIN_MAX_RES} باشه."),
                    &format!(
                        "Terrain resolution must be between {TERRAIN_MIN_RES} and {TERRAIN_MAX_RES}."
                    ),
                ));
            }
            let terrain = Terrain::flat(*resolution, *size, *height_scale, *seed);
            project.scenes[si].terrain = Some(terrain);
            Ok(vec![Command::RestoreTerrain {
                scene_id: Some(project.scenes[si].id.clone()),
                terrain: None,
            }])
        }
        Command::DeleteTerrain { scene_id } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let old = project.scenes[si].terrain.take().ok_or_else(|| {
                terrain_cmd_error(
                    "NO_TERRAIN",
                    "این صحنه زمینی برای حذف نداره.",
                    "This scene has no terrain to delete.",
                )
            })?;
            Ok(vec![Command::RestoreTerrain {
                scene_id: Some(project.scenes[si].id.clone()),
                terrain: Some(old),
            }])
        }
        Command::TerrainSculpt { scene_id, stroke } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let scene_id_value = scene_ref.id.clone();
            let terrain = scene_ref.terrain.as_mut().ok_or_else(no_terrain_error)?;
            let before_heights = terrain.heights().map_err(terrain_cmd_error_ptr)?;
            let resolution = terrain.resolution;
            apply_sculpt(terrain, stroke).map_err(terrain_cmd_error_ptr)?;
            let after_heights = terrain.heights().map_err(terrain_cmd_error_ptr)?;
            let inverse =
                height_tile_inverse(&scene_id_value, resolution, &before_heights, &after_heights)?;
            Ok(vec![inverse])
        }
        Command::TerrainPaint { scene_id, stroke } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let scene_id_value = scene_ref.id.clone();
            let terrain = scene_ref.terrain.as_mut().ok_or_else(no_terrain_error)?;
            let layers = terrain.layers.len();
            let resolution = terrain.resolution;
            let before = terrain.splat(layers).map_err(terrain_cmd_error_ptr)?;
            apply_paint(terrain, stroke).map_err(terrain_cmd_error_ptr)?;
            let after = terrain.splat(layers).map_err(terrain_cmd_error_ptr)?;
            let inverse = u8_tile_inverse(
                &scene_id_value,
                "splat",
                resolution,
                layers as u32,
                &before,
                &after,
            )?;
            Ok(vec![inverse])
        }
        Command::TerrainHoleBrush {
            scene_id,
            dabs,
            hole,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let scene_id_value = scene_ref.id.clone();
            let terrain = scene_ref.terrain.as_mut().ok_or_else(no_terrain_error)?;
            let resolution = terrain.resolution;
            let before = terrain.holes().map_err(terrain_cmd_error_ptr)?;
            apply_hole_brush(terrain, dabs, *hole).map_err(terrain_cmd_error_ptr)?;
            let after = terrain.holes().map_err(terrain_cmd_error_ptr)?;
            let inverse =
                u8_tile_inverse(&scene_id_value, "holes", resolution, 1, &before, &after)?;
            Ok(vec![inverse])
        }
        Command::TerrainFlattenPad {
            scene_id,
            center,
            radius,
            blend_radius,
            target_height,
            node_id,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let scene_id_value = scene_ref.id.clone();
            if !radius.is_finite() || !blend_radius.is_finite() {
                return Err(terrain_cmd_error(
                    "TERRAIN_PAD",
                    "شعاع و حاشیهٔ پد باید عدد معتبر باشن.",
                    "Pad radius and blend radius must be finite numbers.",
                ));
            }
            let computed_center = if let Some(c) = center {
                *c
            } else if let Some(nid) = node_id {
                let node = scene_ref
                    .nodes
                    .iter()
                    .find(|n| &n.id == nid)
                    .ok_or_else(|| node_not_found(nid))?;
                let mut pos = node.transform.position;
                let mut parent = node.parent_id.clone();
                let mut guard = 0usize;
                while let Some(pid) = parent {
                    guard += 1;
                    if guard > scene_ref.nodes.len() + 1 {
                        break;
                    }
                    if let Some(p) = scene_ref.nodes.iter().find(|n| n.id == pid) {
                        pos[0] += p.transform.position[0];
                        pos[1] += p.transform.position[1];
                        pos[2] += p.transform.position[2];
                        parent = p.parent_id.clone();
                    } else {
                        break;
                    }
                }
                [pos[0], pos[2]]
            } else {
                return Err(terrain_cmd_error(
                    "TERRAIN_PAD",
                    "برای پد تسطیح یا مرکز یا یک جسم انتخاب‌شده لازمه.",
                    "A flatten pad needs a centre or a selected entity.",
                ));
            };
            let target_m = if let Some(h) = target_height {
                *h
            } else if let Some(nid) = node_id {
                let node = scene_ref
                    .nodes
                    .iter()
                    .find(|n| &n.id == nid)
                    .ok_or_else(|| node_not_found(nid))?;
                node.transform.position[1]
            } else {
                0.0
            };
            if !target_m.is_finite() || !computed_center[0].is_finite() {
                return Err(terrain_cmd_error(
                    "TERRAIN_PAD",
                    "ارتفاع یا مرکز پد معتبر نیست.",
                    "Pad height or centre is not a finite number.",
                ));
            }
            let scene_ref = &mut project.scenes[si];
            let terrain = scene_ref.terrain.as_mut().ok_or_else(no_terrain_error)?;
            let before_heights = terrain.heights().map_err(terrain_cmd_error_ptr)?;
            let resolution = terrain.resolution;
            let normalized = flatten_pad_target(terrain, target_m);
            flatten_pad(terrain, computed_center, *radius, *blend_radius, normalized)
                .map_err(terrain_cmd_error_ptr)?;
            let after_heights = terrain.heights().map_err(terrain_cmd_error_ptr)?;
            let inverse =
                height_tile_inverse(&scene_id_value, resolution, &before_heights, &after_heights)?;
            Ok(vec![inverse])
        }
        Command::TerrainGenerate {
            scene_id,
            preset,
            seed,
            amplitude,
            erosion_passes,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let scene_id_value = scene_ref.id.clone();
            let before_terrain = scene_ref.terrain.clone().ok_or_else(no_terrain_error)?;
            let terrain = scene_ref.terrain.as_mut().expect("checked terrain");
            generate_terrain(terrain, preset, *seed, *amplitude, *erosion_passes)
                .map_err(terrain_cmd_error_ptr)?;
            Ok(vec![Command::RestoreTerrain {
                scene_id: Some(scene_id_value),
                terrain: Some(before_terrain),
            }])
        }
        Command::TerrainSetLayers { scene_id, layers } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let scene_id_value = scene_ref.id.clone();
            let before_terrain = scene_ref.terrain.clone().ok_or_else(no_terrain_error)?;
            if layers.is_empty() || layers.len() > TERRAIN_MAX_LAYERS {
                return Err(terrain_cmd_error(
                    "TERRAIN_LAYER_COUNT",
                    "زمین باید بین ۱ تا ۸ لایه رنگ داشته باشه.",
                    "Terrain must have between 1 and 8 paint layers.",
                ));
            }
            let terrain = scene_ref.terrain.as_mut().expect("checked terrain");
            set_layers(terrain, layers.clone()).map_err(terrain_cmd_error_ptr)?;
            Ok(vec![Command::RestoreTerrain {
                scene_id: Some(scene_id_value),
                terrain: Some(before_terrain),
            }])
        }
        Command::TerrainAutoPaint {
            scene_id,
            slope_threshold_deg,
            water_level,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let scene_id_value = scene_ref.id.clone();
            let before_terrain = scene_ref.terrain.clone().ok_or_else(no_terrain_error)?;
            let terrain = scene_ref.terrain.as_mut().expect("checked terrain");
            auto_paint_terrain(terrain, *slope_threshold_deg, *water_level)
                .map_err(terrain_cmd_error_ptr)?;
            Ok(vec![Command::RestoreTerrain {
                scene_id: Some(scene_id_value),
                terrain: Some(before_terrain),
            }])
        }
        Command::TerrainSetResolution {
            scene_id,
            resolution,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let scene_id_value = scene_ref.id.clone();
            let before_terrain = scene_ref.terrain.clone().ok_or_else(no_terrain_error)?;
            let terrain = scene_ref.terrain.as_mut().expect("checked terrain");
            resample_terrain(terrain, *resolution).map_err(terrain_cmd_error_ptr)?;
            Ok(vec![Command::RestoreTerrain {
                scene_id: Some(scene_id_value),
                terrain: Some(before_terrain),
            }])
        }
        Command::TerrainSetScatter { scene_id, scatter } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let terrain = scene_ref.terrain.as_mut().ok_or_else(no_terrain_error)?;
            let old = std::mem::replace(&mut terrain.scatter, scatter.clone());
            Ok(vec![Command::TerrainSetScatter {
                scene_id: Some(scene_ref.id.clone()),
                scatter: old,
            }])
        }
        Command::RestoreTerrain { scene_id, terrain } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let old = std::mem::replace(&mut project.scenes[si].terrain, terrain.clone());
            Ok(vec![Command::RestoreTerrain {
                scene_id: Some(project.scenes[si].id.clone()),
                terrain: old,
            }])
        }
        Command::TerrainRestoreGrid {
            scene_id,
            grid,
            tile_size,
            channels,
            tiles,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_ref = &mut project.scenes[si];
            let terrain = scene_ref.terrain.as_mut().ok_or_else(no_terrain_error)?;
            restore_grid_tiles(terrain, grid, *tile_size, *channels, tiles)?;
            Ok(Vec::new())
        }
    }
}

fn no_terrain_error() -> BusError {
    terrain_cmd_error(
        "NO_TERRAIN",
        "این صحنه هنوز زمین نداره؛ اول یک زمین بساز.",
        "This scene has no terrain yet; create one first.",
    )
}

fn terrain_cmd_error(code: &str, fa: &str, en: &str) -> BusError {
    BusError::new(
        code,
        fa,
        en,
        "مقدارهای زمین رو درست کن و دوباره امتحان کن.",
        "Adjust the terrain values and try again.",
    )
}

fn terrain_cmd_error_ptr(err: String) -> BusError {
    terrain_cmd_error(
        "TERRAIN_INVALID",
        &format!("عملیات زمین انجام نشد: {err}"),
        &format!("The terrain operation could not be applied: {err}"),
    )
}

const TERRAIN_TILE: u32 = 8;

fn height_tile_inverse(
    scene_id: &str,
    resolution: u32,
    before: &[f32],
    after: &[f32],
) -> BusResult<Command> {
    let tiles = diff_tiles_f32(resolution, before, after, TERRAIN_TILE)?;
    Ok(Command::TerrainRestoreGrid {
        scene_id: Some(scene_id.to_string()),
        grid: "heightmap".into(),
        tile_size: TERRAIN_TILE,
        channels: 1,
        tiles,
    })
}

fn u8_tile_inverse(
    scene_id: &str,
    grid: &str,
    resolution: u32,
    channels: u32,
    before: &[u8],
    after: &[u8],
) -> BusResult<Command> {
    let tiles = diff_tiles_u8(resolution, channels, before, after, TERRAIN_TILE)?;
    Ok(Command::TerrainRestoreGrid {
        scene_id: Some(scene_id.to_string()),
        grid: grid.into(),
        tile_size: TERRAIN_TILE,
        channels,
        tiles,
    })
}

fn for_each_dirty_tile(
    res: u32,
    tile: u32,
    changed: impl Fn(usize, usize) -> bool,
) -> Vec<(u32, u32, u32, u32)> {
    let mut out = Vec::new();
    let tiles = (res + tile - 1) / tile.max(1);
    for ty in 0..tiles {
        for tx in 0..tiles {
            let x0 = tx * tile;
            let y0 = ty * tile;
            let x1 = (x0 + tile).min(res);
            let y1 = (y0 + tile).min(res);
            let mut dirty = false;
            'scan: for y in y0..y1 {
                for x in x0..x1 {
                    if changed(x as usize, y as usize) {
                        dirty = true;
                        break 'scan;
                    }
                }
            }
            if dirty {
                out.push((x0, y0, x1 - x0, y1 - y0));
            }
        }
    }
    out
}

fn diff_tiles_f32(
    res: u32,
    before: &[f32],
    after: &[f32],
    tile: u32,
) -> BusResult<Vec<TerrainGridTile>> {
    let r = res as usize;
    let rects = for_each_dirty_tile(res, tile, |x, y| {
        before[y * r + x].to_bits() != after[y * r + x].to_bits()
    });
    let mut out = Vec::with_capacity(rects.len());
    for (x, y, w, h) in rects {
        let mut raw = Vec::with_capacity(w as usize * h as usize * 4);
        for row in y..y + h {
            for col in x..x + w {
                raw.extend_from_slice(&before[row as usize * r + col as usize].to_le_bytes());
            }
        }
        out.push(TerrainGridTile {
            x,
            y,
            width: w,
            height: h,
            data: base64::engine::general_purpose::STANDARD.encode(raw),
        });
    }
    Ok(out)
}

fn diff_tiles_u8(
    res: u32,
    channels: u32,
    before: &[u8],
    after: &[u8],
    tile: u32,
) -> BusResult<Vec<TerrainGridTile>> {
    let r = res as usize;
    let ch = channels as usize;
    let rects = for_each_dirty_tile(res, tile, |x, y| {
        let base = (y * r + x) * ch;
        before[base..base + ch] != after[base..base + ch]
    });
    let mut out = Vec::with_capacity(rects.len());
    for (x, y, w, h) in rects {
        let mut raw = Vec::with_capacity(w as usize * h as usize * ch);
        for row in y..y + h {
            for col in x..x + w {
                let base = (row as usize * r + col as usize) * ch;
                raw.extend_from_slice(&before[base..base + ch]);
            }
        }
        out.push(TerrainGridTile {
            x,
            y,
            width: w,
            height: h,
            data: base64::engine::general_purpose::STANDARD.encode(raw),
        });
    }
    Ok(out)
}

fn restore_grid_tiles(
    terrain: &mut Terrain,
    grid: &str,
    _tile_size: u32,
    channels: u32,
    tiles: &[TerrainGridTile],
) -> BusResult<()> {
    let res = terrain.resolution;
    let r = res as usize;
    match grid {
        "heightmap" => {
            let mut heights = terrain.heights().map_err(terrain_cmd_error_ptr)?;
            for tile in tiles {
                let raw = base64::engine::general_purpose::STANDARD
                    .decode(tile.data.as_bytes())
                    .map_err(|_| {
                        terrain_cmd_error(
                            "TERRAIN_TILE",
                            "دادهٔ تکهٔ زمین معتبر نیست.",
                            "Terrain tile payload is not valid base64.",
                        )
                    })?;
                let expected = tile.width as usize * tile.height as usize * 4;
                if raw.len() != expected {
                    return Err(terrain_cmd_error(
                        "TERRAIN_TILE",
                        "اندازهٔ دادهٔ تکهٔ زمین با ابعادش نمی‌خونه.",
                        "Terrain tile payload size does not match its dimensions.",
                    ));
                }
                for row in 0..tile.height {
                    for col in 0..tile.width {
                        let x = (tile.x + col) as usize;
                        let y = (tile.y + row) as usize;
                        if x >= r || y >= r {
                            return Err(terrain_cmd_error(
                                "TERRAIN_TILE",
                                "تکهٔ زمین از محدودهٔ رزولوشن بیرونه.",
                                "Terrain tile is outside the grid resolution.",
                            ));
                        }
                        let off = ((row * tile.width + col) * 4) as usize;
                        let v = f32::from_le_bytes([
                            raw[off],
                            raw[off + 1],
                            raw[off + 2],
                            raw[off + 3],
                        ]);
                        heights[y * r + x] = v;
                    }
                }
            }
            terrain.heightmap = encode_f32_grid(res, res, &heights);
        }
        "splat" | "holes" => {
            let old_layers = terrain.layers.len();
            let ch = if grid == "splat" {
                channels as usize
            } else {
                1
            };
            if grid == "splat" && ch != old_layers {
                return Err(terrain_cmd_error(
                    "TERRAIN_TILE",
                    "تعداد کانال‌های رنگ زمین با لایه‌ها نمی‌خونه.",
                    "Terrain splat channels do not match layer count.",
                ));
            }
            let mut bytes = if grid == "splat" {
                terrain.splat(old_layers).map_err(terrain_cmd_error_ptr)?
            } else {
                terrain.holes().map_err(terrain_cmd_error_ptr)?
            };
            for tile in tiles {
                let raw = base64::engine::general_purpose::STANDARD
                    .decode(tile.data.as_bytes())
                    .map_err(|_| {
                        terrain_cmd_error(
                            "TERRAIN_TILE",
                            "دادهٔ تکهٔ زمین معتبر نیست.",
                            "Terrain tile payload is not valid base64.",
                        )
                    })?;
                let expected = tile.width as usize * tile.height as usize * ch;
                if raw.len() != expected {
                    return Err(terrain_cmd_error(
                        "TERRAIN_TILE",
                        "اندازهٔ دادهٔ تکهٔ زمین با ابعادش نمی‌خونه.",
                        "Terrain tile payload size does not match its dimensions.",
                    ));
                }
                for row in 0..tile.height {
                    for col in 0..tile.width {
                        let x = (tile.x + col) as usize;
                        let y = (tile.y + row) as usize;
                        if x >= r || y >= r {
                            return Err(terrain_cmd_error(
                                "TERRAIN_TILE",
                                "تکهٔ زمین از محدودهٔ رزولوشن بیرونه.",
                                "Terrain tile is outside the grid resolution.",
                            ));
                        }
                        let src = ((row * tile.width + col) * ch as u32) as usize;
                        let dst = (y * r + x) * ch;
                        bytes[dst..dst + ch].copy_from_slice(&raw[src..src + ch]);
                    }
                }
            }
            if grid == "splat" {
                terrain.splat = encode_u8_grid(res, res, old_layers as u32, &bytes);
            } else {
                terrain.holes = encode_u8_grid(res, res, 1, &bytes);
            }
        }
        other => {
            return Err(terrain_cmd_error(
                "TERRAIN_TILE",
                &format!("نوع شبکهٔ زمین «{other}» شناخته نشد."),
                &format!("Unknown terrain grid \"{other}\"."),
            ));
        }
    }
    Ok(())
}
