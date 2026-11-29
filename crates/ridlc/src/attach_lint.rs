//! RSDL-808 `component-not-attachable`: a component uses an interface that has
//! no generated Rust type, so the generated crate has no attach table for it.
//!
//! The Rust backend finds the components (`generate_instances_module_with`
//! returns each one it left without a marker type), and this module places the
//! warning on the component's declared name, or on the system member line of an
//! implicit component.

use ridl_backend_rust::Unattachable;
use ridl_core::RidlDatabase;
use ridl_core::diag::{DiagCode, Diagnostic, Severity, SourceMap, Span};
use ridl_sem::CheckedSystem;

/// One RSDL-808 warning for each component of `unattachable`. A component the
/// closure does not hold draws nothing; every component of the lowered system
/// is in the closure, so none is skipped in a build.
pub(crate) fn component_not_attachable(
    db: &RidlDatabase,
    system: &CheckedSystem,
    unattachable: &[Unattachable],
    sources: &mut SourceMap,
) -> Vec<Diagnostic> {
    let Some(closure) = &system.closure else {
        return Vec::new();
    };
    let mut diagnostics = Vec::new();
    for entry in unattachable {
        let Some(component) = closure
            .components
            .iter()
            .find(|component| component.qualified_name() == entry.component)
        else {
            continue;
        };
        let site = &component.site;
        diagnostics.push(Diagnostic {
            code: DiagCode::RSDL_808,
            severity: Severity::Warning,
            message: format!(
                "component `{}` has no attach table in the Rust crate: its interface `{}` has \
                 no generated Rust type",
                entry.component, entry.interface
            ),
            primary: Span {
                file: sources.file_id(site.file.path(db), site.file.text(db)),
                range: site.range,
            },
            labels: Vec::new(),
            fixits: Vec::new(),
        });
    }
    diagnostics
}
