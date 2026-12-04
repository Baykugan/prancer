use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;

use super::PROTOCOL_VERSION;
use super::common::Target;

#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub version: u32,

    #[serde(flatten)]
    pub operation: RequestOperation,
}

impl Request {
    pub fn new(operation: RequestOperation) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            operation,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "operation", content = "params", rename_all = "snake_case")]
pub enum RequestOperation {
    Run(RunParams),
    Capabilities,
    Prepare(PrepareParams),
    Time(TimeParams),
    Bench(BenchParams),
    Discover(DiscoverParams),
    New(NewParams),
    Locate(LocateParams),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrepareMode {
    Run,
    Time,
    Bench,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RunParams {
    #[serde(flatten)]
    pub target: Target,

    pub input: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PrepareParams {
    #[serde(flatten)]
    pub target: Target,

    pub mode: PrepareMode,
}

pub type TimeParams = RunParams;

#[derive(Debug, Serialize, Deserialize)]
pub struct BenchParams {
    #[serde(flatten)]
    pub target: Target,

    pub input: PathBuf,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Map<String, Value>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct DiscoverParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<u32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<u32>,
}

pub type NewParams = Target;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct LocateParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<u32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<u32>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
}
