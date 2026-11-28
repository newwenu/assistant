//! 附件引用账本（§3.10 第 1 条）的存储侧：一条 JOIN 拿全引用行与所属会话标题。

use std::collections::HashSet;

use rusqlite::Connection;

use crate::attachment_store;
use crate::error::StorageError;

/// 引用侧数据：`referenced` 判孤儿，`rows` 供会话分组与「共享 / 仅引用一次」计数。
pub struct AttachmentRefs {
    pub referenced: HashSet<String>,
    pub rows: Vec<ConvAttachmentRow>,
}

pub struct ConvAttachmentRow {
    pub conversation_id: String,
    pub attachment_id: String,
    pub title: String,
    pub updated_at: i64,
}

/// 一次连接、一条 JOIN 拿全：标题与 `updated_at` 随行带回，避免逐会话回查（N+1）。
pub fn load_attachment_refs(conn: &Connection) -> Result<AttachmentRefs, StorageError> {
    let referenced = attachment_store::get_all_referenced_attachment_ids(conn)?
        .into_iter()
        .collect();

    let mut stmt = conn
        .prepare(
            "SELECT ar.conversation_id, ar.attachment_id, \
                    COALESCE(c.title, ar.conversation_id), COALESCE(c.updated_at, 0) \
             FROM attachment_refs ar \
             LEFT JOIN conversations c ON c.id = ar.conversation_id \
             ORDER BY ar.conversation_id",
        )
        .map_err(|e| StorageError::other(e.to_string()))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(ConvAttachmentRow {
                conversation_id: row.get(0)?,
                attachment_id: row.get(1)?,
                title: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })
        .map_err(|e| StorageError::other(e.to_string()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| StorageError::other(e.to_string()))?;

    Ok(AttachmentRefs { referenced, rows })
}
