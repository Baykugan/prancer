use anyhow::{Context, Result, ensure};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::puzzle::Puzzle;

#[derive(Debug)]
pub struct StorageManager {
    root: PathBuf,
}

impl StorageManager {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn puzzle_dir(&self, year: u32, day: u32) -> PathBuf {
        self.root.join(year.to_string()).join(format!("{day:02}"))
    }

    pub fn puzzle_path(&self, year: u32, day: u32) -> PathBuf {
        self.puzzle_dir(year, day).join("puzzle.toml")
    }

    pub fn input_path(&self, year: u32, day: u32) -> PathBuf {
        self.puzzle_dir(year, day).join("input.txt")
    }

    pub fn load(&self, year: u32, day: u32) -> Result<Puzzle> {
        let path = self.puzzle_path(year, day);

        match fs::read_to_string(&path) {
            Ok(content) => toml::from_str(&content)
                .with_context(|| format!("Invalid puzzle metadata: {}", path.display())),

            Err(err) if err.kind() == ErrorKind::NotFound => Ok(Puzzle::default()),

            Err(err) => Err(err)
                .with_context(|| format!("Failed to read puzzle metadata: {}", path.display())),
        }
    }

    pub fn save(&self, year: u32, day: u32, puzzle: &Puzzle) -> Result<()> {
        let dir = self.puzzle_dir(year, day);
        let path = self.puzzle_path(year, day);

        let content =
            toml::to_string_pretty(puzzle).context("Failed to serialize puzzle metadata")?;

        fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create puzzle directory: {}", dir.display()))?;

        fs::write(&path, content)
            .with_context(|| format!("Failed to write puzzle metadata: {}", path.display()))
    }

    pub fn save_input(&self, year: u32, day: u32, input: &str) -> Result<()> {
        let dir = self.puzzle_dir(year, day);
        let path = self.input_path(year, day);

        fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create puzzle directory: {}", dir.display()))?;

        fs::write(&path, input)
            .with_context(|| format!("Failed to write puzzle input: {}", path.display()))
    }

    pub fn resolve_input(&self, year: u32, day: u32) -> Result<PathBuf> {
        let path = self.input_path(year, day);

        let path = path
            .canonicalize()
            .with_context(|| format!("Failed to resolve puzzle input: {}", path.display()))?;

        ensure!(
            path.is_file(),
            "Puzzle input must be a file: {}",
            path.display()
        );

        Ok(path)
    }

    pub fn years(&self) -> Result<Vec<u32>> {
        numeric_directories(&self.root, |year| year.to_string())
    }

    pub fn days(&self, year: u32) -> Result<Vec<u32>> {
        numeric_directories(&self.root.join(year.to_string()), |day| format!("{day:02}"))
    }
}

