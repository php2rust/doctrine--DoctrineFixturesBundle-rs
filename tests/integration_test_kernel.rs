//! `IntegrationTestKernel`.
//!
//! PHP dumps the container of each kernel under a directory with a random
//! name; here the kernel builds its container at each boot.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle tests/IntegrationTestKernel.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError};
use std::{env, process};

use php2rs_doctrine_doctrinefixturesbundle::{DoctrineFixturesBundle, services};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::{ContainerBuilder, ContainerInterface, Result};
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};

use crate::fixtures::{self, FooBundle};

const CLASS: &str = "Doctrine\\Bundle\\FixturesBundle\\Tests\\IntegrationTestKernel";
const MANAGER_REGISTRY: &str = "Doctrine\\Persistence\\ManagerRegistry";

type ServicesCallback = Box<dyn Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync>;

/// `class IntegrationTestKernel extends Kernel`.
pub struct IntegrationTestKernel {
    services_callback: ServicesCallback,
    /// Another number for each kernel of the process.
    key: usize,
    classes: Arc<ClassRegistry>,
}

impl IntegrationTestKernel {
    /// `new IntegrationTestKernel('dev', true)`, `addServices($callback)`,
    /// `boot()` and `getContainer()`.
    pub fn container(
        callback: impl Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync + 'static,
    ) -> Arc<dyn ContainerInterface> {
        static KERNELS: AtomicUsize = AtomicUsize::new(0);

        let mut classes = ClassRegistry::new();
        classes.add_class(ClassMetadata::class(CLASS));
        classes.add_class(ClassMetadata::interface(MANAGER_REGISTRY));
        services::register_classes(&mut classes);
        fixtures::register_classes(&mut classes);

        let kernel = Self {
            services_callback: Box::new(callback),
            key: KERNELS.fetch_add(1, Ordering::SeqCst),
            classes: Arc::new(classes),
        };
        let kernel = Kernel::create("dev", true, kernel).unwrap();
        kernel.boot().unwrap();
        kernel.get_container().unwrap()
    }

    fn temp_dir() -> String {
        env::temp_dir().to_string_lossy().replace('\\', "/")
    }
}

/// `new class implements CompilerPassInterface`.
struct PublicDoctrinePass;

impl CompilerPassInterface for PublicDoctrinePass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface@anonymous"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        container.find_definition("doctrine")?.set_public(true);
        Ok(())
    }
}

impl KernelSubclass for IntegrationTestKernel {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(Arc::clone(&self.classes))
    }

    fn get_container_class(&self, kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!(
            "test{}{}",
            self.key,
            kernel.do_get_container_class()?
        ))
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(DoctrineFixturesBundle::bundle()),
            Arc::new(FooBundle::bundle()),
        ])
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "a failed test leaves nothing to undo"
    )]
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let mut c = container.lock().unwrap_or_else(PoisonError::into_inner);
        if !c.has_definition("kernel") {
            c.register("kernel", Some(CLASS))?
                .set_synthetic(true)
                .set_public(true);
        }

        c.register("doctrine", Some(MANAGER_REGISTRY))?;

        (self.services_callback)(&mut c)?;

        c.add_object_resource(CLASS)?;
        drop(c);
        Ok(())
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(env!("CARGO_MANIFEST_DIR").replace('\\', "/"))
    }

    fn get_cache_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/doctrine_fixtures_bundle{}-{}",
            Self::temp_dir(),
            process::id(),
            self.key
        ))
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(Self::temp_dir()))
    }

    fn build(&self, _kernel: &AppKernel<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(PublicDoctrinePass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}
