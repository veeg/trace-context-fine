//! [W3C Trace Context]: the `traceparent` and `tracestate` values, with precise parse errors.
//!
//! The specification defines these values as HTTP headers. Other protocols carry the same values, for example
//! gRPC metadata and the AMQP and MQTT bindings of W3C. This crate parses and writes the values as strings, and
//! does not depend on a protocol.
//!
//! - [`TraceContext`] is the trace context of one operation. It holds a [`TraceParent`] and a [`TraceState`].
//! - [`TraceParent`] is the value of a `traceparent` header: a [`TraceId`], a [`ParentId`] and [`TraceFlags`].
//! - [`TraceState`] is the value of a `tracestate` header: the key-value pairs of each tracing system.
//! - [`Error`] tells what is wrong with a rejected header, and where.
//!
//! # Features
//!
//! | Feature | Effect |
//! |---|---|
//! | `rand` | Adds [`TraceContext::new`], [`TraceId::random`] and [`ParentId::random`]. Enabled by default. |
//!
//! # Example
//!
//! ```rust
//! # #[cfg(feature = "rand")] {
//! use trace_context_fine::TraceContext;
//!
//! let incoming = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
//! let context = TraceContext::from_traceparent(incoming).unwrap_or_else(|error| {
//!     eprintln!("{error}");
//!     TraceContext::new()
//! });
//!
//! // A call to a dependency gets a new parent id in the same trace.
//! let outgoing = context.with_random_parent_id();
//! assert!(outgoing.traceparent().starts_with("00-4bf92f3577b34da6a3ce929d0e0e4736-"));
//! # }
//! ```
//!
//! # Errors
//!
//! Header values come from other systems, and can contain anything. An [`Error`] gives the field, the character
//! and the byte offset of the problem. Characters from the input are escaped in the message, so a hostile header
//! cannot add lines to a log. The alternate form `{:#}` adds an excerpt of the input with a caret:
//!
//! ```rust
//! use trace_context_fine::TraceState;
//!
//! let error = "rojo=00f067aa0ba902b7,congo=t61rc\nWkgMzE".parse::<TraceState>().unwrap_err();
//! assert_eq!(
//!     format!("{error:#}"),
//!     concat!(
//!         "invalid tracestate at byte 33: `value` has '\\n', ",
//!         "expected a printable ASCII character other than ',' and '='\n",
//!         "  ...ojo=00f067aa0ba902b7,congo=t61rc\\nWkgMzE\n",
//!         "                                     ^",
//!     ),
//! );
//! ```
//!
//! [W3C Trace Context]: https://www.w3.org/TR/trace-context/
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
// The docs link to items that the `rand` feature adds. Builds with `rand` check these links.
#![cfg_attr(not(feature = "rand"), allow(rustdoc::broken_intra_doc_links))]

/// The examples in `README.md`, run as doctests.
#[cfg(all(doctest, feature = "rand"))]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;

mod context;
mod error;
mod id;
mod traceparent;
mod tracestate;

pub use context::TraceContext;
pub use error::{Error, ErrorKind, Expected, Field, Length, Subject};
pub use id::{ParentId, TraceFlags, TraceId};
pub use traceparent::TraceParent;
pub use tracestate::TraceState;
