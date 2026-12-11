//! Receive a trace context, and send it on to a dependency, as a service does.

use trace_context_fine::{TraceContext, TraceState};

const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

#[test]
fn update_own_entry_and_keep_the_others() {
    let mut context = TraceContext::from_traceparent(TRACEPARENT)
        .unwrap()
        .with_trace_state("rojo=00f067aa0ba902b7,congo=t61rcWkgMzE".parse().unwrap());

    context
        .trace_state_mut()
        .insert("congo", "ucfJifl5GOE")
        .unwrap();

    assert_eq!(
        context.tracestate().as_deref(),
        Some("congo=ucfJifl5GOE,rojo=00f067aa0ba902b7")
    );
}

#[test]
fn invalid_tracestate_keeps_the_traceparent() {
    let context = TraceContext::from_traceparent(TRACEPARENT).unwrap();
    let context = match TraceState::from_header_values(["rojo=1", "Bad=2"]) {
        Ok(state) => context.with_trace_state(state),
        Err(_) => context,
    };
    assert_eq!(context.traceparent(), TRACEPARENT);
    assert_eq!(context.tracestate(), None);
}

#[cfg(feature = "rand")]
#[test]
fn outgoing_call_has_a_new_parent_id_in_the_same_trace() {
    let incoming = TraceContext::from_traceparent(TRACEPARENT).unwrap();
    let outgoing = incoming.clone().with_random_parent_id();
    assert_eq!(outgoing.trace_id(), incoming.trace_id());
    assert_ne!(outgoing.parent_id(), incoming.parent_id());
    assert_eq!(outgoing.trace_flags(), incoming.trace_flags());
}

#[cfg(feature = "rand")]
#[test]
fn invalid_traceparent_starts_a_new_trace() {
    let error = TraceContext::from_traceparent("garbage").unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid traceparent at byte 0: `version` has 'g', expected a lowercase hex digit"
    );
    let context = TraceContext::new();
    assert!(TraceContext::from_traceparent(&context.traceparent()).is_ok());
}
