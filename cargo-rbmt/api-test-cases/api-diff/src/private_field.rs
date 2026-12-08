//! Tests that changing the type of a private field is not an API change.

pub struct Foo {
    _field: usize,
}
