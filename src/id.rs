//! The identifiers and flags of a `traceparent` header.

use std::fmt;
use std::str::FromStr;

use crate::error::{Error, ErrorKind, Expected, Fault, Field, Length, Subject};

const HEX: &[u8; 16] = b"0123456789abcdef";

/// Writes `bytes` as lowercase hex.
fn write_hex(f: &mut fmt::Formatter<'_>, bytes: &[u8]) -> fmt::Result {
    for byte in bytes {
        let pair = [HEX[usize::from(byte >> 4)], HEX[usize::from(byte & 0x0f)]];
        // `pair` holds two ASCII hex digits.
        f.write_str(std::str::from_utf8(&pair).expect("hex digits are ASCII"))?;
    }
    Ok(())
}

/// The value of a lowercase hex digit.
fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// Checks that `input[start..start + 2 * N]` is lowercase hex. Stops at the end of the input.
///
/// All bytes of `input` before `start` must be ASCII. Then the first byte that is not a hex digit is on a character
/// boundary, and the fault can name the character.
pub(crate) fn check_hex(input: &str, start: usize, len: usize, field: Field) -> Result<(), Fault> {
    let bytes = input.as_bytes();
    let end = bytes.len().min(start + len);
    let Some(field_bytes) = bytes.get(start..end) else {
        return Ok(());
    };
    for (offset, byte) in field_bytes.iter().enumerate() {
        if hex_value(*byte).is_none() {
            return Err(Fault::character(
                input,
                start + offset,
                field,
                Expected::LowercaseHex,
            ));
        }
    }
    Ok(())
}

/// Decodes `N` bytes from `input[start..start + 2 * N]`. The caller must check the digits with [`check_hex`] first.
pub(crate) fn decode_hex<const N: usize>(input: &str, start: usize) -> [u8; N] {
    let digits = &input.as_bytes()[start..start + 2 * N];
    let mut bytes = [0; N];
    let (pairs, _) = digits.as_chunks::<2>();
    for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
        let high = hex_value(*high).expect("checked hex digit");
        let low = hex_value(*low).expect("checked hex digit");
        *byte = high << 4 | low;
    }
    bytes
}

/// Parses a field that is exactly `N` bytes as lowercase hex, without separators.
fn parse_hex<const N: usize>(input: &str, field: Field) -> Result<[u8; N], Fault> {
    if input.is_empty() {
        return Err(Fault::whole(ErrorKind::Empty));
    }
    // The characters first: a wrong character explains more than a wrong length.
    check_hex(input, 0, 2 * N, field)?;
    if input.len() != 2 * N {
        // The caret points at the end of a short input, or at the first extra byte of a long input.
        return Err(Fault::at(
            input.len().min(2 * N),
            ErrorKind::Length {
                expected: Length::Exactly(2 * N),
                found: input.len(),
            },
        ));
    }
    Ok(decode_hex(input, 0))
}

