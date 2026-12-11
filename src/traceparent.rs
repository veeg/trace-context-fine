//! The `traceparent` header.

use std::fmt;
use std::str::FromStr;

use crate::error::{Error, ErrorKind, Fault, Field, Length, Subject, char_at};
use crate::id::{ParentId, TraceFlags, TraceId, check_hex, decode_hex};

/// The value of a `traceparent` header: the trace id, the parent id and the trace flags.
///
/// The header has four fields, separated by `-`:
///
/// ```text
/// 00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01
/// version  trace-id                   parent-id        trace-flags
/// ```
///
/// [`FromStr`] parses all versions except `ff`, as the specification requires:
///
/// - Version `00` must be exactly 55 bytes long.
/// - A higher version must be at least 55 bytes long. The parser reads the fields of version `00` from the first
///   55 bytes. After them, the header must end, or continue with `-`. The parser ignores the rest.
///
/// [`Display`](fmt::Display) always writes version `00`.
///
/// See <https://www.w3.org/TR/trace-context/#traceparent-header>.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TraceParent {
    /// The trace id.
    pub trace_id: TraceId,
    /// The parent id.
    pub parent_id: ParentId,
    /// The trace flags.
    pub trace_flags: TraceFlags,
}

impl TraceParent {
    /// The length of a version `00` header, in bytes.
    pub const LEN: usize = 55;

    /// Makes a `traceparent` from its fields.
    pub const fn new(trace_id: TraceId, parent_id: ParentId, trace_flags: TraceFlags) -> Self {
        TraceParent {
            trace_id,
            parent_id,
            trace_flags,
        }
    }
}

/// Writes the header value, with version `00`.
impl fmt::Display for TraceParent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "00-{}-{}-{}",
            self.trace_id, self.parent_id, self.trace_flags
        )
    }
}

impl FromStr for TraceParent {
    type Err = Error;

    fn from_str(input: &str) -> Result<Self, Error> {
        parse(input).map_err(|fault| Error::new(Subject::TraceParent, input, fault))
    }
}

// The layout of the first 55 bytes, for all versions:
//
//   00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01
//   ^^ version (0..2)
//     ^ separator (2)
//      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ trace-id (3..35)
//                                      ^ separator (35)
//                                       ^^^^^^^^^^^^^^^^ parent-id (36..52)
//                                                       ^ separator (52)
//                                                        ^^ trace-flags (53..55)
const FIELDS: [(Field, usize, usize); 4] = [
    (Field::Version, 0, 2),
    (Field::TraceId, 3, 32),
    (Field::ParentId, 36, 16),
    (Field::TraceFlags, 53, 2),
];

fn parse(input: &str) -> Result<TraceParent, Fault> {
    if input.is_empty() {
        return Err(Fault::whole(ErrorKind::Empty));
    }

    // Check each field and separator in order, up to the end of the input. The first wrong character gives a more
    // precise error than the length. Each check sees only ASCII before its own position, so each offset in a fault
    // is on a character boundary.
    for (index, (field, start, len)) in FIELDS.into_iter().enumerate() {
        check_hex(input, start, len, field)?;
        if field == Field::Version && input.starts_with("ff") {
            return Err(Fault::at(0, ErrorKind::ForbiddenVersion));
        }
        let separator = start + len;
        if index + 1 < FIELDS.len() && separator < input.len() {
            check_separator(input, separator, field)?;
        }
    }

    let version_00 = input.starts_with("00");
    if input.len() < TraceParent::LEN {
        // The caret points at the end of the input, where a field is cut off.
        return Err(Fault::at(
            input.len(),
            ErrorKind::Length {
                expected: if version_00 {
                    Length::Exactly(TraceParent::LEN)
                } else {
                    Length::AtLeast(TraceParent::LEN)
                },
                found: input.len(),
            },
        ));
    }
    if input.len() > TraceParent::LEN {
        if version_00 {
            return Err(Fault::at(
                TraceParent::LEN,
                ErrorKind::Length {
                    expected: Length::Exactly(TraceParent::LEN),
                    found: input.len(),
                },
            ));
        }
        // A future version can add fields after a `-`.
        check_separator(input, TraceParent::LEN, Field::TraceFlags)?;
    }

    let trace_id = decode_hex::<16>(input, 3);
    if trace_id == [0; 16] {
        return Err(Fault::at(
            3,
            ErrorKind::AllZeroes {
                field: Field::TraceId,
            },
        ));
    }
    let parent_id = decode_hex::<8>(input, 36);
    if parent_id == [0; 8] {
        return Err(Fault::at(
            36,
            ErrorKind::AllZeroes {
                field: Field::ParentId,
            },
        ));
    }
    let [flags] = decode_hex::<1>(input, 53);

    Ok(TraceParent {
        trace_id: TraceId::from_nonzero(trace_id),
        parent_id: ParentId::from_nonzero(parent_id),
        trace_flags: TraceFlags::from_bits(flags),
    })
}

