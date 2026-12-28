//! Local per-project assistant chat transcript persistence (JSON on disk),
//! separate from the single IR scene so export/delete never mutates scenes.

use ir::agent::{AgentChat, ChatMessage};
use std::fs;
use std::path::PathBuf;

fn chat_path(project_dir: &std::path::Path) -> PathBuf {
    project_dir.join(".triadia").join("agent_chat.json")
}

pub fn load_chat(project_dir: &std::path::Path) -> Result<AgentChat, (String, String)> {
    let path = chat_path(project_dir);
    if !path.exists() {
        return Ok(AgentChat::default());
    }
    let text = fs::read_to_string(&path).map_err(|e| {
        (
            format!("فایل چت دستیار خوانده نشد: {e}"),
            format!("The assistant chat file could not be read: {e}"),
        )
    })?;
    let parsed: AgentChat = serde_json::from_str(&text).map_err(|e| {
        (
            format!("فایل چت دستیار خراب است و نمی‌شود بازش کرد: {e}"),
            format!("The assistant chat file is corrupt and cannot be opened: {e}"),
        )
    })?;
    Ok(parsed)
}

pub fn save_chat(project_dir: &std::path::Path, chat: &AgentChat) -> Result<(), (String, String)> {
    let path = chat_path(project_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            (
                format!("پوشهٔ چت دستیار ساخته نشد: {e}"),
                format!("The assistant chat folder could not be created: {e}"),
            )
        })?;
    }
    let text = serde_json::to_string_pretty(chat).map_err(|e| (e.to_string(), e.to_string()))?;
    fs::write(&path, text).map_err(|e| {
        (
            format!("چت دستیار ذخیره نشد: {e}"),
            format!("The assistant chat could not be saved: {e}"),
        )
    })
}

pub fn delete_chat(project_dir: &std::path::Path) -> Result<bool, (String, String)> {
    let path = chat_path(project_dir);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| {
            (
                format!("چت دستیار پاک نشد: {e}"),
                format!("The assistant chat could not be deleted: {e}"),
            )
        })?;
        Ok(true)
    } else {
        Ok(false)
    }
}

pub fn push_message(chat: &mut AgentChat, mut msg: ChatMessage) -> ChatMessage {
    let seq = chat.next_seq();
    msg.seq = seq;
    if msg.id.is_empty() {
        msg.id = chat.next_message_id(seq);
    }
    chat.messages.push(msg.clone());
    msg
}
