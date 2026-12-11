//! The trace context of one operation: `traceparent` and `tracestate` together.

use std::fmt;

use crate::error::Error;
use crate::id::{ParentId, TraceFlags, TraceId};
use crate::traceparent::TraceParent;
use crate::tracestate::TraceState;

/// The [W3C Trace Context] of one operation: a [`TraceParent`] and a [`TraceState`].
///
/// A distributed trace is a tree of operations in different services. All operations of a trace share the
/// [`TraceId`]. Each operation, such as one HTTP request or one gRPC call, has its own [`ParentId`]. Other tracing systems call it
/// the span id.
///
/// ```text
///  Request (with its own parent-id)
///  |------------------------------|
///      |----|        |-----|
///      Dependency    Dependency  (each call with a new parent-id)
/// ```
///
/// For an incoming request:
///
/// 1. Parse the `traceparent` header with [`TraceContext::from_traceparent`]. If it is missing or invalid, start
///    a new trace with [`TraceContext::new`].
/// 2. Parse the `tracestate` header with [`TraceState::from_header_values`], and add it with
///    [`TraceContext::with_trace_state`]. If it is invalid, discard it and keep the `traceparent`.
///
/// For each call to a dependency, make a context with [`TraceContext::with_random_parent_id`], and send
/// [`TraceContext::traceparent`] and [`TraceContext::tracestate`] as headers.
///
/// ```rust
/// # #[cfg(feature = "rand")] {
/// use trace_context_fine::{TraceContext, TraceState};
///
/// let traceparent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
/// let tracestate = ["rojo=00f067aa0ba902b7", "congo=t61rcWkgMzE"];
///
/// let context = match TraceContext::from_traceparent(traceparent) {
///     Ok(context) => match TraceState::from_header_values(tracestate) {
///         Ok(state) => context.with_trace_state(state),
///         Err(error) => {
///             eprintln!("{error}");
///             context
///         }
///     },
///     Err(error) => {
///         eprintln!("{error}");
///         TraceContext::new()
///     }
/// };
///
/// let outgoing = context.with_random_parent_id();
/// assert_eq!(outgoing.trace_id().to_string(), "4bf92f3577b34da6a3ce929d0e0e4736");
/// assert_ne!(outgoing.parent_id().to_string(), "00f067aa0ba902b7");
/// assert_eq!(
///     outgoing.tracestate().as_deref(),
///     Some("rojo=00f067aa0ba902b7,congo=t61rcWkgMzE"),
/// );
/// # }
/// ```
///
/// [W3C Trace Context]: https://www.w3.org/TR/trace-context/
#[derive(Clone, PartialEq, Eq)]
pub struct TraceContext {
    parent: TraceParent,
    state: TraceState,
}

#[cfg(feature = "rand")]
#[cfg_attr(docsrs, doc(cfg(feature = "rand")))]
impl Default for TraceContext {
    /// Same as [`TraceContext::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl TraceContext {
    /// Starts a new trace, with a random trace id, a random parent id, and the `sampled` flag.
    #[cfg(feature = "rand")]
    #[cfg_attr(docsrs, doc(cfg(feature = "rand")))]
    pub fn new() -> Self {
        TraceContext::from_parts(TraceId::random(), ParentId::random(), TraceFlags::SAMPLED)
    }

    /// Makes a context from known identifiers, with an empty `tracestate`.
    pub fn from_parts(trace_id: TraceId, parent_id: ParentId, trace_flags: TraceFlags) -> Self {
        TraceContext::from(TraceParent::new(trace_id, parent_id, trace_flags))
    }

    /// Parses a `traceparent` header value. The context has an empty `tracestate`.
    ///
    /// # Errors
    ///
    /// Returns an error if the value is not a valid `traceparent`. The specification requires that you then start
    /// a new trace with [`TraceContext::new`].
    pub fn from_traceparent(header: &str) -> Result<Self, Error> {
        header.parse::<TraceParent>().map(TraceContext::from)
    }

    /// Returns the context with `state` as its `tracestate`.
    #[must_use]
    pub fn with_trace_state(mut self, state: TraceState) -> Self {
        self.state = state;
        self
    }

    /// Returns the context with `parent_id`. The trace id, the flags and the `tracestate` do not change.
    #[must_use]
    pub fn with_parent_id(mut self, parent_id: ParentId) -> Self {
        self.parent.parent_id = parent_id;
        self
    }

