//! `ridlc-gen-rust` — the reference codegen plugin over the Rust backend
//! (ADR-0020 decision 10; `docs/design/codegen-plugins.md`).
//!
//! It is the process-host form of `--emit rust`: the request on standard
//! input, in canonical protobuf JSON; the response on standard output, in
//! the same encoding, with one file, `<artifact_base>.rs`. It generates
//! through the same [`Backend`] the in-process host calls, so what the
//! parity test in `tests/parity.rs` compares is the two hosts over one
//! backend — the framing, the two encodings on the pipe, and `ridlc`
//! writing the file.
//!
//! It exists because the Rust backend reads the lowered model: before that the
//! backend read the raw IR, a plugin has none, and the exit test could only be
//! run over `ridlc-gen-model`.
//! What a plugin owes the host, in order, and what this one does:
//!
//! - **Read one document from standard input.** Standard input that is not
//!   a `CodegenRequest` is a message on standard error and exit 1; the host
//!   reports the exit, naming the plugin.
//! - **Refuse a `schema` it does not know** (IR specification §7), with a
//!   diagnostic naming both values — a response, exit 0, because the host
//!   can read it.
//! - **Refuse a nested member of another package.** A nested member whose
//!   interface another package declares gets one error diagnostic and the
//!   response holds no file (driftsys/ridl#1545). A plugin receives the model
//!   of one package, so it cannot tell whether the Rust emitter skips that
//!   interface, and the face it would write refers to items that do not exist
//!   when the emitter does. `--emit rust` has the whole scope and refuses an
//!   interface it skips, and a nested interface with a stream member or an
//!   upload, with RIDL-168.
//! - **Never touch the filesystem** (ADR-0020 decision 9). This binary opens
//!   no file.
//! - **Write one document to standard output** and exit 0.

use std::io::{Read as _, Write as _};
use std::process::ExitCode;

use ridl_backend_rust::Backend;
use ridl_ir::codegen::{self, Backend as _, v1};

/// One error diagnostic per nested member of the request's package whose
/// interface another package declares, in model order.
fn foreign_nested_refusals(request: &v1::CodegenRequest) -> Vec<v1::Diagnostic> {
    let Some(model) = request.model.as_ref() else {
        return Vec::new();
    };
    let package = model
        .name
        .as_ref()
        .map(|name| name.dotted.as_str())
        .unwrap_or_default();
    let mut refusals = Vec::new();
    for interface in &model.interfaces {
        let outer = match interface.identity.as_ref() {
            Some(v1::interface::Identity::Declared(spellings)) => spellings.declared.as_str(),
            Some(v1::interface::Identity::Service(name)) => name.dotted.as_str(),
            None => "",
        };
        for slot in &interface.slots {
            let Some(v1::interaction_slot::Occupant::Nested(nested)) = slot.occupant.as_ref()
            else {
                continue;
            };
            let Some(target) = nested.target.as_ref() else {
                continue;
            };
            if target.package == package {
                continue;
            }
            let member = nested
                .name
                .as_ref()
                .map(|name| name.declared.as_str())
                .unwrap_or_default();
            refusals.push(codegen::error(format!(
                "nested member `{outer}.{member}` names interface `{}`, which package `{}` \
                 declares; a plugin receives the model of one package, so ridlc-gen-rust \
                 cannot tell whether the Rust emitter generates a face for that interface, \
                 and it refuses every nested member of another package \
                 (driftsys/ridl#1545)",
                target.reference, target.package,
            )));
        }
    }
    refusals
}

fn main() -> ExitCode {
    let mut input = String::new();
    if let Err(err) = std::io::stdin().read_to_string(&mut input) {
        eprintln!("ridlc-gen-rust: cannot read standard input: {err}");
        return ExitCode::FAILURE;
    }
    let request = match codegen::request_from_json(&input) {
        Ok(request) => request,
        Err(err) => {
            eprintln!(
                "ridlc-gen-rust: standard input is not a `ridl.codegen.v1.CodegenRequest`: {err}"
            );
            return ExitCode::FAILURE;
        }
    };

    let response = if request.schema == codegen::SCHEMA {
        let refusals = foreign_nested_refusals(&request);
        if refusals.is_empty() {
            Backend.generate(&request)
        } else {
            v1::CodegenResponse {
                files: Vec::new(),
                diagnostics: refusals,
            }
        }
    } else {
        v1::CodegenResponse {
            files: Vec::new(),
            diagnostics: vec![codegen::error(format!(
                "ridlc-gen-rust reads `{}` and the request is `{}`",
                codegen::SCHEMA,
                request.schema
            ))],
        }
    };

    let output = match codegen::response_to_json(&response) {
        Ok(output) => output,
        Err(err) => {
            eprintln!("ridlc-gen-rust: cannot render the response: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mut stdout = std::io::stdout().lock();
    if let Err(err) = stdout
        .write_all(output.as_bytes())
        .and_then(|()| stdout.flush())
    {
        eprintln!("ridlc-gen-rust: cannot write standard output: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
