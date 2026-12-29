//! SQLite database for operational data

use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

use voicegate_common::AccountPlan;

/// SQLite database wrapper
pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Open or create database
    pub fn new(path: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(path)?;

        // Enable WAL mode for better concurrency
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Run database migrations
    pub fn migrate(&self) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();

        conn.execute_batch(
            r#"
            -- Tenants table
            CREATE TABLE IF NOT EXISTS tenants (
                id TEXT PRIMARY KEY,
                email TEXT UNIQUE NOT NULL,
                api_key_hash TEXT NOT NULL,
                plan TEXT NOT NULL DEFAULT 'free',
                balance_seconds INTEGER NOT NULL DEFAULT 0,
                free_balance_seconds INTEGER NOT NULL DEFAULT 3600,
                monthly_limit_minutes INTEGER,
                is_active INTEGER NOT NULL DEFAULT 1,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            -- API keys table (for multiple keys per tenant)
            CREATE TABLE IF NOT EXISTS api_keys (
                id TEXT PRIMARY KEY,
                tenant_id TEXT NOT NULL REFERENCES tenants(id),
                key_hash TEXT NOT NULL,
                name TEXT,
                last_used_at INTEGER,
                created_at INTEGER NOT NULL,
                revoked_at INTEGER,
                UNIQUE(key_hash)
            );

            -- Usage records (raw data, rolled up to DuckDB)
            CREATE TABLE IF NOT EXISTS usage_records (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                tenant_id TEXT NOT NULL,
                job_id TEXT NOT NULL,
                duration_seconds REAL NOT NULL,
                model_tier TEXT NOT NULL,
                cost_microdollars INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            );

            -- Rate limiting
            CREATE TABLE IF NOT EXISTS rate_limits (
                tenant_id TEXT PRIMARY KEY,
                requests_per_minute INTEGER NOT NULL DEFAULT 60,
                concurrent_streams INTEGER NOT NULL DEFAULT 10,
                max_audio_duration_seconds INTEGER NOT NULL DEFAULT 14400
            );

            -- Feature flags
            CREATE TABLE IF NOT EXISTS feature_flags (
                tenant_id TEXT NOT NULL,
                feature TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (tenant_id, feature)
            );

            -- Service health
            CREATE TABLE IF NOT EXISTS service_health (
                service TEXT PRIMARY KEY,
                status TEXT NOT NULL,
                last_check_at INTEGER NOT NULL,
                details TEXT
            );

            -- Indexes
            CREATE INDEX IF NOT EXISTS idx_usage_tenant ON usage_records(tenant_id);
            CREATE INDEX IF NOT EXISTS idx_usage_created ON usage_records(created_at);
            CREATE INDEX IF NOT EXISTS idx_api_keys_tenant ON api_keys(tenant_id);
            "#,
        )?;

        tracing::info!("Database migrations completed");
        Ok(())
    }

    /// Create a new tenant
    pub fn create_tenant(
        &self,
        email: &str,
        plan: AccountPlan,
    ) -> anyhow::Result<(String, String)> {
        let conn = self.conn.lock().unwrap();

        let tenant_id = format!("tenant_{}", uuid::Uuid::new_v4().simple());
        let api_key = generate_api_key(&tenant_id);
        let api_key_hash = hash_api_key(&api_key);
        let now = chrono::Utc::now().timestamp();

        let plan_str = match plan {
            AccountPlan::Free => "free",
            AccountPlan::Standard => "standard",
            AccountPlan::Turbo => "turbo",
            AccountPlan::Enterprise => "enterprise",
        };

        let free_balance = match plan {
            AccountPlan::Free => 3600, // 60 minutes
            _ => 0,
        };

        conn.execute(
            "INSERT INTO tenants (id, email, api_key_hash, plan, free_balance_seconds, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![tenant_id, email, api_key_hash, plan_str, free_balance, now, now],
        )?;

        // Also insert into api_keys table
        let key_id = format!("key_{}", uuid::Uuid::new_v4().simple());
        conn.execute(
            "INSERT INTO api_keys (id, tenant_id, key_hash, name, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![key_id, tenant_id, api_key_hash, "Default", now],
        )?;

        // Set default rate limits
        conn.execute(
            "INSERT INTO rate_limits (tenant_id) VALUES (?1)",
            params![tenant_id],
        )?;

        tracing::info!(tenant_id = %tenant_id, email = %email, "Tenant created");

        Ok((tenant_id, api_key))
    }

    /// Get tenant by ID
    pub fn get_tenant_by_id(&self, tenant_id: &str) -> anyhow::Result<Option<TenantRow>> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn.prepare(
            "SELECT id, email, plan, balance_seconds, free_balance_seconds,
                    monthly_limit_minutes, is_active, created_at, updated_at
             FROM tenants WHERE id = ?1",
        )?;

        let tenant = stmt
            .query_row(params![tenant_id], |row| {
                Ok(TenantRow {
                    id: row.get(0)?,
                    email: row.get(1)?,
                    plan: row.get(2)?,
                    balance_seconds: row.get(3)?,
                    free_balance_seconds: row.get(4)?,
                    monthly_limit_minutes: row.get(5)?,
                    is_active: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            })
            .optional()?;

        Ok(tenant)
    }

    /// Get tenant by API key
    pub fn get_tenant_by_api_key(&self, api_key: &str) -> anyhow::Result<Option<TenantRow>> {
        let conn = self.conn.lock().unwrap();
        let api_key_hash = hash_api_key(api_key);

        let mut stmt = conn.prepare(
            "SELECT t.id, t.email, t.plan, t.balance_seconds, t.free_balance_seconds,
                    t.monthly_limit_minutes, t.is_active, t.created_at, t.updated_at
             FROM tenants t
             JOIN api_keys k ON t.id = k.tenant_id
             WHERE k.key_hash = ?1 AND k.revoked_at IS NULL AND t.is_active = 1",
        )?;

        let tenant = stmt
            .query_row(params![api_key_hash], |row| {
                Ok(TenantRow {
                    id: row.get(0)?,
                    email: row.get(1)?,
                    plan: row.get(2)?,
                    balance_seconds: row.get(3)?,
                    free_balance_seconds: row.get(4)?,
                    monthly_limit_minutes: row.get(5)?,
                    is_active: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            })
            .optional()?;

        // Update last_used_at
        if tenant.is_some() {
            let now = chrono::Utc::now().timestamp();
            conn.execute(
                "UPDATE api_keys SET last_used_at = ?1 WHERE key_hash = ?2",
                params![now, api_key_hash],
            )?;
        }

        Ok(tenant)
    }

    /// Record usage for billing
    pub fn record_usage(
        &self,
        tenant_id: &str,
        job_id: &str,
        duration_seconds: f64,
        model_tier: &str,
        cost_microdollars: i64,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = chrono::Utc::now().timestamp();

        conn.execute(
            "INSERT INTO usage_records (tenant_id, job_id, duration_seconds, model_tier, cost_microdollars, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![tenant_id, job_id, duration_seconds, model_tier, cost_microdollars, now],
        )?;

        // Deduct from balance
        let duration_int = duration_seconds.ceil() as i64;

        // First try to deduct from free balance
        conn.execute(
            "UPDATE tenants
             SET free_balance_seconds = MAX(0, free_balance_seconds - ?1),
                 updated_at = ?2
             WHERE id = ?3 AND free_balance_seconds > 0",
            params![duration_int, now, tenant_id],
        )?;

        // Then deduct remaining from paid balance
        conn.execute(
            "UPDATE tenants
             SET balance_seconds = balance_seconds - ?1,
                 updated_at = ?2
             WHERE id = ?3 AND free_balance_seconds = 0",
            params![duration_int, now, tenant_id],
        )?;

        Ok(())
    }

    /// Get rate limits for tenant
    pub fn get_rate_limits(&self, tenant_id: &str) -> anyhow::Result<Option<RateLimits>> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn.prepare(
            "SELECT requests_per_minute, concurrent_streams, max_audio_duration_seconds
             FROM rate_limits WHERE tenant_id = ?1",
        )?;

        let limits = stmt
            .query_row(params![tenant_id], |row| {
                Ok(RateLimits {
                    requests_per_minute: row.get(0)?,
                    concurrent_streams: row.get(1)?,
                    max_audio_duration_seconds: row.get(2)?,
                })
            })
            .optional()?;

        Ok(limits)
    }

    /// Check if feature is enabled for tenant
    pub fn is_feature_enabled(&self, tenant_id: &str, feature: &str) -> anyhow::Result<bool> {
        let conn = self.conn.lock().unwrap();

        let enabled: Option<i32> = conn
            .query_row(
                "SELECT enabled FROM feature_flags WHERE tenant_id = ?1 AND feature = ?2",
                params![tenant_id, feature],
                |row| row.get(0),
            )
            .optional()?;

        Ok(enabled.unwrap_or(0) == 1)
    }

    /// Update service health status
    pub fn update_service_health(
        &self,
        service: &str,
        status: &str,
        details: Option<&str>,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = chrono::Utc::now().timestamp();

        conn.execute(
            "INSERT OR REPLACE INTO service_health (service, status, last_check_at, details)
             VALUES (?1, ?2, ?3, ?4)",
            params![service, status, now, details],
        )?;

        Ok(())
    }

    /// Get usage records for rollup to DuckDB
    pub fn get_usage_records_for_rollup(&self, limit: i64) -> anyhow::Result<Vec<UsageRecord>> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn.prepare(
            "SELECT id, tenant_id, job_id, duration_seconds, model_tier, cost_microdollars, created_at
             FROM usage_records ORDER BY id LIMIT ?1"
        )?;

        let records = stmt
            .query_map(params![limit], |row| {
                Ok(UsageRecord {
                    id: row.get(0)?,
                    tenant_id: row.get(1)?,
                    job_id: row.get(2)?,
                    duration_seconds: row.get(3)?,
                    model_tier: row.get(4)?,
                    cost_microdollars: row.get(5)?,
                    created_at: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(records)
    }

    /// Delete rolled up usage records
    pub fn delete_usage_records(&self, up_to_id: i64) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM usage_records WHERE id <= ?1",
            params![up_to_id],
        )?;
        Ok(())
    }
}

/// Generate a new API key
fn generate_api_key(tenant_id: &str) -> String {
    use rand::Rng;
    let random: String = rand::thread_rng()
        .sample_iter(&rand::distributions::Alphanumeric)
        .take(24)
        .map(char::from)
        .collect();

    format!(
        "voicegate_{}_{}",
        tenant_id.strip_prefix("tenant_").unwrap_or(tenant_id),
        random
    )
}

/// Hash API key for storage
fn hash_api_key(api_key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(api_key.as_bytes());
    let result = hasher.finalize();
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, result)
}

/// Tenant row from database
#[derive(Debug, Clone)]
pub struct TenantRow {
    pub id: String,
    pub email: String,
    pub plan: String,
    pub balance_seconds: i64,
    pub free_balance_seconds: i64,
    pub monthly_limit_minutes: Option<i64>,
    pub is_active: i32,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Rate limits
#[derive(Debug, Clone)]
pub struct RateLimits {
    pub requests_per_minute: i32,
    pub concurrent_streams: i32,
    pub max_audio_duration_seconds: i32,
}

/// Usage record
#[derive(Debug, Clone)]
pub struct UsageRecord {
    pub id: i64,
    pub tenant_id: String,
    pub job_id: String,
    pub duration_seconds: f64,
    pub model_tier: String,
    pub cost_microdollars: i64,
    pub created_at: i64,
}
