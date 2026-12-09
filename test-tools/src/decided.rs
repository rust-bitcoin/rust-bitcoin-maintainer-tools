// SPDX-License-Identifier: MIT AND Apache-2.0

//! The checks behind the decision form of the macro that `type_groups!` defines.
//!
//! Tests reach this module only through the macros.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The answers of one type, one for each trait in the `traits` list.
pub type Table = Vec<(&'static str, bool)>;

/// Compares two names without spaces, because `stringify!` may add spaces inside a type.
pub fn same(a: &str, b: &str) -> bool {
    a.chars().filter(|c| *c != ' ').eq(b.chars().filter(|c| *c != ' '))
}

fn has(names: &[&str], name: &str) -> bool { names.iter().any(|n| same(n, name)) }

/// Returns a name without the spaces that `stringify!` may add.
fn shown(name: &str) -> String { name.chars().filter(|c| *c != ' ').collect() }

#[track_caller]
fn implemented(table: &Table, trait_name: &str) -> bool {
    match table.iter().find(|(name, _)| *name == trait_name) {
        Some((_, got)) => *got,
        None => panic!("{} is not in the `traits` list", trait_name),
    }
}

/// The decisions that one test makes about one trait.
pub struct Decided {
    trait_name: &'static str,
    decided: Vec<&'static str>,
    table_of: fn(&str) -> Table,
    supertraits: fn(&str) -> &'static [&'static str],
}

impl Decided {
    /// Starts the decisions about `trait_name`.
    ///
    /// `table_of` probes a type, by name, for every listed trait. `supertraits` returns the
    /// supertraits that the list gives for a trait.
    pub fn new(
        trait_name: &'static str,
        table_of: fn(&str) -> Table,
        supertraits: fn(&str) -> &'static [&'static str],
    ) -> Self {
        Self { trait_name, decided: Vec::new(), table_of, supertraits }
    }

    /// Returns every supertrait of a trait, the supertraits of its supertraits included.
    fn closure(&self, trait_name: &str) -> Vec<&'static str> {
        let mut all = Vec::new();
        let mut todo = (self.supertraits)(trait_name).to_vec();
        while let Some(next) = todo.pop() {
            if !has(&all, next) {
                all.push(next);
                todo.extend_from_slice((self.supertraits)(next));
            }
        }
        all
    }

    /// Returns the traits whose answers force the answer for this trait on the probed type.
    ///
    /// A type that implements a trait must implement its supertraits. A type that does not
    /// implement a supertrait cannot implement the trait.
    fn forced_by(&self, table: &Table) -> Vec<&'static str> {
        if implemented(table, self.trait_name) {
            table
                .iter()
                .filter(|(other, got)| *got && has(&self.closure(other), self.trait_name))
                .map(|(other, _)| *other)
                .collect()
        } else {
            self.closure(self.trait_name)
                .into_iter()
                .filter(|sup| !implemented(table, sup))
                .collect()
        }
    }

    /// Asserts the answer for one type and returns the traits that force it.
    #[track_caller]
    fn decide(&mut self, type_name: &'static str, table: &Table, want: bool) -> Vec<&'static str> {
        assert!(
            !has(&self.decided, type_name),
            "{} is decided twice for {}",
            shown(type_name),
            self.trait_name
        );
        self.decided.push(type_name);
        let got = implemented(table, self.trait_name);
        assert!(
            got == want,
            "{} should {}implement {}",
            shown(type_name),
            if want { "" } else { "not " },
            self.trait_name
        );
        self.forced_by(table)
    }

    /// Asserts one entry.
    ///
    /// Every exception must be a member. At least one member must be a free decision, because an
    /// entry of forced answers only repeats what the supertraits already say.
    #[track_caller]
    fn entry(
        &mut self,
        members: &[&'static str],
        exceptions: &[&'static str],
        want: impl Fn(&Table, bool) -> bool,
    ) {
        for ex in exceptions {
            assert!(has(members, ex), "exception {} is not in the group", shown(ex));
        }
        let mut forced = Vec::new();
        let mut free = false;
        for member in members {
            let table = (self.table_of)(member);
            let want = want(&table, has(exceptions, member));
            match self.decide(member, &table, want).first() {
                Some(by) => forced.push(format!("{} by {}", shown(member), by)),
                None => free = true,
            }
        }
        assert!(
            free,
            "{} is forced on every type of the entry, remove it: {}",
            self.trait_name,
            forced.join(", ")
        );
    }

    /// Expects `want` from each member and the opposite from each exception.
    #[track_caller]
    pub fn group(&mut self, want: bool, members: &[&'static str], exceptions: &[&'static str]) {
        self.entry(members, exceptions, |_, exception| want != exception);
    }

    /// Expects each member to answer as it does for `lead`, and each exception the opposite.
    #[track_caller]
    pub fn follows(&mut self, lead: &str, members: &[&'static str], exceptions: &[&'static str]) {
        self.entry(members, exceptions, |table, exception| implemented(table, lead) != exception);
    }

    /// Asserts that every type without a decision has its answer forced.
    #[track_caller]
    pub fn finish(self, all: &[&'static str]) {
        for type_name in all {
            if !has(&self.decided, type_name) {
                let table = (self.table_of)(type_name);
                assert!(
                    !self.forced_by(&table).is_empty(),
                    "{} is neither decided nor forced for {}",
                    shown(type_name),
                    self.trait_name
                );
            }
        }
    }
}