    /// Returns the context with a random parent id. The trace id, the flags and the `tracestate` do not change.
    ///
    /// Use this for each call to a dependency.
    #[cfg(feature = "rand")]
    #[cfg_attr(docsrs, doc(cfg(feature = "rand")))]
    #[must_use]
    pub fn with_random_parent_id(self) -> Self {
        self.with_parent_id(ParentId::random())
    }

    /// Returns the context with `trace_flags`.
    #[must_use]
    pub fn with_trace_flags(mut self, trace_flags: TraceFlags) -> Self {
        self.parent.trace_flags = trace_flags;
        self
    }

    /// The trace id.
    pub fn trace_id(&self) -> TraceId {
        self.parent.trace_id
    }

    /// The parent id.
    pub fn parent_id(&self) -> ParentId {
        self.parent.parent_id
    }

    /// The trace flags.
    pub fn trace_flags(&self) -> TraceFlags {
        self.parent.trace_flags
    }

    /// The `traceparent` fields.
    pub fn trace_parent(&self) -> &TraceParent {
        &self.parent
    }

    /// The `tracestate`.
    pub fn trace_state(&self) -> &TraceState {
        &self.state
    }

    /// The `tracestate`, to change the entry of your system with [`TraceState::insert`].
    pub fn trace_state_mut(&mut self) -> &mut TraceState {
        &mut self.state
    }

    /// The `traceparent` header value, with version `00`.
    pub fn traceparent(&self) -> String {
        self.parent.to_string()
    }

    /// The `tracestate` header value, or `None` if the `tracestate` is empty.
    ///
    /// The specification recommends that you do not send an empty `tracestate` header.
    pub fn tracestate(&self) -> Option<String> {
        (!self.state.is_empty()).then(|| self.state.to_string())
    }
}

impl From<TraceParent> for TraceContext {
    fn from(parent: TraceParent) -> Self {
        TraceContext {
            parent,
            state: TraceState::new(),
        }
    }
}

impl fmt::Debug for TraceContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TraceContext")
            .field("traceparent", &format_args!("{}", self.parent))
            .field("tracestate", &format_args!("{}", self.state))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

    #[test]
    fn from_traceparent_roundtrips() {
        let context = TraceContext::from_traceparent(TRACEPARENT).unwrap();
        assert_eq!(context.traceparent(), TRACEPARENT);
        assert_eq!(context.tracestate(), None);
    }

    #[test]
    fn with_parent_id_keeps_the_rest() {
        let state: TraceState = "rojo=1".parse().unwrap();
        let context = TraceContext::from_traceparent(TRACEPARENT)
            .unwrap()
            .with_trace_state(state.clone())
            .with_parent_id("b7ad6b7169203331".parse().unwrap())
            .with_trace_flags(TraceFlags::NONE);
        assert_eq!(
            context.traceparent(),
            "00-4bf92f3577b34da6a3ce929d0e0e4736-b7ad6b7169203331-00"
        );
        assert_eq!(context.trace_state(), &state);
        assert_eq!(context.tracestate().as_deref(), Some("rojo=1"));
    }

    #[test]
    fn trace_state_mut() {
        let mut context = TraceContext::from_traceparent(TRACEPARENT).unwrap();
        context.trace_state_mut().insert("rojo", "1").unwrap();
        assert_eq!(context.tracestate().as_deref(), Some("rojo=1"));
    }

    #[test]
    fn debug_shows_header_values() {
        let context = TraceContext::from_traceparent(TRACEPARENT)
            .unwrap()
            .with_trace_state("rojo=1".parse().unwrap());
        assert_eq!(
            format!("{context:?}"),
            format!("TraceContext {{ traceparent: {TRACEPARENT}, tracestate: rojo=1 }}")
        );
    }

    #[cfg(feature = "rand")]
    #[test]
    fn new_contexts_differ_and_roundtrip() {
        let context = TraceContext::new();
        assert!(context.trace_flags().is_sampled());
        assert_ne!(context, TraceContext::new());
        assert_eq!(
            TraceContext::from_traceparent(&context.traceparent()).unwrap(),
            context
        );

        let child = context.clone().with_random_parent_id();
        assert_eq!(child.trace_id(), context.trace_id());
        assert_ne!(child.parent_id(), context.parent_id());
    }
}
