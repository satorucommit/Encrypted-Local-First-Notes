use serde::{Deserialize, Serialize};

/// Lightweight note metadata held in the encrypted vault index and sent to the sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummary {
    pub id: String,
    pub title: String,
    pub preview: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Full decrypted note returned by `get_note`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    pub content: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Input payload sent from the frontend to create or update a note.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteInput {
    pub id: Option<String>,
    pub title: String,
    pub content: String,
}

/// Payload emitted alongside the `vault://locked` event.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultLockedPayload {
    pub reason: &'static str,
}

impl Note {
    pub fn to_summary(&self) -> NoteSummary {
        NoteSummary {
            id: self.id.clone(),
            title: self.title.clone(),
            preview: build_preview(&self.content),
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

/// Build a concise single-line plain preview from note markdown content.
pub fn build_preview(content: &str) -> String {
    let snippet: String = content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(2)
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(120)
        .collect();
    snippet
}
