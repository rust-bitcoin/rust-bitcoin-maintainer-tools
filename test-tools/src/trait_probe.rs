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
//!
//! The macro that [`type_groups!`](crate::type_groups) defines can also decide one trait for
//! every type of the groups. The answers that a supertrait forces are left out of the decision.

/// Returns whether `$type` implements `$trait`.
///
/// This only works on concrete types. For a type parameter `T` the answer comes from the bounds
/// on `T`, not from the type that `T` ends up being.
#[macro_export]
macro_rules! implements {
    // The bound is any tokens that can follow `T:`, which is how the `traits` list gives it.
    (@bound $type:ty, $($bound:tt)+) => {{
        struct Probe<T: ?Sized>(::core::marker::PhantomData<T>);
        trait Fallback {
            fn is_implemented(&self) -> bool { false }
        }
        impl<T: ?Sized> Fallback for Probe<T> {}
        trait Specialized {
            fn is_implemented(&self) -> bool { true }
        }
        impl<T: ?Sized + $($bound)+> Specialized for &Probe<T> {}
        // With `&&`, method lookup finds `Specialized` first when `T` implements the trait.
        (&&Probe::<$type>(::core::marker::PhantomData)).is_implemented()
    }};
    ($type:ty, $trait:path) => {
        $crate::implements!(@bound $type, $trait)
    };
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
///
/// # Trait decisions
///
/// With a `traits` list the new macro has a second form. It takes one trait and decides it for
/// every type of the groups. Each line of the list has a name, the supertraits and the bound in
/// parentheses. The bound can be anything that is valid after `T:`, a `for<'a>` bound included.
/// Only one `type_groups!` in a module can have a `traits` list.
///
/// ```
/// # use test_tools::type_groups;
/// #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
/// pub struct Height(u32);
/// #[derive(Clone, PartialEq, Eq)]
/// pub struct ParseError(String);
///
/// type_groups! {
///     $ api;
///     traits = [
///         Clone => (Clone),
///         Copy: Clone => (Copy),
///         Eq: PartialEq => (Eq),
///         Ord: Eq + PartialOrd => (Ord),
///         PartialEq => (PartialEq),
///         PartialOrd: PartialEq => (PartialOrd),
///     ];
///     group values = [Height];
///     group errors = [ParseError];
/// }
///
/// api! { Copy;
///     values: implements;
///     errors: does_not_implement;
/// }
/// // `Copy` forces `Clone` on `Height`, so only `ParseError` is a decision.
/// api! { Clone;
///     errors: implements;
/// }
/// api! { Ord;
///     values: follows PartialOrd;
/// }
/// ```
///
/// An entry is `implements`, `does_not_implement` or `follows Other`. With `follows`, each type
/// is expected to implement the trait only if it implements `Other`. The types in
/// `except = [..]` are expected to do the opposite.
///
/// The supertraits tell which answers are not decisions. A `Copy` type has to be `Clone` and a
/// type without `PartialEq` cannot be `Eq`, so those answers are forced. The test fails if a
/// type is decided twice, if a type is not decided and its answer is not forced, or if every
/// type of an entry has a forced answer.
#[macro_export]
macro_rules! type_groups {
    // With a `traits` list, also define what the decision form needs.
    (
        $d:tt $name:ident;
        traits = [$($traits:tt)*];
        $($groups:tt)+
    ) => {
        $crate::decision_items! { $d [$($traits)*] $($groups)+ }
        $crate::type_groups! { $d $name; $($groups)+ }
    };
    (
        // A literal `$`, then the name of the macro to generate.
        $d:tt $name:ident;
        // Each group and its types.
        $(group $group:ident = [$($ty:ty),+ $(,)?];)+
        // Each union and its groups.
        $(union $union:ident = $($part:ident)|+;)*
    ) => {
        macro_rules! $name {
            // No entries left.
            (@entries $d decided:ident;) => {};
            // Take the next entry and resolve its group.
            (
                @entries $d decided:ident;
                $d group:ident : follows $d lead:ident $d(except = $d except:tt)? ;
                $d($d rest:tt)*
            ) => {
                $name!(
                    @collect [$d group] [] , @decide $d decided, follows $d lead, [$d($d except)?]
                );
                $name!(@entries $d decided; $d($d rest)*);
            };
            (
                @entries $d decided:ident;
                $d group:ident : $d mode:ident $d(except = $d except:tt)? ;
                $d($d rest:tt)*
            ) => {
                $name!(@collect [$d group] [] , @decide $d decided, $d mode, [$d($d except)?]);
                $name!(@entries $d decided; $d($d rest)*);
            };
            // No names left in an entry, pass the types to `decide_entry!`.
            (@collect [] [$d($d ty:tt)*] , @decide $d($d rest:tt)*) => {
                $crate::decide_entry!([$d($d ty)*], $d($d rest)*)
            };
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
            // Decides one trait over the entries, then checks every type left without a decision.
            ($d trait_name:ident; $d($d body:tt)*) => {{
                let mut decided = $crate::decided::Decided::new(
                    stringify!($d trait_name),
                    probe_table_of,
                    supertraits,
                );
                $name!(@entries decided; $d($d body)*);
                decided.finish(all_types());
            }};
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

/// Defines the functions that the decision form calls, from the `traits` list and the groups.
#[doc(hidden)]
#[macro_export]
macro_rules! decision_items {
    (
        // A literal `$`, then each trait with its supertraits and its bound.
        $d:tt [$(
            $(#[$attr:meta])* $trait_name:ident $(: $($sup:ident $(+)?)+)? => ($($bound:tt)+)
        ),* $(,)?]
        $(group $group:ident = [$($ty:ty),+ $(,)?];)+
        $(union $union:ident = $($part:ident)|+;)*
    ) => {
        /// Returns the supertraits of a trait, as the `traits` list gives them.
        #[allow(dead_code)]
        fn supertraits(trait_name: &str) -> &'static [&'static str] {
            match trait_name {
                $($(#[$attr])* stringify!($trait_name) => &[$($(stringify!($sup)),+)?],)*
                _ => &[],
            }
        }

        /// Probes a type for every trait of the list.
        macro_rules! probe_table {
            ($d t:ty) => {{
                let mut table = $crate::decided::Table::new();
                $($(#[$attr])* table.push((
                    stringify!($trait_name),
                    $crate::implements!(@bound $d t, $($bound)+),
                ));)*
                table
            }};
        }

        /// Probes a type of the groups, by name, for every trait of the list.
        #[allow(dead_code)]
        fn probe_table_of(type_name: &str) -> $crate::decided::Table {
            $($(if $crate::decided::same(type_name, stringify!($ty)) {
                return probe_table!($ty);
            })+)+
            panic!("{} is not in any group", type_name)
        }

        /// Returns every type of the groups.
        #[allow(dead_code)]
        fn all_types() -> &'static [&'static str] { &[$($(stringify!($ty),)+)+] }
    };
}

/// Passes one resolved entry to `Decided`. The exceptions come as `[]` or `[[..]]`.
#[doc(hidden)]
#[macro_export]
macro_rules! decide_entry {
    ([$($ty:ty),+ $(,)?], $decided:ident, follows $lead:ident, [$([$($ex:ty),* $(,)?])?]) => {
        $decided.follows(stringify!($lead), &[$(stringify!($ty)),+], &[$($(stringify!($ex)),*)?])
    };
    ([$($ty:ty),+ $(,)?], $decided:ident, implements, [$([$($ex:ty),* $(,)?])?]) => {
        $decided.group(true, &[$(stringify!($ty)),+], &[$($(stringify!($ex)),*)?])
    };
    ([$($ty:ty),+ $(,)?], $decided:ident, does_not_implement, [$([$($ex:ty),* $(,)?])?]) => {
        $decided.group(false, &[$(stringify!($ty)),+], &[$($(stringify!($ex)),*)?])
    };
}
