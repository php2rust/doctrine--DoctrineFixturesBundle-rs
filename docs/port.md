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

Differences:

- A class has no code in the container by its name. `build()` gives the
  bundle's classes their Rust constructors; `services::register_fixture()`
  declares a fixture of the application.
- PHP asks a fixture `instanceof FixtureGroupInterface`; here it answers
  with `as_group()`. `getGroups()` is static in PHP and a method here.
- `PurgerFactory::createForEntityManager()` returns an
  `ORMPurgerInterface`, because the executor of the command takes no other
  purger. In PHP the return type is `PurgerInterface`, and another purger
  causes a `TypeError` in the executor.
- The command writes a message of the executor just before the fixture or
  the purger starts, as PHP does. The fixtures and the purger get a wrapper
  for this (`Announced`), so an executor sees the class name of the fixture,
  not its Rust type.
