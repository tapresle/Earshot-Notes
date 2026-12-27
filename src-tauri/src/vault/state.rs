use std::sync::{Mutex, MutexGuard};

use super::open::{LockedReason, OpenError};
use super::place::Place;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum Status {
    Opening,
    Encrypting,
    Ready,
    Locked { reason: LockedReason },
    Failed { message: String },
}

impl From<&OpenError> for Status {
    fn from(error: &OpenError) -> Self {
        match error {
            OpenError::Locked(reason) => Status::Locked { reason: *reason },
            error => Status::Failed {
                message: error.to_string(),
            },
        }
    }
}

pub struct Vault {
    pub place: Place,
    status: Mutex<Status>,
    changing: Mutex<()>,
}

impl Vault {
    pub fn new(place: Place) -> Self {
        Self {
            place,
            status: Mutex::new(Status::Opening),
            changing: Mutex::new(()),
        }
    }

    pub fn status(&self) -> Status {
        self.lock().clone()
    }

    pub fn is_ready(&self) -> bool {
        *self.lock() == Status::Ready
    }

    pub fn is_locked(&self) -> bool {
        matches!(*self.lock(), Status::Locked { .. })
    }

    pub fn set(&self, status: Status) {
        *self.lock() = status;
    }

    pub fn begin_again(&self) -> bool {
        let mut status = self.lock();
        let stopped = matches!(*status, Status::Locked { .. } | Status::Failed { .. });
        if stopped {
            *status = Status::Opening;
        }
        stopped
    }

    pub fn change_alone(&self) -> MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn lock(&self) -> MutexGuard<'_, Status> {
        self.status.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests;