macro_rules! identifier {
    ($(#[$doc:meta])* $name:ident, $len:literal, $field:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name([u8; $len]);

        impl $name {
            #[doc = concat!("The length of the identifier in bytes. The hex form has ", stringify!($len), " × 2 characters.")]
            pub const LEN: usize = $len;

            /// Makes the identifier from its bytes.
            ///
            /// # Errors
            ///
            /// Returns [`ErrorKind::AllZeroes`] if all bytes are zero. The specification forbids that value.
            pub fn from_bytes(bytes: [u8; $len]) -> Result<Self, Error> {
                if bytes == [0; $len] {
                    let hex = "0".repeat(2 * $len);
                    return Err(Error::new(
                        Subject::$field,
                        &hex,
                        Fault::at(0, ErrorKind::AllZeroes { field: Field::$field }),
                    ));
                }
                Ok($name(bytes))
            }

            /// Makes the identifier from bytes that are known not to be all zeroes.
            pub(crate) fn from_nonzero(bytes: [u8; $len]) -> Self {
                debug_assert_ne!(bytes, [0; $len]);
                $name(bytes)
            }

            /// The bytes of the identifier.
            pub const fn to_bytes(self) -> [u8; $len] {
                self.0
            }

            /// Makes a random identifier with the thread-local random generator. The result is never all zeroes.
            #[cfg(feature = "rand")]
            #[cfg_attr(docsrs, doc(cfg(feature = "rand")))]
            pub fn random() -> Self {
                loop {
                    let bytes: [u8; $len] = rand::random();
                    if bytes != [0; $len] {
                        return $name(bytes);
                    }
                }
            }
        }

        /// Writes the identifier as lowercase hex, as in the `traceparent` header.
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write_hex(f, &self.0)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!(stringify!($name), "({})"), self)
            }
        }

        /// Parses the lowercase hex form, as in the `traceparent` header.
        impl FromStr for $name {
            type Err = Error;

            fn from_str(input: &str) -> Result<Self, Error> {
                let bytes = parse_hex::<$len>(input, Field::$field)
                    .map_err(|fault| Error::new(Subject::$field, input, fault))?;
                if bytes == [0; $len] {
                    return Err(Error::new(
                        Subject::$field,
                        input,
                        Fault::at(0, ErrorKind::AllZeroes { field: Field::$field }),
                    ));
                }
                Ok($name(bytes))
            }
        }
    };
}

identifier!(
    /// The `trace-id` of a distributed trace: 16 bytes, not all zeroes.
    ///
    /// All operations in one distributed trace share the trace id.
    ///
    /// See <https://www.w3.org/TR/trace-context/#trace-id>.
    TraceId,
    16,
    TraceId
);

identifier!(
    /// The `parent-id` of a `traceparent` header: 8 bytes, not all zeroes.
    ///
    /// The parent id identifies one operation in a distributed trace, such as one HTTP request or one gRPC call. Other tracing
    /// systems call it the span id. When a service calls a dependency, it sends a new parent id for that call.
    ///
    /// See <https://www.w3.org/TR/trace-context/#parent-id>.
    ParentId,
    8,
    ParentId
);

/// The `trace-flags` of a `traceparent` header: one byte of flags.
///
/// The type keeps all eight bits, also the bits that this crate does not know.
///
/// See <https://www.w3.org/TR/trace-context/#trace-flags>.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TraceFlags(u8);

impl TraceFlags {
    /// No flags.
    pub const NONE: TraceFlags = TraceFlags(0);
    /// The `sampled` flag: the caller possibly recorded trace data.
    pub const SAMPLED: TraceFlags = TraceFlags(0x01);
    /// The `random-trace-id` flag of Trace Context Level 2: the trace id has at least 7 random bytes.
    pub const RANDOM_TRACE_ID: TraceFlags = TraceFlags(0x02);

    /// Makes the flags from the byte of the header.
    pub const fn from_bits(bits: u8) -> Self {
        TraceFlags(bits)
    }

    /// The byte of the header.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Returns `true` if all flags in `other` are set.
    pub const fn contains(self, other: TraceFlags) -> bool {
        self.0 & other.0 == other.0
    }

    /// Returns `true` if the `sampled` flag is set.
    pub const fn is_sampled(self) -> bool {
        self.contains(TraceFlags::SAMPLED)
    }

    /// Returns a copy with the `sampled` flag set to `sampled`.
    #[must_use]
    pub const fn with_sampled(self, sampled: bool) -> Self {
        if sampled {
            TraceFlags(self.0 | TraceFlags::SAMPLED.0)
        } else {
            TraceFlags(self.0 & !TraceFlags::SAMPLED.0)
        }
    }
}

impl std::ops::BitOr for TraceFlags {
    type Output = TraceFlags;

    fn bitor(self, rhs: TraceFlags) -> TraceFlags {
        TraceFlags(self.0 | rhs.0)
    }
}

/// Writes the flags as two lowercase hex digits, as in the `traceparent` header.
impl fmt::Display for TraceFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_hex(f, &[self.0])
    }
}

