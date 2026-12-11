//! `tracestate` cases from the W3C Trace Context specification and its test suite.

use trace_context_fine::TraceState;

#[test]
fn valid_headers() {
    for (input, normalized) in [
        ("congo=t61rcWkgMzE", "congo=t61rcWkgMzE"),
        (
            "rojo=00f067aa0ba902b7,congo=t61rcWkgMzE",
            "rojo=00f067aa0ba902b7,congo=t61rcWkgMzE",
        ),
        ("fw529a3039@dt=FG7z", "fw529a3039@dt=FG7z"),
        ("a=1 , b=2", "a=1,b=2"),
        ("a=1,,b=2", "a=1,b=2"),
        ("  ", ""),
    ] {
        let state: TraceState = input.parse().unwrap_or_else(|e| panic!("{input:?}: {e}"));
        assert_eq!(state.to_string(), normalized);
    }
}

#[test]
fn invalid_headers() {
    for input in [
        "foo=bar=",
        "foo",
        "=bar",
        "FOO=bar",
        "foo@=bar",
        "@foo=bar",
        "foo@@bar=baz",
        "foo=bar,foo=baz",
        "foo=\u{7f}",
        "foo=bar\tbaz",
    ] {
        assert!(input.parse::<TraceState>().is_err(), "{input:?}");
    }
}

#[test]
fn multiple_header_fields_form_one_list() {
    let state = TraceState::from_header_values(["rojo=1,congo=2", "lime=3"]).unwrap();
    assert_eq!(state.len(), 3);
    assert_eq!(state.to_string(), "rojo=1,congo=2,lime=3");
}
