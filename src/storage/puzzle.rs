use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Puzzle {
    pub part1: Part,
    pub part2: Part,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    pub answer: Option<String>,
    pub lower: Option<String>,
    pub upper: Option<String>,
}