impl fmt::Debug for TraceFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TraceFlags({self})")
    }
}

/// Parses two lowercase hex digits, as in the `traceparent` header.
impl FromStr for TraceFlags {
    type Err = Error;

    fn from_str(input: &str) -> Result<Self, Error> {
        let [bits] = parse_hex::<1>(input, Field::TraceFlags)
            .map_err(|fault| Error::new(Subject::TraceFlags, input, fault))?;
        Ok(TraceFlags(bits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_is_lowercase_hex() {
        let id = TraceId::from_bytes([
            0x4b, 0xf9, 0x2f, 0x35, 0x77, 0xb3, 0x4d, 0xa6, 0xa3, 0xce, 0x92, 0x9d, 0x0e, 0x0e,
            0x47, 0x36,
        ])
        .unwrap();
        assert_eq!(id.to_string(), "4bf92f3577b34da6a3ce929d0e0e4736");
        assert_eq!(
            format!("{id:?}"),
            "TraceId(4bf92f3577b34da6a3ce929d0e0e4736)"
        );

        let id = ParentId::from_bytes([0x00, 0xf0, 0x67, 0xaa, 0x0b, 0xa9, 0x02, 0xb7]).unwrap();
        assert_eq!(id.to_string(), "00f067aa0ba902b7");
        assert_eq!(TraceFlags::SAMPLED.to_string(), "01");
        assert_eq!(TraceFlags::from_bits(0xff).to_string(), "ff");
    }

    #[test]
    fn parse_roundtrips() {
        let id: TraceId = "4bf92f3577b34da6a3ce929d0e0e4736".parse().unwrap();
        assert_eq!(id.to_string(), "4bf92f3577b34da6a3ce929d0e0e4736");
        let id: ParentId = "00f067aa0ba902b7".parse().unwrap();
        assert_eq!(id.to_string(), "00f067aa0ba902b7");
        let flags: TraceFlags = "03".parse().unwrap();
        assert!(flags.is_sampled());
        assert!(flags.contains(TraceFlags::RANDOM_TRACE_ID));
    }

    #[test]
    fn all_zeroes_are_rejected() {
        let error = TraceId::from_bytes([0; 16]).unwrap_err();
        assert_eq!(
            error.kind(),
            &ErrorKind::AllZeroes {
                field: Field::TraceId
            }
        );
        let error = "0000000000000000".parse::<ParentId>().unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid parent-id at byte 0: `parent-id` must not be all zeroes"
        );
    }

    #[test]
    fn wrong_length_is_rejected() {
        let error = "abc".parse::<ParentId>().unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid parent-id at byte 3: expected exactly 16 bytes, found 3"
        );
        let error = "".parse::<TraceFlags>().unwrap_err();
        assert_eq!(error.to_string(), "invalid trace-flags: the value is empty");
    }

    #[test]
    fn uppercase_and_non_ascii_are_rejected() {
        let error = "00F067aa0ba902b7".parse::<ParentId>().unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid parent-id at byte 2: `parent-id` has 'F', expected a lowercase hex digit"
        );
        // A multi-byte character must not split: the error names the whole character.
        let error = "00é067aa0ba902b".parse::<ParentId>().unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid parent-id at byte 2: `parent-id` has 'é', expected a lowercase hex digit"
        );
    }

    #[test]
    fn flags() {
        let flags = TraceFlags::NONE.with_sampled(true);
        assert_eq!(flags, TraceFlags::SAMPLED);
        assert_eq!(flags.with_sampled(false), TraceFlags::NONE);
        assert_eq!(
            (TraceFlags::SAMPLED | TraceFlags::RANDOM_TRACE_ID).bits(),
            0x03
        );
    }

    #[cfg(feature = "rand")]
    #[test]
    fn random_ids_differ() {
        assert_ne!(TraceId::random(), TraceId::random());
        assert_ne!(ParentId::random(), ParentId::random());
    }
}
