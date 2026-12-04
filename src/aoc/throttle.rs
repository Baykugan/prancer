use anyhow::{Context, Result};
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const REQUEST_INTERVAL: Duration = Duration::from_secs(15);

pub struct RequestThrottle {
    path: PathBuf,
    interval: Duration,
}

impl RequestThrottle {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            interval: REQUEST_INTERVAL,
        }
    }

    pub fn acquire(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).context("Failed to create request throttle directory")?;
        }

        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.path)
            .context("Failed to open request throttle file")?;

        file.lock()
            .context("Failed to lock request throttle file")?;

        let mut content = String::new();

        file.read_to_string(&mut content)
            .context("Failed to read request timestamp")?;

        let content = content.trim();

        if !content.is_empty() {
            let last = content
                .parse::<u128>()
                .context("Invalid request timestamp")?;

            let now = timestamp()?;
            let elapsed = now.saturating_sub(last);

            let remaining = self.interval.as_millis().saturating_sub(elapsed);

            if remaining > 0 {
                thread::sleep(Duration::from_millis(
                    u64::try_from(remaining).context("Invalid request interval")?,
                ));
            }
        }

        let now = timestamp()?;

        file.seek(SeekFrom::Start(0))
            .context("Failed to seek request throttle file")?;

        file.set_len(0)
            .context("Failed to truncate request throttle file")?;

        write!(file, "{now}").context("Failed to write request timestamp")?;

        file.sync_all()
            .context("Failed to persist request timestamp")?;

        Ok(())
    }
}