fn check_separator(input: &str, offset: usize, after: Field) -> Result<(), Fault> {
    if input.as_bytes()[offset] == b'-' {
        return Ok(());
    }
    Err(Fault::at(
        offset,
        ErrorKind::Separator {
            after,
            found: char_at(input, offset),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Expected;

    const VALID: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

    fn kind(input: &str) -> (Option<usize>, ErrorKind) {
        let error = input.parse::<TraceParent>().unwrap_err();
        (error.offset(), error.kind().clone())
    }

    #[test]
    fn parses_version_00() {
        let parent: TraceParent = VALID.parse().unwrap();
        assert_eq!(
            parent.trace_id.to_string(),
            "4bf92f3577b34da6a3ce929d0e0e4736"
        );
        assert_eq!(parent.parent_id.to_string(), "00f067aa0ba902b7");
        assert_eq!(parent.trace_flags, TraceFlags::SAMPLED);
        assert_eq!(parent.to_string(), VALID);
    }

    #[test]
    fn keeps_unknown_flags() {
        let input = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-ff";
        let parent: TraceParent = input.parse().unwrap();
        assert_eq!(parent.trace_flags.bits(), 0xff);
        assert_eq!(parent.to_string(), input);
    }

    #[test]
    fn parses_future_versions() {
        let input = "cc-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
        let parent: TraceParent = input.parse().unwrap();
        assert_eq!(parent.to_string(), VALID);

        let input = "cc-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01-what-the-future-holds";
        let parent: TraceParent = input.parse().unwrap();
        assert_eq!(parent.to_string(), VALID);
    }

    #[test]
    fn future_version_needs_dash_after_flags() {
        let input = "cc-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01.";
        assert_eq!(
            kind(input),
            (
                Some(55),
                ErrorKind::Separator {
                    after: Field::TraceFlags,
                    found: '.'
                }
            )
        );
    }

    #[test]
    fn version_00_must_be_exactly_55_bytes() {
        let input = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01-";
        assert_eq!(
            kind(input),
            (
                Some(55),
                ErrorKind::Length {
                    expected: Length::Exactly(55),
                    found: 56
                }
            )
        );
        assert_eq!(
            kind(&VALID[..54]),
            (
                Some(54),
                ErrorKind::Length {
                    expected: Length::Exactly(55),
                    found: 54
                }
            )
        );
        assert_eq!(
            kind("01-4bf92f"),
            (
                Some(9),
                ErrorKind::Length {
                    expected: Length::AtLeast(55),
                    found: 9
                }
            )
        );
    }

    #[test]
    fn rejects_version_ff() {
        let input = "ff-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
        assert_eq!(kind(input), (Some(0), ErrorKind::ForbiddenVersion));
    }

    #[test]
    fn rejects_bad_characters_in_each_field() {
        let cases = [
            ("0g", 1, Field::Version, 'g'),
            ("0A-", 1, Field::Version, 'A'),
            (
                "00-4bf92f3577b34da6a3ce929d0e0e473x-00f067aa0ba902b7-01",
                34,
                Field::TraceId,
                'x',
            ),
            (
                "00-4BF92F3577B34DA6A3CE929D0E0E4736-00f067aa0ba902b7-01",
                4,
                Field::TraceId,
                'B',
            ),
            (
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b ",
                51,
                Field::ParentId,
                ' ',
            ),
            (
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-0z",
                54,
                Field::TraceFlags,
                'z',
            ),
        ];
        for (input, offset, field, found) in cases {
            assert_eq!(
                kind(input),
                (
                    Some(offset),
                    ErrorKind::Character {
                        field,
                        found,
                        expected: Expected::LowercaseHex
                    }
                ),
                "{input}"
            );
        }
    }

    #[test]
    fn rejects_bad_separators() {
        let cases = [
            ("00x", 2, Field::Version, 'x'),
            (
                "00-4bf92f3577b34da6a3ce929d0e0e4736_00f067aa0ba902b7-01",
                35,
                Field::TraceId,
                '_',
            ),
            (
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7\t01",
                52,
                Field::ParentId,
                '\t',
            ),
        ];
        for (input, offset, after, found) in cases {
            assert_eq!(
                kind(input),
                (Some(offset), ErrorKind::Separator { after, found }),
                "{input}"
            );
        }
    }

    #[test]
    fn rejects_all_zero_ids() {
        let input = "00-00000000000000000000000000000000-00f067aa0ba902b7-01";
        assert_eq!(
            kind(input),
            (
                Some(3),
                ErrorKind::AllZeroes {
                    field: Field::TraceId
                }
            )
        );
        let input = "00-4bf92f3577b34da6a3ce929d0e0e4736-0000000000000000-01";
        assert_eq!(
            kind(input),
            (
                Some(36),
                ErrorKind::AllZeroes {
                    field: Field::ParentId
                }
            )
        );
    }

    #[test]
    fn multi_byte_characters_do_not_panic() {
        // 55 bytes, with a two-byte character across the boundary of `trace-id` and the separator.
        let input = "00-4bf92f3577b34da6a3ce929d0e0e473é00f067aa0ba902b7-01";
        assert_eq!(input.len(), 55);
        assert_eq!(
            kind(input),
            (
                Some(34),
                ErrorKind::Character {
                    field: Field::TraceId,
                    found: 'é',
                    expected: Expected::LowercaseHex
                }
            )
        );
        // Every prefix of a valid header with a multi-byte character inserted.
        for split in 0..=VALID.len() {
            let input = format!("{}€{}", &VALID[..split], &VALID[split..]);
            assert!(input.parse::<TraceParent>().is_err(), "{input}");
        }
    }

    #[test]
    fn empty() {
        assert_eq!(kind(""), (None, ErrorKind::Empty));
    }
}
