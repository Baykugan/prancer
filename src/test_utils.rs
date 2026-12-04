use std::sync::{Mutex, MutexGuard};

static PROCESS_LOCK: Mutex<()> = Mutex::new(());

pub fn lock_process() -> MutexGuard<'static, ()> {
    PROCESS_LOCK.lock().unwrap_or_else(|err| err.into_inner())
}
