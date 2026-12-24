//! `Doctrine\Bundle\FixturesBundle\Loader`.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle src/Loader/FixturesProvider.php src/Loader/SymfonyFixturesLoader.php

#![expect(
    clippy::disallowed_types,
    reason = "fixtures are PHP objects, shared by the container, the loader and the executor"
)]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_data_fixtures::loader::add_fixture;
use php2rs_doctrine_data_fixtures::{AbstractLoader, FixtureInterface, Loader};

use crate::dependency_injection::compiler_pass::FixturesCompilerPass;
use crate::fixture::{FixtureGroupInterface, OrmFixtureInterface};

/// `FixturesProvider::class`.
pub const FIXTURES_PROVIDER: &str = "Doctrine\\Bundle\\FixturesBundle\\Loader\\FixturesProvider";
/// `SymfonyFixturesLoader::class`.
pub const SYMFONY_FIXTURES_LOADER: &str =
    "Doctrine\\Bundle\\FixturesBundle\\Loader\\SymfonyFixturesLoader";

/// `Doctrine\Bundle\FixturesBundle\Loader\FixturesProvider`.
pub trait FixturesProvider: Send + Sync {
    /// Returns the array of data fixtures to execute: those of `groups` and
    /// what they depend on, or all of them for no groups.
    ///
    /// # Errors
    ///
    /// The errors of the loader's `getFixtures()`.
    fn get_fixtures(&self, groups: &[String]) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown>;
}

/// An entry of `$loadedFixtures`.
struct LoadedFixture {
    fixture: Arc<dyn FixtureInterface>,
    /// `$fixture::getGroups()`, of a `FixtureGroupInterface`.
    groups: Vec<String>,
}

/// `Doctrine\Bundle\FixturesBundle\Loader\SymfonyFixturesLoader`.
#[derive(Default)]
pub struct SymfonyFixturesLoader {
    parent: Loader,
    /// The fixtures by class, in the order they were given.
    loaded_fixtures: Vec<LoadedFixture>,
    /// The classes of each group.
    groups_fixture_mapping: HashMap<String, Vec<String>>,
}

/// `(new ReflectionClass($class))->getShortName()`: a fixture without a PHP
/// name has the name of its Rust type.
fn short_name(class: &str) -> &str {
    class
        .rsplit_once('\\')
        .or_else(|| class.rsplit_once("::"))
        .map_or(class, |(_, name)| name)
}

impl SymfonyFixturesLoader {
    /// `new SymfonyFixturesLoader()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `addFixtures($fixtures)`: fixtures, each with the groups of its tags.
    ///
    /// # Errors
    ///
    /// The errors of [`AbstractLoader::add_fixture`].
    pub fn add_fixtures(
        &mut self,
        fixtures: Vec<(Arc<dyn OrmFixtureInterface>, Vec<String>)>,
    ) -> Result<(), Thrown> {
        // Because parent::addFixture may call $this->createFixture
        // we cannot call $this->addFixture in this loop
        for (fixture, groups) in fixtures {
            let class = fixture.class().to_owned();
            let own_groups = fixture
                .as_group()
                .map_or_default(FixtureGroupInterface::get_groups);
            self.set_loaded_fixture(LoadedFixture {
                fixture,
                groups: own_groups,
            });
            self.add_groups_fixture_mapping(&class, groups);
        }

        // Now that all fixtures are in the $this->loadedFixtures array,
        // it is safe to call $this->addFixture in this loop
        let fixtures: Vec<_> = self
            .loaded_fixtures
            .iter()
            .map(|loaded| Arc::clone(&loaded.fixture))
            .collect();
        for fixture in fixtures {
            self.add_fixture(fixture)?;
        }
        Ok(())
    }

    /// `$this->loadedFixtures[$class] = $fixture`.
    fn set_loaded_fixture(&mut self, fixture: LoadedFixture) {
        let class = fixture.fixture.class();
        match self
            .loaded_fixtures
            .iter_mut()
            .find(|loaded| loaded.fixture.class() == class)
        {
            Some(loaded) => *loaded = fixture,
            None => self.loaded_fixtures.push(fixture),
        }
    }

