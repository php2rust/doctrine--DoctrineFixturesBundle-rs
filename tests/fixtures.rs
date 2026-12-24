//! The fixture classes and the bundle of upstream's `FooBundle`.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle tests/Fixtures/FooBundle/FooBundle.php
//! Upstream: doctrine/doctrine-fixtures-bundle tests/Fixtures/FooBundle/DataFixtures/DependentOnRequiredConstructorArgsFixtures.php
//! Upstream: doctrine/doctrine-fixtures-bundle tests/Fixtures/FooBundle/DataFixtures/OtherFixtures.php
//! Upstream: doctrine/doctrine-fixtures-bundle tests/Fixtures/FooBundle/DataFixtures/RequiredConstructorArgsFixtures.php
//! Upstream: doctrine/doctrine-fixtures-bundle tests/Fixtures/FooBundle/DataFixtures/WithDeepDependenciesFixtures.php
//! Upstream: doctrine/doctrine-fixtures-bundle tests/Fixtures/FooBundle/DataFixtures/WithDependenciesFixtures.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_data_fixtures::{DependentFixtureInterface, FixtureInterface};
use php2rs_doctrine_doctrinefixturesbundle::services::register_fixture;
use php2rs_doctrine_doctrinefixturesbundle::{
    FIXTURE_GROUP_INTERFACE, FixtureGroupInterface, ORM_FIXTURE_INTERFACE, OrmFixtureInterface,
};
use php2rs_doctrine_orm::entity_manager_interface::BoxFuture;
use php2rs_doctrine_persistence::ObjectManager;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::services::argument;

const DEPENDENT_FIXTURE_INTERFACE: &str =
    "Doctrine\\Common\\DataFixtures\\DependentFixtureInterface";

/// `DependentOnRequiredConstructorArgsFixtures::class`.
pub const DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES: &str = "Doctrine\\Bundle\\FixturesBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\DependentOnRequiredConstructorArgsFixtures";
/// `OtherFixtures::class`.
pub const OTHER_FIXTURES: &str =
    "Doctrine\\Bundle\\FixturesBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\OtherFixtures";
/// `RequiredConstructorArgsFixtures::class`.
pub const REQUIRED_CONSTRUCTOR_ARGS_FIXTURES: &str = "Doctrine\\Bundle\\FixturesBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\RequiredConstructorArgsFixtures";
/// `WithDeepDependenciesFixtures::class`.
pub const WITH_DEEP_DEPENDENCIES_FIXTURES: &str = "Doctrine\\Bundle\\FixturesBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\WithDeepDependenciesFixtures";
/// `WithDependenciesFixtures::class`.
pub const WITH_DEPENDENCIES_FIXTURES: &str = "Doctrine\\Bundle\\FixturesBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\WithDependenciesFixtures";

/// `class FooBundle extends Bundle`.
pub struct FooBundle;

impl FooBundle {
    pub fn bundle() -> Bundle<Self> {
        Bundle::new(
            "Doctrine\\Bundle\\FixturesBundle\\Tests\\Fixtures\\FooBundle\\FooBundle",
            Self,
        )
    }
}

impl BundleSubclass for FooBundle {
    fn file_name(&self) -> String {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures.rs").to_owned()
    }
}

/// A fixture class whose `load()` does nothing.
struct Fixture {
    class: &'static str,
    /// `getDependencies()`, of a `DependentFixtureInterface`.
    dependencies: Option<&'static [&'static str]>,
    /// `getGroups()`, of a `FixtureGroupInterface`.
    groups: Option<&'static [&'static str]>,
}

impl FixtureInterface for Fixture {
    fn class(&self) -> &str {
        self.class
    }

    fn load<'a>(
        &'a self,
        _manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async { Ok(()) })
    }

    fn as_dependent(&self) -> Option<&dyn DependentFixtureInterface> {
        self.dependencies.is_some().then_some(self as _)
    }
}

impl DependentFixtureInterface for Fixture {
    fn get_dependencies(&self) -> Vec<String> {
        strings(self.dependencies)
    }
}

impl OrmFixtureInterface for Fixture {
    fn as_group(&self) -> Option<&dyn FixtureGroupInterface> {
        self.groups.is_some().then_some(self as _)
    }
}

impl FixtureGroupInterface for Fixture {
    fn get_groups(&self) -> Vec<String> {
        strings(self.groups)
    }
}

fn strings(list: Option<&[&str]>) -> Vec<String> {
    list.unwrap_or_default()
        .iter()
        .map(|&s| s.to_owned())
        .collect()
}

fn register(
    registry: &mut ClassRegistry,
    class: &'static str,
    dependencies: Option<&'static [&'static str]>,
    groups: Option<&'static [&'static str]>,
) {
    let mut interfaces = vec![ORM_FIXTURE_INTERFACE];
    if dependencies.is_some() {
        interfaces.push(DEPENDENT_FIXTURE_INTERFACE);
    }
    if groups.is_some() {
        interfaces.push(FIXTURE_GROUP_INTERFACE);
    }
    let metadata = ClassMetadata::class(class).with_interfaces(&interfaces);
    register_fixture(registry, metadata, move |_| {
        Ok(Arc::new(Fixture {
            class,
            dependencies,
            groups,
        }))
    });
}

/// Declares the fixture classes, as PHP's autoloader finds them.
pub fn register_classes(registry: &mut ClassRegistry) {
    register(
        registry,
        OTHER_FIXTURES,
        None,
        Some(&["staging", "fulfilledDependencyGroup"]),
    );
    register(
        registry,
        WITH_DEPENDENCIES_FIXTURES,
        Some(&[OTHER_FIXTURES]),
        Some(&["groupWithDependencies", "fulfilledDependencyGroup"]),
    );
    register(
        registry,
        WITH_DEEP_DEPENDENCIES_FIXTURES,
        Some(&[
            WITH_DEPENDENCIES_FIXTURES,
            DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES,
        ]),
        Some(&["groupWithDeepDependencies"]),
    );
    register(
        registry,
        DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES,
        Some(&[REQUIRED_CONSTRUCTOR_ARGS_FIXTURES]),
        None,
    );

    let metadata = ClassMetadata::class(REQUIRED_CONSTRUCTOR_ARGS_FIXTURES)
        .with_interfaces(&[ORM_FIXTURE_INTERFACE])
        .with_method(MethodMetadata::public("__construct").with_parameters(vec![
            ParameterMetadata::new("fooRequiredArg", Some("string")),
        ]));
    register_fixture(registry, metadata, |arguments| {
        // public string $fooRequiredArg
        let foo_required_arg = argument(arguments, 0, "fooRequiredArg");
        assert_eq!(foo_required_arg, "test".into());
        Ok(Arc::new(Fixture {
            class: REQUIRED_CONSTRUCTOR_ARGS_FIXTURES,
            dependencies: None,
            groups: None,
        }))
    });
}
