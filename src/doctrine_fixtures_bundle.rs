//! `DoctrineFixturesBundle`: the bundle, which registers the compiler
//! passes.
//!
//! Upstream: doctrine/doctrine-fixtures-bundle src/DoctrineFixturesBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the container holds its extensions and classes as an Arc"
)]

use std::sync::Arc;

use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::DoctrineFixturesExtension;
use crate::dependency_injection::compiler_pass::{FixturesCompilerPass, PurgerFactoryCompilerPass};
use crate::services::run_time_classes;

/// `final class DoctrineFixturesBundle extends Bundle`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DoctrineFixturesBundle;

impl DoctrineFixturesBundle {
    /// `DoctrineFixturesBundle::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\FixturesBundle\\DoctrineFixturesBundle";

    /// `new DoctrineFixturesBundle()`; `getPath()` is the package's
    /// directory under `vendor://`.
    #[must_use]
    pub fn bundle() -> Bundle<Self> {
        Bundle::new(Self::CLASS, Self).with_path("vendor://doctrine/doctrine-fixtures-bundle")
    }
}

impl BundleSubclass for DoctrineFixturesBundle {
    fn file_name(&self) -> String {
        "vendor://doctrine/doctrine-fixtures-bundle/src/DoctrineFixturesBundle.php".to_owned()
    }

    fn build(_bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        // Rust only: the bundle's classes get their Rust constructors, as
        // PHP's autoloader finds them once the bundle is installed.
        let mut classes = (*container.class_registry()).clone();
        classes.adopt_implementations(&run_time_classes());
        container.set_class_registry(Arc::new(classes));

        container.add_compiler_pass(
            Pass::new(FixturesCompilerPass),
            PassType::BeforeOptimization,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(PurgerFactoryCompilerPass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(DoctrineFixturesExtension)))
    }
}
