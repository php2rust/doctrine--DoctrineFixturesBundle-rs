# Differences from PHP

This is the complete list of the known differences between `php2rs-doctrine-fixtures-bundle` and
`doctrine/doctrine-fixtures-bundle` 4.3.1. Each one has its reason, and the test that fixes the behaviour
of the port. "Types" in the last column means that the compiler enforces it.

Review: tests and source compared with the PHP source on 2026-12-24
(`parity/ported-test-audit.tsv`). Approved by the owner on 2026-12-25.

| No. | In PHP | In this port | Reason | Test |
|---|---|---|---|---|
| 1 | The container creates a fixture by its class name. | The application calls `services::register_fixture()` once for each fixture class, with a function that creates it. `build()` does this for the classes of the bundle. | Rust cannot create a type by its name. | `integration_test.rs::testFixturesLoader` |
| 2 | A fixture with groups implements `FixtureGroupInterface`, and `getGroups()` is static. | The fixture returns itself from `as_group()`, and `get_groups()` is a method. | A Rust trait object cannot be asked for another trait, and has no static methods. | `integration_test.rs::testFixturesLoaderWithGroupsOptionViaInterface` |
| 3 | `addFixture()` finds the groups of any fixture. | It finds the groups only of a fixture that `add_fixtures()` got before. The container always uses `add_fixtures()`. | `addFixture()` of `doctrine/data-fixtures` takes a `FixtureInterface`, which has no `as_group()`. | `vectors.rs::add_fixture_alone_has_no_own_groups` |
| 4 | `getFixtures()` without groups can return an array with the class names as keys. | It returns a list, in the same order. | The caller uses only the values. | `vectors.rs::loader_groups` |
| 5 | `createForEntityManager()` returns a `PurgerInterface`. A purger that is not an `ORMPurgerInterface` gives a `TypeError` in the command. | It returns an `OrmPurgerInterface`. | The Rust compiler finds the error earlier. | Types |
| 6 | The executor gets the fixtures and the purger themselves. | The command puts each one in a wrapper, `Announced`, which passes on all calls. | The logger cannot write to the output while the executor runs. The wrapper pauses the executor, so that each message is written before its fixture is loaded. | `vectors.rs::command_runs` |
| 7 | A class without a namespace has its own name as short name. | A fixture that keeps the default `class()` has its Rust type name, and the short name is the part after the last `::`. | A Rust type has no PHP class name. | `vectors.rs::the_short_name_of_a_rust_type` |
