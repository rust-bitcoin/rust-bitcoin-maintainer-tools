// SPDX-License-Identifier: MIT AND Apache-2.0

#![allow(dead_code)]

use core::convert::Infallible;
use core::fmt;
use core::marker::PhantomData;
use std::rc::Rc;

use test_tools::{
    assert_does_not_implement, assert_group, assert_implements, implements, type_groups,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Value;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Error;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("error") }
}

impl std::error::Error for Error {}

impl From<Infallible> for Error {
    fn from(never: Infallible) -> Self { match never {} }
}

struct Encoder<'a>(PhantomData<&'a ()>);

struct NotSend(Rc<()>);

trait FromStrRef: for<'a> From<&'a str> {}
impl<T: for<'a> From<&'a str>> FromStrRef for T {}

type_groups! {
    $ api;
    group values = [Value];
    group errors = [Error];
    group codecs = [Encoder<'static>];
    union all = values | errors | codecs;
}

#[test]
fn single_type() {
    assert!(implements!(Value, Copy));
    assert!(!implements!(Error, Copy));
    assert_implements!(Value, core::hash::Hash);
    assert_implements!(Error, From<Infallible>);
    assert_implements!(Error, std::error::Error);
    assert_does_not_implement!(NotSend, Send);
    assert_does_not_implement!(Encoder<'static>, fmt::Debug);
    assert_implements!(String, FromStrRef);
    assert_does_not_implement!(Value, FromStrRef);
}

#[test]
fn unsized_type() {
    assert_implements!(str, fmt::Display);
    assert_implements!([u8], AsRef<[u8]>);
    assert_does_not_implement!(str, Clone);
    assert_does_not_implement!([u8], Default);
}

#[test]
fn groups() {
    api!(all, assert_implements, Send);
    api!(values, assert_implements, Default);
    api!(errors, assert_implements, fmt::Display);
    api!(all, assert_implements, Clone, except = [Encoder<'static>]);
    api!(all, assert_does_not_implement, Copy, except = [Value]);
    api!([Value, Error], assert_implements, fmt::Debug);
    assert_group!([Value, Error], assert_implements, PartialEq);
}

#[test]
#[should_panic(expected = "Error should implement Copy")]
fn missing_impl_fails() {
    api!(all, assert_implements, Copy);
}

#[test]
#[should_panic(expected = "Value should not implement Default")]
fn stray_impl_fails() {
    api!(all, assert_does_not_implement, Default);
}

#[test]
#[should_panic(expected = "exception NotSend is not in the group")]
fn exception_outside_group_fails() {
    api!(values, assert_implements, Copy, except = [NotSend]);
}

#[test]
#[should_panic(expected = "Value should not implement Copy")]
fn exception_still_implements_fails() {
    api!(values, assert_implements, Copy, except = [Value]);
}
