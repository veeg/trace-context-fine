//! The `tracestate` header.

use std::fmt;
use std::str::FromStr;

use crate::error::{Error, ErrorKind, Expected, Fault, Field, Subject};

/// The value of a `tracestate` header: an ordered list of key-value pairs, one for each tracing system.
///
/// Each pair is a list-member. The header separates the list-members with `,`, and each list-member has the form
/// `key=value`:
///
/// ```text
/// congo=t61rcWkgMzE,rojo=00f067aa0ba902b7
/// ```
///
/// The first list-member is the most recent. [`TraceState::insert`] puts a list-member first.
///
/// Rules from the specification:
///
/// - A header has at most 32 list-members. Each key occurs at most once.
/// - A key is a simple key, such as `rojo`, or a multi-tenant key, such as `fw529a3039@dt`.
/// - A simple key starts with a lowercase letter and has at most 256 characters: lowercase letters, digits,
///   `_`, `-`, `*` and `/`.
/// - In a multi-tenant key, the `tenant-id` starts with a lowercase letter or a digit and has at most 241
///   characters. The `system-id` starts with a lowercase letter and has at most 14 characters. Both use the
///   characters of a simple key.
/// - A value has 1 to 256 printable ASCII characters, except `,` and `=`. It does not end with a space.
///
/// The parser accepts empty list-members and spaces or tabs around list-members, as the specification requires.
///
/// See <https://www.w3.org/TR/trace-context/#tracestate-header>.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TraceState {
    members: Vec<(String, String)>,
}

impl TraceState {
    /// The maximum number of list-members.
    pub const MAX_MEMBERS: usize = 32;
    /// The maximum length of a simple key, in bytes.
    pub const MAX_KEY_LEN: usize = 256;
    /// The maximum length of a `tenant-id`, in bytes.
    pub const MAX_TENANT_ID_LEN: usize = 241;
    /// The maximum length of a `system-id`, in bytes.
    pub const MAX_SYSTEM_ID_LEN: usize = 14;
    /// The maximum length of a value, in bytes.
    pub const MAX_VALUE_LEN: usize = 256;

    /// Makes an empty `tracestate`.
    pub const fn new() -> Self {
        TraceState {
            members: Vec::new(),
        }
    }

    /// Parses the values of all `tracestate` header fields of a request, in their order.
    ///
    /// A request can have more than one `tracestate` header field. The specification combines them into one list,
    /// as if the values were joined with `,`. An error refers to the joined value.
    ///
    /// # Errors
    ///
    /// Returns an error if the joined value is not a valid `tracestate`. The specification requires that you then
    /// discard the `tracestate`, but keep the `traceparent`.
    pub fn from_header_values<'a, I>(values: I) -> Result<Self, Error>
    where
        I: IntoIterator<Item = &'a str>,
    {
        let joined = values.into_iter().collect::<Vec<_>>().join(",");
        joined.parse()
    }

    /// The value for `key`, if a list-member has that key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.members
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Puts the list-member `key=value` first, and removes an earlier list-member with the same key.
    ///
    /// Call this when your system adds or changes its entry before it calls another service. If the list then has
    /// more than [`MAX_MEMBERS`](TraceState::MAX_MEMBERS) list-members, the last list-members are removed.
    ///
    /// # Errors
    ///
    /// Returns an error if `key` or `value` is not valid. The `tracestate` does not change.
    pub fn insert(&mut self, key: &str, value: &str) -> Result<(), Error> {
        check_key(key, 0).map_err(|fault| Error::new(Subject::TraceStateKey, key, fault))?;
        check_value(value, 0)
            .map_err(|fault| Error::new(Subject::TraceStateValue, value, fault))?;
        self.remove(key);
        self.members.insert(0, (key.to_owned(), value.to_owned()));
        self.members.truncate(Self::MAX_MEMBERS);
        Ok(())
    }

    /// Removes the list-member with `key`, and returns its value.
    pub fn remove(&mut self, key: &str) -> Option<String> {
        let index = self.members.iter().position(|(k, _)| k == key)?;
        Some(self.members.remove(index).1)
    }

    /// The list-members as `(key, value)`, first to last.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, &str)> {
        self.members.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// The number of list-members.
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Returns `true` if the `tracestate` has no list-members.
    ///
    /// The specification recommends that you do not send an empty `tracestate` header.
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }
}

/// Writes the header value: the list-members as `key=value`, separated by `,`.
impl fmt::Display for TraceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, (key, value)) in self.members.iter().enumerate() {
            if index > 0 {
                f.write_str(",")?;
            }
            write!(f, "{key}={value}")?;
        }
        Ok(())
    }
}

/// Parses one `tracestate` header value. For more than one header field, use
/// [`TraceState::from_header_values`].
impl FromStr for TraceState {
    type Err = Error;

