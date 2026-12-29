//! Analytics using DuckDB for OLAP queries

use std::sync::Arc;
use std::time::Duration;

use duckdb::{Connection, params};

use crate::db::Database;

/// DuckDB analytics engine
pub struct Analytics {
    conn: Connection,
}

impl Analytics {
    /// Create new analytics engine
    pub fn new(path: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(path)?;

        // Create tables
        conn.execute_batch(
            r#"
            -- Daily usage aggregations
            CREATE TABLE IF NOT EXISTS daily_usage (
                date DATE NOT NULL,
                tenant_id VARCHAR NOT NULL,
                model_tier VARCHAR NOT NULL,
                total_duration_seconds DOUBLE NOT NULL,
                total_cost_microdollars BIGINT NOT NULL,
                job_count INTEGER NOT NULL,
                PRIMARY KEY (date, tenant_id, model_tier)
            );

            -- Monthly billing summaries
            CREATE TABLE IF NOT EXISTS monthly_billing (
                month VARCHAR NOT NULL,
                tenant_id VARCHAR NOT NULL,
                total_duration_seconds DOUBLE NOT NULL,
                total_cost_microdollars BIGINT NOT NULL,
                job_count INTEGER NOT NULL,
                PRIMARY KEY (month, tenant_id)
            );

            -- Model performance metrics
            CREATE TABLE IF NOT EXISTS model_metrics (
                date DATE NOT NULL,
                model_tier VARCHAR NOT NULL,
                avg_processing_time_seconds DOUBLE,
                p50_processing_time_seconds DOUBLE,
                p95_processing_time_seconds DOUBLE,
                p99_processing_time_seconds DOUBLE,
                error_count INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (date, model_tier)
            );
            "#,
        )?;

        Ok(Self { conn })
    }

    /// Roll up usage records from SQLite
    pub fn rollup_usage(&self, records: &[crate::db::UsageRecord]) -> anyhow::Result<()> {
        if records.is_empty() {
            return Ok(());
        }

        // Insert into daily aggregations
        let mut stmt = self.conn.prepare(
            "INSERT INTO daily_usage (date, tenant_id, model_tier, total_duration_seconds, total_cost_microdollars, job_count)
             VALUES (?, ?, ?, ?, ?, 1)
             ON CONFLICT (date, tenant_id, model_tier)
             DO UPDATE SET
                total_duration_seconds = total_duration_seconds + excluded.total_duration_seconds,
                total_cost_microdollars = total_cost_microdollars + excluded.total_cost_microdollars,
                job_count = job_count + 1"
        )?;

        for record in records {
            let date = chrono::DateTime::from_timestamp(record.created_at, 0)
                .map(|dt| dt.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| "1970-01-01".to_string());

            stmt.execute(params![
                date,
                record.tenant_id,
                record.model_tier,
                record.duration_seconds,
                record.cost_microdollars,
            ])?;
        }

        tracing::debug!(count = records.len(), "Rolled up usage records");
        Ok(())
    }

    /// Generate monthly billing summary
    pub fn generate_monthly_summary(&self, month: &str) -> anyhow::Result<()> {
        self.conn.execute(
            r#"
            INSERT INTO monthly_billing (month, tenant_id, total_duration_seconds, total_cost_microdollars, job_count)
            SELECT
                ?1 as month,
                tenant_id,
                SUM(total_duration_seconds),
                SUM(total_cost_microdollars),
                SUM(job_count)
            FROM daily_usage
            WHERE strftime('%Y-%m', date) = ?1
            GROUP BY tenant_id
            ON CONFLICT (month, tenant_id)
            DO UPDATE SET
                total_duration_seconds = excluded.total_duration_seconds,
                total_cost_microdollars = excluded.total_cost_microdollars,
                job_count = excluded.job_count
            "#,
            params![month],
        )?;

        tracing::info!(month = %month, "Generated monthly billing summary");
        Ok(())
    }

