# DoctrineFixturesBundle

Private workspace crate: a port of `doctrine/doctrine-fixtures-bundle` 4.3.1
(`9e013ed1`). MIT; the upstream source and tests are copyright their
authors (LICENSE-UPSTREAM). Unofficial, not affiliated with or endorsed
by Doctrine.

```rust
// registerBundles()
Arc::new(DoctrineFixturesBundle::bundle()),

// the kernel's class registry: a fixture of the application
let metadata = ClassMetadata::class("App\\DataFixtures\\AppFixtures")
    .with_interfaces(&[ORM_FIXTURE_INTERFACE]);
services::register_fixture(&mut registry, metadata, |_| Ok(Arc::new(AppFixtures)));
```

| Contract | Source | Evidence |
|---|---|---|
| The bundle, its extension, its services and compiler passes | `src/DoctrineFixturesBundle.php`, `src/DependencyInjection/`, `config/services.php` | IntegrationTest 13 of 13 |
| `ORMFixtureInterface`, `FixtureGroupInterface`, `Fixture` | `src/*Fixture*.php` | IntegrationTest |
| `SymfonyFixturesLoader`, `FixturesProvider`: groups by interface, tag and short name | `src/Loader/` | IntegrationTest, 8 tests |
| `doctrine:fixtures:load` | `src/Command/LoadDataFixturesDoctrineCommand.php` | IntegrationTest, 5 tests |
| `PurgerFactory`, `ORMPurgerFactory` | `src/Purger/` | ORMPurgerFactoryTest 3 of 3 |

Vectors: `scripts/record.sh` runs `oracle/recorders/doctrine_fixtures_bundle.php`
on PHP 8.4.27 and writes `tests/data/doctrine_fixtures_bundle.json`: the
loader with 326 lists of fixtures and 9 lists of groups, 21 runs of the
command with their output, the configuration of the command, and the two
compiler passes (`tests/vectors.rs`).

## Differences

The differences from PHP, with their reasons and tests, are in
[differences.md](differences.md).
