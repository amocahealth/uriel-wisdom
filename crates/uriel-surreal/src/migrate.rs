//! Versioned schema migrations and `schema_meta` embedding-space guard.

use surrealdb::Surreal;
use surrealdb::engine::any::Any;
use tracing::info;
use uriel_core::{Result, SchemaMeta, UrielError};

use crate::convert::{SchemaMetaRow, rid};

include!(concat!(env!("OUT_DIR"), "/migrations.rs"));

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

    let existing = read_schema_meta(db).await?;

    if let Some(meta) = existing {
        verify_embedding_and_version(&meta, embed_model, embed_dim)?;
        if meta.version < SCHEMA_VERSION {
            apply_migrations(db, meta.version, embed_model, embed_dim).await?;
            return write_schema_meta(db, embed_model, embed_dim).await;
        }
        return Ok(meta);
    }

    apply_migrations(db, 0, embed_model, embed_dim).await?;
    write_schema_meta(db, embed_model, embed_dim).await
}

async fn read_schema_meta(db: &Surreal<Any>) -> Result<Option<SchemaMeta>> {
    let mut response = db
        .query("SELECT version, embed_model, embed_dim, applied_at FROM $id")
        .bind(("id", rid("schema_meta", "current")))
        .await
        .map_err(|e| UrielError::Storage(format!("failed querying schema_meta: {e}")))?;
    match response.take::<Vec<SchemaMetaRow>>(0) {
        Ok(rows) => Ok(rows.into_iter().next().map(Into::into)),
        Err(error) => {
            let message = error.to_string();
            if message.contains("schema_meta") && message.contains("does not exist") {
                Ok(None)
            } else {
                Err(UrielError::Storage(format!(
                    "failed decoding schema_meta: {error}"
                )))
            }
        }
    }
}

fn verify_embedding_and_version(
    meta: &SchemaMeta,
    embed_model: &str,
    embed_dim: usize,
) -> Result<()> {
    if meta.embed_model != embed_model || meta.embed_dim != embed_dim {
        return Err(UrielError::EmbeddingMismatch {
            expected_model: meta.embed_model.clone(),
            expected_dim: meta.embed_dim,
            actual_model: embed_model.to_owned(),
            actual_dim: embed_dim,
        });
    }
    if meta.version > SCHEMA_VERSION {
        return Err(UrielError::SchemaMismatch {
            database: meta.version,
            expected: SCHEMA_VERSION,
        });
    }
    Ok(())
}

async fn apply_migrations(
    db: &Surreal<Any>,
    from_version: u32,
    embed_model: &str,
    embed_dim: usize,
) -> Result<()> {
    for migration in MIGRATIONS
        .iter()
        .filter(|migration| migration.version > from_version)
    {
        let sql = migration
            .sql
            .replace("{{EMBED_DIM}}", &embed_dim.to_string());
        let response = db.query(sql).await.map_err(|error| {
            UrielError::Storage(format!(
                "failed applying migration {}: {error}",
                migration.file_name
            ))
        })?;
        response.check().map_err(|error| {
            UrielError::Storage(format!(
                "migration {} returned error: {error}",
                migration.file_name
            ))
        })?;
        info!(
            version = migration.version,
            file_name = migration.file_name,
            embed_dim,
            "applied Uriel SurrealDB schema migration"
        );
        write_schema_meta_at(db, embed_model, embed_dim, migration.version).await?;
    }
    Ok(())
}

async fn write_schema_meta(
    db: &Surreal<Any>,
    embed_model: &str,
    embed_dim: usize,
) -> Result<SchemaMeta> {
    write_schema_meta_at(db, embed_model, embed_dim, SCHEMA_VERSION).await
}

async fn write_schema_meta_at(
    db: &Surreal<Any>,
    embed_model: &str,
    embed_dim: usize,
    version: u32,
) -> Result<SchemaMeta> {
    let meta_id = rid("schema_meta", "current");
    let mut meta_resp = db
        .query(
            "UPSERT $id CONTENT { version: $version, embed_model: $model, embed_dim: $dim, applied_at: time::now() }",
        )
        .bind(("id", meta_id))
        .bind(("version", i64::from(version)))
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn bundled_schema_uses_the_requested_embedding_dimension() {
        assert!(!MIGRATIONS.is_empty());
        assert_eq!(MIGRATIONS.len(), 1);
        assert_eq!(MIGRATIONS[0].version, 2);
        let sql = MIGRATIONS[0].sql.replace("{{EMBED_DIM}}", "1024");

        assert!(sql.contains("HNSW DIMENSION 1024"));
        assert!(!sql.contains("{{EMBED_DIM}}"));
    }

    #[test]
    fn verifies_embedding_before_schema_version() {
        let meta = SchemaMeta {
            version: SCHEMA_VERSION,
            embed_model: "model-a".into(),
            embed_dim: 768,
            applied_at: Utc::now(),
        };

        assert!(matches!(
            verify_embedding_and_version(&meta, "model-b", 768),
            Err(UrielError::EmbeddingMismatch { .. })
        ));
        assert!(verify_embedding_and_version(&meta, "model-a", 768).is_ok());
    }
}
