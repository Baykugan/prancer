use super::*;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn serialize_run_request() {
    let request = Request::new(RequestOperation::Run(RunParams {
        target: Target {
            year: 2026,
            day: 3,
            part: 1,
            variant: "default".into(),
        },
        input: PathBuf::from("/path/to/input"),
    }));

    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        json!({
            "version": 1,
            "operation": "run",
            "params": {
                "year": 2026,
                "day": 3,
                "part": 1,
                "variant": "default",
                "input": "/path/to/input"
            }
        })
    );
}

#[test]
fn serialize_capabilities_request() {
    let request = Request::new(RequestOperation::Capabilities);

    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        json!({
            "version": 1,
            "operation": "capabilities"
        })
    );
}

#[test]
fn deserialize_default_variant() {
    let target: Target = serde_json::from_value(json!({
        "year": 2026,
        "day": 3,
        "part": 1
    }))
        .unwrap();

    assert_eq!(target.variant, "default");
}

#[test]
fn deserialize_successful_response() {
    let response: Response<RunResult> = serde_json::from_value(json!({
        "version": 1,
        "status": "success",
        "result": {
            "answer": 42
        }
    }))
        .unwrap();

    assert_eq!(response.version, PROTOCOL_VERSION);

    match response.outcome {
        Outcome::Success {
            result: Some(result),
        } => {
            assert_eq!(result.answer.as_i64(), Some(42));
        }
        other => panic!("Unexpected outcome: {other:?}"),
    }
}

#[test]
fn deserialize_unsuccessful_responses() {
    for status in ["unsolved", "unsupported", "failure"] {
        let response: Response<RunResult> =
            serde_json::from_value(json!({
                "version": 1,
                "status": status,
                "message": "Diagnostic message"
            }))
                .unwrap();

        let message = match (status, response.outcome) {
            ("unsolved", Outcome::Unsolved { message }) => message,
            ("unsupported", Outcome::Unsupported { message }) => message,
            ("failure", Outcome::Failure { message }) => message,
            other => panic!("Unexpected outcome: {other:?}"),
        };

        assert_eq!(message.as_deref(), Some("Diagnostic message"));
    }
}

#[test]
fn deserialize_empty_successful_response() {
    let omitted: Response<PrepareResult> =
        serde_json::from_value(json!({
            "version": 1,
            "status": "success"
        }))
            .unwrap();

    let empty: Response<PrepareResult> =
        serde_json::from_value(json!({
            "version": 1,
            "status": "success",
            "result": {}
        }))
            .unwrap();

    assert!(matches!(
        omitted.outcome,
        Outcome::Success { result: None }
    ));

    assert!(matches!(
        empty.outcome,
        Outcome::Success { result: Some(_) }
    ));
}