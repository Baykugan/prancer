use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Run,
    Capabilities,
    Prepare,
    Time,
    Bench,
    Discover,
    New,
    Locate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub year: u32,
    pub day: u32,
    pub part: u32,

    #[serde(default = "default_variant")]
    pub variant: String,
}

fn default_variant() -> String {
    "default".into()
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Empty {}
