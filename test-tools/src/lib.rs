// SPDX-License-Identifier: MIT AND Apache-2.0

//! This crate has macros for the tests of rust-bitcoin crates. Add it as a dev dependency.
//!
//! * [`trait_probe`] asserts that a type implements a trait, or that it does not.

#![no_std]

extern crate alloc;

#[doc(hidden)]
pub mod decided;
pub mod trait_probe;