fn timestamp() -> Result<u128> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("System clock precedes Unix epoch")?
        .as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Barrier};
    use std::time::Instant;
    use tempfile::{TempDir, tempdir};

    const TEST_INTERVAL: Duration = Duration::from_millis(50);

    fn setup() -> (TempDir, RequestThrottle) {
        let dir = tempdir().unwrap();

        let throttle = RequestThrottle {
            path: dir.path().join("aoc").join("last-request"),
            interval: TEST_INTERVAL,
        };

        (dir, throttle)
    }

    fn read_timestamp(throttle: &RequestThrottle) -> u128 {
        fs::read_to_string(&throttle.path)
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    }

    fn write_timestamp(throttle: &RequestThrottle, value: u128) {
        fs::create_dir_all(throttle.path.parent().unwrap()).unwrap();
        fs::write(&throttle.path, value.to_string()).unwrap();
    }

    #[test]
    fn default_interval_is_fifteen_seconds() {
        let dir = tempdir().unwrap();
        let throttle = RequestThrottle::new(dir.path().join("last-request"));

        assert_eq!(throttle.interval, Duration::from_secs(15));
    }

    #[test]
    fn construction_does_not_create_files() {
        let (_dir, throttle) = setup();

        assert!(!throttle.path.exists());
        assert!(!throttle.path.parent().unwrap().exists());
    }

    #[test]
    fn first_acquisition_creates_timestamp() {
        let (_dir, throttle) = setup();

        let before = timestamp().unwrap();

        throttle.acquire().unwrap();

        let stored = read_timestamp(&throttle);
        let after = timestamp().unwrap();

        assert!(stored >= before);
        assert!(stored <= after);
    }

    #[test]
    fn acquisition_creates_parent_directory() {
        let (_dir, throttle) = setup();

        assert!(!throttle.path.parent().unwrap().exists());

        throttle.acquire().unwrap();

        assert!(throttle.path.parent().unwrap().is_dir());
        assert!(throttle.path.is_file());
    }

    #[test]
    fn acquisition_accepts_empty_file() {
        let (_dir, throttle) = setup();

        fs::create_dir_all(throttle.path.parent().unwrap()).unwrap();
        fs::write(&throttle.path, "").unwrap();

        throttle.acquire().unwrap();

        assert!(read_timestamp(&throttle) > 0);
    }

    #[test]
    fn acquisition_accepts_whitespace_only_file() {
        let (_dir, throttle) = setup();

        fs::create_dir_all(throttle.path.parent().unwrap()).unwrap();
        fs::write(&throttle.path, " \n\t ").unwrap();

        throttle.acquire().unwrap();

        assert!(read_timestamp(&throttle) > 0);
    }

    #[test]
    fn acquisition_accepts_timestamp_with_whitespace() {
        let (_dir, throttle) = setup();

        fs::create_dir_all(throttle.path.parent().unwrap()).unwrap();
        fs::write(&throttle.path, "  1\n").unwrap();

        throttle.acquire().unwrap();

        assert!(read_timestamp(&throttle) > 1);
    }

    #[test]
    fn recent_request_enforces_interval() {
        let (_dir, throttle) = setup();

        throttle.acquire().unwrap();

        let first = read_timestamp(&throttle);

        throttle.acquire().unwrap();

        let second = read_timestamp(&throttle);

        assert!(second - first >= TEST_INTERVAL.as_millis());
    }

    #[test]
    fn expired_timestamp_is_replaced() {
        let (_dir, throttle) = setup();

        let old = timestamp().unwrap() - 60_000;

        write_timestamp(&throttle, old);

        throttle.acquire().unwrap();

        assert!(read_timestamp(&throttle) > old);
    }

    #[test]
    fn future_timestamp_enforces_full_interval() {
        let (_dir, throttle) = setup();

        write_timestamp(&throttle, timestamp().unwrap() + 60_000);

        let start = Instant::now();

        throttle.acquire().unwrap();

        assert!(start.elapsed() >= TEST_INTERVAL);
        assert!(read_timestamp(&throttle) <= timestamp().unwrap());
    }

    #[test]
    fn invalid_timestamp_is_rejected() {
        let (_dir, throttle) = setup();

        fs::create_dir_all(throttle.path.parent().unwrap()).unwrap();
        fs::write(&throttle.path, "invalid").unwrap();

        let error = throttle.acquire().unwrap_err();

        assert_eq!(error.to_string(), "Invalid request timestamp");
    }

    #[test]
    fn invalid_timestamp_is_preserved() {
        let (_dir, throttle) = setup();

        fs::create_dir_all(throttle.path.parent().unwrap()).unwrap();
        fs::write(&throttle.path, "invalid").unwrap();

        assert!(throttle.acquire().is_err());

        assert_eq!(fs::read_to_string(&throttle.path).unwrap(), "invalid",);
    }

    #[test]
    fn directory_as_timestamp_file_is_rejected() {
        let (_dir, throttle) = setup();

        fs::create_dir_all(&throttle.path).unwrap();

        let error = throttle.acquire().unwrap_err();

        assert_eq!(error.to_string(), "Failed to open request throttle file",);
    }

    #[test]
    fn file_as_parent_directory_is_rejected() {
        let (_dir, throttle) = setup();

        fs::write(throttle.path.parent().unwrap(), "").unwrap();

        let error = throttle.acquire().unwrap_err();

        assert_eq!(
            error.to_string(),
            "Failed to create request throttle directory",
        );
    }

    #[test]
    fn timestamp_persists_across_instances() {
        let (_dir, first) = setup();

        first.acquire().unwrap();

        let previous = read_timestamp(&first);

        let second = RequestThrottle {
            path: first.path.clone(),
            interval: TEST_INTERVAL,
        };

        drop(first);

        second.acquire().unwrap();

        assert!(read_timestamp(&second) - previous >= TEST_INTERVAL.as_millis());
    }

    #[test]
    fn independent_paths_do_not_share_timestamps() {
        let (dir, first) = setup();

        let second = RequestThrottle {
            path: dir.path().join("other-request"),
            interval: TEST_INTERVAL,
        };

        first.acquire().unwrap();

        assert!(!second.path.exists());

        second.acquire().unwrap();

        assert!(first.path.exists());
        assert!(second.path.exists());
    }

    #[test]
    fn timestamp_replacement_removes_trailing_content() {
        let (_dir, throttle) = setup();

        write_timestamp(&throttle, u128::MAX);

        throttle.acquire().unwrap();

        let content = fs::read_to_string(&throttle.path).unwrap();
        let stored = content.parse::<u128>().unwrap();

        assert!(stored <= timestamp().unwrap());
        assert_eq!(content, stored.to_string());
    }

    #[test]
    fn concurrent_acquisitions_are_serialized() {
        const WORKERS: usize = 4;

        let (_dir, throttle) = setup();

        let path = throttle.path.clone();
        let barrier = Arc::new(Barrier::new(WORKERS + 1));

        let workers: Vec<_> = (0..WORKERS)
            .map(|_| {
                let barrier = Arc::clone(&barrier);

                let throttle = RequestThrottle {
                    path: path.clone(),
                    interval: TEST_INTERVAL,
                };

                thread::spawn(move || {
                    barrier.wait();
                    throttle.acquire().unwrap();
                })
            })
            .collect();

        let start = Instant::now();

        barrier.wait();

        for worker in workers {
            worker.join().unwrap();
        }

        assert!(start.elapsed() >= TEST_INTERVAL * (WORKERS as u32 - 1));

        assert!(read_timestamp(&throttle) > 0);
    }
}
