// SPDX-License-Identifier: MIT AND Apache-2.0

//! The macros here assert that a type implements a trait, or that it does not.
//!
//! The check happens when the test runs, not when it compiles, so a missing or accidental impl
//! fails a test and the build still passes. It uses dtolnay's autoref specialization, see
//! <https://github.com/dtolnay/case-studies/blob/master/autoref-specialization/README.md>.
//!
//! The trait is written as a path. `Debug` and `Hash` are in the prelude only as derive macros,
//! so write the path of the trait, `core::fmt::Debug`.
//!
//! A bound with `for<'a>`, such as `for<'de> Deserialize<'de>`, is not a path. Define a local
//! trait that has the bound and assert the local trait.
//!
//! ```
//! # use test_tools::assert_implements;
//! trait FromStrRef: for<'a> From<&'a str> {}
//! impl<T: for<'a> From<&'a str>> FromStrRef for T {}
//! assert_implements!(String, FromStrRef);
//! ```
//!
//! This example checks groups of types.
//!
//! ```
//! use test_tools::{assert_does_not_implement, assert_implements, type_groups};
//!
//! #[derive(Clone, Copy, Debug)]
//! pub struct Height(u32);
//! #[derive(Clone, Debug)]
//! pub struct ParseError(String);
//!
//! type_groups! {
//!     $ api;
//!     group values = [Height];
//!     group errors = [ParseError];
//!     union all = values | errors;
//! }
//!
//! api!(all, assert_implements, Clone);
//! api!(all, assert_implements, core::fmt::Debug);
//! api!(all, assert_does_not_implement, Copy, except = [Height]);
//! assert_implements!(Height, Send);
//! assert_does_not_implement!(ParseError, Default);
//! ```

/// Returns whether `$type` implements `$trait`.
///
/// This only works on concrete types. For a type parameter `T` the answer comes from the bounds
/// on `T`, not from the type that `T` ends up being.
#[macro_export]
macro_rules! implements {
    ($type:ty, $trait:path) => {{
        struct Probe<T: ?Sized>(::core::marker::PhantomData<T>);
        trait Fallback {
            fn is_implemented(&self) -> bool { false }
        }
        impl<T: ?Sized> Fallback for Probe<T> {}
        trait Specialized {
            fn is_implemented(&self) -> bool { true }
        }
        impl<T: ?Sized + $trait> Specialized for &Probe<T> {}
        // With `&&`, method lookup finds `Specialized` first when `T` implements the trait.
        (&&Probe::<$type>(::core::marker::PhantomData)).is_implemented()
    }};
}

/// Asserts that `$type` implements `$trait`.
#[macro_export]
macro_rules! assert_implements {
    ($type:ty, $trait:path) => {
        $crate::assert_group!([$type], assert_implements, $trait)
    };
}

/// Asserts that `$type` does not implement `$trait`.
#[macro_export]
macro_rules! assert_does_not_implement {
    ($type:ty, $trait:path) => {
        $crate::assert_group!([$type], assert_does_not_implement, $trait)
    };
}

