use serde::{Deserialize, Serialize};
use serde_json::Number;
use std::path::PathBuf;

use super::common::{Empty, Target};

#[derive(Debug, Serialize, Deserialize)]
pub struct Response<R> {
    pub version: u32,

    #[serde(flatten)]
    pub outcome: Outcome<R>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome<R> {
    Success {
        #[serde(skip_serializing_if = "Option::is_none")]
        result: Option<R>,
    },
    Unsolved {
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    Unsupported {
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    Failure {
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RunResult {
    pub answer: Number,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CapabilitiesResult {
    pub capabilities: Vec<String>,
}

pub type PrepareResult = Empty;

#[derive(Debug, Serialize, Deserialize)]
pub struct TimeResult {
    pub answer: Number,
    pub elapsed_ns: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BenchResult {
    pub answer: Number,
    pub samples: u64,
    pub mean_ns: f64,
    pub median_ns: f64,
    pub min_ns: f64,
    pub max_ns: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoverResult {
    pub solutions: Vec<Target>,
}

pub type NewResult = Empty;

#[derive(Debug, Serialize, Deserialize)]
pub struct LocateResult {
    pub path: PathBuf,
}
