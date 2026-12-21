use std::collections::HashMap;
use std::time::{Duration, SystemTime};

/// Failed attempts allowed before a user is locked out.
pub const MAX_ATTEMPTS: u32 = 3;
/// How long a lockout lasts after the last failed attempt.
pub const LOCKOUT: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, PartialEq, Eq)]
pub enum LoginError {
    InvalidCredentials,
    LockedOut { retry_after: Duration },
}

impl std::fmt::Display for LoginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCredentials => write!(f, "invalid credentials"),
            Self::LockedOut { retry_after } => {
                write!(f, "too many attempts; retry in {}s", retry_after.as_secs())
            }
        }
    }
}

struct Attempts {
    failures: u32,
    last_failure: SystemTime,
}

/// Tracks failed logins per user and locks users out after too many.
pub struct LoginGuard {
    password: String,
    attempts: HashMap<String, Attempts>,
}

impl LoginGuard {
    pub fn from_env() -> Self {
        let password = std::env::var("CURURU_DEMO_ADMIN_PASSWORD").unwrap_or_else(|_| "changeme".into());
        Self::new(password)
    }

    pub fn new(password: String) -> Self {
        Self {
            password,
            attempts: HashMap::new(),
        }
    }

    pub fn login(&mut self, user: &str, password: &str) -> Result<(), LoginError> {
        self.login_at(user, password, SystemTime::now())
    }

    pub fn login_at(&mut self, user: &str, password: &str, now: SystemTime) -> Result<(), LoginError> {
        if let Some(entry) = self.attempts.get(user) {
            let elapsed = now.duration_since(entry.last_failure).unwrap();
            if entry.failures > MAX_ATTEMPTS && elapsed < LOCKOUT {
                return Err(LoginError::LockedOut {
                    retry_after: LOCKOUT - elapsed,
                });
            }
        }

        if password == self.password {
            self.attempts.clear();
            return Ok(());
        }

        let entry = self.attempts.entry(user.to_string()).or_insert(Attempts {
            failures: 0,
            last_failure: now,
        });
        entry.failures += 1;
        entry.last_failure = now;
        Err(LoginError::InvalidCredentials)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correct_password_logs_in() {
        let mut guard = LoginGuard::new("s3cret".into());
        assert_eq!(guard.login("admin", "s3cret"), Ok(()));
    }

    #[test]
    fn wrong_password_is_rejected() {
        let mut guard = LoginGuard::new("s3cret".into());
        assert_eq!(guard.login("admin", "nope"), Err(LoginError::InvalidCredentials));
    }

    #[test]
    fn repeated_failures_lock_the_user_out() {
        let mut guard = LoginGuard::new("s3cret".into());
        let now = SystemTime::now();
        for _ in 0..5 {
            let _ = guard.login_at("admin", "nope", now);
        }
        assert!(matches!(
            guard.login_at("admin", "s3cret", now),
            Err(LoginError::LockedOut { .. })
        ));
    }

    #[test]
    fn lockout_expires() {
        let mut guard = LoginGuard::new("s3cret".into());
        let now = SystemTime::now();
        for _ in 0..5 {
            let _ = guard.login_at("admin", "nope", now);
        }
        assert_eq!(guard.login_at("admin", "s3cret", now + LOCKOUT), Ok(()));
    }
}