    fn from_str(input: &str) -> Result<Self, Error> {
        parse(input).map_err(|fault| Error::new(Subject::TraceState, input, fault))
    }
}

/// Optional white space around list-members.
const OWS: [char; 2] = [' ', '\t'];

fn parse(input: &str) -> Result<TraceState, Fault> {
    let mut members: Vec<(String, String)> = Vec::new();
    let mut start = 0;
    for piece in input.split(',') {
        let member_start = start + (piece.len() - piece.trim_start_matches(OWS).len());
        start += piece.len() + 1;
        let member = piece.trim_matches(OWS);
        if member.is_empty() {
            continue;
        }

        let (key, value) = match member.split_once('=') {
            Some((key, value)) => (key, Some(value)),
            None => (member, None),
        };
        // The key first: for `foo bar`, the space in the key explains more than the missing `=`.
        check_key(key, member_start)?;
        let Some(value) = value else {
            return Err(Fault::at(
                member_start + member.len(),
                ErrorKind::MissingEquals,
            ));
        };
        check_value(value, member_start + key.len() + 1)?;

        if members.iter().any(|(k, _)| k == key) {
            return Err(Fault::at(
                member_start,
                ErrorKind::DuplicateKey { key: key.into() },
            ));
        }
        if members.len() == TraceState::MAX_MEMBERS {
            return Err(Fault::at(
                member_start,
                ErrorKind::TooManyMembers {
                    max: TraceState::MAX_MEMBERS,
                },
            ));
        }
        members.push((key.to_owned(), value.to_owned()));
    }
    Ok(TraceState { members })
}

fn is_key_char(c: char) -> bool {
    matches!(c, 'a'..='z' | '0'..='9' | '_' | '-' | '*' | '/')
}

/// Checks a key. `base` is the offset of the key in the input, for the faults.
fn check_key(key: &str, base: usize) -> Result<(), Fault> {
    match key.split_once('@') {
        None => check_key_part(
            key,
            base,
            Field::Key,
            Expected::LowercaseLetter,
            TraceState::MAX_KEY_LEN,
        ),
        Some((tenant, system)) => {
            check_key_part(
                tenant,
                base,
                Field::TenantId,
                Expected::LowercaseLetterOrDigit,
                TraceState::MAX_TENANT_ID_LEN,
            )?;
            check_key_part(
                system,
                base + tenant.len() + 1,
                Field::SystemId,
                Expected::LowercaseLetter,
                TraceState::MAX_SYSTEM_ID_LEN,
            )
        }
    }
}

fn check_key_part(
    part: &str,
    base: usize,
    field: Field,
    first: Expected,
    max: usize,
) -> Result<(), Fault> {
    let mut chars = part.char_indices();
    let Some((_, c)) = chars.next() else {
        return Err(Fault::at(base, ErrorKind::EmptyField { field }));
    };
    let first_ok = match first {
        Expected::LowercaseLetterOrDigit => c.is_ascii_lowercase() || c.is_ascii_digit(),
        _ => c.is_ascii_lowercase(),
    };
    if !first_ok {
        return Err(character(base, field, c, first));
    }
    if let Some((offset, c)) = chars.find(|(_, c)| !is_key_char(*c)) {
        return Err(character(base + offset, field, c, Expected::KeyCharacter));
    }
    if part.len() > max {
        return Err(Fault::at(
            base,
            ErrorKind::FieldTooLong {
                field,
                max,
                found: part.len(),
            },
        ));
    }
    Ok(())
}

/// Checks a value. `base` is the offset of the value in the input, for the faults.
fn check_value(value: &str, base: usize) -> Result<(), Fault> {
    if value.is_empty() {
        return Err(Fault::at(
            base,
            ErrorKind::EmptyField {
                field: Field::Value,
            },
        ));
    }
    let allowed = |c: char| matches!(c, ' '..='~') && c != ',' && c != '=';
    if let Some((offset, c)) = value.char_indices().find(|(_, c)| !allowed(*c)) {
        return Err(character(
            base + offset,
            Field::Value,
            c,
            Expected::ValueCharacter,
        ));
    }
    if value.ends_with(' ') {
        return Err(Fault::at(base + value.len() - 1, ErrorKind::TrailingSpace));
    }
    if value.len() > TraceState::MAX_VALUE_LEN {
        return Err(Fault::at(
            base,
            ErrorKind::FieldTooLong {
                field: Field::Value,
                max: TraceState::MAX_VALUE_LEN,
                found: value.len(),
            },
        ));
    }
    Ok(())
}

