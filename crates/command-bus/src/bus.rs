use crate::audit::{AuditEntry, AuditLog};
use crate::command::{component_type_name, Command, TerrainGridTile};
use crate::diff::{compute_diff, Diff};
use crate::error::{BusError, BusResult};
use base64::Engine;
use ir::characters::{self, CharacterDef};
use ir::level;
use ir::lighting;
use ir::materials;
use ir::terrain::*;
use ir::types::*;
use ir::validate::{has_errors, validate_project, IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
        if self
            .commands
            .iter()
            .any(|c| c.is_confirmation_worthy(&self.base))
        {
            return true;
        }
        // Agent changes to global graphics settings are broad-scope and need
        // an explicit user confirmation; human edits stay one-step undoable.
        if self.actor.kind == "agent"
            && self.commands.iter().any(|c| {
                matches!(
                    c,
                    Command::SetPreset { .. }
                        | Command::SetPresetKeepAdvanced { .. }
                        | Command::SetAdvancedGraphics { .. }
                        | Command::ResetAdvancedGraphics {}
                        | Command::RemoveBehaviorCard { .. }
                        | Command::InsertCardRecipe { .. }
                        | Command::AddCard { .. }
                        | Command::RemoveCard { .. }
                        | Command::UpdateCard { .. }
                        | Command::ReorderCards { .. }
                        | Command::SetCardEnabled { .. }
                        | Command::SetCardBreakpoint { .. }
                        | Command::SetBehaviorRuntime { .. }
                        | Command::InsertSentence { .. }
                        | Command::SetSentence { .. }
                        | Command::AddVariable { .. }
                        | Command::UpdateVariable { .. }
                        | Command::RemoveVariable { .. }
                        | Command::SetHudConfig { .. }
                        | Command::SetMenus { .. }
                        | Command::SetSaveConfig { .. }
                        | Command::AddEnemyAgent { .. }
                        | Command::UpdateEnemyAgent { .. }
                        | Command::RemoveEnemyAgent { .. }
                        | Command::SetNavConfig { .. }
                        | Command::RebakeNav { .. }
                        | Command::SetAiDifficulty { .. }
                        | Command::SetCombatConfig { .. }
                        | Command::SetAnimConfig { .. }
                        | Command::SetCharacterConfig { .. }
                        | Command::CreateCharacter { .. }
                        | Command::UpdateCharacter { .. }
                        | Command::DeleteCharacter { .. }
                        | Command::SetFpsConfig { .. }
                        | Command::ApplyFpsTemplate { .. }
                        | Command::UpdateFpsTemplate {}
                        | Command::SetRacingConfig { .. }
                        | Command::ApplyRacingTemplate { .. }
                        | Command::UpdateRacingTemplate {}
                        | Command::SetAdventureConfig { .. }
                        | Command::ApplyAdventureTemplate { .. }
                        | Command::UpdateAdventureTemplate {}
                        | Command::SetPlatformerConfig { .. }
                        | Command::ApplyPlatformerTemplate { .. }
                        | Command::UpdatePlatformerTemplate {}
                        | Command::SetVfxConfig { .. }
                        | Command::ApplyVfxTemplate { .. }
                        | Command::UpdateVfxTemplate {}
                        | Command::SetAudioConfig { .. }
                        | Command::ApplyAudioTemplate { .. }
                        | Command::UpdateAudioTemplate {}
                        | Command::SetCutsceneConfig { .. }
                        | Command::ApplyCutsceneTemplate { .. }
                        | Command::BuildCutsceneFromDescription { .. }
                        | Command::UpdateCutsceneTemplate {}
                        | Command::SetCoopConfig { .. }
                        | Command::ApplyCoopTemplate { .. }
                        | Command::ConvertSceneToCoop { .. }
                        | Command::UpdateCoopTemplate {}
                        | Command::SetAgentConfig { .. }
                        | Command::UpdateAgentPlan { .. }
                ) || matches!(
                    c,
                    Command::AddBehaviorCard { behavior } | Command::SetBehaviorCard { behavior }
                        if !behavior.cards.is_empty()
                )
            })
        {
            return true;
        }
        false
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
            prev_hash: String::new(),
            entry_hash: String::new(),
            licence_summary: self
                .commands
                .iter()
                .flat_map(|c| match c {
                    Command::InstallAsset { asset } => vec![format!(
                        "{} · {} · {} · {}",
                        asset.id, asset.source_url, asset.licence, asset.hash
                    )],
                    Command::SetPlugins { plugins } => plugins
                        .installed
                        .iter()
                        .map(|p| {
                            format!(
                                "{} · {} · {} · {}",
                                p.manifest.id, p.manifest.source_url, p.manifest.licence, p.sha256
                            )
                        })
                        .collect(),
                    _ => Vec::new(),
                })
                .collect(),
            source: self
                .commands
                .iter()
                .find_map(|c| match c {
                    Command::InstallAsset { asset } => Some(asset.source_url.clone()),
                    Command::SetPlugins { plugins } => plugins
                        .installed
                        .iter()
                        .find(|p| p.installed_by != "revoke")
                        .map(|p| p.manifest.source_url.clone()),
                    _ => None,
                })
                .unwrap_or_default(),
            licence: self
                .commands
                .iter()
                .find_map(|c| match c {
                    Command::InstallAsset { asset } => Some(asset.licence.clone()),
                    Command::SetPlugins { plugins } => plugins
                        .installed
                        .iter()
                        .find(|p| p.installed_by != "revoke")
                        .map(|p| p.manifest.licence.clone()),
                    _ => None,
                })
                .unwrap_or_default(),
            asset_hash: self
                .commands
                .iter()
                .find_map(|c| match c {
                    Command::InstallAsset { asset } => Some(asset.hash.clone()),
                    Command::SetPlugins { plugins } => plugins
                        .installed
                        .iter()
                        .find(|p| p.installed_by != "revoke")
                        .map(|p| p.sha256.clone()),
                    _ => None,
                })
                .unwrap_or_default(),
            tier: if self.actor.kind == "agent" {
                ir::agent_tools::commands_tier(
                    &self
                        .commands
                        .iter()
                        .map(|c| c.kind().to_string())
                        .collect::<Vec<_>>(),
                )
                .to_string()
            } else {
                "user".to_string()
            },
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
            prev_hash: String::new(),
            entry_hash: String::new(),
            licence_summary: Vec::new(),
            source: String::new(),
            licence: String::new(),
            asset_hash: String::new(),
            tier: "system".into(),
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
            prev_hash: String::new(),
            entry_hash: String::new(),
            licence_summary: Vec::new(),
            source: String::new(),
            licence: String::new(),
            asset_hash: String::new(),
            tier: "system".into(),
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
fn character_cmd_error(code: &str, fa: &str, en: &str) -> BusError {
    BusError::new(
        code,
        fa,
        en,
        "شناسه و تنظیمات شخصیت رو بررسی کن و دوباره تلاش کن.",
        "Check the character id and settings, then try again.",
    )
}

fn character_descendants(scene: &Scene, root_id: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    out.insert(root_id.to_string());
    loop {
        let mut added = false;
        for n in &scene.nodes {
            if let Some(pid) = &n.parent_id {
                if out.contains(pid) && !out.contains(&n.id) {
                    out.insert(n.id.clone());
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }
    out
}

fn sync_character_scene(project: &mut Project, def: &CharacterDef) -> BusResult<()> {
    let Some(si) = project
        .scenes
        .iter()
        .position(|s| s.nodes.iter().any(|n| n.id == def.node_id))
    else {
        return Err(character_cmd_error(
            "CHAR_NODE_MISSING",
            "جسم شخصیت در صحنه پیدا نشد.",
            "The character entity was not found in the scene.",
        ));
    };
    let scene = &mut project.scenes[si];
    let Some(ni) = scene.nodes.iter().position(|n| n.id == def.node_id) else {
        return Err(character_cmd_error(
            "CHAR_NODE_MISSING",
            "جسم شخصیت در صحنه پیدا نشد.",
            "The character entity was not found in the scene.",
        ));
    };
    {
        let node = &mut scene.nodes[ni];
        node.tags.retain(|t| {
            t != "hero" && t != "enemy" && t != "npc" && t != "procedural" && t != "imported"
        });
        node.tags.push(def.preset.clone());
        node.tags.push(def.kind.clone());
        for comp in &mut node.components {
            match comp {
                Component::Mesh {
                    shape: MeshShape::Capsule { radius, height },
                } => {
                    *radius = (def.capsule.radius * 0.78).max(0.12);
                    *height = def.capsule.height.max(0.4);
                }
                Component::Mesh { .. } => {}
                Component::Material {
                    color, roughness, ..
                } => {
                    *color = def.colors.skin.clone();
                    *roughness = 0.68;
                }
                Component::Collider {
                    shape,
                    size,
                    radius,
                    height,
                    ..
                } => {
                    *shape = "capsule".into();
                    *radius = def.capsule.radius;
                    *height = def.capsule.height;
                    *size = [
                        def.capsule.radius * 2.0,
                        def.capsule.height,
                        def.capsule.radius * 2.0,
                    ];
                }
                _ => {}
            }
        }
    }
    if def.kind == "procedural" && !def.outfit_prefab_id.is_empty() {
        let outfit = characters::outfit_instance_node(def);
        if let Some(oi) = scene.nodes.iter().position(|n| n.id == outfit.id) {
            scene.nodes[oi] = outfit;
        } else {
            scene.nodes.push(outfit);
        }
    } else if def.kind == "imported" {
        let outfit_id = format!("{}-outfit", def.node_id);
        scene.nodes.retain(|n| n.id != outfit_id);
    }
    Ok(())
}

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
        Command::RemoveCardFromStack {
            behavior_id,
            card_id,
        } => {
            let idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        format!("پشتهٔ کارت «{behavior_id}» پیدا نشد."),
                        format!("Card stack \"{behavior_id}\" was not found."),
                        "فهرست کارت‌ها رو تازه کن.",
                        "Refresh the card list.",
                    )
                })?;
            let old = project.behaviors[idx].clone();
            let pos = project.behaviors[idx]
                .cards
                .iter()
                .position(|c| &c.id == card_id)
                .ok_or_else(|| {
                    BusError::new(
                        "CARD_NOT_FOUND",
                        format!("کارت «{card_id}» در این پشته پیدا نشد."),
                        format!("Card \"{card_id}\" was not found in this stack."),
                        "فهرست کارت‌ها رو تازه کن.",
                        "Refresh the card list.",
                    )
                })?;
            project.behaviors[idx].cards.remove(pos);
            ir::sentences::sync_behavior_sentences(project);
            Ok(vec![Command::RestoreBehaviorExact { behavior: old }])
        }
        Command::InsertCardRecipe {
            recipe_id,
            target_node_id,
            seed,
        } => {
            let behavior = ir::cards::build_recipe_behavior(recipe_id, target_node_id, seed)
                .ok_or_else(|| {
                    BusError::new(
                        "CARD_RECIPE_UNKNOWN",
                        format!("دستور کارت «{recipe_id}» شناخته نشد."),
                        format!("Card recipe \"{recipe_id}\" was not found."),
                        "از فهرست دستورهای آماده یکی رو انتخاب کن.",
                        "Pick one of the starter recipes from the list.",
                    )
                })?;
            if project.behaviors.iter().any(|b| b.id == behavior.id) {
                return Err(BusError::new(
                    "DUPLICATE_BEHAVIOR_ID",
                    "این دفتر کارت از قبل هست.",
                    "This behavior card stack already exists.",
                    "دوباره با شناسهٔ تازه امتحان کن.",
                    "Try again with a fresh seed.",
                ));
            }
            let target_exists = project
                .scenes
                .iter()
                .any(|s| s.nodes.iter().any(|n| n.id == *target_node_id))
                || project
                    .prefabs
                    .iter()
                    .any(|p| p.nodes.iter().any(|n| n.id == *target_node_id));
            if !target_exists {
                return Err(BusError::new(
                    "CARD_TARGET_MISSING",
                    "جسمی که کارت روش می‌شینه پیدا نشد.",
                    "The target entity for the card stack was not found.",
                    "یک جسم موجود در صحنه انتخاب کن.",
                    "Pick an existing entity in the scene.",
                ));
            }
            project.behaviors.push(behavior.clone());
            Ok(vec![Command::RemoveBehaviorCard {
                behavior_id: behavior.id,
            }])
        }
        Command::AddCard {
            behavior_id,
            card,
            index,
        } => {
            let b_idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "دفتر کارت پیدا نشد.",
                        "That behavior card stack was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let old = project.behaviors[b_idx].clone();
            if project.behaviors[b_idx]
                .cards
                .iter()
                .any(|c| c.id == card.id)
            {
                return Err(BusError::new(
                    "CARD_ID_DUPLICATE",
                    "این کارت با همین شناسه در دفتر هست.",
                    "A card with this id already exists in the stack.",
                    "یک کارت تازه اضافه کن.",
                    "Add a fresh card.",
                ));
            }
            let at = index
                .unwrap_or(project.behaviors[b_idx].cards.len())
                .min(project.behaviors[b_idx].cards.len());
            project.behaviors[b_idx].cards.insert(at, card.clone());
            ir::sentences::sync_behavior_sentences(project);
            Ok(vec![Command::RestoreBehaviorExact { behavior: old }])
        }
        Command::RemoveCard {
            behavior_id,
            card_id,
        } => {
            let b_idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "دفتر کارت پیدا نشد.",
                        "That behavior card stack was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let old = project.behaviors[b_idx].clone();
            let idx = project.behaviors[b_idx]
                .cards
                .iter()
                .position(|c| &c.id == card_id)
                .ok_or_else(|| {
                    BusError::new(
                        "CARD_NOT_FOUND",
                        "کارت موردنظر در این دفتر نیست.",
                        "That card is not in this stack.",
                        "فهرست کارت‌ها رو تازه کن.",
                        "Refresh the card stack.",
                    )
                })?;
            project.behaviors[b_idx].cards.remove(idx);
            ir::sentences::sync_behavior_sentences(project);
            Ok(vec![Command::RestoreBehaviorExact { behavior: old }])
        }
        Command::UpdateCard { behavior_id, card } => {
            let b_idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "دفتر کارت پیدا نشد.",
                        "That behavior card stack was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let old = project.behaviors[b_idx].clone();
            let slot = project.behaviors[b_idx]
                .cards
                .iter_mut()
                .find(|c| c.id == card.id)
                .ok_or_else(|| {
                    BusError::new(
                        "CARD_NOT_FOUND",
                        "کارت موردنظر در این دفتر نیست.",
                        "That card is not in this stack.",
                        "فهرست کارت‌ها رو تازه کن.",
                        "Refresh the card stack.",
                    )
                })?;
            *slot = card.clone();
            ir::sentences::sync_behavior_sentences(project);
            Ok(vec![Command::RestoreBehaviorExact { behavior: old }])
        }
        Command::ReorderCards {
            behavior_id,
            card_ids,
        } => {
            let b_idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "دفتر کارت پیدا نشد.",
                        "That behavior card stack was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let old = project.behaviors[b_idx].clone();
            let old_ids: Vec<String> = project.behaviors[b_idx]
                .cards
                .iter()
                .map(|c| c.id.clone())
                .collect();
            let old_set: BTreeSet<&str> = old_ids.iter().map(|s| s.as_str()).collect();
            let new_set: BTreeSet<&str> = card_ids.iter().map(|s| s.as_str()).collect();
            if old_set != new_set || card_ids.len() != old_ids.len() {
                return Err(BusError::new(
                    "CARD_REORDER",
                    "ترتیب تازه باید دقیقاً همهٔ کارت‌های همین دفتر رو داشته باشه.",
                    "The new order must contain exactly the cards of this stack.",
                    "فهرست کارت‌ها رو تازه کن و دوباره بچین.",
                    "Refresh the stack and reorder again.",
                ));
            }
            let mut old_cards = project.behaviors[b_idx].cards.clone();
            let mut new_cards = Vec::with_capacity(card_ids.len());
            for id in card_ids {
                let pos = old_cards.iter().position(|c| &c.id == id).ok_or_else(|| {
                    BusError::new(
                        "CARD_REORDER",
                        "یکی از کارت‌های ترتیب تازه پیدا نشد.",
                        "One card in the new order was not found.",
                        "فهرست کارت‌ها رو تازه کن.",
                        "Refresh the stack.",
                    )
                })?;
                new_cards.push(old_cards.remove(pos));
            }
            project.behaviors[b_idx].cards = new_cards;
            ir::sentences::sync_behavior_sentences(project);
            Ok(vec![Command::RestoreBehaviorExact { behavior: old }])
        }
        Command::SetCardEnabled {
            behavior_id,
            card_id,
            enabled,
        } => {
            let b_idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "دفتر کارت پیدا نشد.",
                        "That behavior card stack was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let old_behavior = project.behaviors[b_idx].clone();
            let card = project.behaviors[b_idx]
                .cards
                .iter_mut()
                .find(|c| &c.id == card_id)
                .ok_or_else(|| {
                    BusError::new(
                        "CARD_NOT_FOUND",
                        "کارت موردنظر در این دفتر نیست.",
                        "That card is not in this stack.",
                        "فهرست کارت‌ها رو تازه کن.",
                        "Refresh the card stack.",
                    )
                })?;
            card.enabled = *enabled;
            ir::sentences::sync_behavior_sentences(project);
            Ok(vec![Command::RestoreBehaviorExact {
                behavior: old_behavior,
            }])
        }
        Command::SetCardBreakpoint {
            behavior_id,
            card_id,
            breakpoint,
        } => {
            let b_idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "دفتر کارت پیدا نشد.",
                        "That behavior card stack was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let old_behavior = project.behaviors[b_idx].clone();
            let card = project.behaviors[b_idx]
                .cards
                .iter_mut()
                .find(|c| &c.id == card_id)
                .ok_or_else(|| {
                    BusError::new(
                        "CARD_NOT_FOUND",
                        "کارت موردنظر در این دفتر نیست.",
                        "That card is not in this stack.",
                        "فهرست کارت‌ها رو تازه کن.",
                        "Refresh the card stack.",
                    )
                })?;
            card.breakpoint = *breakpoint;
            Ok(vec![Command::RestoreBehaviorExact {
                behavior: old_behavior,
            }])
        }
        Command::SetBehaviorRuntime {
            behavior_id,
            enabled,
            once,
            cooldown_secs,
            priority,
        } => {
            let b_idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "دفتر کارت پیدا نشد.",
                        "That behavior card stack was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let old = project.behaviors[b_idx].clone();
            if let Some(v) = enabled {
                project.behaviors[b_idx].enabled = *v;
            }
            if let Some(v) = once {
                project.behaviors[b_idx].once = *v;
            }
            if let Some(v) = cooldown_secs {
                project.behaviors[b_idx].cooldown_secs = *v;
            }
            if let Some(v) = priority {
                project.behaviors[b_idx].priority = *v;
            }
            Ok(vec![Command::RestoreBehaviorExact { behavior: old }])
        }
        Command::InsertSentence {
            template_id,
            slots,
            seed,
        } => {
            let behavior =
                ir::sentences::build_sentence_behavior(project, template_id, slots, seed).map_err(
                    |e| {
                        BusError::new(
                            &e.code,
                            e.message_fa,
                            e.message_en,
                            "جای خالی‌های جمله رو درست کن و دوباره امتحان کن.",
                            "Fix the sentence slots and try again.",
                        )
                    },
                )?;
            if project.behaviors.iter().any(|b| b.id == behavior.id) {
                return Err(BusError::new(
                    "DUPLICATE_BEHAVIOR_ID",
                    "این جمله از قبل به بازی اضافه شده.",
                    "This sentence already exists in the game.",
                    "دوباره با دانهٔ تازه امتحان کن.",
                    "Try again with a fresh seed.",
                ));
            }
            project.behaviors.push(behavior.clone());
            Ok(vec![Command::RemoveBehaviorCard {
                behavior_id: behavior.id,
            }])
        }
        Command::SetSentence {
            behavior_id,
            template_id,
            slots,
        } => {
            let b_idx = project
                .behaviors
                .iter()
                .position(|b| &b.id == behavior_id)
                .ok_or_else(|| {
                    BusError::new(
                        "BEHAVIOR_NOT_FOUND",
                        "دفتر کارت پیدا نشد.",
                        "That behavior card stack was not found.",
                        "فهرست رفتارها رو تازه کن.",
                        "Refresh the behavior list.",
                    )
                })?;
            let old = project.behaviors[b_idx].clone();
            let mut built =
                ir::sentences::build_sentence_behavior(project, template_id, slots, behavior_id)
                    .map_err(|e| {
                        BusError::new(
                            &e.code,
                            e.message_fa,
                            e.message_en,
                            "جای خالی‌های جمله رو درست کن و دوباره امتحان کن.",
                            "Fix the sentence slots and try again.",
                        )
                    })?;
            built.id = behavior_id.clone();
            // Re-key card ids to the preserved behavior id to avoid stale ids.
            for (i, c) in built.cards.iter_mut().enumerate() {
                c.id = format!("c{}", i + 1);
            }
            project.behaviors[b_idx] = built;
            Ok(vec![Command::RestoreBehaviorExact { behavior: old }])
        }
        Command::RestoreBehaviorExact { behavior } => {
            let Some(idx) = project.behaviors.iter().position(|b| b.id == behavior.id) else {
                return Err(BusError::new(
                    "BEHAVIOR_NOT_FOUND",
                    "دفتر کارت پیدا نشد.",
                    "That behavior card stack was not found.",
                    "فهرست رفتارها رو تازه کن.",
                    "Refresh the behavior list.",
                ));
            };
            project.behaviors[idx] = behavior.clone();
            Ok(vec![Command::RestoreBehaviorExact {
                behavior: project.behaviors[idx].clone(),
            }])
        }
        Command::AddVariable { variable } => {
            if project
                .state_ui
                .variables
                .iter()
                .any(|v| v.id == variable.id)
                || project
                    .state_ui
                    .variables
                    .iter()
                    .any(|v| v.name == variable.name)
            {
                return Err(BusError::new(
                    "VARIABLE_DUPLICATE",
                    "این متغیر از قبل هست یا اسمش تکراریه.",
                    "This variable already exists or its name is duplicated.",
                    "یک اسم تازه انتخاب کن.",
                    "Pick a fresh name.",
                ));
            }
            project.state_ui.variables.push(variable.clone());
            Ok(vec![Command::RemoveVariable {
                variable_id: variable.id.clone(),
            }])
        }
        Command::UpdateVariable { variable } => {
            let idx = project
                .state_ui
                .variables
                .iter()
                .position(|v| v.id == variable.id)
                .ok_or_else(|| {
                    BusError::new(
                        "VARIABLE_NOT_FOUND",
                        "این متغیر پیدا نشد.",
                        "That variable was not found.",
                        "فهرست متغیرها رو تازه کن.",
                        "Refresh the variable list.",
                    )
                })?;
            let old = std::mem::replace(&mut project.state_ui.variables[idx], variable.clone());
            Ok(vec![Command::UpdateVariable { variable: old }])
        }
        Command::RemoveVariable { variable_id } => {
            let idx = project
                .state_ui
                .variables
                .iter()
                .position(|v| &v.id == variable_id)
                .ok_or_else(|| {
                    BusError::new(
                        "VARIABLE_NOT_FOUND",
                        "این متغیر پیدا نشد.",
                        "That variable was not found.",
                        "فهرست متغیرها رو تازه کن.",
                        "Refresh the variable list.",
                    )
                })?;
            let removed = project.state_ui.variables.remove(idx);
            Ok(vec![Command::AddVariable { variable: removed }])
        }
        Command::SetHudConfig { hud } => {
            let old = std::mem::replace(&mut project.state_ui.hud, hud.clone());
            Ok(vec![Command::SetHudConfig { hud: old }])
        }
        Command::SetMenus { menus } => {
            let old = std::mem::replace(&mut project.state_ui.menus, menus.clone());
            Ok(vec![Command::SetMenus { menus: old }])
        }
        Command::SetSaveConfig { save } => {
            let old = std::mem::replace(&mut project.state_ui.save, save.clone());
            Ok(vec![Command::SetSaveConfig { save: old }])
        }
        Command::AddEnemyAgent { enemy } => {
            if project.ai.enemies.iter().any(|e| e.id == enemy.id) {
                return Err(BusError::new(
                    "AI_ENEMY_DUPLICATE",
                    "این دشمن از قبل هست یا شناسه‌اش تکراریه.",
                    "This enemy already exists or its id is duplicated.",
                    "یک شناسهٔ تازه انتخاب کن.",
                    "Pick a fresh id.",
                ));
            }
            if project
                .ai
                .enemies
                .iter()
                .any(|e| e.node_id == enemy.node_id)
            {
                return Err(BusError::new(
                    "AI_ENEMY_NODE_TAKEN",
                    "این جسم از قبل مغز دشمن داره.",
                    "This entity already has an enemy brain.",
                    "برای دشمن جدید یک جسم تازه انتخاب کن.",
                    "Pick another entity for the new enemy.",
                ));
            }
            project.ai.enemies.push(enemy.clone());
            Ok(vec![Command::RemoveEnemyAgent {
                enemy_id: enemy.id.clone(),
            }])
        }
        Command::UpdateEnemyAgent { enemy } => {
            let idx = project
                .ai
                .enemies
                .iter()
                .position(|e| e.id == enemy.id)
                .ok_or_else(|| {
                    BusError::new(
                        "AI_ENEMY_NOT_FOUND",
                        "این دشمن پیدا نشد.",
                        "That enemy was not found.",
                        "فهرست دشمن‌ها رو تازه کن.",
                        "Refresh the enemy list.",
                    )
                })?;
            let old = std::mem::replace(&mut project.ai.enemies[idx], enemy.clone());
            Ok(vec![Command::UpdateEnemyAgent { enemy: old }])
        }
        Command::RemoveEnemyAgent { enemy_id } => {
            let idx = project
                .ai
                .enemies
                .iter()
                .position(|e| &e.id == enemy_id)
                .ok_or_else(|| {
                    BusError::new(
                        "AI_ENEMY_NOT_FOUND",
                        "این دشمن پیدا نشد.",
                        "That enemy was not found.",
                        "فهرست دشمن‌ها رو تازه کن.",
                        "Refresh the enemy list.",
                    )
                })?;
            let removed = project.ai.enemies.remove(idx);
            Ok(vec![Command::AddEnemyAgent { enemy: removed }])
        }
        Command::SetNavConfig { nav } => {
            let old = std::mem::replace(&mut project.ai.nav, nav.clone());
            Ok(vec![Command::SetNavConfig { nav: old }])
        }
        Command::RebakeNav { scene_id } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let scene_snapshot = project.scenes[si].clone();
            let nav_snapshot = project.ai.nav.clone();
            let sig = ir::ai::navmesh_signature(project, &scene_snapshot, &nav_snapshot);
            let old = std::mem::replace(&mut project.ai.nav, nav_snapshot);
            project.ai.nav.baked_signature = sig;
            Ok(vec![Command::SetNavConfig { nav: old }])
        }
        Command::SetAiDifficulty { difficulty } => {
            let old = std::mem::replace(&mut project.ai.difficulty, difficulty.clone());
            Ok(vec![Command::SetAiDifficulty { difficulty: old }])
        }
        Command::SetCombatConfig { combat } => {
            let old = std::mem::replace(&mut project.combat, combat.clone());
            Ok(vec![Command::SetCombatConfig { combat: old }])
        }
        Command::SetAnimConfig { anim } => {
            let old = std::mem::replace(&mut project.anim, anim.clone());
            Ok(vec![Command::SetAnimConfig { anim: old }])
        }
        Command::SetCharacterConfig { characters: next } => {
            let old = std::mem::replace(&mut project.characters, next.clone());
            Ok(vec![Command::SetCharacterConfig { characters: old }])
        }
        Command::CreateCharacter {
            scene_id,
            character,
            position,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let mut def = character.clone();
            if !characters::CHARACTER_KINDS.contains(&def.kind.as_str()) {
                let fa = format!("نوع شخصیت «{}» شناخته نشد.", def.kind);
                let en = format!("Character kind \"{}\" is not recognised.", def.kind);
                return Err(character_cmd_error("CHAR_KIND", &fa, &en));
            }
            if def.id.trim().is_empty()
                || project.characters.characters.iter().any(|c| c.id == def.id)
            {
                return Err(character_cmd_error(
                    "CHAR_ID",
                    "شناسهٔ شخصیت خالی یا تکراریه.",
                    "The character id is empty or duplicated.",
                ));
            }
            if def.node_id.trim().is_empty()
                || project.scenes[si].nodes.iter().any(|n| n.id == def.node_id)
            {
                return Err(character_cmd_error(
                    "CHAR_NODE",
                    "جسم صحنه برای شخصیت خالیه یا شناسه‌اش تکراریه.",
                    "The character's scene entity id is empty or already exists.",
                ));
            }
            if !position.iter().all(|v| v.is_finite()) {
                return Err(character_cmd_error(
                    "CHAR_POSITION",
                    "جای شخصیت معتبر نیست.",
                    "The character position is invalid.",
                ));
            }
            let old_config = project.characters.clone();
            let mut added_prefabs = Vec::new();
            if def.kind == "procedural" {
                if !characters::OUTFIT_STYLES.contains(&def.outfit_style.as_str()) {
                    let fa = format!("سبک لباس «{}» شناخته نشد.", def.outfit_style);
                    let en = format!("Outfit style \"{}\" is not recognised.", def.outfit_style);
                    return Err(character_cmd_error("CHAR_OUTFIT", &fa, &en));
                }
                def.outfit_prefab_id = format!("outfit-{}", def.outfit_style);
                characters::refit_procedural(&mut def);
                for prefab in characters::builtin_outfit_prefabs() {
                    if !project.prefabs.iter().any(|p| p.id == prefab.id) {
                        added_prefabs.push(prefab.id.clone());
                        project.prefabs.push(prefab);
                    }
                }
            }
            let node = characters::character_scene_node(&def, *position);
            project.scenes[si].nodes.push(node);
            project.scenes[si].root_node_ids.push(def.node_id.clone());
            if def.kind == "procedural" {
                project.scenes[si]
                    .nodes
                    .push(characters::outfit_instance_node(&def));
            }
            project.characters.characters.push(def.clone());
            let mut inv = vec![Command::SetCharacterConfig {
                characters: old_config,
            }];
            inv.push(Command::DeleteNodes {
                scene_id: Some(project.scenes[si].id.clone()),
                node_ids: vec![def.node_id.clone()],
            });
            for prefab_id in added_prefabs {
                inv.push(Command::RemovePrefabDef { prefab_id });
            }
            Ok(inv)
        }
        Command::UpdateCharacter { character } => {
            let old = project
                .characters
                .character(&character.id)
                .cloned()
                .ok_or_else(|| {
                    character_cmd_error(
                        "CHAR_NOT_FOUND",
                        "این شخصیت پیدا نشد.",
                        "That character was not found.",
                    )
                })?;
            if old.node_id != character.node_id {
                return Err(character_cmd_error(
                    "CHAR_NODE_IMMUTABLE",
                    "جسم صحنهٔ شخصیت رو نمی‌شه عوض کرد؛ شخصیت تازه بساز.",
                    "A character's scene entity cannot be changed; create a new character instead.",
                ));
            }
            if old.kind != character.kind {
                return Err(character_cmd_error(
                    "CHAR_KIND_IMMUTABLE",
                    "نوع شخصیت (ساخته‌شده یا واردشده) رو نمی‌شه عوض کرد.",
                    "A character's kind (procedural or imported) cannot be changed.",
                ));
            }
            let mut def = character.clone();
            let mut added_prefabs = Vec::new();
            if def.kind == "procedural" {
                if !characters::OUTFIT_STYLES.contains(&def.outfit_style.as_str()) {
                    let fa = format!("سبک لباس «{}» شناخته نشد.", def.outfit_style);
                    let en = format!("Outfit style \"{}\" is not recognised.", def.outfit_style);
                    return Err(character_cmd_error("CHAR_OUTFIT", &fa, &en));
                }
                def.outfit_prefab_id = format!("outfit-{}", def.outfit_style);
                characters::refit_procedural(&mut def);
                if !project.prefabs.iter().any(|p| p.id == def.outfit_prefab_id) {
                    if let Some(prefab) = characters::outfit_prefab(&def.outfit_style) {
                        added_prefabs.push(prefab.id.clone());
                        project.prefabs.push(prefab);
                    }
                }
            }
            let idx = project
                .characters
                .characters
                .iter()
                .position(|c| c.id == def.id)
                .unwrap();
            project.characters.characters[idx] = def.clone();
            sync_character_scene(project, &def)?;
            let mut inv = Vec::new();
            for prefab_id in added_prefabs {
                inv.push(Command::RemovePrefabDef { prefab_id });
            }
            inv.push(Command::UpdateCharacter { character: old });
            Ok(inv)
        }
        Command::SetFpsConfig { fps } => {
            let old = std::mem::replace(&mut project.fps, fps.clone());
            Ok(vec![Command::SetFpsConfig { fps: old }])
        }
        Command::ApplyFpsTemplate { variant } => {
            if !ir::fps::FPS_VARIANTS.contains(&variant.as_str()) {
                return Err(character_cmd_error(
                    "FPS_TEMPLATE_VARIANT",
                    &format!("حالت قالب FPS «{variant}» شناخته نشد."),
                    &format!("FPS template variant \"{variant}\" is not recognised."),
                ));
            }
            if project.scenes.is_empty() {
                return Err(character_cmd_error(
                    "NO_SCENE",
                    "برای قالب FPS اول یک صحنه لازمه.",
                    "The FPS template needs a scene first.",
                ));
            }
            let scene_index = 0usize;
            let scene_id = project.scenes[scene_index].id.clone();
            let build = ir::fps::build_fps_template(&scene_id, &project.id, variant);
            let old_scene = std::mem::replace(&mut project.scenes[scene_index], build.scene);
            let old_behaviors = std::mem::take(&mut project.behaviors);
            let old_combat = std::mem::replace(&mut project.combat, build.combat);
            let old_ai = std::mem::replace(&mut project.ai, build.ai);
            let old_state_ui = std::mem::replace(&mut project.state_ui, build.state_ui);
            let old_anim = std::mem::replace(&mut project.anim, build.anim);
            let old_fps = std::mem::replace(&mut project.fps, build.fps);
            let old_origin = std::mem::replace(
                &mut project.template_origin,
                format!("fps-{variant}-v{}", ir::fps::FPS_TEMPLATE_VERSION),
            );
            Ok(vec![Command::RestoreFpsTemplateSnapshot {
                scene_index,
                scene: old_scene,
                behaviors: old_behaviors,
                combat: old_combat,
                ai: old_ai,
                state_ui: old_state_ui,
                anim: old_anim,
                fps: old_fps,
                template_origin: old_origin,
            }])
        }
        Command::UpdateFpsTemplate {} => {
            let old = project.fps.clone();
            let changes = ir::fps::upgrade_template_preserving_edits(project);
            if changes.is_empty() {
                return Ok(vec![]);
            }
            Ok(vec![Command::SetFpsConfig { fps: old }])
        }
        Command::SetRacingConfig { racing } => {
            let old = std::mem::replace(&mut project.racing, racing.clone());
            Ok(vec![Command::SetRacingConfig { racing: old }])
        }
        Command::ApplyRacingTemplate { variant, seed } => {
            if variant != "circuit" && !variant.is_empty() {
                return Err(character_cmd_error(
                    "RACE_TEMPLATE_VARIANT",
                    &format!("حالت قالب مسابقه «{variant}» شناخته نشد."),
                    &format!("Racing template variant \"{variant}\" is not recognised."),
                ));
            }
            if project.scenes.is_empty() {
                return Err(character_cmd_error(
                    "NO_SCENE",
                    "برای قالب مسابقه اول یک صحنه لازمه.",
                    "The racing template needs a scene first.",
                ));
            }
            let scene_index = 0usize;
            let scene_id = project.scenes[scene_index].id.clone();
            let build = ir::racing::build_racing_template(
                &scene_id,
                &project.id,
                "circuit",
                seed.unwrap_or(23),
            );
            let old_scene = std::mem::replace(&mut project.scenes[scene_index], build.scene);
            let old_behaviors = std::mem::take(&mut project.behaviors);
            let old_combat = std::mem::take(&mut project.combat);
            let old_ai = std::mem::take(&mut project.ai);
            let old_state_ui = std::mem::replace(&mut project.state_ui, build.state_ui);
            let old_anim = std::mem::take(&mut project.anim);
            let old_characters = std::mem::take(&mut project.characters);
            let old_fps = std::mem::take(&mut project.fps);
            let old_racing = std::mem::replace(&mut project.racing, build.racing);
            let old_origin = std::mem::replace(
                &mut project.template_origin,
                format!("racing-circuit-v{}", ir::racing::RACING_TEMPLATE_VERSION),
            );
            Ok(vec![Command::RestoreRacingTemplateSnapshot {
                scene_index,
                scene: old_scene,
                behaviors: old_behaviors,
                combat: old_combat,
                ai: old_ai,
                state_ui: old_state_ui,
                anim: old_anim,
                characters: old_characters,
                fps: old_fps,
                racing: old_racing,
                template_origin: old_origin,
            }])
        }
        Command::UpdateRacingTemplate {} => {
            let old = project.racing.clone();
            let changes = ir::racing::upgrade_racing_template_preserving_edits(project);
            if changes.is_empty() {
                return Ok(vec![]);
            }
            Ok(vec![Command::SetRacingConfig { racing: old }])
        }
        Command::RestoreRacingTemplateSnapshot {
            scene_index,
            scene,
            behaviors,
            combat,
            ai,
            state_ui,
            anim,
            characters,
            fps,
            racing,
            template_origin,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.behaviors = behaviors.clone();
            project.combat = combat.clone();
            project.ai = ai.clone();
            project.state_ui = state_ui.clone();
            project.anim = anim.clone();
            project.characters = characters.clone();
            project.fps = fps.clone();
            project.racing = racing.clone();
            project.template_origin = template_origin.clone();
            Ok(Vec::new())
        }
        Command::SetAdventureConfig { adventure } => {
            let old = std::mem::replace(&mut project.adventure, adventure.clone());
            Ok(vec![Command::SetAdventureConfig { adventure: old }])
        }
        Command::ApplyAdventureTemplate { variant, seed } => {
            if variant != "village" && !variant.is_empty() {
                return Err(character_cmd_error(
                    "ADVENTURE_TEMPLATE_VARIANT",
                    &format!("حالت قالب ماجراجویی «{variant}» شناخته نشد."),
                    &format!("Adventure template variant \"{variant}\" is not recognised."),
                ));
            }
            if project.scenes.is_empty() {
                return Err(character_cmd_error(
                    "NO_SCENE",
                    "برای قالب ماجراجویی اول یک صحنه لازمه.",
                    "The adventure template needs a scene first.",
                ));
            }
            let scene_index = 0usize;
            let scene_id = project.scenes[scene_index].id.clone();
            let build = ir::adventure::build_adventure_template(
                &scene_id,
                &project.id,
                "village",
                seed.unwrap_or(24),
            );
            let old_scene = std::mem::replace(&mut project.scenes[scene_index], build.scene);
            let old_behaviors = std::mem::take(&mut project.behaviors);
            let old_combat = std::mem::take(&mut project.combat);
            let old_ai = std::mem::take(&mut project.ai);
            let old_state_ui = std::mem::replace(&mut project.state_ui, build.state_ui);
            let old_anim = std::mem::take(&mut project.anim);
            let old_characters = std::mem::take(&mut project.characters);
            let old_fps = std::mem::take(&mut project.fps);
            let old_racing = std::mem::take(&mut project.racing);
            let old_adventure = std::mem::replace(&mut project.adventure, build.adventure);
            let old_origin = std::mem::replace(
                &mut project.template_origin,
                format!(
                    "adventure-village-v{}",
                    ir::adventure::ADVENTURE_TEMPLATE_VERSION
                ),
            );
            Ok(vec![Command::RestoreAdventureTemplateSnapshot {
                scene_index,
                scene: old_scene,
                behaviors: old_behaviors,
                combat: old_combat,
                ai: old_ai,
                state_ui: old_state_ui,
                anim: old_anim,
                characters: old_characters,
                fps: old_fps,
                racing: old_racing,
                adventure: old_adventure,
                template_origin: old_origin,
            }])
        }
        Command::UpdateAdventureTemplate {} => {
            let old = project.adventure.clone();
            let changes = ir::adventure::upgrade_adventure_template_preserving_edits(project);
            if changes.is_empty() {
                return Ok(vec![]);
            }
            Ok(vec![Command::SetAdventureConfig { adventure: old }])
        }
        Command::RestoreAdventureTemplateSnapshot {
            scene_index,
            scene,
            behaviors,
            combat,
            ai,
            state_ui,
            anim,
            characters,
            fps,
            racing,
            adventure,
            template_origin,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.behaviors = behaviors.clone();
            project.combat = combat.clone();
            project.ai = ai.clone();
            project.state_ui = state_ui.clone();
            project.anim = anim.clone();
            project.characters = characters.clone();
            project.fps = fps.clone();
            project.racing = racing.clone();
            project.adventure = adventure.clone();
            project.template_origin = template_origin.clone();
            Ok(Vec::new())
        }
        Command::SetPlatformerConfig { platformer } => {
            let old = std::mem::replace(&mut project.platformer, platformer.clone());
            Ok(vec![Command::SetPlatformerConfig { platformer: old }])
        }
        Command::ApplyPlatformerTemplate { variant, seed } => {
            if variant != "level-pack" && !variant.is_empty() {
                return Err(character_cmd_error(
                    "PF_TEMPLATE_VARIANT",
                    &format!("حالت قالب پلتفرمر «{variant}» شناخته نشد."),
                    &format!("Platformer template variant \"{variant}\" is not recognised."),
                ));
            }
            if project.scenes.is_empty() {
                return Err(character_cmd_error(
                    "NO_SCENE",
                    "برای قالب پلتفرمر اول یک صحنه لازمه.",
                    "The platformer template needs a scene first.",
                ));
            }
            let scene_index = 0usize;
            let scene_id = project.scenes[scene_index].id.clone();
            let build = ir::platformer::build_platformer_template(
                &scene_id,
                &project.id,
                "level-pack",
                seed.unwrap_or(25),
            );
            let old_scene = std::mem::replace(&mut project.scenes[scene_index], build.scene);
            let old_behaviors = std::mem::take(&mut project.behaviors);
            let old_combat = std::mem::take(&mut project.combat);
            let old_ai = std::mem::take(&mut project.ai);
            let old_state_ui = std::mem::replace(&mut project.state_ui, build.state_ui);
            let old_anim = std::mem::take(&mut project.anim);
            let old_characters = std::mem::take(&mut project.characters);
            let old_fps = std::mem::take(&mut project.fps);
            let old_racing = std::mem::take(&mut project.racing);
            let old_adventure = std::mem::take(&mut project.adventure);
            let old_platformer = std::mem::replace(&mut project.platformer, build.platformer);
            let old_origin = std::mem::replace(
                &mut project.template_origin,
                format!(
                    "platformer-level-pack-v{}",
                    ir::platformer::PLATFORMER_TEMPLATE_VERSION
                ),
            );
            Ok(vec![Command::RestorePlatformerTemplateSnapshot {
                scene_index,
                scene: old_scene,
                behaviors: old_behaviors,
                combat: old_combat,
                ai: old_ai,
                state_ui: old_state_ui,
                anim: old_anim,
                characters: old_characters,
                fps: old_fps,
                racing: old_racing,
                adventure: old_adventure,
                platformer: old_platformer,
                template_origin: old_origin,
            }])
        }
        Command::UpdatePlatformerTemplate {} => {
            let old = project.platformer.clone();
            let changes = ir::platformer::upgrade_platformer_template_preserving_edits(project);
            if changes.is_empty() {
                return Ok(vec![]);
            }
            Ok(vec![Command::SetPlatformerConfig { platformer: old }])
        }
        Command::RestorePlatformerTemplateSnapshot {
            scene_index,
            scene,
            behaviors,
            combat,
            ai,
            state_ui,
            anim,
            characters,
            fps,
            racing,
            adventure,
            platformer,
            template_origin,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.behaviors = behaviors.clone();
            project.combat = combat.clone();
            project.ai = ai.clone();
            project.state_ui = state_ui.clone();
            project.anim = anim.clone();
            project.characters = characters.clone();
            project.fps = fps.clone();
            project.racing = racing.clone();
            project.adventure = adventure.clone();
            project.platformer = platformer.clone();
            project.template_origin = template_origin.clone();
            Ok(Vec::new())
        }
        Command::SetVfxConfig { vfx } => {
            let old = std::mem::replace(&mut project.vfx, vfx.clone());
            Ok(vec![Command::SetVfxConfig { vfx: old }])
        }
        Command::ApplyVfxTemplate { variant, seed } => {
            if variant != "board" && !variant.is_empty() {
                return Err(character_cmd_error(
                    "VFX_TEMPLATE_VARIANT",
                    &format!("حالت قالب VFX «{variant}» شناخته نشد."),
                    &format!("VFX template variant \"{variant}\" is not recognised."),
                ));
            }
            if project.scenes.is_empty() {
                return Err(character_cmd_error(
                    "NO_SCENE",
                    "برای قالب VFX اول یک صحنه لازمه.",
                    "The VFX template needs a scene first.",
                ));
            }
            let scene_index = 0usize;
            let scene_id = project.scenes[scene_index].id.clone();
            let build =
                ir::vfx::build_vfx_template(&scene_id, &project.id, "board", seed.unwrap_or(26));
            let old_scene = std::mem::replace(&mut project.scenes[scene_index], build.scene);
            let old_behaviors = std::mem::take(&mut project.behaviors);
            let old_combat = std::mem::take(&mut project.combat);
            let old_ai = std::mem::take(&mut project.ai);
            let old_state_ui = std::mem::replace(&mut project.state_ui, build.state_ui);
            let old_anim = std::mem::take(&mut project.anim);
            let old_characters = std::mem::take(&mut project.characters);
            let old_fps = std::mem::take(&mut project.fps);
            let old_racing = std::mem::take(&mut project.racing);
            let old_adventure = std::mem::take(&mut project.adventure);
            let old_platformer = std::mem::take(&mut project.platformer);
            let old_vfx = std::mem::replace(&mut project.vfx, build.vfx);
            let old_origin = std::mem::replace(
                &mut project.template_origin,
                format!("vfx-board-v{}", ir::vfx::VFX_TEMPLATE_VERSION),
            );
            Ok(vec![Command::RestoreVfxTemplateSnapshot {
                scene_index,
                scene: old_scene,
                behaviors: old_behaviors,
                combat: old_combat,
                ai: old_ai,
                state_ui: old_state_ui,
                anim: old_anim,
                characters: old_characters,
                fps: old_fps,
                racing: old_racing,
                adventure: old_adventure,
                platformer: old_platformer,
                vfx: old_vfx,
                template_origin: old_origin,
            }])
        }
        Command::UpdateVfxTemplate {} => {
            let old = project.vfx.clone();
            let changes = ir::vfx::upgrade_vfx_template_preserving_edits(project);
            if changes.is_empty() {
                return Ok(vec![]);
            }
            Ok(vec![Command::SetVfxConfig { vfx: old }])
        }
        Command::RestoreVfxTemplateSnapshot {
            scene_index,
            scene,
            behaviors,
            combat,
            ai,
            state_ui,
            anim,
            characters,
            fps,
            racing,
            adventure,
            platformer,
            vfx,
            template_origin,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.behaviors = behaviors.clone();
            project.combat = combat.clone();
            project.ai = ai.clone();
            project.state_ui = state_ui.clone();
            project.anim = anim.clone();
            project.characters = characters.clone();
            project.fps = fps.clone();
            project.racing = racing.clone();
            project.adventure = adventure.clone();
            project.platformer = platformer.clone();
            project.vfx = vfx.clone();
            project.template_origin = template_origin.clone();
            Ok(Vec::new())
        }
        Command::SetAudioConfig { audio } => {
            let old = std::mem::replace(&mut project.audio, audio.clone());
            Ok(vec![Command::SetAudioConfig { audio: old }])
        }
        Command::ApplyAudioTemplate { variant, seed } => {
            if variant != "showcase" && !variant.is_empty() {
                return Err(character_cmd_error(
                    "AUDIO_TEMPLATE_VARIANT",
                    &format!("حالت قالب صدا «{variant}» شناخته نشد."),
                    &format!("Audio template variant \"{variant}\" is not recognised."),
                ));
            }
            if project.scenes.is_empty() {
                return Err(character_cmd_error(
                    "NO_SCENE",
                    "برای قالب صدا اول یک صحنه لازمه.",
                    "The audio template needs a scene first.",
                ));
            }
            let scene_index = 0usize;
            let scene_id = project.scenes[scene_index].id.clone();
            let build = ir::audio::build_audio_template(
                &scene_id,
                &project.id,
                "showcase",
                seed.unwrap_or(27),
            );
            let old_scene = std::mem::replace(&mut project.scenes[scene_index], build.scene);
            let old_behaviors = std::mem::take(&mut project.behaviors);
            let old_combat = std::mem::take(&mut project.combat);
            let old_ai = std::mem::take(&mut project.ai);
            let old_state_ui = std::mem::replace(&mut project.state_ui, build.state_ui);
            let old_anim = std::mem::take(&mut project.anim);
            let old_characters = std::mem::take(&mut project.characters);
            let old_fps = std::mem::take(&mut project.fps);
            let old_racing = std::mem::take(&mut project.racing);
            let old_adventure = std::mem::take(&mut project.adventure);
            let old_platformer = std::mem::take(&mut project.platformer);
            let old_vfx = std::mem::take(&mut project.vfx);
            let old_audio = std::mem::replace(&mut project.audio, build.audio);
            let old_origin = std::mem::replace(
                &mut project.template_origin,
                format!("audio-showcase-v{}", ir::audio::AUDIO_TEMPLATE_VERSION),
            );
            Ok(vec![Command::RestoreAudioTemplateSnapshot {
                scene_index,
                scene: old_scene,
                behaviors: old_behaviors,
                combat: old_combat,
                ai: old_ai,
                state_ui: old_state_ui,
                anim: old_anim,
                characters: old_characters,
                fps: old_fps,
                racing: old_racing,
                adventure: old_adventure,
                platformer: old_platformer,
                vfx: old_vfx,
                audio: old_audio,
                template_origin: old_origin,
            }])
        }
        Command::UpdateAudioTemplate {} => {
            let old = project.audio.clone();
            let changes = ir::audio::upgrade_audio_template_preserving_edits(project);
            if changes.is_empty() {
                return Ok(vec![]);
            }
            Ok(vec![Command::SetAudioConfig { audio: old }])
        }
        Command::SetAgentConfig { agent } => {
            let old = std::mem::replace(&mut project.agent, agent.clone());
            Ok(vec![Command::SetAgentConfig { agent: old }])
        }
        Command::SaveAgentPlan { plan } => {
            if plan.status != "draft" || plan.approved {
                return Err(character_cmd_error(
                    "AGENT_PLAN_APPROVAL",
                    "برنامهٔ تازه باید پیش‌نویس و تأییدنشده باشه؛ تأیید از فرمان جدا انجام می‌شه.",
                    "A new plan must be an unapproved draft; approval is a separate command.",
                ));
            }
            if project.agent.plan(&plan.id).is_some() {
                return Err(character_cmd_error(
                    "AGENT_PLAN_EXISTS",
                    "برنامه‌ای با این شناسه از قبل هست.",
                    "A plan with this id already exists.",
                ));
            }
            let old = project.agent.clone();
            project.agent.active_plan_id = plan.id.clone();
            project.agent.plans.push(plan.clone());
            Ok(vec![Command::SetAgentConfig { agent: old }])
        }
        Command::UpdateAgentPlan { plan } => {
            let Some(existing) = project.agent.plan(&plan.id).cloned() else {
                return Err(character_cmd_error(
                    "AGENT_PLAN_NOT_FOUND",
                    "برنامهٔ موردنظر برای ویرایش پیدا نشد.",
                    "The plan to edit was not found.",
                ));
            };
            if !matches!(existing.status.as_str(), "draft" | "approved") {
                return Err(character_cmd_error(
                    "AGENT_PLAN_NOT_EDITABLE",
                    "فقط برنامهٔ پیش‌نویس یا تأییدشدهٔ هنوز اجرانشده قابل ویرایشه.",
                    "Only a draft or approved-not-started plan can be edited.",
                ));
            }
            if existing.done_steps() > 0 {
                return Err(character_cmd_error(
                    "AGENT_PLAN_NOT_EDITABLE",
                    "برنامهٔ نیمه‌اجراشده را نمی‌شه ویرایش کرد؛ Undo یا لغو استفاده کن.",
                    "A partly executed plan cannot be edited; use Undo or cancel.",
                ));
            }
            let old = project.agent.clone();
            let mut next = plan.clone();
            next.approved = false;
            next.status = "draft".into();
            if let Some(slot) = project.agent.plans.iter_mut().find(|p| p.id == plan.id) {
                *slot = next;
            }
            project.agent.active_plan_id = plan.id.clone();
            Ok(vec![Command::SetAgentConfig { agent: old }])
        }
        Command::ApproveAgentPlan { plan_id } => {
            let old = project.agent.clone();
            ir::agent::approve_plan(&mut project.agent, plan_id)
                .map_err(|(fa, en)| character_cmd_error("AGENT_PLAN_APPROVAL", &fa, &en))?;
            Ok(vec![Command::SetAgentConfig { agent: old }])
        }
        Command::RejectAgentPlan { plan_id } => {
            let old = project.agent.clone();
            ir::agent::reject_plan(&mut project.agent, plan_id)
                .map_err(|(fa, en)| character_cmd_error("AGENT_PLAN_NOT_EDITABLE", &fa, &en))?;
            Ok(vec![Command::SetAgentConfig { agent: old }])
        }
        Command::UpdateAgentProgress {
            plan_id,
            plan_status,
            step_id,
            step_status,
            error_fa,
            error_en,
            result_hash,
        } => {
            if !ir::agent::PLAN_STATUSES.contains(&plan_status.as_str())
                || (!step_status.is_empty()
                    && !ir::agent::STEP_STATUSES.contains(&step_status.as_str()))
            {
                return Err(character_cmd_error(
                    "AGENT_PLAN_STATUS",
                    "وضعیت برنامه یا مرحله شناخته نشد.",
                    "Plan or step status is not recognised.",
                ));
            }
            let old = project.agent.clone();
            let Some(plan) = project.agent.plans.iter_mut().find(|p| p.id == *plan_id) else {
                return Err(character_cmd_error(
                    "AGENT_PLAN_NOT_FOUND",
                    "برنامهٔ موردنظر پیدا نشد.",
                    "The plan was not found.",
                ));
            };
            if matches!(
                plan_status.as_str(),
                "approved" | "running" | "paused" | "done" | "failed" | "cancelled"
            ) && !plan.approved
            {
                return Err(character_cmd_error(
                    "AGENT_PLAN_APPROVAL",
                    "برنامه بدون تأیید بازیکن نمی‌تونه اجرا بشه.",
                    "The plan cannot run without explicit user approval.",
                ));
            }
            plan.status = plan_status.clone();
            if !step_id.is_empty() {
                let Some(step) = plan.step_mut(step_id) else {
                    return Err(character_cmd_error(
                        "AGENT_STEP_NOT_FOUND",
                        "مرحلهٔ موردنظر در برنامه پیدا نشد.",
                        "The step was not found in the plan.",
                    ));
                };
                if !step_status.is_empty() {
                    step.status = step_status.clone();
                }
                if !error_fa.is_empty() || !error_en.is_empty() {
                    step.error_fa = error_fa.clone();
                    step.error_en = error_en.clone();
                }
                if !result_hash.is_empty() {
                    step.result_hash = result_hash.clone();
                }
            }
            Ok(vec![Command::SetAgentConfig { agent: old }])
        }
        Command::SaveVisionRun { run } => {
            let old = project.agent.clone();
            if let Some(slot) = project
                .agent
                .vision_runs
                .iter_mut()
                .find(|r| r.id == run.id)
            {
                *slot = run.clone();
            } else {
                project.agent.vision_runs.push(run.clone());
            }
            Ok(vec![Command::SetAgentConfig { agent: old }])
        }
        Command::SetPlugins { plugins } => {
            if let Some(err) = plugins.validate().into_iter().next() {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let old = std::mem::replace(&mut project.plugins, plugins.clone());
            Ok(vec![Command::SetPlugins { plugins: old }])
        }
        Command::SetGraphConfig { graph } => {
            if let Some(err) = ir::graph::graph_errors(graph).into_iter().next() {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let old = std::mem::replace(&mut project.graph, graph.clone());
            Ok(vec![Command::SetGraphConfig { graph: old }])
        }
        Command::SetCodeConfig { code } => {
            if let Some(err) = ir::code::validate_code_config(code).into_iter().next() {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let mut next = code.clone();
            ir::code::record_history(&project.code, &mut next);
            if let Some(err) = ir::code::validate_code_config(&next).into_iter().next() {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let old = std::mem::replace(&mut project.code, next);
            Ok(vec![Command::SetCodeConfig { code: old }])
        }
        Command::SetMaterialGraphConfig { config } => {
            let mut probe = project.clone();
            probe.material_graph = config.clone();
            if let Some(err) = ir::shader_graph::shader_errors(&probe).into_iter().next() {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let old = std::mem::replace(&mut project.material_graph, config.clone());
            Ok(vec![Command::SetMaterialGraphConfig { config: old }])
        }
        Command::SetEnvironmentConfig { config } => {
            let mut probe = project.clone();
            probe.environment_dynamics = config.clone();
            if let Some(err) = ir::environment::environment_errors(&probe)
                .into_iter()
                .next()
            {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let old = std::mem::replace(&mut project.environment_dynamics, config.clone());
            Ok(vec![Command::SetEnvironmentConfig { config: old }])
        }
        Command::SetPhysicsFunConfig { config } => {
            let mut probe = project.clone();
            probe.physics_fun = config.clone();
            if let Some(err) = ir::physics_fun::physics_errors(&probe).into_iter().next() {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let old = std::mem::replace(&mut project.physics_fun, config.clone());
            Ok(vec![Command::SetPhysicsFunConfig { config: old }])
        }
        Command::SetProfileSaveConfig { config } => {
            if let Some(err) = ir::profiles_saves::profiles_save_errors(config)
                .into_iter()
                .next()
            {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let old = std::mem::replace(&mut project.profile_save, config.clone());
            Ok(vec![Command::SetProfileSaveConfig { config: old }])
        }
        Command::SetAccessibilityConfig { config } => {
            let mut probe = project.clone();
            probe.accessibility = config.clone();
            if let Some(err) = ir::accessibility::accessibility_errors(&probe)
                .into_iter()
                .next()
            {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let old = std::mem::replace(&mut project.accessibility, config.clone());
            Ok(vec![Command::SetAccessibilityConfig { config: old }])
        }
        Command::SetBotConfig { config } => {
            if let Some(err) = ir::playtest_bots::bot_errors(config).into_iter().next() {
                return Err(character_cmd_error(
                    &err.code,
                    &err.message_fa,
                    &err.message_en,
                ));
            }
            let old = std::mem::replace(&mut project.bot, config.clone());
            Ok(vec![Command::SetBotConfig { config: old }])
        }
        Command::RetryAgentStep { plan_id, step_id } => {
            let old = project.agent.clone();
            ir::agent::retry_failed_step(&mut project.agent, plan_id, step_id)
                .map_err(|(fa, en)| character_cmd_error("AGENT_STEP_NOT_FOUND", &fa, &en))?;
            Ok(vec![Command::SetAgentConfig { agent: old }])
        }
        Command::SetCoopConfig { coop } => {
            let old = std::mem::replace(&mut project.coop, coop.clone());
            Ok(vec![Command::SetCoopConfig { coop: old }])
        }
        Command::ApplyCoopTemplate { variant, seed } => {
            let norm = if variant == "third_person" {
                "third_person"
            } else if variant == "platformer" || variant.is_empty() {
                "platformer"
            } else {
                return Err(character_cmd_error(
                    "COOP_TEMPLATE_VARIANT",
                    &format!("حالت قالب دونفرهٔ «{variant}» شناخته نشد."),
                    &format!("Co-op template variant \"{variant}\" is not recognised."),
                ));
            };
            if project.scenes.is_empty() {
                return Err(character_cmd_error(
                    "NO_SCENE",
                    "برای قالب دونفره اول یک صحنه لازمه.",
                    "The co-op template needs a scene first.",
                ));
            }
            let scene_index = 0usize;
            let scene_id = project.scenes[scene_index].id.clone();
            let build =
                ir::coop::build_coop_template(&scene_id, &project.id, norm, seed.unwrap_or(29));
            let old_scene = std::mem::replace(&mut project.scenes[scene_index], build.scene);
            let old_behaviors = std::mem::take(&mut project.behaviors);
            let old_combat = std::mem::take(&mut project.combat);
            let old_ai = std::mem::take(&mut project.ai);
            let old_state_ui = std::mem::replace(&mut project.state_ui, build.state_ui);
            let old_anim = std::mem::take(&mut project.anim);
            let old_characters = std::mem::take(&mut project.characters);
            let old_fps = std::mem::take(&mut project.fps);
            let old_racing = std::mem::take(&mut project.racing);
            let old_adventure = std::mem::take(&mut project.adventure);
            let old_platformer = std::mem::take(&mut project.platformer);
            let old_vfx = std::mem::take(&mut project.vfx);
            let old_audio = std::mem::take(&mut project.audio);
            let old_cutscene = std::mem::take(&mut project.cutscene);
            let old_coop = std::mem::replace(&mut project.coop, build.coop);
            let old_origin = std::mem::replace(
                &mut project.template_origin,
                format!("coop-{norm}-v{}", ir::coop::COOP_TEMPLATE_VERSION),
            );
            Ok(vec![Command::RestoreCoopTemplateSnapshot {
                scene_index,
                scene: old_scene,
                behaviors: old_behaviors,
                combat: old_combat,
                ai: old_ai,
                state_ui: old_state_ui,
                anim: old_anim,
                characters: old_characters,
                fps: old_fps,
                racing: old_racing,
                adventure: old_adventure,
                platformer: old_platformer,
                vfx: old_vfx,
                audio: old_audio,
                cutscene: old_cutscene,
                coop: old_coop,
                template_origin: old_origin,
            }])
        }
        Command::ConvertSceneToCoop { mode } => {
            let conv = ir::coop::convert_scene_to_coop(project, mode).map_err(|(fa, en)| {
                let code = if en.contains("No player Character") {
                    "COOP_NO_PLAYER"
                } else {
                    "COOP_CONVERT"
                };
                character_cmd_error(code, &fa, &en)
            })?;
            if project.scenes.is_empty() {
                return Err(character_cmd_error(
                    "NO_SCENE",
                    "برای تبدیل به دونفره اول یک صحنه لازمه.",
                    "A scene is needed before converting to co-op.",
                ));
            }
            let scene_index = 0usize;
            let old_scene = std::mem::replace(&mut project.scenes[scene_index], conv.scene);
            let old_coop = std::mem::replace(&mut project.coop, conv.config);
            Ok(vec![Command::RestoreCoopConvertSnapshot {
                scene_index,
                scene: old_scene,
                coop: old_coop,
            }])
        }
        Command::UpdateCoopTemplate {} => {
            let old = project.coop.clone();
            if project.coop.template_id.is_empty() {
                project.coop.template_id = ir::coop::COOP_TEMPLATE_ID.into();
            }
            project.coop.template_version = project
                .coop
                .template_version
                .max(ir::coop::COOP_TEMPLATE_VERSION);
            if project.coop == old {
                return Ok(vec![]);
            }
            Ok(vec![Command::SetCoopConfig { coop: old }])
        }
        Command::RestoreCoopTemplateSnapshot {
            scene_index,
            scene,
            behaviors,
            combat,
            ai,
            state_ui,
            anim,
            characters,
            fps,
            racing,
            adventure,
            platformer,
            vfx,
            audio,
            cutscene,
            coop,
            template_origin,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.behaviors = behaviors.clone();
            project.combat = combat.clone();
            project.ai = ai.clone();
            project.state_ui = state_ui.clone();
            project.anim = anim.clone();
            project.characters = characters.clone();
            project.fps = fps.clone();
            project.racing = racing.clone();
            project.adventure = adventure.clone();
            project.platformer = platformer.clone();
            project.vfx = vfx.clone();
            project.audio = audio.clone();
            project.cutscene = cutscene.clone();
            project.coop = coop.clone();
            project.template_origin = template_origin.clone();
            Ok(Vec::new())
        }
        Command::RestoreCoopConvertSnapshot {
            scene_index,
            scene,
            coop,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.coop = coop.clone();
            Ok(Vec::new())
        }
        Command::GenerateProc {
            generator,
            seed,
            params,
            replace_unlocked,
        } => {
            if project.scenes.is_empty() {
                return Err(BusError::new(
                    "NO_SCENE",
                    "برای ساخت رویه‌ای اول یک صحنه لازمه.",
                    "A scene is needed before procedural generation.",
                    "یک پروژه یا صحنه بساز و دوباره تلاش کن.",
                    "Create a project or scene and try again.",
                ));
            }
            let Some(gen) = ir::procedural::normalize_generator(generator) else {
                return Err(BusError::new(
                    "PROCGEN_GENERATOR",
                    "نوع ساخت باید city، forest یا rooms باشه.",
                    "Generator must be city, forest or rooms.",
                    "یکی از سه حالت شهر، جنگل یا اتاق را انتخاب کن.",
                    "Pick city, forest or room.",
                ));
            };
            ir::procedural::validate_proc_params(params).map_err(|e| {
                BusError::new(
                    &e.code,
                    &e.message_fa,
                    &e.message_en,
                    &e.suggestion_fa,
                    &e.suggestion_en,
                )
            })?;
            if *seed > ir::procedural::PROC_MAX_SEED {
                return Err(BusError::new(
                    "PROCGEN_SEED",
                    "دانه باید عدد صحیح بین ۰ تا ۹۹۹٬۹۹۹٬۹۹۹ باشه.",
                    "Seed must be an integer between 0 and 999,999,999.",
                    "یه دانهٔ معتبر وارد کن.",
                    "Enter a valid seed.",
                ));
            }
            let removed_ids: Vec<String> = if *replace_unlocked {
                project
                    .procedural
                    .batches
                    .iter()
                    .filter(|b| b.generator == gen && !b.locked)
                    .map(|b| b.id.clone())
                    .collect()
            } else {
                Vec::new()
            };
            let remaining_batch_ids: BTreeSet<String> = project
                .procedural
                .batches
                .iter()
                .filter(|b| !removed_ids.contains(&b.id))
                .map(|b| b.id.clone())
                .collect();
            let mut generated = None;
            for ordinal in 0..64 {
                let out = ir::procedural::generate_proc(project, gen, *seed, params, ordinal)
                    .map_err(|e| {
                        BusError::new(
                            &e.code,
                            &e.message_fa,
                            &e.message_en,
                            &e.suggestion_fa,
                            &e.suggestion_en,
                        )
                    })?;
                if !remaining_batch_ids.contains(&out.batch.id) {
                    generated = Some(out);
                    break;
                }
            }
            let Some(out) = generated else {
                return Err(BusError::new(
                    "PROCGEN_BATCH_FULL",
                    "جای خالی برای دستهٔ ساخت تازه پیدا نشد.",
                    "No free slot for a new procedural batch.",
                    "دسته‌های قدیمی را حذف کن.",
                    "Delete older batches first.",
                ));
            };
            let old_scene = project.scenes[0].clone();
            let old_proc = project.procedural.clone();
            let removed_nodes: BTreeSet<String> = project
                .procedural
                .batches
                .iter()
                .filter(|b| removed_ids.contains(&b.id))
                .flat_map(|b| b.node_ids.iter().cloned())
                .collect();
            let scene = &mut project.scenes[0];
            scene.nodes.retain(|n| !removed_nodes.contains(&n.id));
            scene.root_node_ids.retain(|id| !removed_nodes.contains(id));
            project
                .procedural
                .batches
                .retain(|b| !removed_ids.contains(&b.id));
            scene.root_node_ids.push(out.batch.root_node_id.clone());
            scene.nodes.extend(out.nodes);
            project.procedural.batches.push(out.batch);
            Ok(vec![Command::RestoreProcGenSnapshot {
                scene_index: 0,
                scene: old_scene,
                procedural: old_proc,
            }])
        }
        Command::SetProcBatchLocked { batch_id, locked } => {
            let Some(batch) = project
                .procedural
                .batches
                .iter_mut()
                .find(|b| &b.id == batch_id)
            else {
                return Err(BusError::new(
                    "PROCGEN_BATCH_NOT_FOUND",
                    "دستهٔ ساخت پیدا نشد.",
                    "Procedural batch was not found.",
                    "فهرست دسته‌ها را تازه کن.",
                    "Refresh the batch list.",
                ));
            };
            let old = batch.locked;
            batch.locked = *locked;
            Ok(vec![Command::SetProcBatchLocked {
                batch_id: batch_id.clone(),
                locked: old,
            }])
        }
        Command::DeleteProcBatch { batch_id } => {
            if project.scenes.is_empty() {
                return Err(BusError::new(
                    "NO_SCENE",
                    "صحنه‌ای برای حذف وجود نداره.",
                    "There is no scene to delete from.",
                    "اول یک صحنه بساز.",
                    "Create a scene first.",
                ));
            }
            let Some(batch) = project
                .procedural
                .batches
                .iter()
                .find(|b| &b.id == batch_id)
                .cloned()
            else {
                return Err(BusError::new(
                    "PROCGEN_BATCH_NOT_FOUND",
                    "دستهٔ ساخت پیدا نشد.",
                    "Procedural batch was not found.",
                    "فهرست دسته‌ها را تازه کن.",
                    "Refresh the batch list.",
                ));
            };
            if batch.locked {
                return Err(BusError::new(
                    "PROCGEN_BATCH_LOCKED",
                    "این دسته قفله؛ اول قفلش رو باز کن.",
                    "This batch is locked; unlock it first.",
                    "قفل دسته را بردار و دوباره تلاش کن.",
                    "Unlock the batch and try again.",
                ));
            }
            let old_scene = project.scenes[0].clone();
            let old_proc = project.procedural.clone();
            let ids: BTreeSet<String> = batch.node_ids.iter().cloned().collect();
            let scene = &mut project.scenes[0];
            scene.nodes.retain(|n| !ids.contains(&n.id));
            scene.root_node_ids.retain(|id| !ids.contains(id));
            project.procedural.batches.retain(|b| b.id != batch.id);
            Ok(vec![Command::RestoreProcGenSnapshot {
                scene_index: 0,
                scene: old_scene,
                procedural: old_proc,
            }])
        }
        Command::RestoreProcGenSnapshot {
            scene_index,
            scene,
            procedural,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.procedural = procedural.clone();
            Ok(Vec::new())
        }
        Command::ImportTranslations { entries } => {
            let old_strings = project.strings.clone();
            let old_adventure = project.adventure.clone();
            ir::localisation::apply_translations(project, entries).map_err(|e| {
                BusError::new(
                    "LOC_IMPORT_INVALID",
                    format!("وارد کردن فایل ترجمه ممکن نشد: {e}"),
                    format!("Translation import failed: {e}"),
                    "کلیدها و ستون‌های fa/en فایل ترجمه را بررسی کن.",
                    "Check the translation file keys and fa/en columns.",
                )
            })?;
            Ok(vec![Command::RestoreTranslationsSnapshot {
                strings: old_strings,
                adventure: old_adventure,
            }])
        }
        Command::RestoreTranslationsSnapshot { strings, adventure } => {
            project.strings = strings.clone();
            project.adventure = adventure.clone();
            Ok(Vec::new())
        }
        Command::SetTouchConfig { touch } => {
            let old = std::mem::replace(&mut project.touch, touch.clone());
            Ok(vec![Command::SetTouchConfig { touch: old }])
        }
        Command::SetCutsceneConfig { cutscene } => {
            let old = std::mem::replace(&mut project.cutscene, cutscene.clone());
            Ok(vec![Command::SetCutsceneConfig { cutscene: old }])
        }
        Command::ApplyCutsceneTemplate { variant, seed } => {
            if variant != "intro" && !variant.is_empty() {
                return Err(character_cmd_error(
                    "CUTSCENE_TEMPLATE_VARIANT",
                    &format!("حالت قالب صحنهٔ سینمایی «{variant}» شناخته نشد."),
                    &format!("Cutscene template variant \"{variant}\" is not recognised."),
                ));
            }
            if project.scenes.is_empty() {
                return Err(character_cmd_error(
                    "NO_SCENE",
                    "برای قالب صحنهٔ سینمایی اول یک صحنه لازمه.",
                    "The cutscene template needs a scene first.",
                ));
            }
            let scene_index = 0usize;
            let scene_id = project.scenes[scene_index].id.clone();
            let build = ir::cutscene::build_cutscene_template(
                &scene_id,
                &project.id,
                "intro",
                seed.unwrap_or(28),
            );
            let old_scene = std::mem::replace(&mut project.scenes[scene_index], build.scene);
            let old_behaviors = std::mem::take(&mut project.behaviors);
            let old_combat = std::mem::take(&mut project.combat);
            let old_ai = std::mem::take(&mut project.ai);
            let old_state_ui = std::mem::replace(&mut project.state_ui, build.state_ui);
            let old_anim = std::mem::take(&mut project.anim);
            let old_characters = std::mem::take(&mut project.characters);
            let old_fps = std::mem::take(&mut project.fps);
            let old_racing = std::mem::take(&mut project.racing);
            let new_adventure = ir::adventure::AdventureConfig {
                dialogues: vec![build.dialogue_tree],
                ..ir::adventure::AdventureConfig::default()
            };
            let old_adventure = std::mem::replace(&mut project.adventure, new_adventure);
            let old_platformer = std::mem::take(&mut project.platformer);
            let old_vfx = std::mem::take(&mut project.vfx);
            let old_audio = std::mem::replace(&mut project.audio, build.audio);
            let old_cutscene = std::mem::replace(&mut project.cutscene, build.cutscene);
            let old_origin = std::mem::replace(
                &mut project.template_origin,
                format!(
                    "cutscene-intro-v{}",
                    ir::cutscene::CUTSCENE_TEMPLATE_VERSION
                ),
            );
            Ok(vec![Command::RestoreCutsceneTemplateSnapshot {
                scene_index,
                scene: old_scene,
                behaviors: old_behaviors,
                combat: old_combat,
                ai: old_ai,
                state_ui: old_state_ui,
                anim: old_anim,
                characters: old_characters,
                fps: old_fps,
                racing: old_racing,
                adventure: old_adventure,
                platformer: old_platformer,
                vfx: old_vfx,
                audio: old_audio,
                cutscene: old_cutscene,
                template_origin: old_origin,
            }])
        }
        Command::BuildCutsceneFromDescription { description, seed } => {
            let build = ir::cutscene::build_cutscene_from_description(
                project,
                description,
                seed.unwrap_or(28),
            )
            .map_err(|(fa, en)| {
                let code = if description.trim().is_empty() {
                    "CUTSCENE_DESCRIPTION"
                } else if en.contains("Target node") {
                    "CUTSCENE_ACTOR"
                } else {
                    "CUTSCENE_BUILD"
                };
                character_cmd_error(code, &fa, &en)
            })?;
            let old = std::mem::replace(&mut project.cutscene, build.config);
            Ok(vec![Command::SetCutsceneConfig { cutscene: old }])
        }
        Command::UpdateCutsceneTemplate {} => {
            let old = project.cutscene.clone();
            if project.cutscene.template_id.is_empty() {
                project.cutscene.template_id = ir::cutscene::CUTSCENE_TEMPLATE_ID.into();
            }
            project.cutscene.template_version = project
                .cutscene
                .template_version
                .max(ir::cutscene::CUTSCENE_TEMPLATE_VERSION);
            if project.cutscene == old {
                return Ok(vec![]);
            }
            Ok(vec![Command::SetCutsceneConfig { cutscene: old }])
        }
        Command::RestoreCutsceneTemplateSnapshot {
            scene_index,
            scene,
            behaviors,
            combat,
            ai,
            state_ui,
            anim,
            characters,
            fps,
            racing,
            adventure,
            platformer,
            vfx,
            audio,
            cutscene,
            template_origin,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.behaviors = behaviors.clone();
            project.combat = combat.clone();
            project.ai = ai.clone();
            project.state_ui = state_ui.clone();
            project.anim = anim.clone();
            project.characters = characters.clone();
            project.fps = fps.clone();
            project.racing = racing.clone();
            project.adventure = adventure.clone();
            project.platformer = platformer.clone();
            project.vfx = vfx.clone();
            project.audio = audio.clone();
            project.cutscene = cutscene.clone();
            project.template_origin = template_origin.clone();
            Ok(Vec::new())
        }
        Command::RestoreAudioTemplateSnapshot {
            scene_index,
            scene,
            behaviors,
            combat,
            ai,
            state_ui,
            anim,
            characters,
            fps,
            racing,
            adventure,
            platformer,
            vfx,
            audio,
            template_origin,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.behaviors = behaviors.clone();
            project.combat = combat.clone();
            project.ai = ai.clone();
            project.state_ui = state_ui.clone();
            project.anim = anim.clone();
            project.characters = characters.clone();
            project.fps = fps.clone();
            project.racing = racing.clone();
            project.adventure = adventure.clone();
            project.platformer = platformer.clone();
            project.vfx = vfx.clone();
            project.audio = audio.clone();
            project.template_origin = template_origin.clone();
            Ok(Vec::new())
        }
        Command::RestoreFpsTemplateSnapshot {
            scene_index,
            scene,
            behaviors,
            combat,
            ai,
            state_ui,
            anim,
            fps,
            template_origin,
        } => {
            if let Some(slot) = project.scenes.get_mut(*scene_index) {
                *slot = scene.clone();
            }
            project.behaviors = behaviors.clone();
            project.combat = combat.clone();
            project.ai = ai.clone();
            project.state_ui = state_ui.clone();
            project.anim = anim.clone();
            project.fps = fps.clone();
            project.template_origin = template_origin.clone();
            Ok(Vec::new())
        }
        Command::DeleteCharacter { character_id } => {
            let def = project
                .characters
                .character(character_id)
                .cloned()
                .ok_or_else(|| {
                    character_cmd_error(
                        "CHAR_NOT_FOUND",
                        "این شخصیت پیدا نشد.",
                        "That character was not found.",
                    )
                })?;
            let old_config = project.characters.clone();
            let mut removed_nodes = Vec::new();
            let mut removed_scene_id: Option<String> = None;
            if let Some(si) = project
                .scenes
                .iter()
                .position(|s| s.nodes.iter().any(|n| n.id == def.node_id))
            {
                let scene = &mut project.scenes[si];
                let subtree = character_descendants(scene, &def.node_id);
                removed_nodes = scene
                    .nodes
                    .iter()
                    .filter(|n| subtree.contains(&n.id))
                    .cloned()
                    .collect();
                scene.nodes.retain(|n| !subtree.contains(&n.id));
                scene.root_node_ids.retain(|id| !subtree.contains(id));
                removed_scene_id = Some(scene.id.clone());
            }
            project
                .characters
                .characters
                .retain(|c| c.id != *character_id);
            let mut removed_prefabs = Vec::new();
            if project.characters.characters.is_empty() {
                let mut kept = Vec::new();
                for prefab in project.prefabs.drain(..) {
                    if prefab.id.starts_with("outfit-") {
                        removed_prefabs.push(prefab);
                    } else {
                        kept.push(prefab);
                    }
                }
                project.prefabs = kept;
            } else if !def.outfit_prefab_id.is_empty()
                && !project
                    .characters
                    .characters
                    .iter()
                    .any(|c| c.outfit_prefab_id == def.outfit_prefab_id)
            {
                if let Some(pos) = project
                    .prefabs
                    .iter()
                    .position(|p| p.id == def.outfit_prefab_id && p.id.starts_with("outfit-"))
                {
                    removed_prefabs.push(project.prefabs.remove(pos));
                }
            }
            let mut inv = Vec::new();
            for prefab in removed_prefabs.into_iter().rev() {
                inv.push(Command::RestorePrefabDef { prefab });
            }
            if !removed_nodes.is_empty() {
                inv.push(Command::RestoreNodes {
                    scene_id: removed_scene_id,
                    nodes: removed_nodes,
                    behaviors: Vec::new(),
                    spawn_points: Vec::new(),
                    restore_components: Vec::new(),
                });
            }
            inv.push(Command::SetCharacterConfig {
                characters: old_config,
            });
            Ok(inv)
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
            let old_adv = std::mem::replace(
                &mut project.settings.advanced,
                ir::graphics::advanced_for_preset(*preset),
            );
            Ok(vec![
                Command::SetAdvancedGraphics { advanced: old_adv },
                Command::SetPreset { preset: old },
            ])
        }
        Command::SetPresetKeepAdvanced { preset } => {
            let old = std::mem::replace(&mut project.settings.preset, *preset);
            Ok(vec![Command::SetPresetKeepAdvanced { preset: old }])
        }
        Command::SetAdvancedGraphics { advanced } => {
            let old = std::mem::replace(&mut project.settings.advanced, advanced.clone());
            Ok(vec![Command::SetAdvancedGraphics { advanced: old }])
        }
        Command::ResetAdvancedGraphics {} => {
            let old = std::mem::replace(
                &mut project.settings.advanced,
                ir::graphics::advanced_for_preset(project.settings.preset),
            );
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
        Command::CreatePrefabFromNodes {
            scene_id,
            node_ids,
            name_fa,
            name_en,
            prefab_id,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            if node_ids.is_empty() {
                return Err(level_cmd_error(
                    "PREFAB_EMPTY",
                    "برای ساخت پیش‌ساز اول چند تا جسم انتخاب کن.",
                    "Select some entities before creating a prefab.",
                ));
            }
            if name_fa.trim().is_empty() || name_en.trim().is_empty() {
                return Err(level_cmd_error(
                    "PREFAB_NAME",
                    "نام فارسی و انگلیسی پیش‌ساز لازمه.",
                    "A prefab needs both a Persian and an English name.",
                ));
            }
            let scene = &project.scenes[si];
            for id in node_ids {
                if !scene.nodes.iter().any(|n| n.id == *id) {
                    return Err(node_not_found(id));
                }
            }
            let mut selected: BTreeSet<String> = node_ids.iter().cloned().collect();
            loop {
                let mut added = false;
                for n in &scene.nodes {
                    if let Some(pid) = &n.parent_id {
                        if selected.contains(pid) && !selected.contains(&n.id) {
                            selected.insert(n.id.clone());
                            added = true;
                        }
                    }
                }
                if !added {
                    break;
                }
            }
            let nodes: Vec<Node> = scene
                .nodes
                .iter()
                .filter(|n| selected.contains(&n.id))
                .map(|n| {
                    let mut c = n.clone();
                    if let Some(pid) = &c.parent_id {
                        if !selected.contains(pid) {
                            c.parent_id = None;
                        }
                    }
                    c.components
                        .retain(|comp| !matches!(comp, Component::Behavior { .. }));
                    c
                })
                .collect();
            let pid = match prefab_id {
                Some(id) if !id.trim().is_empty() => id.trim().to_string(),
                _ => ir::stable_id(
                    "prefab",
                    &format!("{}|{}", name_en.trim(), node_ids.join(",")),
                ),
            };
            if project.prefabs.iter().any(|p| p.id == pid) {
                return Err(level_cmd_error(
                    "PREFAB_EXISTS",
                    &format!("پیش‌سازی با شناسهٔ «{pid}» از قبل هست."),
                    &format!("A prefab with id \"{pid}\" already exists."),
                ));
            }
            project.prefabs.push(PrefabDef {
                id: pid.clone(),
                name_fa: name_fa.trim().to_string(),
                name_en: name_en.trim().to_string(),
                nodes,
            });
            Ok(vec![Command::RemovePrefabDef { prefab_id: pid }])
        }
        Command::InsertPrefabInstance {
            scene_id,
            prefab_id,
            position,
            rotation_deg,
            scale,
            name,
            node_id,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let Some(prefab) = project.prefabs.iter().find(|p| &p.id == prefab_id).cloned() else {
                return Err(level_cmd_error(
                    "PREFAB_NOT_FOUND",
                    &format!("پیش‌ساز «{prefab_id}» پیدا نشد."),
                    &format!("Prefab \"{prefab_id}\" was not found."),
                ));
            };
            validate_vec3(*position, "position")?;
            let rot = rotation_deg.unwrap_or([0.0, 0.0, 0.0]);
            validate_vec3(rot, "rotation")?;
            let sc = scale.unwrap_or([1.0, 1.0, 1.0]);
            validate_vec3(sc, "scale")?;
            if sc.iter().any(|v| *v <= 0.0) {
                return Err(level_cmd_error(
                    "PREFAB_SCALE",
                    "مقیاس نمونه باید بیشتر از صفر باشه.",
                    "Instance scale must be greater than zero.",
                ));
            }
            let scene = &mut project.scenes[si];
            let base_id = match node_id {
                Some(id) if !id.trim().is_empty() => id.trim().to_string(),
                _ => ir::stable_id(
                    "prefab-instance",
                    &format!(
                        "{prefab_id}:{:.3}:{:.3}:{:.3}:{}",
                        position[0],
                        position[1],
                        position[2],
                        scene.nodes.len()
                    ),
                ),
            };
            let mut id = base_id.clone();
            let mut suffix = 2;
            while scene.nodes.iter().any(|n| n.id == id) {
                id = format!("{base_id}-{suffix}");
                suffix += 1;
            }
            let display_name = name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if prefab.name_en.trim().is_empty() {
                        prefab.name_fa.clone()
                    } else {
                        prefab.name_en.clone()
                    }
                });
            let node = Node {
                id: id.clone(),
                parent_id: None,
                name: display_name,
                transform: Transform {
                    position: *position,
                    rotation_euler_deg: rot,
                    scale: sc,
                },
                kind: NodeKind::Group,
                components: vec![Component::PrefabInstance {
                    prefab_id: prefab_id.clone(),
                    overrides: Vec::new(),
                }],
                visible: true,
                locked: false,
                tags: Vec::new(),
            };
            scene.nodes.push(node);
            scene.root_node_ids.push(id.clone());
            Ok(vec![Command::DeleteNodes {
                scene_id: Some(scene.id.clone()),
                node_ids: vec![id],
            }])
        }
        Command::DeletePrefab { prefab_id } => {
            let old_prefab = {
                let idx = project
                    .prefabs
                    .iter()
                    .position(|p| &p.id == prefab_id)
                    .ok_or_else(|| {
                        level_cmd_error(
                            "PREFAB_NOT_FOUND",
                            &format!("پیش‌ساز «{prefab_id}» پیدا نشد."),
                            &format!("Prefab \"{prefab_id}\" was not found."),
                        )
                    })?;
                let old = project.prefabs[idx].clone();
                let mut uses = 0usize;
                for scene in &project.scenes {
                    uses += scene
                        .nodes
                        .iter()
                        .filter(|n| {
                            n.components.iter().any(|c| {
                                matches!(c, Component::PrefabInstance { prefab_id: pid, .. } if pid == prefab_id)
                            })
                        })
                        .count();
                }
                for p in &project.prefabs {
                    if p.id == *prefab_id {
                        continue;
                    }
                    uses += p
                        .nodes
                        .iter()
                        .filter(|n| {
                            n.components.iter().any(|c| {
                                matches!(c, Component::PrefabInstance { prefab_id: pid, .. } if pid == prefab_id)
                            })
                        })
                        .count();
                }
                if uses > 0 {
                    return Err(level_cmd_error(
                        "PREFAB_IN_USE",
                        &format!("پیش‌ساز «{prefab_id}» هنوز {uses} نمونه/ارجاع داره؛ اول نمونه‌هاش رو پاک کن."),
                        &format!("Prefab \"{prefab_id}\" still has {uses} instance(s)/reference(s); remove them first."),
                    ));
                }
                project.prefabs.remove(idx);
                old
            };
            Ok(vec![Command::RestorePrefabDef { prefab: old_prefab }])
        }
        Command::UpdatePrefab { prefab } => {
            let Some(idx) = project.prefabs.iter().position(|p| p.id == prefab.id) else {
                return Err(level_cmd_error(
                    "PREFAB_NOT_FOUND",
                    &format!("پیش‌ساز «{}» پیدا نشد.", prefab.id),
                    &format!("Prefab \"{}\" was not found.", prefab.id),
                ));
            };
            if prefab.name_fa.trim().is_empty() || prefab.name_en.trim().is_empty() {
                return Err(level_cmd_error(
                    "PREFAB_NAME",
                    "نام فارسی و انگلیسی پیش‌ساز لازمه.",
                    "A prefab needs both a Persian and an English name.",
                ));
            }
            if prefab.nodes.is_empty() {
                return Err(level_cmd_error(
                    "PREFAB_EMPTY",
                    "پیش‌ساز باید حداقل یک جسم داشته باشه.",
                    "A prefab must contain at least one entity.",
                ));
            }
            let mut ids = BTreeSet::new();
            for n in &prefab.nodes {
                if !ids.insert(n.id.as_str()) {
                    return Err(level_cmd_error(
                        "PREFAB_NODE_ID",
                        &format!("شناسهٔ جسم «{}» در پیش‌ساز تکراریه.", n.id),
                        &format!("Entity id \"{}\" is duplicated inside the prefab.", n.id),
                    ));
                }
            }
            let old = std::mem::replace(&mut project.prefabs[idx], prefab.clone());
            Ok(vec![Command::RestorePrefabDef { prefab: old }])
        }
        Command::SetPrefabOverride {
            node_id,
            prefab_node_id,
            field,
            value,
        } => {
            let (si, ni) = find_node(project, node_id)?;
            let node_name = project.scenes[si].nodes[ni].name.clone();
            let scene_id_value = project.scenes[si].id.clone();
            let prefab_id = project.scenes[si].nodes[ni]
                .components
                .iter()
                .find_map(|c| match c {
                    Component::PrefabInstance { prefab_id, .. } => Some(prefab_id.clone()),
                    _ => None,
                })
                .ok_or_else(|| {
                    level_cmd_error(
                        "NO_PREFAB_INSTANCE",
                        &format!("«{node_name}» نمونهٔ پیش‌ساز نیست."),
                        &format!("\"{node_name}\" is not a prefab instance."),
                    )
                })?;
            let prefab = project
                .prefabs
                .iter()
                .find(|p| p.id == prefab_id)
                .ok_or_else(|| {
                    level_cmd_error(
                        "PREFAB_NOT_FOUND",
                        &format!("پیش‌ساز «{prefab_id}» پیدا نشد."),
                        &format!("Prefab \"{prefab_id}\" was not found."),
                    )
                })?;
            let Some(target) = prefab.nodes.iter().find(|n| &n.id == prefab_node_id) else {
                return Err(level_cmd_error(
                    "PREFAB_OVERRIDE",
                    &format!("جسم «{prefab_node_id}» در پیش‌ساز نیست."),
                    &format!("Node \"{prefab_node_id}\" is not in the prefab."),
                ));
            };
            let mut probe = target.clone();
            level::apply_override_to_node(&mut probe, field, value).map_err(|e| {
                level_cmd_error(
                    "PREFAB_OVERRIDE",
                    &format!("بازنویسی «{field}» معتبر نیست: {e}"),
                    &format!("Override \"{field}\" is invalid: {e}"),
                )
            })?;
            let mut old_value: Option<Value> = None;
            let mut updated = false;
            for comp in &mut project.scenes[si].nodes[ni].components {
                if let Component::PrefabInstance { overrides, .. } = comp {
                    if let Some(existing) = overrides
                        .iter_mut()
                        .find(|o| &o.node_id == prefab_node_id && &o.field == field)
                    {
                        old_value = Some(existing.value.clone());
                        existing.value = value.clone();
                        updated = true;
                    } else {
                        old_value = None;
                        overrides.push(PrefabOverride {
                            node_id: prefab_node_id.clone(),
                            field: field.clone(),
                            value: value.clone(),
                        });
                        updated = true;
                    }
                }
            }
            if !updated {
                return Err(level_cmd_error(
                    "NO_PREFAB_INSTANCE",
                    "نمونهٔ پیش‌ساز پیدا نشد.",
                    "Prefab instance was not found.",
                ));
            }
            let inverse = match old_value {
                Some(old) => Command::SetPrefabOverride {
                    node_id: node_id.clone(),
                    prefab_node_id: prefab_node_id.clone(),
                    field: field.clone(),
                    value: old,
                },
                None => Command::ClearPrefabOverride {
                    node_id: node_id.clone(),
                    prefab_node_id: prefab_node_id.clone(),
                    field: field.clone(),
                },
            };
            let _ = scene_id_value;
            Ok(vec![inverse])
        }
        Command::ClearPrefabOverride {
            node_id,
            prefab_node_id,
            field,
        } => {
            let (si, ni) = find_node(project, node_id)?;
            let mut old_value: Option<Value> = None;
            for comp in &mut project.scenes[si].nodes[ni].components {
                if let Component::PrefabInstance { overrides, .. } = comp {
                    if let Some(pos) = overrides
                        .iter()
                        .position(|o| &o.node_id == prefab_node_id && &o.field == field)
                    {
                        old_value = Some(overrides.remove(pos).value);
                    }
                }
            }
            let Some(old) = old_value else {
                return Err(level_cmd_error(
                    "PREFAB_OVERRIDE_NOT_FOUND",
                    "این بازنویسی روی نمونه وجود نداره.",
                    "That override does not exist on this instance.",
                ));
            };
            Ok(vec![Command::SetPrefabOverride {
                node_id: node_id.clone(),
                prefab_node_id: prefab_node_id.clone(),
                field: field.clone(),
                value: old,
            }])
        }
        Command::ScatterPlace {
            scene_id,
            prefab_id,
            count,
            center,
            radius,
            seed,
            min_spacing,
            scale_min,
            scale_max,
            random_rotation,
            group_tag,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let Some(prefab) = project.prefabs.iter().find(|p| &p.id == prefab_id).cloned() else {
                return Err(level_cmd_error(
                    "PREFAB_NOT_FOUND",
                    &format!("پیش‌ساز «{prefab_id}» پیدا نشد."),
                    &format!("Prefab \"{prefab_id}\" was not found."),
                ));
            };
            if *count == 0 || *count > 20_000 {
                return Err(level_cmd_error(
                    "SCATTER_COUNT",
                    "تعداد پراکندگی باید بین ۱ تا ۲۰۰۰۰ باشه.",
                    "Scatter count must be between 1 and 20000.",
                ));
            }
            validate_vec3(*center, "center")?;
            if !radius.is_finite() || *radius <= 0.0 || *radius > 1024.0 {
                return Err(level_cmd_error(
                    "SCATTER_RADIUS",
                    "شعاع پراکندگی باید بین ۰ تا ۱۰۲۴ متر باشه.",
                    "Scatter radius must be between 0 and 1024 metres.",
                ));
            }
            if !min_spacing.is_finite() || *min_spacing < 0.0 || *min_spacing > 256.0 {
                return Err(level_cmd_error(
                    "SCATTER_SPACING",
                    "فاصلهٔ کمینه باید بین ۰ تا ۲۵۶ متر باشه.",
                    "Min spacing must be between 0 and 256 metres.",
                ));
            }
            if !scale_min.is_finite()
                || !scale_max.is_finite()
                || *scale_min <= 0.0
                || *scale_max <= 0.0
                || scale_min > scale_max
                || *scale_max > 100.0
            {
                return Err(level_cmd_error(
                    "SCATTER_SCALE",
                    "بازهٔ مقیاس پراکندگی معتبر نیست.",
                    "Scatter scale range is invalid.",
                ));
            }
            let group = group_tag
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    ir::stable_id(
                        "scatter-group",
                        &format!(
                            "{prefab_id}:{}:{}:{}:{}",
                            seed,
                            count,
                            radius,
                            center[0] + center[2]
                        ),
                    )
                });
            let scene = &mut project.scenes[si];
            let scene_id_value = scene.id.clone();
            let old_nodes: Vec<Node> = scene
                .nodes
                .iter()
                .filter(|n| n.tags.iter().any(|t| t == &group))
                .cloned()
                .collect();
            let old_ids: BTreeSet<String> = old_nodes.iter().map(|n| n.id.clone()).collect();
            scene.nodes.retain(|n| !old_ids.contains(&n.id));
            scene.root_node_ids.retain(|id| !old_ids.contains(id));
            let terrain_heights = scene.terrain.as_ref();
            let positions = level::scatter_positions(*center, *radius, *count, *seed, *min_spacing);
            let mut new_ids = Vec::new();
            let mut used: BTreeSet<String> = scene.nodes.iter().map(|n| n.id.clone()).collect();
            for (i, p) in positions.iter().enumerate() {
                let y = if let Some(t) = terrain_heights {
                    t.height_at(p[0], p[2]) + center[1]
                } else {
                    center[1]
                };
                let rot_y = if *random_rotation {
                    level::scatter_jitter(*seed, i, 17) * 360.0
                } else {
                    0.0
                };
                let sc = scale_min + (scale_max - scale_min) * level::scatter_jitter(*seed, i, 31);
                let base = ir::stable_id(&format!("{group}:{seed}"), &format!("{i}"));
                let mut id = base.clone();
                let mut suffix = 2;
                while used.contains(&id) {
                    id = format!("{base}-{suffix}");
                    suffix += 1;
                }
                used.insert(id.clone());
                scene.nodes.push(Node {
                    id: id.clone(),
                    parent_id: None,
                    name: format!("{} {}", prefab.name_en, i + 1),
                    transform: Transform {
                        position: [p[0], y, p[2]],
                        rotation_euler_deg: [0.0, rot_y, 0.0],
                        scale: [sc, sc, sc],
                    },
                    kind: NodeKind::Group,
                    components: vec![Component::PrefabInstance {
                        prefab_id: prefab_id.clone(),
                        overrides: Vec::new(),
                    }],
                    visible: true,
                    locked: false,
                    tags: vec![group.clone(), "scatter".into()],
                });
                scene.root_node_ids.push(id.clone());
                new_ids.push(id);
            }
            Ok(vec![
                Command::RestoreNodes {
                    scene_id: Some(scene_id_value.clone()),
                    nodes: old_nodes,
                    behaviors: Vec::new(),
                    spawn_points: Vec::new(),
                    restore_components: Vec::new(),
                },
                Command::DeleteNodes {
                    scene_id: Some(scene_id_value),
                    node_ids: new_ids,
                },
            ])
        }
        Command::ArrayDuplicate {
            scene_id,
            node_ids,
            copies,
            offset,
            id_namespace,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            if node_ids.is_empty() {
                return Err(level_cmd_error(
                    "NO_NODES",
                    "هیچ جسمی انتخاب نشده.",
                    "No entities were selected.",
                ));
            }
            if *copies == 0 || *copies > 500 {
                return Err(level_cmd_error(
                    "ARRAY_COPIES",
                    "تعداد کپی باید بین ۱ تا ۵۰۰ باشه.",
                    "Array copies must be between 1 and 500.",
                ));
            }
            validate_vec3(*offset, "offset")?;
            let scene = &mut project.scenes[si];
            let sources: Vec<Node> = {
                let mut out = Vec::new();
                for id in node_ids {
                    let n = scene
                        .nodes
                        .iter()
                        .find(|n| n.id == *id)
                        .ok_or_else(|| node_not_found(id))?;
                    out.push(n.clone());
                }
                out
            };
            let mut used: BTreeSet<String> = scene.nodes.iter().map(|n| n.id.clone()).collect();
            let mut new_ids = Vec::new();
            for copy in 1..=*copies {
                for src in &sources {
                    let base = ir::stable_id(id_namespace, &format!("{}:copy:{}", src.id, copy));
                    let mut id = base.clone();
                    let mut suffix = 2;
                    while used.contains(&id) {
                        id = format!("{base}-{suffix}");
                        suffix += 1;
                    }
                    used.insert(id.clone());
                    let mut c = src.clone();
                    c.id = id.clone();
                    let k = copy as f64;
                    c.transform.position[0] += offset[0] * k;
                    c.transform.position[1] += offset[1] * k;
                    c.transform.position[2] += offset[2] * k;
                    if c.parent_id.is_none() {
                        scene.root_node_ids.push(id.clone());
                    }
                    scene.nodes.push(c);
                    new_ids.push(id);
                }
            }
            Ok(vec![Command::DeleteNodes {
                scene_id: Some(scene.id.clone()),
                node_ids: new_ids,
            }])
        }
        Command::DuplicateAlongPath {
            scene_id,
            node_ids,
            points,
            id_namespace,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            if node_ids.is_empty() || points.is_empty() {
                return Err(level_cmd_error(
                    "NO_NODES",
                    "اجسام و نقطه‌های مسیر لازمه.",
                    "Entities and path points are required.",
                ));
            }
            if points.len() > 500 {
                return Err(level_cmd_error(
                    "PATH_TOO_LONG",
                    "مسیر حداکثر ۵۰۰ نقطه می‌تونه داشته باشه.",
                    "A path may have at most 500 points.",
                ));
            }
            for p in points {
                validate_vec3(*p, "point")?;
            }
            let scene = &mut project.scenes[si];
            let sources: Vec<Node> = {
                let mut out = Vec::new();
                for id in node_ids {
                    let n = scene
                        .nodes
                        .iter()
                        .find(|n| n.id == *id)
                        .ok_or_else(|| node_not_found(id))?;
                    out.push(n.clone());
                }
                out
            };
            let count = sources.len() as f64;
            let centroid = [
                sources.iter().map(|n| n.transform.position[0]).sum::<f64>() / count,
                sources.iter().map(|n| n.transform.position[1]).sum::<f64>() / count,
                sources.iter().map(|n| n.transform.position[2]).sum::<f64>() / count,
            ];
            let mut used: BTreeSet<String> = scene.nodes.iter().map(|n| n.id.clone()).collect();
            let mut new_ids = Vec::new();
            for (pi, point) in points.iter().enumerate() {
                for src in &sources {
                    let base = ir::stable_id(id_namespace, &format!("{}:path:{}", src.id, pi));
                    let mut id = base.clone();
                    let mut suffix = 2;
                    while used.contains(&id) {
                        id = format!("{base}-{suffix}");
                        suffix += 1;
                    }
                    used.insert(id.clone());
                    let mut c = src.clone();
                    c.id = id.clone();
                    c.parent_id = None;
                    c.transform.position = [
                        point[0] + (src.transform.position[0] - centroid[0]),
                        point[1] + (src.transform.position[1] - centroid[1]),
                        point[2] + (src.transform.position[2] - centroid[2]),
                    ];
                    scene.root_node_ids.push(id.clone());
                    scene.nodes.push(c);
                    new_ids.push(id);
                }
            }
            Ok(vec![Command::DeleteNodes {
                scene_id: Some(scene.id.clone()),
                node_ids: new_ids,
            }])
        }
        Command::MirrorDuplicate {
            scene_id,
            node_ids,
            axis,
            plane,
            id_namespace,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            if node_ids.is_empty() {
                return Err(level_cmd_error(
                    "NO_NODES",
                    "هیچ جسمی انتخاب نشده.",
                    "No entities were selected.",
                ));
            }
            if !plane.is_finite() {
                return Err(level_cmd_error(
                    "MIRROR_PLANE",
                    "صفحهٔ قرینه باید عدد معتبر باشه.",
                    "Mirror plane must be a finite number.",
                ));
            }
            let ax = match axis.as_str() {
                "x" => 0usize,
                "y" => 1,
                "z" => 2,
                _ => {
                    return Err(level_cmd_error(
                        "MIRROR_AXIS",
                        "محور قرینه باید x، y یا z باشه.",
                        "Mirror axis must be x, y or z.",
                    ))
                }
            };
            let scene = &mut project.scenes[si];
            let sources: Vec<Node> = {
                let mut out = Vec::new();
                for id in node_ids {
                    let n = scene
                        .nodes
                        .iter()
                        .find(|n| n.id == *id)
                        .ok_or_else(|| node_not_found(id))?;
                    out.push(n.clone());
                }
                out
            };
            let mut used: BTreeSet<String> = scene.nodes.iter().map(|n| n.id.clone()).collect();
            let mut new_ids = Vec::new();
            for src in &sources {
                let base = ir::stable_id(id_namespace, &format!("{}:mirror", src.id));
                let mut id = base.clone();
                let mut suffix = 2;
                while used.contains(&id) {
                    id = format!("{base}-{suffix}");
                    suffix += 1;
                }
                used.insert(id.clone());
                let mut c = src.clone();
                c.id = id.clone();
                c.parent_id = None;
                c.transform.position[ax] = 2.0 * plane - src.transform.position[ax];
                let (a, b) = match ax {
                    0 => (1, 2),
                    1 => (0, 2),
                    _ => (0, 1),
                };
                c.transform.rotation_euler_deg[a] = -c.transform.rotation_euler_deg[a];
                c.transform.rotation_euler_deg[b] = -c.transform.rotation_euler_deg[b];
                scene.root_node_ids.push(id.clone());
                scene.nodes.push(c);
                new_ids.push(id);
            }
            Ok(vec![Command::DeleteNodes {
                scene_id: Some(scene.id.clone()),
                node_ids: new_ids,
            }])
        }
        Command::AlignNodes {
            scene_id,
            node_ids,
            mode,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            if node_ids.is_empty() {
                return Err(level_cmd_error(
                    "NO_NODES",
                    "هیچ جسمی انتخاب نشده.",
                    "No entities were selected.",
                ));
            }
            let (axis, kind) = parse_align_mode(mode)?;
            let scene = &mut project.scenes[si];
            for id in node_ids {
                if !scene.nodes.iter().any(|n| &n.id == id) {
                    return Err(node_not_found(id));
                }
            }
            let Some(sel) = level::selection_bounds(&scene.nodes, node_ids) else {
                return Err(level_cmd_error(
                    "NO_BOUNDS",
                    "محدودهٔ انتخاب محاسبه نشد.",
                    "Selection bounds could not be computed.",
                ));
            };
            let target = match kind {
                "min" => sel.min[axis],
                "max" => sel.max[axis],
                _ => (sel.min[axis] + sel.max[axis]) * 0.5,
            };
            let mut inverses = Vec::new();
            let snapshot = scene.nodes.clone();
            for id in node_ids {
                let Some(b) = level::node_world_bounds(&snapshot, id) else {
                    continue;
                };
                let current = match kind {
                    "min" => b.min[axis],
                    "max" => b.max[axis],
                    _ => (b.min[axis] + b.max[axis]) * 0.5,
                };
                let delta = target - current;
                if delta.abs() < 1e-9 {
                    continue;
                }
                if let Some(node) = scene.nodes.iter_mut().find(|n| n.id == *id) {
                    let old = node.transform;
                    node.transform.position[axis] += delta;
                    inverses.push(Command::SetTransform {
                        node_id: id.clone(),
                        transform: old,
                    });
                }
            }
            Ok(inverses)
        }
        Command::DistributeNodes {
            scene_id,
            node_ids,
            axis,
            mode,
            spacing,
        } => {
            let si = scene_index(project, scene_id.as_deref())?;
            if node_ids.len() < 2 {
                return Err(level_cmd_error(
                    "TOO_FEW_NODES",
                    "برای پخش منظم حداقل دو جسم لازمه.",
                    "Even distribution needs at least two entities.",
                ));
            }
            let ax = match axis.as_str() {
                "x" => 0usize,
                "y" => 1,
                "z" => 2,
                _ => {
                    return Err(level_cmd_error(
                        "DISTRIBUTE_AXIS",
                        "محور باید x، y یا z باشه.",
                        "Axis must be x, y or z.",
                    ))
                }
            };
            if !matches!(mode.as_str(), "even" | "spacing") {
                return Err(level_cmd_error(
                    "DISTRIBUTE_MODE",
                    "حالت پخش باید even یا spacing باشه.",
                    "Distribution mode must be even or spacing.",
                ));
            }
            let scene = &mut project.scenes[si];
            for id in node_ids {
                if !scene.nodes.iter().any(|n| &n.id == id) {
                    return Err(node_not_found(id));
                }
            }
            let snapshot = scene.nodes.clone();
            let mut entries: Vec<(String, f64)> = Vec::new();
            for id in node_ids {
                let Some(b) = level::node_world_bounds(&snapshot, id) else {
                    continue;
                };
                entries.push((id.clone(), (b.min[ax] + b.max[ax]) * 0.5));
            }
            entries.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            if entries.len() < 2 {
                return Ok(Vec::new());
            }
            let count = entries.len() as f64;
            let spacing_val = match mode.as_str() {
                "spacing" => {
                    let s = spacing.unwrap_or(1.0);
                    if !s.is_finite() || s <= 0.0 {
                        return Err(level_cmd_error(
                            "DISTRIBUTE_SPACING",
                            "فاصله باید عدد مثبت باشه.",
                            "Spacing must be a positive number.",
                        ));
                    }
                    s
                }
                _ => 0.0,
            };
            let first = entries[0].1;
            let last = entries[entries.len() - 1].1;
            let mut targets: Vec<(String, f64)> = Vec::new();
            let mut prev = first;
            for (i, (id, center)) in entries.iter().enumerate() {
                let target = if i == 0 {
                    *center
                } else if mode == "even" {
                    if i == entries.len() - 1 {
                        *center
                    } else {
                        first + (last - first) * i as f64 / (count - 1.0)
                    }
                } else {
                    prev + spacing_val
                };
                prev = target;
                targets.push((id.clone(), target - center));
            }
            let mut inverses = Vec::new();
            for (id, delta) in targets {
                if delta.abs() < 1e-9 {
                    continue;
                }
                if let Some(node) = scene.nodes.iter_mut().find(|n| n.id == *id) {
                    let old = node.transform;
                    node.transform.position[ax] += delta;
                    inverses.push(Command::SetTransform {
                        node_id: id,
                        transform: old,
                    });
                }
            }
            Ok(inverses)
        }
        Command::RemovePrefabDef { prefab_id } => {
            if let Some(pos) = project.prefabs.iter().position(|p| p.id == *prefab_id) {
                project.prefabs.remove(pos);
            }
            Ok(Vec::new())
        }
        Command::RestorePrefabDef { prefab } => {
            if let Some(pos) = project.prefabs.iter().position(|p| p.id == prefab.id) {
                let previous = std::mem::replace(&mut project.prefabs[pos], prefab.clone());
                Ok(vec![Command::RestorePrefabDef { prefab: previous }])
            } else {
                project.prefabs.push(prefab.clone());
                Ok(vec![Command::RemovePrefabDef {
                    prefab_id: prefab.id.clone(),
                }])
            }
        }
        Command::ApplyMaterialPreset {
            scene_id: _,
            node_ids,
            preset,
        } => {
            let params = materials::preset_params(preset)
                .map_err(|e| material_cmd_error("MATERIAL_PRESET", &e))?;
            if node_ids.is_empty() {
                return Err(material_cmd_error("NO_NODES", "هیچ جسمی انتخاب نشده."));
            }
            let mut inverses = Vec::new();
            for id in node_ids {
                let (si, ni) = find_node(project, id)?;
                let comps = &mut project.scenes[si].nodes[ni].components;
                if !comps
                    .iter()
                    .any(|c| matches!(c, Component::Material { .. }))
                {
                    return Err(material_cmd_error(
                        "MATERIAL_NOT_FOUND",
                        "این جسم متریال نداره که پیش‌تنظیم بگیره.",
                    ));
                }
                let old = comps.clone();
                let empty = BTreeMap::new();
                materials::apply_params_to_node(
                    &mut project.scenes[si].nodes[ni],
                    &params,
                    None,
                    None,
                    Some(&empty),
                )
                .map_err(|e| material_cmd_error("MATERIAL_PRESET", &e))?;
                if let Some(Component::MaterialExt {
                    material_id,
                    material_variant,
                    material_overrides,
                    ..
                }) = project.scenes[si].nodes[ni]
                    .components
                    .iter_mut()
                    .find(|c| matches!(c, Component::MaterialExt { .. }))
                {
                    *material_id = None;
                    *material_variant = None;
                    material_overrides.clear();
                }
                inverses.push(Command::RestoreNodeComponents {
                    node_id: id.clone(),
                    components: old,
                });
            }
            Ok(inverses)
        }
        Command::CopyMaterial {
            from_node_id,
            to_node_ids,
        } => {
            let (ssi, sni) = find_node(project, from_node_id)?;
            let source = project.scenes[ssi].nodes[sni].clone();
            let params = materials::params_from_node(&source).ok_or_else(|| {
                material_cmd_error("MATERIAL_NOT_FOUND", "جسم مبدأ متریال نداره.")
            })?;
            let (src_id, src_variant, src_overrides) = source
                .components
                .iter()
                .find_map(|c| match c {
                    Component::MaterialExt {
                        material_id,
                        material_variant,
                        material_overrides,
                        ..
                    } => Some((
                        material_id.clone(),
                        material_variant.clone(),
                        material_overrides.clone(),
                    )),
                    _ => None,
                })
                .unwrap_or((None, None, BTreeMap::new()));
            let mut inverses = Vec::new();
            for id in to_node_ids {
                if id == from_node_id {
                    continue;
                }
                let (si, ni) = find_node(project, id)?;
                if !project.scenes[si].nodes[ni]
                    .components
                    .iter()
                    .any(|c| matches!(c, Component::Material { .. }))
                {
                    return Err(material_cmd_error(
                        "MATERIAL_NOT_FOUND",
                        "یکی از اجسام مقصد متریال نداره.",
                    ));
                }
                let old = project.scenes[si].nodes[ni].components.clone();
                materials::apply_params_to_node(
                    &mut project.scenes[si].nodes[ni],
                    &params,
                    src_id.as_deref(),
                    src_variant.as_deref(),
                    Some(&src_overrides),
                )
                .map_err(|e| material_cmd_error("MATERIAL_COPY", &e))?;
                if let Some(Component::MaterialExt {
                    material_id,
                    material_variant,
                    material_overrides,
                    ..
                }) = project.scenes[si].nodes[ni]
                    .components
                    .iter_mut()
                    .find(|c| matches!(c, Component::MaterialExt { .. }))
                {
                    *material_id = src_id.clone();
                    *material_variant = src_variant.clone();
                    *material_overrides = src_overrides.clone();
                }
                inverses.push(Command::RestoreNodeComponents {
                    node_id: id.clone(),
                    components: old,
                });
            }
            Ok(inverses)
        }
        Command::SetMaterialOverride {
            node_id,
            field,
            value,
        } => {
            if !materials::MATERIAL_PARAM_FIELDS.contains(&field.as_str()) {
                return Err(material_cmd_error(
                    "MATERIAL_OVERRIDE_FIELD",
                    "این پارامتر متریال شناخته نشد.",
                ));
            }
            let (si, ni) = find_node(project, node_id)?;
            let node = &mut project.scenes[si].nodes[ni];
            let (def_id, variant, mut overrides) = node
                .components
                .iter()
                .find_map(|c| match c {
                    Component::MaterialExt {
                        material_id,
                        material_variant,
                        material_overrides,
                        ..
                    } => Some((
                        material_id.clone(),
                        material_variant.clone(),
                        material_overrides.clone(),
                    )),
                    _ => None,
                })
                .ok_or_else(|| {
                    material_cmd_error(
                        "MATERIAL_NOT_LINKED",
                        "این جسم به متریال کتابخانه وصل نیست؛ اول یک متریال کتابخانه‌ای اعمال کن.",
                    )
                })?;
            let Some(def_id) = def_id else {
                return Err(material_cmd_error(
                    "MATERIAL_NOT_LINKED",
                    "این جسم به متریال کتابخانه وصل نیست؛ اول یک متریال کتابخانه‌ای اعمال کن.",
                ));
            };
            let def = project
                .materials
                .iter()
                .find(|m| m.id == def_id)
                .cloned()
                .ok_or_else(|| {
                    material_cmd_error("MATERIAL_NOT_FOUND", "متریال کتابخانه پیدا نشد.")
                })?;
            overrides.insert(field.clone(), value.clone());
            let resolved = materials::resolve_material(&def, variant.as_deref(), &overrides)
                .map_err(|e| material_cmd_error("MATERIAL_OVERRIDE", &e))?;
            let old = node.components.clone();
            materials::apply_params_to_node(
                node,
                &resolved,
                Some(&def_id),
                variant.as_deref(),
                Some(&overrides),
            )
            .map_err(|e| material_cmd_error("MATERIAL_OVERRIDE", &e))?;
            Ok(vec![Command::RestoreNodeComponents {
                node_id: node_id.clone(),
                components: old,
            }])
        }
        Command::ResetMaterialOverrides { node_id } => {
            let (si, ni) = find_node(project, node_id)?;
            let node = &mut project.scenes[si].nodes[ni];
            let (def_id, variant) = node
                .components
                .iter()
                .find_map(|c| match c {
                    Component::MaterialExt {
                        material_id,
                        material_variant,
                        ..
                    } => Some((material_id.clone(), material_variant.clone())),
                    _ => None,
                })
                .ok_or_else(|| {
                    material_cmd_error("MATERIAL_NOT_LINKED", "متریال کتابخانه‌ای وصل نیست.")
                })?;
            let Some(def_id) = def_id else {
                return Err(material_cmd_error(
                    "MATERIAL_NOT_LINKED",
                    "متریال کتابخانه‌ای وصل نیست.",
                ));
            };
            let def = project
                .materials
                .iter()
                .find(|m| m.id == def_id)
                .cloned()
                .ok_or_else(|| {
                    material_cmd_error("MATERIAL_NOT_FOUND", "متریال کتابخانه پیدا نشد.")
                })?;
            let empty = BTreeMap::new();
            let resolved = materials::resolve_material(&def, variant.as_deref(), &empty)
                .map_err(|e| material_cmd_error("MATERIAL_OVERRIDE", &e))?;
            let old = node.components.clone();
            materials::apply_params_to_node(
                node,
                &resolved,
                Some(&def_id),
                variant.as_deref(),
                Some(&empty),
            )
            .map_err(|e| material_cmd_error("MATERIAL_OVERRIDE", &e))?;
            Ok(vec![Command::RestoreNodeComponents {
                node_id: node_id.clone(),
                components: old,
            }])
        }
        Command::CreateMaterialDef { material } => {
            validate_material_def(material)?;
            if project.materials.iter().any(|m| m.id == material.id) {
                return Err(material_cmd_error(
                    "MATERIAL_EXISTS",
                    "متریالی با این شناسه در کتابخانه هست.",
                ));
            }
            project.materials.push(material.clone());
            Ok(vec![Command::RemoveMaterialDef {
                material_id: material.id.clone(),
            }])
        }
        Command::UpdateMaterialDef { material } => {
            validate_material_def(material)?;
            let Some(pos) = project.materials.iter().position(|m| m.id == material.id) else {
                return Err(material_cmd_error(
                    "MATERIAL_NOT_FOUND",
                    "متریال کتابخانه پیدا نشد.",
                ));
            };
            let old_def = std::mem::replace(&mut project.materials[pos], material.clone());
            let mut inverses = Vec::new();
            for si in 0..project.scenes.len() {
                for ni in 0..project.scenes[si].nodes.len() {
                    let linked =
                        project.scenes[si].nodes[ni]
                            .components
                            .iter()
                            .find_map(|c| match c {
                                Component::MaterialExt {
                                    material_id,
                                    material_variant,
                                    material_overrides,
                                    ..
                                } if material_id.as_deref() == Some(material.id.as_str()) => {
                                    Some((material_variant.clone(), material_overrides.clone()))
                                }
                                _ => None,
                            });
                    let Some((variant, overrides)) = linked else {
                        continue;
                    };
                    let resolved =
                        materials::resolve_material(material, variant.as_deref(), &overrides)
                            .map_err(|e| material_cmd_error("MATERIAL_OVERRIDE", &e))?;
                    let node_id = project.scenes[si].nodes[ni].id.clone();
                    let old_components = project.scenes[si].nodes[ni].components.clone();
                    materials::apply_params_to_node(
                        &mut project.scenes[si].nodes[ni],
                        &resolved,
                        Some(&material.id),
                        variant.as_deref(),
                        Some(&overrides),
                    )
                    .map_err(|e| material_cmd_error("MATERIAL_UPDATE", &e))?;
                    inverses.push(Command::RestoreNodeComponents {
                        node_id,
                        components: old_components,
                    });
                }
            }
            inverses.push(Command::RestoreMaterialDef { material: old_def });
            Ok(inverses)
        }
        Command::DeleteMaterialDef { material_id } => {
            let Some(pos) = project.materials.iter().position(|m| &m.id == material_id) else {
                return Err(material_cmd_error(
                    "MATERIAL_NOT_FOUND",
                    "متریال کتابخانه پیدا نشد.",
                ));
            };
            let uses = project
                .scenes
                .iter()
                .flat_map(|s| s.nodes.iter())
                .filter(|n| {
                    n.components.iter().any(|c| {
                        matches!(c, Component::MaterialExt { material_id: Some(id), .. } if id == material_id)
                    })
                })
                .count();
            if uses > 0 {
                return Err(material_cmd_error(
                    "MATERIAL_IN_USE",
                    "این متریال هنوز روی جسم‌ها استفاده می‌شه؛ اول اتصالش رو بردار.",
                ));
            }
            let old = project.materials.remove(pos);
            Ok(vec![Command::RestoreMaterialDef { material: old }])
        }
        Command::ApplyMaterialDef {
            scene_id: _,
            node_ids,
            material_id,
            variant,
        } => {
            let def = project
                .materials
                .iter()
                .find(|m| &m.id == material_id)
                .cloned()
                .ok_or_else(|| {
                    material_cmd_error("MATERIAL_NOT_FOUND", "متریال کتابخانه پیدا نشد.")
                })?;
            if let Some(v) = variant {
                if !def.variants.iter().any(|x| &x.id == v) {
                    return Err(material_cmd_error(
                        "MATERIAL_VARIANT",
                        "این نسخهٔ متریال در کتابخانه نیست.",
                    ));
                }
            }
            let empty = BTreeMap::new();
            let resolved = materials::resolve_material(&def, variant.as_deref(), &empty)
                .map_err(|e| material_cmd_error("MATERIAL_VARIANT", &e))?;
            let mut inverses = Vec::new();
            for id in node_ids {
                let (si, ni) = find_node(project, id)?;
                if !project.scenes[si].nodes[ni]
                    .components
                    .iter()
                    .any(|c| matches!(c, Component::Material { .. }))
                {
                    return Err(material_cmd_error(
                        "MATERIAL_NOT_FOUND",
                        "این جسم متریال نداره.",
                    ));
                }
                let old = project.scenes[si].nodes[ni].components.clone();
                materials::apply_params_to_node(
                    &mut project.scenes[si].nodes[ni],
                    &resolved,
                    Some(material_id),
                    variant.as_deref(),
                    Some(&empty),
                )
                .map_err(|e| material_cmd_error("MATERIAL_APPLY", &e))?;
                inverses.push(Command::RestoreNodeComponents {
                    node_id: id.clone(),
                    components: old,
                });
            }
            Ok(inverses)
        }
        Command::RestoreNodeComponents {
            node_id,
            components,
        } => {
            let (si, ni) = find_node(project, node_id)?;
            project.scenes[si].nodes[ni].components = components.clone();
            Ok(Vec::new())
        }
        Command::RemoveMaterialDef { material_id } => {
            if let Some(pos) = project.materials.iter().position(|m| &m.id == material_id) {
                project.materials.remove(pos);
            }
            Ok(Vec::new())
        }
        Command::RestoreMaterialDef { material } => {
            if let Some(pos) = project.materials.iter().position(|m| m.id == material.id) {
                let previous = std::mem::replace(&mut project.materials[pos], material.clone());
                Ok(vec![Command::RestoreMaterialDef { material: previous }])
            } else {
                project.materials.push(material.clone());
                Ok(vec![Command::RemoveMaterialDef {
                    material_id: material.id.clone(),
                }])
            }
        }
        Command::ApplyMoodPreset { scene_id, preset } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let env = lighting::mood_environment(preset).map_err(|e| {
                BusError::new(
                    "LIGHTING_MOOD",
                    format!("پیش‌تنظیم نور و هوا شناخته نشد: {e}"),
                    format!("Unknown lighting mood preset: {e}"),
                    "یکی از پیش‌تنظیم‌های mood رو انتخاب کن.",
                    "Pick one of the mood presets.",
                )
            })?;
            let old = std::mem::replace(&mut project.scenes[si].environment, env);
            Ok(vec![Command::SetEnvironment {
                scene_id: Some(project.scenes[si].id.clone()),
                environment: old,
            }])
        }
        Command::SetTimeOfDay { scene_id, hour } => {
            if !hour.is_finite() || !(0.0..=24.0).contains(hour) {
                return Err(BusError::new(
                    "TIME_OF_DAY",
                    "ساعت روز باید بین ۰ تا ۲۴ باشه.",
                    "Time of day must be between 0 and 24.",
                    "یک ساعت معتبر انتخاب کن.",
                    "Pick a valid hour.",
                ));
            }
            let si = scene_index(project, scene_id.as_deref())?;
            let old = project.scenes[si].environment.clone();
            project.scenes[si].environment.time_of_day = *hour;
            project.scenes[si].environment.sun_direction_deg =
                lighting::sun_angles(*hour).rotation_deg;
            Ok(vec![Command::SetEnvironment {
                scene_id: Some(project.scenes[si].id.clone()),
                environment: old,
            }])
        }
        Command::SetDayNight {
            scene_id,
            day_night,
        } => {
            if let Some(d) = day_night {
                if !d.duration_secs.is_finite()
                    || !(1.0..=86_400.0).contains(&d.duration_secs)
                    || !(0.0..=24.0).contains(&d.start_hour)
                    || !(0.0..=24.0).contains(&d.dawn_hour)
                    || !(0.0..=24.0).contains(&d.dusk_hour)
                {
                    return Err(BusError::new(
                        "DAY_NIGHT_RANGE",
                        "تنظیمات چرخهٔ شبانه‌روز معتبر نیست.",
                        "Day/night cycle settings are invalid.",
                        "مدت و ساعت‌ها رو در محدودهٔ درست وارد کن.",
                        "Enter duration and hours in valid ranges.",
                    ));
                }
            }
            let si = scene_index(project, scene_id.as_deref())?;
            let old = std::mem::replace(
                &mut project.scenes[si].environment.day_night,
                day_night.clone(),
            );
            Ok(vec![Command::SetDayNight {
                scene_id: Some(project.scenes[si].id.clone()),
                day_night: old,
            }])
        }
        Command::AddLightProbe { scene_id, probe } => {
            if probe.id.trim().is_empty()
                || !probe.position.iter().all(|v| v.is_finite())
                || !probe.range.is_finite()
                || probe.range <= 0.0
                || !["omni", "reflection"].contains(&probe.kind.as_str())
            {
                return Err(BusError::new(
                    "LIGHT_PROBE_INVALID",
                    "مشخصات پروب نور معتبر نیست.",
                    "Light probe settings are invalid.",
                    "شناسه، مکان، نوع و شعاع پروب رو بررسی کن.",
                    "Check the probe id, position, kind and range.",
                ));
            }
            let si = scene_index(project, scene_id.as_deref())?;
            if project.scenes[si]
                .environment
                .probes
                .iter()
                .any(|p| p.id == probe.id)
            {
                return Err(BusError::new(
                    "LIGHT_PROBE_DUPLICATE",
                    "پروبی با این شناسه از قبل هست.",
                    "A probe with that id already exists.",
                    "یک شناسهٔ تازه انتخاب کن.",
                    "Pick a fresh id.",
                ));
            }
            project.scenes[si].environment.probes.push(probe.clone());
            Ok(vec![Command::RemoveLightProbe {
                scene_id: Some(project.scenes[si].id.clone()),
                probe_id: probe.id.clone(),
            }])
        }
        Command::RemoveLightProbe { scene_id, probe_id } => {
            let si = scene_index(project, scene_id.as_deref())?;
            let pos = project.scenes[si]
                .environment
                .probes
                .iter()
                .position(|p| &p.id == probe_id)
                .ok_or_else(|| {
                    BusError::new(
                        "LIGHT_PROBE_NOT_FOUND",
                        "این پروب نور پیدا نشد.",
                        "Light probe was not found.",
                        "فهرست پروب‌ها رو تازه کن.",
                        "Refresh the probe list.",
                    )
                })?;
            let old = project.scenes[si].environment.probes.remove(pos);
            Ok(vec![Command::AddLightProbe {
                scene_id: Some(project.scenes[si].id.clone()),
                probe: old,
            }])
        }
    }
}

fn material_cmd_error(code: &str, message: &str) -> BusError {
    let fa = match code {
        "MATERIAL_PRESET" => format!("پیش‌تنظیم متریال شناخته نشد یا پشتیبانی نمی‌شه: {message}"),
        "MATERIAL_NOT_FOUND" => "این جسم یا متریال کتابخانه پیدا نشد.".to_string(),
        "MATERIAL_NOT_LINKED" => {
            "این جسم به متریال کتابخانه وصل نیست؛ اول یک متریال کتابخانه‌ای اعمال کن.".to_string()
        }
        "MATERIAL_IN_USE" => {
            "این متریال هنوز روی جسم‌ها استفاده می‌شه؛ اول اتصالش رو بردار.".to_string()
        }
        "MATERIAL_OVERRIDE" => format!("بازنویسی متریال معتبر نیست: {message}"),
        "NO_NODES" => "هیچ جسمی انتخاب نشده.".to_string(),
        _ => format!("عملیات متریال انجام نشد: {message}"),
    };
    let en = match code {
        "MATERIAL_PRESET" => format!("Unknown or unsupported material preset: {message}"),
        "MATERIAL_NOT_FOUND" => "The entity or library material was not found.".to_string(),
        "MATERIAL_NOT_LINKED" => {
            "This entity is not linked to a library material; apply one first.".to_string()
        }
        "MATERIAL_IN_USE" => {
            "This material is still used by entities; unlink it first.".to_string()
        }
        "MATERIAL_OVERRIDE" => format!("Material override is invalid: {message}"),
        "NO_NODES" => "No entities were selected.".to_string(),
        _ => format!("The material operation failed: {message}"),
    };
    BusError::new(
        code,
        fa,
        en,
        "متریال یا انتخاب رو بررسی کن و دوباره امتحان کن.",
        "Check the material or selection and try again.",
    )
}

fn validate_material_def(def: &MaterialDef) -> BusResult<()> {
    if def.id.trim().is_empty() {
        return Err(material_cmd_error("MATERIAL_ID", "material id is empty"));
    }
    if def.name_fa.trim().is_empty() || def.name_en.trim().is_empty() {
        return Err(material_cmd_error(
            "MATERIAL_NAME",
            "fa/en names are required",
        ));
    }
    let p = &def.params;
    if !p.roughness.is_finite()
        || !(0.0..=1.0).contains(&p.roughness)
        || !p.metalness.is_finite()
        || !(0.0..=1.0).contains(&p.metalness)
        || !p.transparency.is_finite()
        || !(0.0..=1.0).contains(&p.transparency)
        || !p.emissive_strength.is_finite()
        || p.emissive_strength < 0.0
        || !p.uv_scale.is_finite()
        || p.uv_scale <= 0.0
        || !p.parallax_depth.is_finite()
        || !(0.0..=0.1).contains(&p.parallax_depth)
        || !p.uv_offset.iter().all(|v| v.is_finite())
        || !is_hex_color(&p.color)
        || !is_hex_color(&p.emissive)
        || !is_hex_color(&p.outline_color)
    {
        return Err(material_cmd_error(
            "MATERIAL_PARAMS",
            "parameter range is invalid",
        ));
    }
    let mut vids = BTreeSet::new();
    for v in &def.variants {
        if v.id.trim().is_empty() || !vids.insert(v.id.as_str()) {
            return Err(material_cmd_error(
                "MATERIAL_VARIANT",
                "variant id is empty or duplicated",
            ));
        }
        materials::apply_param_overrides(&def.params, &v.overrides)
            .map_err(|e| material_cmd_error("MATERIAL_VARIANT", &e))?;
    }
    Ok(())
}

fn is_hex_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

fn level_cmd_error(code: &str, fa: &str, en: &str) -> BusError {
    BusError::new(
        code,
        fa,
        en,
        "انتخاب یا مقادیر ابزار چیدمان رو درست کن و دوباره امتحان کن.",
        "Adjust the selection or level tool values and try again.",
    )
}

fn validate_vec3(v: [f64; 3], label: &str) -> BusResult<()> {
    if v.iter().any(|x| !x.is_finite()) {
        return Err(level_cmd_error(
            "INVALID_VEC3",
            &format!("مقدار {label} باید عدد معتبر باشه."),
            &format!("{label} must contain finite numbers."),
        ));
    }
    Ok(())
}

fn parse_align_mode(mode: &str) -> BusResult<(usize, &'static str)> {
    let axis = match mode.chars().last() {
        Some('X') | Some('x') => 0usize,
        Some('Y') | Some('y') => 1,
        Some('Z') | Some('z') => 2,
        _ => {
            return Err(level_cmd_error(
                "ALIGN_MODE",
                "حالت تراز باید با X، Y یا Z تمام بشه.",
                "Align mode must end with X, Y or Z.",
            ))
        }
    };
    let kind = if mode.starts_with("min") {
        "min"
    } else if mode.starts_with("max") {
        "max"
    } else if mode.starts_with("center") {
        "center"
    } else {
        return Err(level_cmd_error(
            "ALIGN_MODE",
            "حالت تراز باید min، center یا max باشه.",
            "Align mode must be min, center or max.",
        ));
    };
    Ok((axis, kind))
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
