//! `traceparent` cases from the W3C Trace Context specification and its test suite.

use trace_context_fine::{ErrorKind, Field, TraceFlags, TraceParent};

fn parse(input: &str) -> Result<TraceParent, ErrorKind> {
    input.parse::<TraceParent>().map_err(|e| e.kind().clone())
}

#[test]
fn examples_from_the_specification() {
    let parent = parse("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01").unwrap();
    assert!(parent.trace_flags.is_sampled());
    let parent = parse("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-00").unwrap();
    assert!(!parent.trace_flags.is_sampled());
}

#[test]
fn valid_variants() {
    for input in [
        // Unknown flags.
        "00-12345678901234567890123456789012-1234567890123456-09",
        // Higher versions, with and without more fields.
        "01-12345678901234567890123456789012-1234567890123456-01",
        "fe-12345678901234567890123456789012-1234567890123456-01-anything",
        "cc-12345678901234567890123456789012-1234567890123456-01-",
    ] {
        assert!(parse(input).is_ok(), "{input}");
    }
}

#[test]
fn invalid_variants() {
    for input in [
        "",
        "00",
        "00-",
        " 00-12345678901234567890123456789012-1234567890123456-01",
        "00-12345678901234567890123456789012-1234567890123456-01 ",
        "00-12345678901234567890123456789012-1234567890123456-01.",
        "0-12345678901234567890123456789012-1234567890123456-01",
        "000-12345678901234567890123456789012-1234567890123456-01",
        "00-1234567890123456789012345678901-1234567890123456-01",
        "00-123456789012345678901234567890123-1234567890123456-01",
        "00-12345678901234567890123456789012-123456789012345-01",
        "00-12345678901234567890123456789012-12345678901234567-01",
        "00-12345678901234567890123456789012-1234567890123456-1",
        "00-12345678901234567890123456789012-1234567890123456-001",
        "00-12345678901234567890123456789012-1234567890123456-0G",
        "00-12345678901234567890123456789012-1234567890123456-0A",
        "00_12345678901234567890123456789012_1234567890123456_01",
        "01-12345678901234567890123456789012-1234567890123456-01.",
        "ff-12345678901234567890123456789012-1234567890123456-01",
    ] {
        assert!(parse(input).is_err(), "{input:?}");
    }
}

#[test]
fn zero_ids_name_the_field() {
    assert_eq!(
        parse("00-00000000000000000000000000000000-1234567890123456-01"),
        Err(ErrorKind::AllZeroes {
            field: Field::TraceId
        })
    );
    assert_eq!(
        parse("00-12345678901234567890123456789012-0000000000000000-01"),
        Err(ErrorKind::AllZeroes {
            field: Field::ParentId
        })
    );
}

#[test]
fn higher_version_is_sent_as_version_00() {
    let parent = parse("cc-12345678901234567890123456789012-1234567890123456-03-x").unwrap();
    assert_eq!(parent.trace_flags, TraceFlags::from_bits(0x03));
    assert_eq!(
        parent.to_string(),
        "00-12345678901234567890123456789012-1234567890123456-03"
    );
}
