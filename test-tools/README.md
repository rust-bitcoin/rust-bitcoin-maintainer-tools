# test-tools

This crate has macros for the tests of rust-bitcoin crates. Add it as a dev dependency. It is not a member of the workspace because its MSRV is lower.

## trait_probe

Asserts that a type implements a trait, or that it does not. Types can be put in named groups, so one line checks all of them. It is for the API tests of a crate, so a missing or accidental impl fails a test instead of passing silently.

```toml
[dev-dependencies]
rbmt-test-tools = "0.1"
```

```rust
use test_tools::type_groups;

type_groups! {
    $ api;
    group values = [Height, Weight];
    group errors = [ParseError];
    union all = values | errors;
}

api!(all, assert_implements, Clone);
api!(errors, assert_implements, std::error::Error);
api!(all, assert_does_not_implement, Default, except = [Weight]);
```

The macro has a second form, which checks one trait on every type in a single test. You list the traits with their supertraits in `traits`, then say for each group whether its types implement the trait. The test fails if a type is not in any entry. The exception is a type whose answer a supertrait already fixes, such as `Clone` on a `Copy` type. You leave that type out, and an entry with only such types fails the test.

```rust
type_groups! {
    $ api;
    traits = [
        Clone => (Clone),
        Copy: Clone => (Copy),
    ];
    group values = [Height, Weight];
    group errors = [ParseError];
}

api! { Copy;
    values: implements;
    errors: does_not_implement;
}
```