    fn loaded_fixture(&self, class: &str) -> Option<&LoadedFixture> {
        self.loaded_fixtures
            .iter()
            .find(|loaded| loaded.fixture.class() == class)
    }

    /// Generates an array of the groups and their fixtures.
    fn add_groups_fixture_mapping(&mut self, class_name: &str, groups: Vec<String>) {
        for group in groups {
            let classes = self.groups_fixture_mapping.entry(group).or_default();
            if !classes.iter().any(|class| class == class_name) {
                classes.push(class_name.to_owned());
            }
        }
    }

    /// Collects any dependent fixtures from the given classes.
    fn collect_dependencies(
        &self,
        fixture_classes: &[String],
        dependencies: &mut HashSet<String>,
    ) -> Result<(), Thrown> {
        for class in fixture_classes {
            dependencies.insert(class.clone());
            let fixture = self.get_fixture(class)?;
            if let Some(dependent) = fixture.as_dependent() {
                self.collect_dependencies(&dependent.get_dependencies(), dependencies)?;
            }
        }
        Ok(())
    }

    /// Returns the array of data fixtures to execute.
    ///
    /// # Errors
    ///
    /// The errors of [`AbstractLoader::get_fixtures`].
    pub fn get_fixtures_of(
        &self,
        groups: &[String],
    ) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown> {
        let mut fixtures = AbstractLoader::get_fixtures(self)?;

        if groups.is_empty() {
            return Ok(fixtures);
        }

        let mut required_fixtures = HashSet::new();
        for group in groups {
            if let Some(classes) = self.groups_fixture_mapping.get(group) {
                self.collect_dependencies(classes, &mut required_fixtures)?;
            }
        }

        fixtures.retain(|fixture| required_fixtures.contains(fixture.class()));
        Ok(fixtures)
    }
}

impl AbstractLoader for SymfonyFixturesLoader {
    fn loader(&self) -> &Loader {
        &self.parent
    }

    fn loader_mut(&mut self) -> &mut Loader {
        &mut self.parent
    }

    /// The groups of a fixture that [`SymfonyFixturesLoader::add_fixtures`]
    /// did not give are not known: a [`FixtureInterface`] has none.
    fn add_fixture(&mut self, fixture: Arc<dyn FixtureInterface>) -> Result<(), Thrown> {
        let class = fixture.class().to_owned();
        let groups = self
            .loaded_fixture(&class)
            .map_or_default(|loaded| loaded.groups.clone());
        self.set_loaded_fixture(LoadedFixture {
            fixture: Arc::clone(&fixture),
            groups: groups.clone(),
        });

        self.add_groups_fixture_mapping(&class, vec![short_name(&class).to_owned()]);
        self.add_groups_fixture_mapping(&class, groups);

        add_fixture(self, fixture)
    }

    /// Overridden to not allow new fixture classes to be instantiated.
    fn create_fixture(&self, class: &str) -> Result<Arc<dyn FixtureInterface>, Thrown> {
        // We don't actually need to create the fixture. We just return the
        // one that already exists.
        self.loaded_fixture(class)
            .map(|loaded| Arc::clone(&loaded.fixture))
            .ok_or_else(|| {
                Thrown::new(
                    "LogicException",
                    format!(
                        "The \"{class}\" fixture class is trying to be loaded, but is not available. Make sure this class is defined as a service and tagged with \"{}\".",
                        FixturesCompilerPass::FIXTURE_TAG
                    ),
                    0,
                )
            })
    }
}

/// The loader as the container shares it.
impl FixturesProvider for Mutex<SymfonyFixturesLoader> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards the lists of the loader: PHP has no locks to poison"
    )]
    fn get_fixtures(&self, groups: &[String]) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_fixtures_of(groups)
    }
}
