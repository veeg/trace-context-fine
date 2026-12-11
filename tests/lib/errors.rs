//! The rendered errors for hostile and malformed input.
//!
//! The snapshots show both forms of each error: `{}` on the first line, then `{:#}`. Review a change to a snapshot as
//! a change to what an operator reads in a log.

use std::fmt::Write;

use trace_context_fine::{Error, TraceParent, TraceState};

fn render(cases: &[(&str, Result<(), Error>)]) -> String {
    // Long inputs come from expressions in the tests. The snapshot shows each input in its excerpt.
    let mut out = String::new();
    for (name, result) in cases {
        let error = result.as_ref().expect_err(name);
        writeln!(out, "## {name}\n{error}\n{error:#}\n").unwrap();
    }
    out
}

fn traceparent(input: &str) -> Result<(), Error> {
    input.parse::<TraceParent>().map(drop)
}

fn tracestate(input: &str) -> Result<(), Error> {
    input.parse::<TraceState>().map(drop)
}

#[test]
fn traceparent_errors() {
    let long = format!(
        "01-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01{}",
        "x".repeat(200)
    );
    let rendered = render(&[
        ("empty", traceparent("")),
        ("garbage", traceparent("askljdhasdasd")),
        (
            "too short",
            traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-0"),
        ),
        (
            "too long for version 00",
            traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01-extra"),
        ),
        (
            "future version without dash after flags",
            traceparent(&long),
        ),
        (
            "forbidden version",
            traceparent("ff-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"),
        ),
        (
            "uppercase trace-id",
            traceparent("00-4BF92F3577B34DA6A3CE929D0E0E4736-00f067aa0ba902b7-01"),
        ),
        (
            "non-hex parent-id",
            traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-9bvxzy4l00000000-01"),
        ),
        (
            "all-zero trace-id",
            traceparent("00-00000000000000000000000000000000-00f067aa0ba902b7-01"),
        ),
        (
            "all-zero parent-id",
            traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-0000000000000000-01"),
        ),
        (
            "wrong separator",
            traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736_00f067aa0ba902b7-01"),
        ),
        (
            "newline injection",
            traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7\nX-Injected: 1"),
        ),
        (
            "terminal escape",
            traceparent("\u{1b}[2J00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"),
        ),
        (
            "non-ASCII",
            traceparent("00-4bf92f3577b34da6a3ce929d0e0e47€6-00f067aa0ba902b7-01"),
        ),
        (
            "NUL byte",
            traceparent("00-4bf92f3577b34da6\0a3ce929d0e0e4736-00f067aa0ba902b7-01"),
        ),
    ]);
    insta::with_settings!({ omit_expression => true }, {
        insta::assert_snapshot!(rendered);
    });
}

#[test]
fn tracestate_errors() {
    let many = (0..33)
        .map(|i| format!("k{i}=v"))
        .collect::<Vec<_>>()
        .join(",");
    let long_value = format!("rojo=1,congo={}", "v".repeat(300));
    let rendered = render(&[
        ("uppercase key", tracestate("rojo=1,Congo=2")),
        ("missing equals", tracestate("rojo=1, congo ,lime=3")),
        ("space in key", tracestate("rojo=1,con go=2")),
        ("empty value", tracestate("rojo=")),
        ("equals in value", tracestate("rojo=a=b")),
        (
            "newline in value",
            tracestate("rojo=00f067aa0ba902b7,congo=t61rc\nWkgMzE"),
        ),
        ("empty system-id", tracestate("tenant@=1")),
        ("system-id starts with a digit", tracestate("tenant@9sys=1")),
        (
            "system-id too long",
            tracestate("tenant@abcdefghijklmnop=1"),
        ),
        ("value too long", tracestate(&long_value)),
        ("duplicate key", tracestate("rojo=1,congo=2,rojo=3")),
        ("too many list-members", tracestate(&many)),
        ("non-ASCII value", tracestate("rojo=caf\u{e9}")),
        ("bidi override", tracestate("rojo=\u{202e}evil")),
    ]);
    insta::with_settings!({ omit_expression => true }, {
        insta::assert_snapshot!(rendered);
    });
}
