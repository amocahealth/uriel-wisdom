//! Versioned schema migrations and `schema_meta` embedding-space guard.

use surrealdb::Surreal;
use surrealdb::engine::any::Any;
use tracing::info;
use uriel_core::{Result, SchemaMeta, UrielError};

use crate::convert::{SchemaMetaRow, rid};

/// Current bundled schema migration version.
pub const SCHEMA_VERSION: u32 = 1;

const MIGRATION_0001: &str = include_str!("../../../schema/0001_init.surql");

/// Apply schema migrations and strictly verify `embed_model` + `embed_dim` compatibility.
pub async fn ensure_schema(
    db: &Surreal<Any>,
    embed_model: &str,
    embed_dim: usize,
) -> Result<SchemaMeta> {
    if embed_dim == 0 {
        return Err(UrielError::Validation(
            "embedding dimension must be greater than zero".into(),
        ));
    }

    // Attempt to read schema_meta; on a fresh DB the table/record does not exist yet.
    let mut existing_resp = db
        .query("SELECT version, embed_model, embed_dim, applied_at FROM $id")
        .bind(("id", rid("schema_meta", "current")))
        .await
        .map_err(|e| UrielError::Storage(format!("failed querying schema_meta: {e}")))?;

    let existing = existing_resp
        .take::<Vec<SchemaMetaRow>>(0)
        .ok()
        .and_then(|rows| rows.into_iter().next());

    if let Some(row) = existing {
        let meta: SchemaMeta = row.into();
        meta.verify_compatibility(SCHEMA_VERSION, embed_model, embed_dim)?;
        return Ok(meta);
    }

    // Fresh database — apply 0001_init.surql with the active embedding dimension.
    let sql = MIGRATION_0001.replace("{{EMBED_DIM}}", &embed_dim.to_string());
    let resp = db
        .query(sql)
        .await
        .map_err(|e| UrielError::Storage(format!("failed applying migration 0001: {e}")))?;
    resp.check()
        .map_err(|e| UrielError::Storage(format!("migration 0001 returned error: {e}")))?;

    let meta_id = rid("schema_meta", "current");
    let mut meta_resp = db
        .query(
            "CREATE $id CONTENT { version: $version, embed_model: $model, embed_dim: $dim, applied_at: time::now() }",
        )
        .bind(("id", meta_id))
        .bind(("version", i64::from(SCHEMA_VERSION)))
        .bind(("model", embed_model.to_owned()))
        .bind(("dim", embed_dim as i64))
        .await
        .map_err(|e| UrielError::Storage(format!("failed writing schema_meta: {e}")))?;

    meta_resp
        .take::<Vec<SchemaMetaRow>>(0)
        .map_err(|e| UrielError::Storage(format!("failed reading created schema_meta: {e}")))?
        .into_iter()
        .next()
        .map(Into::into)
        .inspect(|m: &SchemaMeta| {
            info!(
                version = m.version,
                embed_model = %m.embed_model,
                embed_dim = m.embed_dim,
                "applied Uriel SurrealDB schema"
            );
        })
        .ok_or_else(|| UrielError::Storage("schema_meta creation returned empty result".into()))
}