    /// Get tenant usage for billing
    pub fn get_tenant_usage(&self, tenant_id: &str, month: &str) -> anyhow::Result<TenantUsage> {
        let mut stmt = self.conn.prepare(
            "SELECT total_duration_seconds, total_cost_microdollars, job_count
             FROM monthly_billing
             WHERE tenant_id = ? AND month = ?",
        )?;

        let usage = stmt.query_row(params![tenant_id, month], |row| {
            Ok(TenantUsage {
                tenant_id: tenant_id.to_string(),
                month: month.to_string(),
                total_duration_seconds: row.get(0)?,
                total_cost_microdollars: row.get(1)?,
                job_count: row.get(2)?,
            })
        })?;

        Ok(usage)
    }

    /// Get usage by model tier
    pub fn get_usage_by_model(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> anyhow::Result<Vec<ModelUsage>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT
                model_tier,
                SUM(total_duration_seconds) as duration,
                SUM(total_cost_microdollars) as cost,
                SUM(job_count) as jobs
            FROM daily_usage
            WHERE date >= ? AND date <= ?
            GROUP BY model_tier
            ORDER BY duration DESC
            "#,
        )?;

        let usage = stmt
            .query_map(params![start_date, end_date], |row| {
                Ok(ModelUsage {
                    model_tier: row.get(0)?,
                    total_duration_seconds: row.get(1)?,
                    total_cost_microdollars: row.get(2)?,
                    job_count: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(usage)
    }

    /// Get top tenants by usage
    pub fn get_top_tenants(&self, limit: i32, month: &str) -> anyhow::Result<Vec<TenantUsage>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT tenant_id, month, total_duration_seconds, total_cost_microdollars, job_count
            FROM monthly_billing
            WHERE month = ?
            ORDER BY total_duration_seconds DESC
            LIMIT ?
            "#,
        )?;

        let tenants = stmt
            .query_map(params![month, limit], |row| {
                Ok(TenantUsage {
                    tenant_id: row.get(0)?,
                    month: row.get(1)?,
                    total_duration_seconds: row.get(2)?,
                    total_cost_microdollars: row.get(3)?,
                    job_count: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(tenants)
    }
}

/// Tenant usage data
#[derive(Debug, Clone)]
pub struct TenantUsage {
    pub tenant_id: String,
    pub month: String,
    pub total_duration_seconds: f64,
    pub total_cost_microdollars: i64,
    pub job_count: i32,
}

/// Model usage data
#[derive(Debug, Clone)]
pub struct ModelUsage {
    pub model_tier: String,
    pub total_duration_seconds: f64,
    pub total_cost_microdollars: i64,
    pub job_count: i32,
}

/// Run the analytics aggregation loop
pub async fn run_aggregation_loop(db: Arc<Database>) {
    let analytics_path = std::env::var("VOICEGATE_ANALYTICS_PATH")
        .unwrap_or_else(|_| "/data/analytics.duckdb".to_string());

    let analytics = match Analytics::new(&analytics_path) {
        Ok(a) => a,
        Err(e) => {
            tracing::error!(error = %e, "Failed to initialize analytics");
            return;
        }
    };

    tracing::info!("Analytics aggregation loop started");

    loop {
        // Roll up usage records every minute
        tokio::time::sleep(Duration::from_secs(60)).await;

        match db.get_usage_records_for_rollup(1000) {
            Ok(records) => {
                if !records.is_empty() {
                    let max_id = records.iter().map(|r| r.id).max().unwrap_or(0);

                    if let Err(e) = analytics.rollup_usage(&records) {
                        tracing::error!(error = %e, "Failed to roll up usage");
                        continue;
                    }

                    if let Err(e) = db.delete_usage_records(max_id) {
                        tracing::error!(error = %e, "Failed to delete rolled up records");
                    }
                }
            }
            Err(e) => {
                tracing::error!(error = %e, "Failed to get usage records");
            }
        }
    }
}
