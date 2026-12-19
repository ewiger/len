//! The standard library, written in LEN and embedded in every library/binary
//! build. Imports compile it with the normal parser and elaborator, once per
//! checking session. No project files, LEN_PATH or installation are needed.

use crate::elaborator::{Conflict, Loader};

pub const MODULES: &[(&str, &str)] = &[
    ("std.logic", include_str!("../lib/std/logic.len")),
    ("std.resolution", include_str!("../lib/std/resolution.len")),
    (
        "std.knowledge",
        include_str!("../lib/std/knowledge/mod.len"),
    ),
    (
        "std.knowledge.inquiry",
        include_str!("../lib/std/knowledge/inquiry.len"),
    ),
    (
        "std.knowledge.truth",
        include_str!("../lib/std/knowledge/truth.len"),
    ),
];

pub fn source(module: &str) -> Option<&'static str> {
    MODULES
        .iter()
        .find(|(name, _)| *name == module)
        .map(|(_, source)| *source)
}

fn standard(module: &str) -> bool {
    module == "std" || module.starts_with("std.")
}

/// `std` is a compiler-owned namespace. User modules and configuration must
/// not silently change the ontology of an installed standard library.
pub(crate) struct WithLibrary<'a>(pub &'a dyn Loader);

impl Loader for WithLibrary<'_> {
    fn load(&self, module: &str) -> Option<String> {
        if standard(module) {
            source(module).map(str::to_string)
        } else {
            self.0.load(module)
        }
    }

    fn conflict(&self, module: &str) -> Option<Conflict> {
        if standard(module) {
            None
        } else {
            self.0.conflict(module)
        }
    }

    fn configuration(&self, module: &str) -> Result<String, String> {
        if standard(module) {
            Ok(String::new())
        } else {
            self.0.configuration(module)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        elaborator::{check_file, NoImports},
        syntax::Level,
    };

    #[test]
    fn every_bundled_module_compiles_as_ontology_only() {
        for (name, source) in MODULES {
            let result = check_file(source, name, Level::OntologyOnly, &NoImports);
            assert!(
                result.diagnostics.is_empty(),
                "{name}: {:?}",
                result.diagnostics
            );
            assert!(result.module.requests.is_empty());
        }
    }

    #[test]
    fn host_files_do_not_override_the_standard_library() {
        struct Host;
        impl Loader for Host {
            fn load(&self, _: &str) -> Option<String> {
                Some("type Bogus".into())
            }
        }
        let result = check_file(
            "module user\nfrom std.knowledge import Context\nconst K: Context",
            "user",
            Level::OntologyOnly,
            &Host,
        );
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(result.module.constants[0].1, "std.knowledge.Context");
    }
}
