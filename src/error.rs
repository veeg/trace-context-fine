//! The error type for all parsing and validation in this crate.

use std::fmt;

/// The error returned when a header value, an identifier, or a `tracestate` entry is invalid.
///
/// The error keeps a copy of the rejected input and the byte offset of the problem, if the problem has a
/// position. The [`Display`](fmt::Display) output has two forms:
///
/// - `{}` writes one line. Use it for logs. Characters from the input are escaped, so that a hostile header
///   cannot add lines or control characters to the log.
/// - `{:#}` adds an excerpt of the input below the line, with a caret under the problem.
///
/// ```rust
/// use trace_context_fine::TraceParent;
///
/// let error = "00-4bf92f3577b34da6a3ce929d0e0e47g6-00f067aa0ba902b7-01"
///     .parse::<TraceParent>()
///     .unwrap_err();
///
/// assert_eq!(
///     error.to_string(),
///     "invalid traceparent at byte 33: `trace-id` has 'g', expected a lowercase hex digit",
/// );
/// assert_eq!(
///     format!("{error:#}"),
///     concat!(
///         "invalid traceparent at byte 33: `trace-id` has 'g', expected a lowercase hex digit\n",
///         "  ...4da6a3ce929d0e0e47g6-00f067aa0ba902b7-01\n",
///         "                       ^",
///     ),
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    subject: Subject,
    kind: ErrorKind,
    input: Box<str>,
    offset: Option<usize>,
}

impl Error {
    pub(crate) fn new(subject: Subject, input: &str, fault: Fault) -> Self {
        Error {
            subject,
            kind: fault.kind,
            input: input.into(),
            offset: fault.offset,
        }
    }

    /// What the rejected input was meant to be.
    pub fn subject(&self) -> Subject {
        self.subject
    }

    /// What is wrong with the input.
    pub fn kind(&self) -> &ErrorKind {
        &self.kind
    }

    /// The rejected input, unchanged.
    pub fn input(&self) -> &str {
        &self.input
    }

    /// The byte offset of the problem in [`input`](Error::input), if the problem has a position.
    ///
    /// The offset is always on a character boundary of the input.
    pub fn offset(&self) -> Option<usize> {
        self.offset
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid {}", self.subject)?;
        if let Some(offset) = self.offset {
            write!(f, " at byte {offset}")?;
        }
        write!(f, ": {}", self.kind)?;
        if f.alternate() && !self.input.is_empty() {
            Excerpt::new(&self.input, self.offset).write(f)?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

/// What the rejected input was meant to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Subject {
    /// A `traceparent` header value.
    TraceParent,
    /// A `tracestate` header value.
    TraceState,
    /// A `tracestate` key, given to [`TraceState::insert`](crate::TraceState::insert).
    TraceStateKey,
    /// A `tracestate` value, given to [`TraceState::insert`](crate::TraceState::insert).
    TraceStateValue,
    /// A [`TraceId`](crate::TraceId).
    TraceId,
    /// A [`ParentId`](crate::ParentId).
    ParentId,
    /// A [`TraceFlags`](crate::TraceFlags) value.
    TraceFlags,
}

impl fmt::Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Subject::TraceParent => "traceparent",
            Subject::TraceState => "tracestate",
            Subject::TraceStateKey => "tracestate key",
            Subject::TraceStateValue => "tracestate value",
            Subject::TraceId => "trace-id",
            Subject::ParentId => "parent-id",
            Subject::TraceFlags => "trace-flags",
        })
    }
}

/// A field of a `traceparent` header or of a `tracestate` list-member.
///
/// The names follow the grammar in the W3C Trace Context specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Field {
    /// The `version` field of `traceparent`.
    Version,
    /// The `trace-id` field of `traceparent`.
    TraceId,
    /// The `parent-id` field of `traceparent`.
    ParentId,
    /// The `trace-flags` field of `traceparent`.
    TraceFlags,
    /// The key of a `tracestate` list-member.
    Key,
    /// The `tenant-id` part of a multi-tenant `tracestate` key (`tenant-id@system-id`).
    TenantId,
    /// The `system-id` part of a multi-tenant `tracestate` key (`tenant-id@system-id`).
    SystemId,
    /// The value of a `tracestate` list-member.
    Value,
}

impl fmt::Display for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Field::Version => "`version`",
            Field::TraceId => "`trace-id`",
            Field::ParentId => "`parent-id`",
            Field::TraceFlags => "`trace-flags`",
            Field::Key => "`key`",
            Field::TenantId => "`tenant-id`",
            Field::SystemId => "`system-id`",
            Field::Value => "`value`",
        })
    }
}