fn character(offset: usize, field: Field, found: char, expected: Expected) -> Fault {
    Fault::at(
        offset,
        ErrorKind::Character {
            field,
            found,
            expected,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fault(input: &str) -> (Option<usize>, ErrorKind) {
        let error = input.parse::<TraceState>().unwrap_err();
        (error.offset(), error.kind().clone())
    }

    #[test]
    fn parses_and_displays() {
        let state: TraceState = "rojo=00f067aa0ba902b7,congo=t61rcWkgMzE".parse().unwrap();
        assert_eq!(state.len(), 2);
        assert_eq!(state.get("rojo"), Some("00f067aa0ba902b7"));
        assert_eq!(state.get("congo"), Some("t61rcWkgMzE"));
        assert_eq!(state.get("missing"), None);
        assert_eq!(
            state.iter().collect::<Vec<_>>(),
            [("rojo", "00f067aa0ba902b7"), ("congo", "t61rcWkgMzE")]
        );
        assert_eq!(state.to_string(), "rojo=00f067aa0ba902b7,congo=t61rcWkgMzE");
    }

    #[test]
    fn accepts_empty_members_and_white_space() {
        let state: TraceState = " \t, rojo=1 ,,\tcongo=2\t, ".parse().unwrap();
        assert_eq!(state.to_string(), "rojo=1,congo=2");
        let state: TraceState = "".parse().unwrap();
        assert!(state.is_empty());
        assert_eq!(state.to_string(), "");
    }

    #[test]
    fn accepts_multi_tenant_keys_and_special_characters() {
        let state: TraceState = "fw529a3039@dt=FG7z,0tenant@sys-tem_*/=a b!~\""
            .parse()
            .unwrap();
        assert_eq!(state.get("fw529a3039@dt"), Some("FG7z"));
        assert_eq!(state.get("0tenant@sys-tem_*/"), Some("a b!~\""));
    }

    #[test]
    fn value_can_start_with_a_space() {
        let state: TraceState = "k= v".parse().unwrap();
        assert_eq!(state.get("k"), Some(" v"));
    }

    #[test]
    fn joins_header_values() {
        let state = TraceState::from_header_values(["rojo=1", "", "congo=2,lime=3"]).unwrap();
        assert_eq!(state.to_string(), "rojo=1,congo=2,lime=3");

        let error = TraceState::from_header_values(["rojo=1", "rojo=2"]).unwrap_err();
        assert_eq!(error.input(), "rojo=1,rojo=2");
        assert_eq!(error.offset(), Some(7));
    }

    #[test]
    fn rejects_bad_keys() {
        assert_eq!(
            fault("Rojo=1"),
            (
                Some(0),
                ErrorKind::Character {
                    field: Field::Key,
                    found: 'R',
                    expected: Expected::LowercaseLetter
                }
            )
        );
        assert_eq!(
            fault("a=1, ro.jo=1"),
            (
                Some(7),
                ErrorKind::Character {
                    field: Field::Key,
                    found: '.',
                    expected: Expected::KeyCharacter
                }
            )
        );
        assert_eq!(
            fault("=1"),
            (Some(0), ErrorKind::EmptyField { field: Field::Key })
        );
        assert_eq!(
            fault("@dt=1"),
            (
                Some(0),
                ErrorKind::EmptyField {
                    field: Field::TenantId
                }
            )
        );
        assert_eq!(
            fault("t@=1"),
            (
                Some(2),
                ErrorKind::EmptyField {
                    field: Field::SystemId
                }
            )
        );
        assert_eq!(
            fault("t@9=1"),
            (
                Some(2),
                ErrorKind::Character {
                    field: Field::SystemId,
                    found: '9',
                    expected: Expected::LowercaseLetter
                }
            )
        );
        assert_eq!(
            fault("t@d@t=1"),
            (
                Some(3),
                ErrorKind::Character {
                    field: Field::SystemId,
                    found: '@',
                    expected: Expected::KeyCharacter
                }
            )
        );
        assert_eq!(
            fault("_t@dt=1"),
            (
                Some(0),
                ErrorKind::Character {
                    field: Field::TenantId,
                    found: '_',
                    expected: Expected::LowercaseLetterOrDigit
                }
            )
        );
        assert_eq!(
            fault("kéy=1"),
            (
                Some(1),
                ErrorKind::Character {
                    field: Field::Key,
                    found: 'é',
                    expected: Expected::KeyCharacter
                }
            )
        );
    }

    #[test]
    fn key_length_limits() {
        let max = format!("k{}", "a".repeat(255));
        assert!(format!("{max}=1").parse::<TraceState>().is_ok());
        assert_eq!(
            fault(&format!("{max}a=1")),
            (
                Some(0),
                ErrorKind::FieldTooLong {
                    field: Field::Key,
                    max: 256,
                    found: 257
                }
            )
        );

        let tenant = "t".repeat(241);
        assert!(format!("{tenant}@sys=1").parse::<TraceState>().is_ok());
        assert_eq!(
            fault(&format!("{tenant}t@sys=1")),
            (
                Some(0),
                ErrorKind::FieldTooLong {
                    field: Field::TenantId,
                    max: 241,
                    found: 242
                }
            )
        );
        assert!("t@abcdefghijklmn=1".parse::<TraceState>().is_ok());
        assert_eq!(
            fault("t@abcdefghijklmno=1"),
            (
                Some(2),
                ErrorKind::FieldTooLong {
                    field: Field::SystemId,
                    max: 14,
                    found: 15
                }
            )
        );
    }

    #[test]
    fn rejects_bad_values() {
        assert_eq!(fault("k"), (Some(1), ErrorKind::MissingEquals));
        assert_eq!(fault("a=1, k ,b=2"), (Some(6), ErrorKind::MissingEquals));
        assert_eq!(
            fault("k="),
            (
                Some(2),
                ErrorKind::EmptyField {
                    field: Field::Value
                }
            )
        );
        assert_eq!(
            fault("k=a=b"),
            (
                Some(3),
                ErrorKind::Character {
                    field: Field::Value,
                    found: '=',
                    expected: Expected::ValueCharacter
                }
            )
        );
        assert_eq!(
            fault("k=a\tb"),
            (
                Some(3),
                ErrorKind::Character {
                    field: Field::Value,
                    found: '\t',
                    expected: Expected::ValueCharacter
                }
            )
        );
        assert_eq!(
            fault("k=\u{7f}"),
            (
                Some(2),
                ErrorKind::Character {
                    field: Field::Value,
                    found: '\u{7f}',
                    expected: Expected::ValueCharacter
                }
            )
        );
        let max = "v".repeat(256);
        assert!(format!("k={max}").parse::<TraceState>().is_ok());
        assert_eq!(
            fault(&format!("k={max}v")),
            (
                Some(2),
                ErrorKind::FieldTooLong {
                    field: Field::Value,
                    max: 256,
                    found: 257
                }
            )
        );
    }

    #[test]
    fn rejects_duplicate_keys() {
        assert_eq!(
            fault("a=1,b=2,a=3"),
            (Some(8), ErrorKind::DuplicateKey { key: "a".into() })
        );
    }

    #[test]
    fn member_limit() {
        let members = |n: usize| {
            (0..n)
                .map(|i| format!("k{i}=v"))
                .collect::<Vec<_>>()
                .join(",")
        };
        let state: TraceState = members(32).parse().unwrap();
        assert_eq!(state.len(), 32);
        // Empty list-members do not count.
        let state: TraceState = format!("{},,,", members(32)).parse().unwrap();
        assert_eq!(state.len(), 32);

        let input = members(33);
        let offset = input.rfind(",k32").unwrap() + 1;
        assert_eq!(
            fault(&input),
            (Some(offset), ErrorKind::TooManyMembers { max: 32 })
        );
    }

    #[test]
    fn insert_moves_member_first() {
        let mut state: TraceState = "rojo=1,congo=2".parse().unwrap();
        state.insert("congo", "3").unwrap();
        assert_eq!(state.to_string(), "congo=3,rojo=1");
        state.insert("lime", "4").unwrap();
        assert_eq!(state.to_string(), "lime=4,congo=3,rojo=1");
        assert_eq!(state.remove("congo").as_deref(), Some("3"));
        assert_eq!(state.remove("congo"), None);
        assert_eq!(state.to_string(), "lime=4,rojo=1");
    }

    #[test]
    fn insert_drops_last_member_at_limit() {
        let mut state = TraceState::new();
        for i in 0..32 {
            state.insert(&format!("k{i}"), "v").unwrap();
        }
        state.insert("new", "v").unwrap();
        assert_eq!(state.len(), 32);
        assert_eq!(state.iter().next(), Some(("new", "v")));
        assert_eq!(state.get("k0"), None, "the oldest list-member is dropped");
    }

    #[test]
    fn insert_rejects_invalid_input_without_change() {
        let mut state: TraceState = "rojo=1".parse().unwrap();

        let error = state.insert("Rojo", "1").unwrap_err();
        assert_eq!(error.subject(), Subject::TraceStateKey);
        assert_eq!(
            error.to_string(),
            "invalid tracestate key at byte 0: `key` has 'R', expected a lowercase letter"
        );

        let error = state.insert("rojo", "a,b").unwrap_err();
        assert_eq!(error.subject(), Subject::TraceStateValue);
        assert_eq!(error.offset(), Some(1));

        let error = state.insert("rojo", "ab ").unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid tracestate value at byte 2: `value` ends with a space"
        );

        assert_eq!(state.to_string(), "rojo=1");
    }
}
