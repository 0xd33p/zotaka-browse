use serde_json::{Value, json};
use zotaka_protocol::{ErrorCode, HumanReason, ProtocolError, SnapshotOptions};

#[test]
fn error_envelope_serializes_required_fields_and_codes() {
    let required = [
        (ErrorCode::StaleRef, "stale_ref"),
        (ErrorCode::Covered, "covered"),
        (ErrorCode::Disabled, "disabled"),
        (ErrorCode::Navigating, "navigating"),
        (ErrorCode::NotFound, "not_found"),
        (ErrorCode::Timeout, "timeout"),
        (ErrorCode::SandboxDenied, "sandbox_denied"),
        (ErrorCode::QuotaExceeded, "quota_exceeded"),
        (ErrorCode::WorkerCrashed, "worker_crashed"),
        (ErrorCode::Unsupported, "unsupported"),
        (ErrorCode::FetchFailed, "fetch_failed"),
        (ErrorCode::ParseFailed, "parse_failed"),
        (ErrorCode::NeedsHuman, "needs_human"),
        (ErrorCode::MalformedJson, "malformed_json"),
        (ErrorCode::MalformedRequest, "malformed_request"),
        (ErrorCode::UnknownVerb, "unknown_verb"),
    ];
    for (code, expected) in required {
        let error = ProtocolError::new(code, "boom");
        let value = serde_json::to_value(&error).unwrap();
        let object = value.as_object().unwrap();
        assert_eq!(object.len(), 5);
        for field in ["code", "message", "retryable", "session", "generation"] {
            assert!(object.contains_key(field), "missing field {field}");
        }
        assert_eq!(value["code"], expected);
        assert_eq!(value["message"], "boom");
        assert_eq!(value["session"], Value::Null);
        assert_eq!(value["generation"], 0);
    }
}

#[test]
fn needs_human_error_serializes_structured_challenge_metadata() {
    let error = ProtocolError::new(ErrorCode::NeedsHuman, "challenge").challenge("cloudflare");
    assert!(!error.retryable);
    let value = serde_json::to_value(&error).unwrap();
    assert_eq!(value["code"], "needs_human");
    assert_eq!(value["reason"], "challenge");
    assert_eq!(value["vendor"], "cloudflare");
    let decoded: ProtocolError = serde_json::from_value(value).unwrap();
    assert_eq!(decoded.human_reason(), Some(HumanReason::Challenge));
    assert_eq!(decoded.human_vendor(), Some("cloudflare"));
}

#[test]
fn quota_error_carries_retry_after_when_set() {
    let error = ProtocolError::new(ErrorCode::QuotaExceeded, "too many tabs").retry_after(3);
    assert!(error.retryable);
    let value = serde_json::to_value(&error).unwrap();
    assert_eq!(value["retry_after"], 3);
    assert_eq!(value.as_object().unwrap().len(), 6);
    let decoded: ProtocolError = serde_json::from_value(value).unwrap();
    assert_eq!(decoded, error);
}

#[test]
fn snapshot_options_default_to_compact_interactive_visible() {
    let options: SnapshotOptions = serde_json::from_value(json!({})).unwrap();
    assert!(options.interactive);
    assert!(options.visible);
    assert!(options.compact);
    assert_eq!(options.depth, None);
    assert_eq!(options.scope, None);
    assert!(!options.geometry);
    assert_eq!(options.max_tokens, None);
    assert!(!options.json);
}

#[test]
fn snapshot_options_accept_geometry_and_max_tokens() {
    let options: SnapshotOptions =
        serde_json::from_value(json!({ "geometry": true, "maxTokens": 2000 })).unwrap();
    assert!(options.geometry);
    assert_eq!(options.max_tokens, Some(2000));
    let unknown = serde_json::from_value::<SnapshotOptions>(json!({ "max_tokens": 2000 }));
    assert!(unknown.is_err());
}

#[test]
fn token_estimator_is_ceiling_of_quarter_bytes() {
    assert_eq!(zotaka_protocol::estimate_tokens(""), 0);
    assert_eq!(zotaka_protocol::estimate_tokens("a"), 1);
    assert_eq!(zotaka_protocol::estimate_tokens("abcd"), 1);
    assert_eq!(zotaka_protocol::estimate_tokens("abcde"), 2);
    assert_eq!(zotaka_protocol::estimate_tokens("é"), 1);
    assert_eq!(zotaka_protocol::estimate_tokens("ééé"), 2);
}