/// The characters that are allowed at the position of an [`ErrorKind::Character`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Expected {
    /// `0`-`9` or `a`-`f`. The specification does not allow uppercase hex digits.
    LowercaseHex,
    /// `a`-`z`.
    LowercaseLetter,
    /// `a`-`z` or `0`-`9`.
    LowercaseLetterOrDigit,
    /// `a`-`z`, `0`-`9`, `_`, `-`, `*` or `/`.
    KeyCharacter,
    /// A printable ASCII character (`0x20`-`0x7e`), except `,` and `=`.
    ValueCharacter,
}

impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Expected::LowercaseHex => "a lowercase hex digit",
            Expected::LowercaseLetter => "a lowercase letter",
            Expected::LowercaseLetterOrDigit => "a lowercase letter or a digit",
            Expected::KeyCharacter => "a lowercase letter, a digit, '_', '-', '*' or '/'",
            Expected::ValueCharacter => "a printable ASCII character other than ',' and '='",
        })
    }
}

/// The length that an input must have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Length {
    /// Exactly this number of bytes.
    Exactly(usize),
    /// This number of bytes or more.
    AtLeast(usize),
}

impl fmt::Display for Length {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Length::Exactly(n) => write!(f, "exactly {n} bytes"),
            Length::AtLeast(n) => write!(f, "at least {n} bytes"),
        }
    }
}

/// What is wrong with the input of an [`Error`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The input is empty.
    Empty,
    /// The input has the wrong length.
    Length {
        /// The length that the input must have.
        expected: Length,
        /// The length of the input, in bytes.
        found: usize,
    },
    /// A field contains a character that is not allowed at that position.
    Character {
        /// The field that contains the character.
        field: Field,
        /// The character.
        found: char,
        /// The characters that are allowed at that position.
        expected: Expected,
    },
    /// A `-` separator of `traceparent` is missing.
    Separator {
        /// The field before the separator.
        after: Field,
        /// The character at the position of the separator.
        found: char,
    },
    /// The `traceparent` version is `ff`. The specification forbids this version.
    ForbiddenVersion,
    /// The `trace-id` or the `parent-id` is all zeroes. The specification forbids this value.
    AllZeroes {
        /// The field that is all zeroes.
        field: Field,
    },
    /// A `tracestate` key, `tenant-id`, `system-id` or value is empty.
    EmptyField {
        /// The empty field.
        field: Field,
    },
    /// A `tracestate` key, `tenant-id`, `system-id` or value is too long.
    FieldTooLong {
        /// The field that is too long.
        field: Field,
        /// The maximum length of the field, in bytes.
        max: usize,
        /// The length of the field, in bytes.
        found: usize,
    },
    /// A `tracestate` value ends with a space.
    TrailingSpace,
    /// A `tracestate` list-member has no `=` between the key and the value.
    MissingEquals,
    /// A `tracestate` key occurs in more than one list-member.
    DuplicateKey {
        /// The key.
        key: Box<str>,
    },
    /// A `tracestate` header has more list-members than the specification allows.
    TooManyMembers {
        /// The maximum number of list-members.
        max: usize,
    },
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::Empty => f.write_str("the value is empty"),
            ErrorKind::Length { expected, found } => {
                write!(f, "expected {expected}, found {found}")
            }
            ErrorKind::Character {
                field,
                found,
                expected,
            } => write!(f, "{field} has {found:?}, expected {expected}"),
            ErrorKind::Separator { after, found } => {
                write!(f, "expected '-' after {after}, found {found:?}")
            }
            ErrorKind::ForbiddenVersion => f.write_str("version `ff` is forbidden"),
            ErrorKind::AllZeroes { field } => write!(f, "{field} must not be all zeroes"),
            ErrorKind::EmptyField { field } => write!(f, "{field} is empty"),
            ErrorKind::FieldTooLong { field, max, found } => {
                write!(f, "{field} is {found} bytes long, the maximum is {max}")
            }
            ErrorKind::TrailingSpace => write!(f, "{} ends with a space", Field::Value),
            ErrorKind::MissingEquals => f.write_str("list-member has no '=' after the key"),
            ErrorKind::DuplicateKey { key } => {
                write!(f, "key {key:?} occurs in more than one list-member")
            }
            ErrorKind::TooManyMembers { max } => {
                write!(f, "more than {max} list-members")
            }
        }
    }
}

/// An error without its subject and input. The parsers return it; the public functions add the rest.
#[derive(Debug)]
pub(crate) struct Fault {
    pub(crate) kind: ErrorKind,
    pub(crate) offset: Option<usize>,
}

impl Fault {
    pub(crate) fn at(offset: usize, kind: ErrorKind) -> Self {
        Fault {
            kind,
            offset: Some(offset),
        }
    }

    pub(crate) fn whole(kind: ErrorKind) -> Self {
        Fault { kind, offset: None }
    }

    /// A [`ErrorKind::Character`] for the character at `offset`.
    ///
    /// `offset` must be on a character boundary of `input`.
    pub(crate) fn character(input: &str, offset: usize, field: Field, expected: Expected) -> Self {
        Fault::at(
            offset,
            ErrorKind::Character {
                field,
                found: char_at(input, offset),
                expected,
            },
        )
    }
}

