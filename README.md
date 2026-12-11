# trace-context-fine

A Rust library for [W3C Trace Context]. It parses and writes the `traceparent` and `tracestate` values. When a
value is invalid, the error names the field, the character and the byte offset.

## Protocols

The specification defines `traceparent` and `tracestate` as HTTP headers. Other protocols carry the same values
with the same names:

- gRPC sends them as metadata entries.
- W3C has drafts for AMQP and MQTT: [Trace Context: AMQP protocol] and [Trace Context: MQTT protocol].
- Message queues such as Kafka send them as message headers.

The crate reads and writes the values as `&str` and `String`. It does not depend on a protocol or on an HTTP
library.

## Example

```rust
use trace_context_fine::{TraceContext, TraceState};

let traceparent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
let tracestate = ["rojo=00f067aa0ba902b7", "congo=t61rcWkgMzE"];

// An invalid `traceparent` starts a new trace.
let context = TraceContext::from_traceparent(traceparent).unwrap_or_else(|error| {
    eprintln!("{error}");
    TraceContext::new()
});

// An invalid `tracestate` is discarded. The `traceparent` stays.
let mut context = match TraceState::from_header_values(tracestate) {
    Ok(state) => context.with_trace_state(state),
    Err(error) => {
        eprintln!("{error}");
        context
    }
};

// Update the entry of your system. It moves to the start of the list.
context.trace_state_mut().insert("congo", "ucfJifl5GOE").unwrap();

// A call to a dependency gets a new parent id in the same trace.
let outgoing = context.with_random_parent_id();
let headers = [
    ("traceparent", outgoing.traceparent()),
    ("tracestate", outgoing.tracestate().unwrap_or_default()),
];
```

## Errors

Header values come from other systems. They can contain anything, also newlines and terminal escape sequences.
The error message escapes each character from the input, so a hostile header cannot add lines to a log.

`{}` writes one line:

```text
invalid traceparent at byte 52: expected '-' after `parent-id`, found '\n'
```

`{:#}` adds an excerpt of the input, with a caret under the problem. The excerpt keeps at most 40 columns of the
input:

```text
invalid traceparent at byte 52: expected '-' after `parent-id`, found '\n'
  ...0e0e4736-00f067aa0ba902b7\nX-Injected: 1
                              ^
```

`Error::kind`, `Error::offset` and `Error::input` give the same data as values. The snapshots in
`tests/lib/snapshots` show the message for each kind of error.

## Specification

The crate follows [W3C Trace Context] Level 1:

- `traceparent` version `00` must be exactly 55 bytes. A higher version must be at least 55 bytes. The parser
  reads the fields of version `00` from it, and ignores the data after the next `-`. Version `ff` is invalid.
- Hex digits must be lowercase. The trace id and the parent id must not be all zeroes.
- The crate always writes version `00`. It keeps all eight bits of the trace flags.
- `tracestate` has at most 32 list-members, and each key occurs at most once. The crate checks the key and value
  grammar of the specification.

## Features

| Feature | Effect |
|---|---|
| `rand` | Adds `TraceContext::new`, `TraceId::random` and `ParentId::random`. Enabled by default. |

## License

MIT or Apache-2.0, at your option.

[W3C Trace Context]: https://www.w3.org/TR/trace-context/
[Trace Context: AMQP protocol]: https://w3c.github.io/trace-context-amqp/
[Trace Context: MQTT protocol]: https://w3c.github.io/trace-context-mqtt/