/// Asserts that every type in a list implements a trait, or that none does.
///
/// The types in `except = [..]` are expected to do the opposite. Each one must be in the list.
///
/// ```
/// # use test_tools::assert_group;
/// assert_group!([u8, u32], assert_implements, Copy);
/// assert_group!([u8, String], assert_implements, Copy, except = [String]);
/// ```
#[macro_export]
macro_rules! assert_group {
    // Checks every exception is in the group, then expects the opposite of `$want` for them.
    (@except [$($ty:ty),+ $(,)?], $want:expr, $trait:path, [$($ex:ty),+ $(,)?]) => {{
        // `stringify!` may add spaces inside a type, so compare without them.
        let same = |a: &str, b: &str| {
            a.chars().filter(|c| *c != ' ').eq(b.chars().filter(|c| *c != ' '))
        };
        let members = [$(stringify!($ty)),+];
        let exceptions = [$(stringify!($ex)),+];
        for ex in exceptions {
            assert!(members.iter().any(|m| same(m, ex)), "exception {} is not in the group", ex);
        }
        $($crate::assert_group!(
            @one $ty, $trait, $want != exceptions.iter().any(|ex| same(ex, stringify!($ty)))
        );)+
    }};
    (@one $ty:ty, $trait:path, $want:expr) => {{
        let want: bool = $want;
        let got = $crate::implements!($ty, $trait);
        assert!(
            got == want,
            "{} should {}implement {}",
            stringify!($ty),
            if want { "" } else { "not " },
            stringify!($trait)
        );
    }};
    // Each type implements the trait, and each exception does not.
    ($types:tt, assert_implements, $trait:path, except = $except:tt) => {
        $crate::assert_group!(@except $types, true, $trait, $except)
    };
    // No type implements the trait, and each exception does.
    ($types:tt, assert_does_not_implement, $trait:path, except = $except:tt) => {
        $crate::assert_group!(@except $types, false, $trait, $except)
    };
    // Each type implements the trait.
    ([$($ty:ty),+ $(,)?], assert_implements, $trait:path) => {
        $($crate::assert_group!(@one $ty, $trait, true);)+
    };
    // No type implements the trait.
    ([$($ty:ty),+ $(,)?], assert_does_not_implement, $trait:path) => {
        $($crate::assert_group!(@one $ty, $trait, false);)+
    };
}

/// Defines a macro named `$name`.
///
/// The new macro works like [`assert_group!`], but a group name can go where the list of types
/// goes. A `group` is a list of types. A `union` has the types of every group it names.
///
/// The first token must be a literal `$`. `type_groups!` writes another macro, and that macro
/// has `$` in its rules. `type_groups!` cannot write a `$` by itself, so the caller passes one.
///
/// ```
/// # use test_tools::type_groups;
/// type_groups! {
///     $ ints;
///     group signed = [i8, i32];
///     group unsigned = [u8, u32];
///     union all = signed | unsigned;
/// }
///
/// ints!(all, assert_implements, Copy);
/// ints!(signed, assert_implements, core::ops::Neg);
/// ints!(unsigned, assert_does_not_implement, core::ops::Neg);
/// ints!([u8, i8], assert_implements, Default);
/// ```
#[macro_export]
macro_rules! type_groups {
    (
        // A literal `$`, then the name of the macro to generate.
        $d:tt $name:ident;
        // Each group and its types.
        $(group $group:ident = [$($ty:ty),+ $(,)?];)+
        // Each union and its groups.
        $(union $union:ident = $($part:ident)|+;)*
    ) => {
        macro_rules! $name {
            // No names left, pass the types to `assert_group!`.
            (@collect [] [$d($d ty:tt)*] $d($d rest:tt)*) => {
                $crate::assert_group!([$d($d ty)*] $d($d rest)*)
            };
            // Take the next name.
            (@collect [$d next:ident $d($d names:ident)*] $d types:tt $d($d rest:tt)*) => {
                $name!(@resolve $d next [$d($d names)*] $d types $d($d rest)*)
            };
            // A group adds its types.
            $((@resolve $group [$d($d names:ident)*] [$d($d types:tt)*] $d($d rest:tt)*) => {
                $name!(@collect [$d($d names)*] [$d($d types)* $($ty,)+] $d($d rest)*)
            };)+
            // A union adds its groups to the names left.
            $((@resolve $union [$d($d names:ident)*] $d types:tt $d($d rest:tt)*) => {
                $name!(@collect [$($part)+ $d($d names)*] $d types $d($d rest)*)
            };)*
            // An explicit list of types.
            ([$d($d ty:tt)*], $d($d rest:tt)*) => {
                $crate::assert_group!([$d($d ty)*], $d($d rest)*)
            };
            // A group name, start resolving it.
            ($d group:ident, $d($d rest:tt)*) => {
                $name!(@collect [$d group] [] , $d($d rest)*)
            };
        }
    };
}
