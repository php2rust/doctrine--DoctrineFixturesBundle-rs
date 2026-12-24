//! The Rust constructors of the bundle's services and of the fixtures.
//!
//! PHP's container creates a class by its name. Here the class registry of
//! the container holds a constructor for each class:
//! [`run_time_classes`] has the bundle's, which `build()` adds, and
//! [`register_fixture`] declares a fixture of the application.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a service is shared by the container and the services that get it (Arc), as PHP shares objects"
)]

use std::sync::{Arc, Mutex, PoisonError};

use doctrine_bundle::services::ServiceObject;
use doctrine_bundle::services::classes::declare_class;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_doctrine_data_fixtures::loader::{FIXTURE_INTERFACE, SHARED_FIXTURE_INTERFACE};
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_http_kernel::services::argument;

use crate::command::{LOAD_DATA_FIXTURES_DOCTRINE_COMMAND, LoadDataFixturesDoctrineCommand};
use crate::fixture::{FIXTURE_GROUP_INTERFACE, ORM_FIXTURE_INTERFACE, OrmFixtureInterface};
use crate::loader::{
    FIXTURES_PROVIDER, FixturesProvider, SYMFONY_FIXTURES_LOADER, SymfonyFixturesLoader,
};
use crate::purger::{ORM_PURGER_FACTORY, OrmPurgerFactory, PURGER_FACTORY, PurgerFactory};

/// `Doctrine\Common\DataFixtures\Loader`.
const LOADER: &str = "Doctrine\\Common\\DataFixtures\\Loader";

/// `Doctrine\Bundle\DoctrineBundle\Command\DoctrineCommand`.
const DOCTRINE_COMMAND: &str = "Doctrine\\Bundle\\DoctrineBundle\\Command\\DoctrineCommand";

/// `Doctrine\Common\DataFixtures\AbstractFixture`.
const ABSTRACT_FIXTURE: &str = "Doctrine\\Common\\DataFixtures\\AbstractFixture";

/// `Symfony\Component\Console\Command\Command`.
const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";

fn type_error(message: String) -> Thrown {
    Thrown::new("TypeError", message, 0)
}

fn error(e: &Thrown) -> Error {
    Error::new(
        ErrorKind::Other(e.class.clone()),
        e.message.to_string_lossy().into_owned(),
    )
}

/// `(string) $value`, lossy.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// A fixture as the service of its class.
#[must_use]
pub fn fixture_value(fixture: Arc<dyn OrmFixtureInterface>) -> Value {
    let class = fixture.class().to_owned();
    ServiceObject::value(class, &[ORM_FIXTURE_INTERFACE, FIXTURE_INTERFACE], fixture)
}

/// A purger factory of the class `class`, as a service.
pub fn purger_factory_value(class: impl Into<String>, factory: Arc<dyn PurgerFactory>) -> Value {
    ServiceObject::value(class, &[PURGER_FACTORY], factory)
}

/// A provider of fixtures of the class `class`, as a service: what an
/// application sets as `doctrine.fixtures.provider`.
pub fn fixtures_provider_value(
    class: impl Into<String>,
    provider: Arc<dyn FixturesProvider>,
) -> Value {
    ServiceObject::value(class, &[FIXTURES_PROVIDER], provider)
}

/// The `doctrine.fixtures.loader` service that `value` is.
#[must_use]
pub fn fixtures_loader_of(value: &Value) -> Option<Arc<Mutex<SymfonyFixturesLoader>>> {
    ServiceObject::<Mutex<SymfonyFixturesLoader>>::of(value)
}

/// The provider of fixtures that `value` is.
#[must_use]
pub fn fixtures_provider_of(value: &Value) -> Option<Arc<dyn FixturesProvider>> {
    fixtures_loader_of(value)
        .map(|loader| loader as _)
        .or_else(|| ServiceObject::<dyn FixturesProvider>::of(value))
}

/// Declares the fixture class of `metadata`, which `new` makes from the
/// constructor's arguments, in the container's class registry and in the
/// class table the loader looks for dependencies in.
pub fn register_fixture(
    registry: &mut ClassRegistry,
    metadata: ClassMetadata,
    new: impl Fn(&PhpArray) -> Result<Arc<dyn OrmFixtureInterface>> + Send + Sync + 'static,
) {
    let name = metadata.name.clone();
    registry.add_implementation(
        metadata.with_constructor(move |arguments| new(arguments).map(fixture_value)),
    );
    declare_class(registry, &name);
}

/// `SymfonyFixturesLoader::addFixtures($fixtures)`, on PHP values.
#[expect(
    clippy::disallowed_methods,
    reason = "the lock guards the lists of the loader: PHP has no locks to poison"
)]
fn add_fixtures(
    loader: &Mutex<SymfonyFixturesLoader>,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let entries = arguments
        .first()
        .and_then(Value::as_array)
        .ok_or_else(|| {
            type_error(format!(
                "{SYMFONY_FIXTURES_LOADER}::addFixtures(): Argument #1 ($fixtures) must be of type array"
            ))
        })?;
    let mut fixtures = Vec::new();
    for entry in entries.values().filter_map(Value::as_array) {
        let fixture = entry
            .get(&Key::from("fixture"))
            .cloned()
            .unwrap_or_default();
        let fixture = ServiceObject::<dyn OrmFixtureInterface>::of(&fixture).ok_or_else(|| {
            type_error(format!(
                "{SYMFONY_FIXTURES_LOADER}::addFixture(): Argument #1 ($fixture) must be of type {FIXTURE_INTERFACE}, {} given",
                fixture.debug_type()
            ))
        })?;
        let groups = entry
            .get(&Key::from("groups"))
            .and_then(Value::as_array)
            .map_or_default(|groups| groups.values().map(string).collect());
        fixtures.push((fixture, groups));
    }
    loader
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .add_fixtures(fixtures)?;
    Ok(Value::Null)
}