/// The character that starts at byte `offset` of `input`.
pub(crate) fn char_at(input: &str, offset: usize) -> char {
    input[offset..]
        .chars()
        .next()
        .expect("offset is a character boundary before the end of the input")
}

/// The excerpt of the input that `{:#}` writes below the error line.
///
/// The excerpt escapes each character that is not printable ASCII, so that it fits on one line. It keeps at most
/// [`Excerpt::WIDTH`] columns of the input. If it must cut the input, it keeps the columns around the problem and
/// marks each cut with `...`.
struct Excerpt<'a> {
    input: &'a str,
    offset: Option<usize>,
}

impl<'a> Excerpt<'a> {
    /// The maximum number of input columns in the excerpt.
    const WIDTH: usize = 40;
    /// The number of input columns before the caret, if the excerpt must cut the input.
    const BEFORE: usize = 16;
    const CUT: &'static str = "...";
    const INDENT: &'static str = "  ";

    fn new(input: &'a str, offset: Option<usize>) -> Self {
        Excerpt { input, offset }
    }

    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Each piece is the escaped form of one input character, with the byte offset of the character.
        let pieces: Vec<(usize, String)> = self
            .input
            .char_indices()
            .map(|(offset, c)| (offset, escape(c)))
            .collect();
        // The caret can point at the end of the input, for example for a missing '='.
        let target = match self.offset {
            Some(offset) => pieces
                .iter()
                .position(|(o, _)| *o >= offset)
                .unwrap_or(pieces.len()),
            None => 0,
        };

        let columns_before =
            |from: usize| -> usize { pieces[from..target].iter().map(|(_, p)| p.len()).sum() };
        let mut start = 0;
        let total: usize = pieces.iter().map(|(_, p)| p.len()).sum();
        if total > Self::WIDTH {
            while start < target && columns_before(start) > Self::BEFORE {
                start += 1;
            }
            // Near the end of the input, fill the excerpt with more columns before the caret.
            let mut rest: usize = pieces[start..].iter().map(|(_, p)| p.len()).sum();
            while start > 0 && rest + pieces[start - 1].1.len() <= Self::WIDTH {
                start -= 1;
                rest += pieces[start].1.len();
            }
        }
        let mut end = start;
        let mut width = 0;
        while end < pieces.len() && width + pieces[end].1.len() <= Self::WIDTH {
            width += pieces[end].1.len();
            end += 1;
        }

        let prefix = if start > 0 { Self::CUT } else { "" };
        let suffix = if end < pieces.len() { Self::CUT } else { "" };
        write!(f, "\n{}{prefix}", Self::INDENT)?;
        for (_, piece) in &pieces[start..end] {
            f.write_str(piece)?;
        }
        f.write_str(suffix)?;

        if self.offset.is_some() {
            let column = prefix.len() + columns_before(start);
            write!(f, "\n{}{:column$}^", Self::INDENT, "")?;
        }
        Ok(())
    }
}

/// Printable ASCII stays as it is. All other characters use the Rust escape syntax, such as `\n` or `\u{e9}`.
fn escape(c: char) -> String {
    if c == ' ' || c.is_ascii_graphic() {
        c.to_string()
    } else {
        c.escape_default().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(input: &str, offset: Option<usize>) -> String {
        struct Show<'a>(&'a str, Option<usize>);
        impl fmt::Display for Show<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                Excerpt::new(self.0, self.1).write(f)
            }
        }
        Show(input, offset).to_string()
    }

    #[test]
    fn short_input_is_shown_whole() {
        assert_eq!(render("abc", Some(1)), "\n  abc\n   ^");
        assert_eq!(render("abc", None), "\n  abc");
    }

    #[test]
    fn caret_can_point_past_the_end() {
        assert_eq!(render("abc", Some(3)), "\n  abc\n     ^");
    }

    #[test]
    fn control_and_non_ascii_characters_are_escaped() {
        assert_eq!(render("a\nb", Some(2)), "\n  a\\nb\n     ^");
        assert_eq!(render("é-x", Some(2)), "\n  \\u{e9}-x\n        ^");
        assert_eq!(render("\u{1b}[31m", Some(0)), "\n  \\u{1b}[31m\n  ^");
    }

    #[test]
    fn long_input_is_cut_around_the_offset() {
        let input = "0123456789".repeat(10);
        assert_eq!(
            render(&input, Some(50)),
            "\n  ...4567890123456789012345678901234567890123...\n                     ^"
        );
        assert_eq!(
            render(&input, Some(2)),
            "\n  0123456789012345678901234567890123456789...\n    ^"
        );
        assert_eq!(
            render(&input, Some(99)),
            format!(
                "\n  ...{}\n  {}^",
                "0123456789".repeat(4),
                " ".repeat(Excerpt::CUT.len() + 39)
            )
        );
    }
}
