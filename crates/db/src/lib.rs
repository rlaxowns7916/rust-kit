//! Database connection pool starter backed by [`sqlx`] and pure-Rust TLS (`rustls`).
//!
//! Enforces explicit, non-zero pool timeouts and never logs raw connection URLs
//! (which may contain credentials). Enable drivers via additive Cargo features
//! (`postgres` and/or `sqlite`).

use std::fmt;
use std::time::Duration;

/// Default maximum number of connections in the pool.
pub const DEFAULT_MAX_CONNECTIONS: u32 = 10;

/// Default minimum number of idle connections kept open in the pool.
pub const DEFAULT_MIN_CONNECTIONS: u32 = 1;

/// Default timeout for acquiring a connection from the pool.
pub const DEFAULT_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(10);

/// Default idle timeout before unused connections are closed.
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(600);

/// Default maximum lifetime for a pooled connection.
pub const DEFAULT_MAX_LIFETIME: Duration = Duration::from_secs(1800);

/// Configuration for building an [`sqlx`] connection pool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbConfig {
    /// Maximum connections allowed in the pool. Must be at least `1`.
    pub max_connections: u32,
    /// Minimum idle connections kept in the pool. Must not exceed `max_connections`.
    pub min_connections: u32,
    /// Maximum wait time when acquiring a connection. Must be greater than zero.
    pub acquire_timeout: Duration,
    /// Optional idle timeout before closing unused connections. When set, must be greater than zero.
    pub idle_timeout: Option<Duration>,
    /// Optional maximum connection lifetime. When set, must be greater than zero.
    pub max_lifetime: Option<Duration>,
    /// Whether to run a health check before returning a pooled connection.
    pub test_before_acquire: bool,
}

impl Default for DbConfig {
    fn default() -> Self {
        Self {
            max_connections: DEFAULT_MAX_CONNECTIONS,
            min_connections: DEFAULT_MIN_CONNECTIONS,
            acquire_timeout: DEFAULT_ACQUIRE_TIMEOUT,
            idle_timeout: Some(DEFAULT_IDLE_TIMEOUT),
            max_lifetime: Some(DEFAULT_MAX_LIFETIME),
            test_before_acquire: false,
        }
    }
}

impl DbConfig {
    /// Validates pool sizing and timeout invariants.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] when pool bounds are invalid or a configured timeout is zero.
    pub const fn validate(&self) -> Result<(), Error> {
        if self.max_connections == 0 || self.min_connections > self.max_connections {
            return Err(Error::InvalidPoolSize {
                min: self.min_connections,
                max: self.max_connections,
            });
        }
        if self.acquire_timeout.is_zero() {
            return Err(Error::InvalidAcquireTimeout);
        }
        if let Some(idle) = self.idle_timeout {
            if idle.is_zero() {
                return Err(Error::InvalidIdleTimeout);
            }
        }
        if let Some(lifetime) = self.max_lifetime {
            if lifetime.is_zero() {
                return Err(Error::InvalidMaxLifetime);
            }
        }
        Ok(())
    }
}

/// Errors produced while validating database settings, connecting, migrating, or pinging.
#[derive(Debug)]
pub enum Error {
    /// Pool size bounds are invalid (`max == 0` or `min > max`).
    InvalidPoolSize {
        /// Configured minimum connections.
        min: u32,
        /// Configured maximum connections.
        max: u32,
    },
    /// Acquire timeout was set to zero.
    InvalidAcquireTimeout,
    /// Idle timeout was explicitly set to zero.
    InvalidIdleTimeout,
    /// Maximum connection lifetime was explicitly set to zero.
    InvalidMaxLifetime,
    /// Underlying `sqlx` connection or query error.
    Sqlx(sqlx::Error),
    /// Underlying `sqlx` migration error.
    Migrate(sqlx::migrate::MigrateError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPoolSize { min, max } => write!(
                f,
                "invalid database pool bounds: min={min}, max={max} (requires max >= 1 and min <= max)"
            ),
            Self::InvalidAcquireTimeout => {
                f.write_str("database acquire timeout must be greater than zero")
            }
            Self::InvalidIdleTimeout => {
                f.write_str("database idle timeout must be greater than zero when set")
            }
            Self::InvalidMaxLifetime => {
                f.write_str("database max lifetime must be greater than zero when set")
            }
            Self::Sqlx(err) => write!(f, "database error: {err}"),
            Self::Migrate(err) => write!(f, "database migration error: {err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sqlx(err) => Some(err),
            Self::Migrate(err) => Some(err),
            Self::InvalidPoolSize { .. }
            | Self::InvalidAcquireTimeout
            | Self::InvalidIdleTimeout
            | Self::InvalidMaxLifetime => None,
        }
    }
}

