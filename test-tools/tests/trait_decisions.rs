// SPDX-License-Identifier: MIT AND Apache-2.0

#![allow(dead_code)]

use core::fmt;

use test_tools::type_groups;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Unordered;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Error;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("error") }
}

impl std::error::Error for Error {}

struct Opaque;

type_groups! {
    $ api;
    traits = [
        Clone => (Clone),
        Copy: Clone => (Copy),
        Debug => (fmt::Debug),
        Display => (fmt::Display),
        Eq: PartialEq => (Eq),
        Error: Debug + Display => (std::error::Error),
        FromStrRef => (for<'a> From<&'a str>),
        Ord: Eq + PartialOrd => (Ord),
        PartialEq => (PartialEq),
        PartialOrd: PartialEq => (PartialOrd),
    ];
    group values = [Value, Unordered];
    group errors = [Error];
    group opaque = [Opaque];
    union all = values | errors | opaque;
}

#[test]
fn decisions() {
    api! { Copy;
        values: implements;
        errors: does_not_implement;
    }
    api! { PartialOrd;
        values: implements except = [Unordered];
        errors: does_not_implement;
    }
    api! { FromStrRef;
        all: does_not_implement;
    }
}

#[test]
fn forced_types_are_left_out() {
    // `Copy` forces `Clone` on the values.
    api! { Clone;
        errors: implements;
        opaque: does_not_implement;
    }
    // A type without `Display` cannot implement `Error`.
    api! { Error;
        errors: implements;
    }
}

#[test]
fn follows() {
    api! { Ord;
        values: follows PartialOrd;
    }
    api! { Display;
        all: follows Error;
    }
}

#[test]
#[should_panic(expected = "Error should implement Copy")]
fn wrong_answer_fails() {
    api! { Copy;
        values: implements;
        errors: implements;
    }
}

#[test]
#[should_panic(expected = "Clone is forced on every type of the entry, remove it: Value by Copy")]
fn forced_entry_fails() {
    api! { Clone;
        values: implements;
        errors: implements;
        opaque: does_not_implement;
    }
}

#[test]
#[should_panic(expected = "Error is neither decided nor forced for Copy")]
fn undecided_type_fails() {
    api! { Copy;
        values: implements;
    }
}

#[test]
#[should_panic(expected = "Value is decided twice for Copy")]
fn type_decided_twice_fails() {
    api! { Copy;
        values: implements;
        all: does_not_implement except = [Value, Unordered];
    }
}

#[test]
#[should_panic(expected = "exception Value is not in the group")]
fn exception_outside_group_fails() {
    api! { Copy;
        errors: does_not_implement except = [Value];
    }
}

#[test]
#[should_panic(expected = "Hash is not in the `traits` list")]
fn unlisted_trait_fails() {
    api! { Hash;
        all: does_not_implement;
    }
}