/// The constructor of `LoadDataFixturesDoctrineCommand`.
fn new_command(arguments: &PhpArray) -> Result<Value> {
    let invalid = |position: i64, name: &str, type_name: &str, given: &Value| {
        error(&type_error(format!(
            "{LOAD_DATA_FIXTURES_DOCTRINE_COMMAND}::__construct(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        )))
    };

    let fixtures_loader = argument(arguments, 0, "fixturesLoader");
    let fixtures_loader = fixtures_provider_of(&fixtures_loader)
        .ok_or_else(|| invalid(1, "fixturesLoader", FIXTURES_PROVIDER, &fixtures_loader))?;
    let doctrine = argument(arguments, 1, "doctrine");
    let doctrine = ManagerRegistryObject::of(&doctrine).ok_or_else(|| {
        invalid(
            2,
            "doctrine",
            "Doctrine\\Persistence\\ManagerRegistry",
            &doctrine,
        )
    })?;

    let mut purger_factories = Vec::new();
    if let Value::Array(factories) = argument(arguments, 2, "purgerFactories") {
        for (alias, factory) in factories.iter() {
            let factory = ServiceObject::<dyn PurgerFactory>::of(factory)
                .ok_or_else(|| invalid(3, "purgerFactories", PURGER_FACTORY, factory))?;
            purger_factories.push((string(&alias.to_value()), factory));
        }
    }

    let command =
        LoadDataFixturesDoctrineCommand::command(fixtures_loader, doctrine, purger_factories)
            .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
    Ok(SharedCommand::new(command).to_value())
}

/// The classes of the bundle's services, with their Rust constructors.
#[must_use]
pub fn run_time_classes() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    registry
}

/// Declares the classes of the bundle's services, as PHP's autoloader
/// finds them.
pub fn register_classes(registry: &mut ClassRegistry) {
    for interface in [
        FIXTURES_PROVIDER,
        PURGER_FACTORY,
        FIXTURE_INTERFACE,
        FIXTURE_GROUP_INTERFACE,
        "Doctrine\\Common\\DataFixtures\\DependentFixtureInterface",
        "Doctrine\\Common\\DataFixtures\\OrderedFixtureInterface",
    ] {
        registry.add_implementation(ClassMetadata::interface(interface));
    }
    registry.add_implementation(
        ClassMetadata::interface(ORM_FIXTURE_INTERFACE).with_interfaces(&[FIXTURE_INTERFACE]),
    );
    registry.add_implementation(
        ClassMetadata::interface(SHARED_FIXTURE_INTERFACE).with_interfaces(&[FIXTURE_INTERFACE]),
    );
    // The parents of the bundle's services and of fixtures: a class whose ancestor is unknown cannot be reflected.
    for parent in [
        ClassMetadata::class(LOADER),
        ClassMetadata::class(COMMAND),
        ClassMetadata::class(DOCTRINE_COMMAND)
            .with_abstract(true)
            .with_parent(COMMAND),
        ClassMetadata::class(ABSTRACT_FIXTURE)
            .with_abstract(true)
            .with_interfaces(&[SHARED_FIXTURE_INTERFACE]),
        ClassMetadata::class("Doctrine\\Bundle\\FixturesBundle\\Fixture")
            .with_abstract(true)
            .with_parent(ABSTRACT_FIXTURE)
            .with_interfaces(&[ORM_FIXTURE_INTERFACE]),
    ] {
        registry.add_implementation(parent);
    }
    registry.add_implementation(
        ClassMetadata::class(LOAD_DATA_FIXTURES_DOCTRINE_COMMAND)
            .with_parent(DOCTRINE_COMMAND)
            .with_constructor(new_command),
    );
    registry.add_implementation(
        ClassMetadata::class(SYMFONY_FIXTURES_LOADER)
            .with_parent(LOADER)
            .with_interfaces(&[FIXTURES_PROVIDER])
            .with_constructor(|_| {
                Ok(ServiceObject::with_methods(
                    SYMFONY_FIXTURES_LOADER,
                    &[LOADER, FIXTURES_PROVIDER],
                    Arc::new(Mutex::new(SymfonyFixturesLoader::new())),
                    &[("addFixtures", add_fixtures)],
                ))
            }),
    );
    registry.add_implementation(
        ClassMetadata::class(ORM_PURGER_FACTORY)
            .with_interfaces(&[PURGER_FACTORY])
            .with_constructor(|_| {
                Ok(purger_factory_value(
                    ORM_PURGER_FACTORY,
                    Arc::new(OrmPurgerFactory),
                ))
            }),
    );
}
