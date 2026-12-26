//! Transactional Command Bus: every IR mutation flows through here with
//! preview/Diff, confirmation classes, session-only undo/redo, and a persisted
//! audit log of user/agent/system transactions.
#![allow(clippy::result_large_err)]

pub mod audit;
pub mod bus;
pub mod command;
pub mod diff;
pub mod error;

pub use audit::{AuditEntry, AuditLog};
pub use bus::{
    apply_command, now_ms, Actor, CancelOutcome, ChangeOutcome, CommandBus, CommitOutcome,
    Confirmation, HistoryEntry, HistorySummary, Transaction, TransactionPreview,
};
pub use command::{
    component_label_en, component_label_fa, component_type_name, count_subtree, fa_number, Command,
};
pub use diff::{
    budget_counts, card_kind_fa, compute_diff, BudgetCounts, BudgetDelta, Diff, DiffEntity,
    FieldChange,
};
pub use error::{BusError, BusResult};