/// Connects a PostgreSQL pool with explicit timeouts and logs pool metadata (never the URL).
///
/// # Errors
///
/// Returns validation errors for invalid [`DbConfig`] or [`Error::Sqlx`] on connection failure.
#[cfg(feature = "postgres")]
pub async fn connect_postgres(config: &DbConfig, url: &str) -> Result<sqlx::PgPool, Error> {
    config.validate()?;
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(config.max_connections)
        .min_connections(config.min_connections)
        .acquire_timeout(config.acquire_timeout)
        .idle_timeout(config.idle_timeout)
        .max_lifetime(config.max_lifetime)
        .test_before_acquire(config.test_before_acquire)
        .connect(url)
        .await
        .map_err(Error::Sqlx)?;

    tracing::info!(
        driver = "postgres",
        max_connections = config.max_connections,
        min_connections = config.min_connections,
        acquire_timeout_ms = config.acquire_timeout.as_millis(),
        "database pool connected"
    );
    Ok(pool)
}

/// Connects a SQLite pool with explicit timeouts and logs pool metadata (never the URL).
///
/// # Errors
///
/// Returns validation errors for invalid [`DbConfig`] or [`Error::Sqlx`] on connection failure.
#[cfg(feature = "sqlite")]
pub async fn connect_sqlite(config: &DbConfig, url: &str) -> Result<sqlx::SqlitePool, Error> {
    config.validate()?;
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(config.max_connections)
        .min_connections(config.min_connections)
        .acquire_timeout(config.acquire_timeout)
        .idle_timeout(config.idle_timeout)
        .max_lifetime(config.max_lifetime)
        .test_before_acquire(config.test_before_acquire)
        .connect(url)
        .await
        .map_err(Error::Sqlx)?;

    tracing::info!(
        driver = "sqlite",
        max_connections = config.max_connections,
        min_connections = config.min_connections,
        acquire_timeout_ms = config.acquire_timeout.as_millis(),
        "database pool connected"
    );
    Ok(pool)
}

/// Runs `SELECT 1` against a PostgreSQL pool for readiness checks.
///
/// # Errors
///
/// Returns [`Error::Sqlx`] if the database cannot be reached.
#[cfg(feature = "postgres")]
pub async fn ping_postgres(pool: &sqlx::PgPool) -> Result<(), Error> {
    let _row = sqlx::query("SELECT 1")
        .execute(pool)
        .await
        .map_err(Error::Sqlx)?;
    Ok(())
}

/// Runs `SELECT 1` against a SQLite pool for readiness checks.
///
/// # Errors
///
/// Returns [`Error::Sqlx`] if the database cannot be reached.
#[cfg(feature = "sqlite")]
pub async fn ping_sqlite(pool: &sqlx::SqlitePool) -> Result<(), Error> {
    let _row = sqlx::query("SELECT 1")
        .execute(pool)
        .await
        .map_err(Error::Sqlx)?;
    Ok(())
}

/// Runs embedded or loaded SQLx migrations against a PostgreSQL pool.
///
/// # Errors
///
/// Returns [`Error::Migrate`] if any migration fails.
#[cfg(feature = "postgres")]
pub async fn migrate_postgres(
    pool: &sqlx::PgPool,
    migrator: &sqlx::migrate::Migrator,
) -> Result<(), Error> {
    migrator.run(pool).await.map_err(Error::Migrate)
}

/// Runs embedded or loaded SQLx migrations against a SQLite pool.
///
/// # Errors
///
/// Returns [`Error::Migrate`] if any migration fails.
#[cfg(feature = "sqlite")]
pub async fn migrate_sqlite(
    pool: &sqlx::SqlitePool,
    migrator: &sqlx::migrate::Migrator,
) -> Result<(), Error> {
    migrator.run(pool).await.map_err(Error::Migrate)
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "assertions are allowed in unit tests"
)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        assert!(DbConfig::default().validate().is_ok());
    }

    #[test]
    fn zero_max_connections_is_rejected() {
        let config = DbConfig {
            max_connections: 0,
            min_connections: 0,
            ..DbConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(Error::InvalidPoolSize { min: 0, max: 0 })
        ));
    }

    #[test]
    fn min_exceeding_max_is_rejected() {
        let config = DbConfig {
            max_connections: 2,
            min_connections: 5,
            ..DbConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(Error::InvalidPoolSize { min: 5, max: 2 })
        ));
    }

    #[test]
    fn zero_timeouts_are_rejected() {
        let acquire = DbConfig {
            acquire_timeout: Duration::ZERO,
            ..DbConfig::default()
        };
        assert!(matches!(
            acquire.validate(),
            Err(Error::InvalidAcquireTimeout)
        ));

        let idle = DbConfig {
            idle_timeout: Some(Duration::ZERO),
            ..DbConfig::default()
        };
        assert!(matches!(idle.validate(), Err(Error::InvalidIdleTimeout)));

        let lifetime = DbConfig {
            max_lifetime: Some(Duration::ZERO),
            ..DbConfig::default()
        };
        assert!(matches!(
            lifetime.validate(),
            Err(Error::InvalidMaxLifetime)
        ));
    }

    #[cfg(feature = "sqlite")]
    #[tokio::test]
    async fn sqlite_in_memory_connect_and_ping_succeed() {
        let config = DbConfig {
            max_connections: 1,
            min_connections: 1,
            ..DbConfig::default()
        };
        let pool = connect_sqlite(&config, "sqlite::memory:")
            .await
            .expect("connect sqlite memory db");
        assert!(ping_sqlite(&pool).await.is_ok());
        pool.close().await;
    }
}
