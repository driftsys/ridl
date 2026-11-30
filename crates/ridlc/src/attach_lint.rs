//! RSDL-808 `component-not-attachable`: a component uses an interface that has
//! no generated Rust type, so the generated crate has no attach table for it.
//!
//! The Rust backend finds the components (`unattachable_components`), and this
//! module places the warning on the component's declared name, or on the system
//! member line of an implicit component. The build raises the lint before it
//! applies the lint levels, so a level at `deny` stops the build before any
//! artifact is written.

use ridl_backend_rust::Unattachable;
use ridl_core::RidlDatabase;
use ridl_core::diag::{DiagCode, Diagnostic, Severity, SourceMap, Span};
use ridl_sem::CheckedSystem;

/// One RSDL-808 warning for each component of `unattachable`. Every component
/// of the lowered system is in the closure, so none is missing in a build; a
/// component that is missing draws nothing.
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
            debug_assert!(
                false,
                "component `{}` is not in the closure",
                entry.component
            );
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
