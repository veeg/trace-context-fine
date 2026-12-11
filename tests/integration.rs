//! The integration tests, in one test binary.

#[path = "lib/errors.rs"]
mod errors;
#[path = "lib/propagation.rs"]
mod propagation;
#[path = "lib/traceparent.rs"]
mod traceparent;
#[path = "lib/tracestate.rs"]
mod tracestate;