fn numeric_directories(path: &Path, format_name: impl Fn(u32) -> String) -> Result<Vec<u32>> {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,

        Err(err) if err.kind() == ErrorKind::NotFound => {
            return Ok(Vec::new());
        }

        Err(err) => {
            return Err(err)
                .with_context(|| format!("Failed to read directory: {}", path.display()));
        }
    };

    let mut values = Vec::new();

    for entry in entries {
        let entry = entry?;

        if !entry.file_type()?.is_dir() {
            continue;
        }

        let name = entry.file_name();

        let Some(name) = name.to_str() else {
            continue;
        };

        let Ok(value) = name.parse::<u32>() else {
            continue;
        };

        if name == format_name(value) {
            values.push(value);
        }
    }

    values.sort_unstable();

    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{TempDir, tempdir};

    fn setup() -> (TempDir, StorageManager) {
        let dir = tempdir().unwrap();
        let manager = StorageManager::new(dir.path().join("puzzles"));

        (dir, manager)
    }

    #[test]
    fn puzzle_directory_path() {
        let (dir, manager) = setup();

        assert_eq!(
            manager.puzzle_dir(2026, 4),
            dir.path().join("puzzles/2026/04")
        );

        assert_eq!(
            manager.puzzle_dir(2026, 12),
            dir.path().join("puzzles/2026/12")
        );
    }

    #[test]
    fn puzzle_metadata_path() {
        let (dir, manager) = setup();

        assert_eq!(
            manager.puzzle_path(2026, 4),
            dir.path().join("puzzles/2026/04/puzzle.toml")
        );
    }

    #[test]
    fn puzzle_input_path() {
        let (dir, manager) = setup();

        assert_eq!(
            manager.input_path(2026, 4),
            dir.path().join("puzzles/2026/04/input.txt")
        );
    }

    #[test]
    fn path_construction_does_not_create_directories() {
        let (dir, manager) = setup();

        manager.puzzle_dir(2026, 4);
        manager.puzzle_path(2026, 4);
        manager.input_path(2026, 4);

        assert!(!dir.path().join("puzzles").exists());
    }

    #[test]
    fn load_missing_puzzle() {
        let (dir, manager) = setup();

        let puzzle = manager.load(2026, 4).unwrap();

        assert_eq!(puzzle.part1.answer, None);
        assert_eq!(puzzle.part1.lower, None);
        assert_eq!(puzzle.part1.upper, None);

        assert_eq!(puzzle.part2.answer, None);
        assert_eq!(puzzle.part2.lower, None);
        assert_eq!(puzzle.part2.upper, None);

        assert!(!dir.path().join("puzzles").exists());
    }

    #[test]
    fn load_valid_puzzle() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.puzzle_dir(2026, 4)).unwrap();

        fs::write(
            manager.puzzle_path(2026, 4),
            r#"
[part1]
answer = "3475"

[part2]
lower = "3200"
upper = "4000"
"#,
        )
        .unwrap();

        let puzzle = manager.load(2026, 4).unwrap();

        assert_eq!(puzzle.part1.answer.as_deref(), Some("3475"));
        assert_eq!(puzzle.part1.lower, None);
        assert_eq!(puzzle.part1.upper, None);

        assert_eq!(puzzle.part2.answer, None);
        assert_eq!(puzzle.part2.lower.as_deref(), Some("3200"));
        assert_eq!(puzzle.part2.upper.as_deref(), Some("4000"));
    }

    #[test]
    fn load_partial_puzzle() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.puzzle_dir(2026, 4)).unwrap();

        fs::write(
            manager.puzzle_path(2026, 4),
            r#"
[part1]
lower = "1000"
"#,
        )
        .unwrap();

        let puzzle = manager.load(2026, 4).unwrap();

        assert_eq!(puzzle.part1.answer, None);
        assert_eq!(puzzle.part1.lower.as_deref(), Some("1000"));
        assert_eq!(puzzle.part1.upper, None);

        assert_eq!(puzzle.part2.answer, None);
        assert_eq!(puzzle.part2.lower, None);
        assert_eq!(puzzle.part2.upper, None);
    }

    #[test]
    fn load_invalid_puzzle() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.puzzle_dir(2026, 4)).unwrap();

        fs::write(manager.puzzle_path(2026, 4), "invalid = [").unwrap();

        let error = manager.load(2026, 4).unwrap_err();

        assert!(
            error.to_string().contains("Invalid puzzle metadata"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn load_invalid_answer_type() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.puzzle_dir(2026, 4)).unwrap();

        fs::write(
            manager.puzzle_path(2026, 4),
            r#"
[part1]
answer = 3475
"#,
        )
        .unwrap();

        let error = manager.load(2026, 4).unwrap_err();

        assert!(
            error.to_string().contains("Invalid puzzle metadata"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn load_unreadable_puzzle() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.puzzle_path(2026, 4)).unwrap();

        let error = manager.load(2026, 4).unwrap_err();

        assert!(
            error.to_string().contains("Failed to read puzzle metadata"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn save_and_load_puzzle() {
        let (_dir, manager) = setup();

        let mut puzzle = Puzzle::default();

        puzzle.part1.answer = Some("3475".into());
        puzzle.part2.lower = Some("3200".into());
        puzzle.part2.upper = Some("4000".into());

        manager.save(2026, 4, &puzzle).unwrap();

        assert!(manager.puzzle_path(2026, 4).is_file());

        let loaded = manager.load(2026, 4).unwrap();

        assert_eq!(loaded.part1.answer, puzzle.part1.answer);
        assert_eq!(loaded.part1.lower, puzzle.part1.lower);
        assert_eq!(loaded.part1.upper, puzzle.part1.upper);

        assert_eq!(loaded.part2.answer, puzzle.part2.answer);
        assert_eq!(loaded.part2.lower, puzzle.part2.lower);
        assert_eq!(loaded.part2.upper, puzzle.part2.upper);
    }

    #[test]
    fn save_and_load_string_answers() {
        let (_dir, manager) = setup();

        for answer in [
            "",
            "42",
            "-42",
            "001234",
            "CMZ",
            "123456789012345678901234567890",
            "first\nsecond",
            "  answer  ",
            "æøå",
        ] {
            let mut puzzle = Puzzle::default();

            puzzle.part1.answer = Some(answer.into());

            manager.save(2026, 4, &puzzle).unwrap();

            let loaded = manager.load(2026, 4).unwrap();

            assert_eq!(loaded.part1.answer.as_deref(), Some(answer));
        }
    }

    #[test]
    fn save_updated_puzzle() {
        let (_dir, manager) = setup();

        let mut puzzle = Puzzle::default();

        puzzle.part1.lower = Some("3200".into());
        puzzle.part1.upper = Some("4000".into());

        manager.save(2026, 4, &puzzle).unwrap();

        puzzle.part1.answer = Some("3475".into());
        puzzle.part1.lower = None;
        puzzle.part1.upper = None;

        manager.save(2026, 4, &puzzle).unwrap();

        let loaded = manager.load(2026, 4).unwrap();

        assert_eq!(loaded.part1.answer.as_deref(), Some("3475"));
        assert_eq!(loaded.part1.lower, None);
        assert_eq!(loaded.part1.upper, None);
    }

    #[test]
    fn save_puzzle_invalid_directory() {
        let (_dir, manager) = setup();

        let path = manager.puzzle_dir(2026, 4);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "not a directory").unwrap();

        let error = manager.save(2026, 4, &Puzzle::default()).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("Failed to create puzzle directory"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn save_puzzle_invalid_path() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.puzzle_path(2026, 4)).unwrap();

        let error = manager.save(2026, 4, &Puzzle::default()).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("Failed to write puzzle metadata"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn save_input() {
        let (_dir, manager) = setup();

        let input = "123\n456\n789\n";

        manager.save_input(2026, 4, input).unwrap();

        let path = manager.input_path(2026, 4);

        assert!(path.is_file());
        assert_eq!(fs::read_to_string(path).unwrap(), input);
    }

    #[test]
    fn save_input_preserves_contents() {
        let (_dir, manager) = setup();

        for input in [
            "",
            "123",
            "123\n",
            "123\n\n",
            "  123  \n",
            "123\r\n456\r\n",
            "æøå\n",
        ] {
            manager.save_input(2026, 4, input).unwrap();

            let stored = fs::read(manager.input_path(2026, 4)).unwrap();

            assert_eq!(stored, input.as_bytes());
        }
    }

    #[test]
    fn save_updated_input() {
        let (_dir, manager) = setup();

        manager.save_input(2026, 4, "original\n").unwrap();
        manager.save_input(2026, 4, "updated\n").unwrap();

        let stored = fs::read_to_string(manager.input_path(2026, 4)).unwrap();

        assert_eq!(stored, "updated\n");
    }

    #[test]
    fn save_input_invalid_directory() {
        let (_dir, manager) = setup();

        let path = manager.puzzle_dir(2026, 4);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "not a directory").unwrap();

        let error = manager.save_input(2026, 4, "input").unwrap_err();

        assert!(
            error
                .to_string()
                .contains("Failed to create puzzle directory"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn save_input_invalid_path() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.input_path(2026, 4)).unwrap();

        let error = manager.save_input(2026, 4, "input").unwrap_err();

        assert!(
            error.to_string().contains("Failed to write puzzle input"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn resolve_existing_input() {
        let (_dir, manager) = setup();

        manager.save_input(2026, 4, "123\n").unwrap();

        let path = manager.resolve_input(2026, 4).unwrap();

        assert!(path.is_absolute());
        assert!(path.is_file());

        assert_eq!(path, manager.input_path(2026, 4).canonicalize().unwrap());
    }

    #[test]
    fn resolve_missing_input() {
        let (_dir, manager) = setup();

        let error = manager.resolve_input(2026, 4).unwrap_err();

        assert!(
            error.to_string().contains("Failed to resolve puzzle input"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn resolve_directory_as_input() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.input_path(2026, 4)).unwrap();

        let error = manager.resolve_input(2026, 4).unwrap_err();

        assert!(
            error.to_string().contains("Puzzle input must be a file"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn metadata_and_input_are_independent() {
        let (_dir, manager) = setup();

        let mut puzzle = Puzzle::default();

        puzzle.part1.answer = Some("42".into());

        manager.save(2026, 4, &puzzle).unwrap();

        assert!(!manager.input_path(2026, 4).exists());

        manager.save_input(2026, 4, "original\n").unwrap();

        let loaded = manager.load(2026, 4).unwrap();

        assert_eq!(loaded.part1.answer.as_deref(), Some("42"));

        puzzle.part1.answer = Some("84".into());

        manager.save(2026, 4, &puzzle).unwrap();

        assert_eq!(
            fs::read_to_string(manager.input_path(2026, 4)).unwrap(),
            "original\n"
        );
    }

    #[test]
    fn puzzles_are_independent() {
        let (_dir, manager) = setup();

        for (year, day, answer, input) in [
            (2025, 4, "10", "first"),
            (2026, 4, "20", "second"),
            (2026, 5, "30", "third"),
        ] {
            let mut puzzle = Puzzle::default();

            puzzle.part1.answer = Some(answer.into());

            manager.save(year, day, &puzzle).unwrap();
            manager.save_input(year, day, input).unwrap();
        }

        for (year, day, answer, input) in [
            (2025, 4, "10", "first"),
            (2026, 4, "20", "second"),
            (2026, 5, "30", "third"),
        ] {
            let puzzle = manager.load(year, day).unwrap();

            assert_eq!(puzzle.part1.answer.as_deref(), Some(answer));

            assert_eq!(
                fs::read_to_string(manager.input_path(year, day)).unwrap(),
                input
            );
        }
    }

    #[test]
    fn years_missing_root() {
        let (dir, manager) = setup();

        assert!(manager.years().unwrap().is_empty());
        assert!(!dir.path().join("puzzles").exists());
    }

    #[test]
    fn years_empty_root() {
        let (_dir, manager) = setup();

        fs::create_dir_all(&manager.root).unwrap();

        assert!(manager.years().unwrap().is_empty());
    }

    #[test]
    fn years_sorted() {
        let (_dir, manager) = setup();

        for year in [2026, 2024, 2025] {
            manager.save_input(year, 1, "input").unwrap();
        }

        assert_eq!(manager.years().unwrap(), vec![2024, 2025, 2026]);
    }

    #[test]
    fn years_ignore_unrelated_entries() {
        let (_dir, manager) = setup();

        for name in ["2026", "2024", "notes", "02025", "-2023"] {
            fs::create_dir_all(manager.root.join(name)).unwrap();
        }

        fs::write(manager.root.join("2025"), "").unwrap();
        fs::write(manager.root.join("README.txt"), "").unwrap();

        assert_eq!(manager.years().unwrap(), vec![2024, 2026]);
    }

    #[test]
    fn years_invalid_root() {
        let (_dir, manager) = setup();

        fs::write(&manager.root, "not a directory").unwrap();

        let error = manager.years().unwrap_err();

        assert!(
            error.to_string().contains("Failed to read directory"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn days_missing_year() {
        let (_dir, manager) = setup();

        assert!(manager.days(2026).unwrap().is_empty());
    }

    #[test]
    fn days_empty_year() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.root.join("2026")).unwrap();

        assert!(manager.days(2026).unwrap().is_empty());
    }

    #[test]
    fn days_sorted() {
        let (_dir, manager) = setup();

        for day in [12, 4, 1, 9] {
            manager.save_input(2026, day, "input").unwrap();
        }

        assert_eq!(manager.days(2026).unwrap(), vec![1, 4, 9, 12]);
    }

    #[test]
    fn days_ignore_unrelated_entries() {
        let (_dir, manager) = setup();

        let year_dir = manager.root.join("2026");

        for name in ["01", "04", "12", "2", "003", "notes", "-1"] {
            fs::create_dir_all(year_dir.join(name)).unwrap();
        }

        fs::write(year_dir.join("05"), "").unwrap();
        fs::write(year_dir.join("README.txt"), "").unwrap();

        assert_eq!(manager.days(2026).unwrap(), vec![1, 4, 12]);
    }

    #[test]
    fn days_are_year_specific() {
        let (_dir, manager) = setup();

        manager.save_input(2025, 1, "input").unwrap();
        manager.save_input(2025, 2, "input").unwrap();

        manager.save_input(2026, 3, "input").unwrap();
        manager.save_input(2026, 4, "input").unwrap();

        assert_eq!(manager.days(2025).unwrap(), vec![1, 2]);
        assert_eq!(manager.days(2026).unwrap(), vec![3, 4]);
    }

    #[test]
    fn days_invalid_year_directory() {
        let (_dir, manager) = setup();

        fs::create_dir_all(&manager.root).unwrap();
        fs::write(manager.root.join("2026"), "").unwrap();

        let error = manager.days(2026).unwrap_err();

        assert!(
            error.to_string().contains("Failed to read directory"),
            "Unexpected error: {error:#}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn enumeration_ignores_non_utf8_names() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let (_dir, manager) = setup();

        fs::create_dir_all(manager.root.join(OsString::from_vec(vec![0xff]))).unwrap();

        assert!(manager.years().unwrap().is_empty());
    }
}
