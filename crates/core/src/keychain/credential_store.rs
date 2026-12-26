//! Credential Manager (Windows) or the keyring (Linux), through the `keyring` crate.
//! Neither asks for a password after an app update.

use keyring::{Entry, Error};

use super::error;
use crate::{AppError, AppResult};

fn failed(e: Error) -> AppError {
    error(e.to_string())
}

pub fn read(service: &str, account: &str) -> AppResult<Option<String>> {
    match Entry::new(service, account).and_then(|e| e.get_password()) {
        Ok(secret) => Ok(Some(secret)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(failed(e)),
    }
}

pub fn write(service: &str, account: &str, secret: &str) -> AppResult<()> {
    Entry::new(service, account).and_then(|e| e.set_password(secret)).map_err(failed)
}

pub fn delete(service: &str, account: &str) -> AppResult<()> {
    match Entry::new(service, account).and_then(|e| e.delete_credential()) {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(failed(e)),
    }
}
