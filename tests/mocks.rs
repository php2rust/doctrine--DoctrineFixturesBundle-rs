//! The mock objects of the tests: they keep the arguments of the calls.
//!
//! The entity manager is a real one, on an in-memory `SQLite` database
//! without tables, in place of a mock with a mocked connection.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_doctrine_data_fixtures::purger::{OrmPurgerInterface, PurgerInterface};
use php2rs_doctrine_dbal::DriverManager;
use php2rs_doctrine_doctrinefixturesbundle::purger::PurgerFactory;
use php2rs_doctrine_orm::configuration::Configuration;
use php2rs_doctrine_orm::entity_manager::EntityManager;
use php2rs_doctrine_orm::entity_manager_interface::{
    BoxFuture, EntityManagerInterface, object_manager_of,
};
use php2rs_doctrine_orm::mapping::driver::AttributeDriver;
use php2rs_doctrine_orm::mapping::driver::attribute_driver::Paths;
use php2rs_doctrine_persistence::mapping::driver::{ClassLocator, ClassNames};
use php2rs_doctrine_persistence::{
    Connection, ConnectionRegistry, ManagerRegistry, Managers, ObjectManager, ObjectRepository,
};

pub type Em = Arc<dyn EntityManagerInterface>;

/// `createConfiguredMock(ForwardCompatibleEntityManager::class, ...)`.
pub fn entity_manager() -> Em {
    let locator: Arc<dyn ClassLocator> = Arc::new(ClassNames::new(Vec::<String>::new()));
    let config = Configuration::new();
    config.set_metadata_driver_impl(Arc::new(
        AttributeDriver::new(Paths::Locator(locator), true).unwrap(),
    ));
    config.enable_native_lazy_objects(true).unwrap();

    let mut params = PhpArray::new();
    params.insert("driver", Value::string("sqlite3"));
    params.insert("memory", Value::Bool(true));
    let connection = Arc::new(DriverManager::get_connection(params, None).unwrap());
    EntityManager::create(connection, config, None).unwrap()
}

/// `createMock(ManagerRegistry::class)`, whose `getManager()` returns the
/// entity manager.
pub struct MockManagerRegistry {
    em: Em,
    /// The names `getManager()` was called with.
    managers: Mutex<Vec<Option<String>>>,
}

impl MockManagerRegistry {
    pub fn new(em: &Em) -> Arc<Self> {
        Arc::new(Self {
            em: Arc::clone(em),
            managers: Mutex::default(),
        })
    }

    /// `expects(self::once())->method('getManager')->with($name)`.
    pub fn assert_get_manager_once_with(&self, name: Option<&str>) {
        assert_eq!(*self.managers.lock().unwrap(), [name.map(str::to_owned)]);
    }
}

impl ConnectionRegistry for MockManagerRegistry {
    fn get_default_connection_name(&self) -> String {
        String::new()
    }

    fn get_connection(&self, _: Option<&str>) -> Result<Connection, Thrown> {
        panic!("ManagerRegistry::getConnection() is not configured on the mock")
    }

    fn get_connections(&self) -> Result<Vec<(String, Connection)>, Thrown> {
        Ok(Vec::new())
    }

    fn get_connection_names(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

impl ManagerRegistry for MockManagerRegistry {
    fn get_default_manager_name(&self) -> String {
        String::new()
    }

    fn get_manager(&self, name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        self.managers.lock().unwrap().push(name.map(str::to_owned));
        Ok(object_manager_of(Arc::clone(&self.em)))
    }

    fn get_managers(&self) -> Result<Managers, Thrown> {
        Ok(Managers::default())
    }

    fn reset_manager(&self, _: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        panic!("ManagerRegistry::resetManager() is not configured on the mock")
    }

    fn get_manager_names(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn get_repository(
        &self,
        _: &str,
        _: Option<&str>,
    ) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        panic!("ManagerRegistry::getRepository() is not configured on the mock")
    }

    fn get_manager_for_class(&self, _: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        Ok(None)
    }
}

/// `createMock(ORMPurgerInterface::class)`.
struct MockPurger;

impl PurgerInterface for MockPurger {
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        Box::pin(async { Ok(()) })
    }
}

impl OrmPurgerInterface for MockPurger {
    fn set_entity_manager(&self, _em: Em) {}
}

/// The arguments of a call of `createForEntityManager()`.
struct Call {
    em_name: Option<String>,
    em: Em,
    excluded: Vec<String>,
    purge_with_truncate: bool,
}

/// `createMock(PurgerFactory::class)`, whose `createForEntityManager()`
/// returns a mock purger.
#[derive(Default)]
pub struct MockPurgerFactory(Mutex<Vec<Call>>);

impl MockPurgerFactory {
    /// `expects(self::once())->method('createForEntityManager')
    /// ->with($emName, $em, $excluded, $purgeWithTruncate)`.
    pub fn assert_created_once_with(
        &self,
        em_name: Option<&str>,
        em: &Em,
        excluded: &[&str],
        purge_with_truncate: bool,
    ) {
        let calls = self.0.lock().unwrap();
        let [call] = calls.as_slice() else {
            panic!("createForEntityManager() was called {} times", calls.len());
        };
        assert_eq!(call.em_name.as_deref(), em_name);
        assert!(Arc::ptr_eq(&call.em, em));
        assert_eq!(call.excluded, excluded);
        assert_eq!(call.purge_with_truncate, purge_with_truncate);
        drop(calls);
    }
}

impl PurgerFactory for MockPurgerFactory {
    fn create_for_entity_manager(
        &self,
        em_name: Option<&str>,
        em: Em,
        excluded: Vec<String>,
        purge_with_truncate: bool,
    ) -> Arc<dyn OrmPurgerInterface> {
        self.0.lock().unwrap().push(Call {
            em_name: em_name.map(str::to_owned),
            em,
            excluded,
            purge_with_truncate,
        });
        Arc::new(MockPurger)
    }
}
