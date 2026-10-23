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
