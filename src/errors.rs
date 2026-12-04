//! Error codes: every failure forge reports carries one, printed as `error[E_CODE]: message`, so an AI
//! (or a script) can tell a bad parameter from a resource limit or broken geometry without parsing prose.

use std::fmt;

/// What kind of failure. `as_str` is the stable, printed form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// The script does not parse
    Syntax,
    /// The script itself failed at run time (nil index, arithmetic on a string, ...)
    Script,
    /// A constructor got a wrong, unknown, missing or out-of-range parameter
    Param,
    /// An IR file does not match its schema (the message names the JSON path)
    Schema,
    /// The scene would need more triangles, segments, copies or frames than the limits allow
    Budget,
    /// The geometry asked for is invalid (an outline that crosses itself, has no area, ...)
    Geometry,
    /// The built asset breaks a hard requirement (a declared relation, the triangle budget): not exported
    Constraint,
    /// The script ran longer than allowed
    Timeout,
    /// The script used more memory than allowed
    Memory,
    /// A file could not be read or written
    Io,
    /// Anything else (command-line usage, renderer, ...)
    Other,
}

impl Code {
    pub const ALL: [Code; 11] = [
        Code::Syntax,
        Code::Script,
        Code::Param,
        Code::Schema,
        Code::Budget,
        Code::Geometry,
        Code::Constraint,
        Code::Timeout,
        Code::Memory,
        Code::Io,
        Code::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Code::Syntax => "E_SYNTAX",
            Code::Script => "E_SCRIPT",
            Code::Param => "E_PARAM",
            Code::Schema => "E_SCHEMA",
            Code::Budget => "E_BUDGET",
            Code::Geometry => "E_GEOMETRY",
            Code::Constraint => "E_CONSTRAINT",
            Code::Timeout => "E_TIMEOUT",
            Code::Memory => "E_MEMORY",
            Code::Io => "E_IO",
            Code::Other => "E_OTHER",
        }
    }

    pub fn parse(s: &str) -> Option<Code> {
        Code::ALL.into_iter().find(|c| c.as_str() == s)
    }
}

/// An error with a code. Wrapped in `anyhow::Error`; `code_of` finds it again.
#[derive(Debug)]
pub struct Coded {
    pub code: Code,
    pub msg: String,
}

impl fmt::Display for Coded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl std::error::Error for Coded {}

pub fn coded(code: Code, msg: impl Into<String>) -> anyhow::Error {
    anyhow::Error::new(Coded { code, msg: msg.into() })
}

/// The code of an error, looking through any context added on top of it.
pub fn code_of(e: &anyhow::Error) -> Option<Code> {
    e.chain().find_map(|c| c.downcast_ref::<Coded>().map(|x| x.code))
}

/// Give an error without a code this one; an error that already has a code keeps it.
pub fn or_code(e: anyhow::Error, code: Code) -> anyhow::Error {
    if code_of(&e).is_some() { e } else { coded(code, format!("{e:#}")) }
}

/// Scripts mark their errors with a `[E_CODE] ` tag inside the message (the prelude's `fail`).
/// Returns the first tag's code and the message without it.
pub fn take_tag(msg: &str) -> (Option<Code>, String) {
    let mut from = 0;
    while let Some(i) = msg[from..].find("[E_") {
        let start = from + i;
        if let Some(j) = msg[start..].find(']') {
            let end = start + j;
            if let Some(code) = Code::parse(&msg[start + 1..end]) {
                let rest = msg[end + 1..].strip_prefix(' ').unwrap_or(&msg[end + 1..]);
                return (Some(code), format!("{}{}", &msg[..start], rest));
            }
        }
        from = start + 3;
    }
    (None, msg.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_found_and_removed() {
        let (c, m) = take_tag("t.luau:1: box: [E_PARAM] unknown parameter 'sz'");
        assert_eq!(c, Some(Code::Param));
        assert_eq!(m, "t.luau:1: box: unknown parameter 'sz'");
        let (c, m) = take_tag("no tag [E_NOPE] here");
        assert_eq!(c, None);
        assert_eq!(m, "no tag [E_NOPE] here");
        let e = anyhow::Error::from(coded(Code::Budget, "too many")).context("while building");
        assert_eq!(code_of(&e), Some(Code::Budget));
        assert_eq!(code_of(&or_code(anyhow::anyhow!("plain"), Code::Io)), Some(Code::Io));
        assert_eq!(code_of(&or_code(coded(Code::Param, "x"), Code::Io)), Some(Code::Param));
    }
}
