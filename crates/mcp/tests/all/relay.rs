//! `Relay`: the answers of calls answered later reach the caller and the activity log.

use mcp::{Relay, Reply};
use serde_json::json;
use tokio::sync::oneshot;

#[test]
fn a_relay_passes_a_later_answer_on_and_reports_it() {
    let (caller, mut answer) = oneshot::channel();
    let (reply, mut relay) = Relay::new(caller);
    // Not answered yet.
    assert_eq!(relay.poll(), None);
    assert!(answer.try_recv().is_err());
    reply.send(Ok(Reply::Json(json!({ "saved": true })))).unwrap();
    let text = relay.poll().unwrap().unwrap();
    assert!(text.contains("saved"), "{text}");
    // The caller gets the answer itself.
    assert!(matches!(answer.try_recv(), Ok(Ok(Reply::Json(v))) if v == json!({ "saved": true })));
}

#[test]
fn a_call_dropped_unanswered_is_an_error() {
    let (caller, mut answer) = oneshot::channel();
    let (reply, mut relay) = Relay::new(caller);
    drop(reply);
    assert!(relay.poll().unwrap().is_err());
    assert!(matches!(answer.try_recv(), Ok(Err(_))));
}
